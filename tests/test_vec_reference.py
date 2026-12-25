"""Int16 codes, the space and the meeting against a plain reference written apart (`tests/reference/vec.py`,
standard library only).

Three kinds of test, each on the built package as a black box. Every small input, with the reference's answer
and its bytes beside the package's: every vector of one to three values drawn from ten exact values, every pair
of those of one or two values, codes at both ends of an i16 and scales at the ends of their fields, every space
over a small set of fields, every meeting the constructor is handed over small fields, and every pair of rows
over three slots with values -1, 0 and 1, with zeros listed and left out, in both orders. Forged values, each
refused by `read` or told by `verify_meeting`, with the true one beside them, which passes. And every refusal,
in its order within a call.
"""
import hashlib
import importlib.util
import itertools
import math
import random
import struct
import sys
import unittest
from fractions import Fraction as F
from pathlib import Path

from fastwsp import OutsideDomain, Overflow
from fastwsp.ground.vec import Int8Vectors, Int16Vectors, Meeting, Space, meet, verify_meeting

_spec = importlib.util.spec_from_file_location("vec_reference", Path(__file__).parent / "reference" / "vec.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

VARIANT = {"OutsideDomain": OutsideDomain, "Overflow": Overflow}
I64_MIN, I64_MAX, I128_MIN, I128_MAX, U64_MAX = ref.I64_MIN, ref.I64_MAX, ref.I128_MIN, ref.I128_MAX, ref.U64_MAX
TEN = [-3.0, -1.0, 0.0, 1.0, 2.0, 5.0, 0.5, -0.75, 32767.0, 65535 / 2]
D1 = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
D2 = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"


def answer(call):
    """("value", result) or ("refused", variant name), for the package and the reference alike."""
    try:
        return ("value", call())
    except ref.Refused as e:
        return ("refused", e.variant)
    except OutsideDomain:
        return ("refused", "OutsideDomain")
    except Overflow:
        return ("refused", "Overflow")


def fields(v):
    """What a set of int16 vectors is, read through the package's accessors."""
    return (v.dim, [v.row(i) for i in range(len(v))], [v.scale(i) for i in range(len(v))])


def ref_fields(v):
    return (v.dim, v.codes, [tuple(s) for s in v.scales])


def space_of(s):
    return ref.space(s.splitter, s.rules, s.family, s.width, s.coding)


def built(sp):
    return Space(sp.width, sp.coding, sp.family, sp.splitter, sp.rules)


def meeting_fields(m):
    return (m.space, m.shared, m.first, m.dot)


class Int16AgainstTheReference(unittest.TestCase):
    def assertSameVectors(self, v, r):
        self.assertEqual(fields(v), ref_fields(r))
        self.assertEqual(v.bytes(), ref.to_bytes(r))
        self.assertEqual(v.digest(), ref.digest(ref.to_bytes(r)))
        self.assertEqual(v.codes(), r.flat())

    def test_the_worked_examples(self):
        e1 = Int16Vectors.from_i64(2, [3, 4, 6, 8])
        self.assertSameVectors(e1, ref.from_i64(2, [3, 4, 6, 8]))
        self.assertEqual(e1.bytes().hex(), "696e743136203220322020202020200a01018000dcffffff01018000ddffffff"
                                           "ff5fff7fff5fff7f")
        self.assertEqual(e1.digest(), "452806e6a126d105104a10c4b20c4e5338b799691ccabbf961d797b4bdbcc920")
        self.assertEqual((e1.code_dot(0, e1, 1), e1.cosine(0, e1, 1, 8), e1.cosine(0, e1, 1, 62)),
                         (1677606914, 256, 4611686018427387904))
        self.assertEqual(e1.similarity(0, e1, 1), F(59029162642577681293825, 1180591620717411303424))
        self.assertEqual(e1.bound(0, e1, 1), F(8070733926009584125, 4722366482869645213696))
        for values, digest in (([1], "a6feaaef951b7fb1017c98d9508bacf279c0f9a11abce8cbd1645d3620c35359"),
                               ([0], "9d6d4232f654b98bf70eec7765b50be97a0b576a387ec42620316c47680f99dc"),
                               ([I64_MIN], "c51a9467f316d3cd294edae892d0bb01325d8d26eeac4f1fe88e615875cb902c"),
                               ([I64_MAX, I64_MIN, 1], "ebb021b4874a43e7990bdde2515193f785819a8dcb3221d83959292ad119cbf1")):
            v = Int16Vectors.from_i64(len(values), values)
            self.assertSameVectors(v, ref.from_i64(len(values), values))
            self.assertEqual(v.digest(), digest)
        e3 = Int16Vectors.from_i64(3, [])
        self.assertEqual((len(e3), e3.dim, e3.digest()),
                         (0, 3, "33be01ec13b5ccb8f73b5c5e7542e8e4656e931bb9119c9684418dbb784bed19"))
        for values, digest in (([sys.float_info.max, -sys.float_info.max],
                                "3ce1d27864383e538925d72cf6327ebdfa53084b4c6e95bca9d2dcea0c366c77"),
                               ([5e-324, 0.0], "f5d946274d930f0d3741ed0c8aa5b2267945da0d4c279d086080bd688bd37425"),
                               ([0.1, 0.2, -0.3], "d9adf64e2713b8618ad9a9830d531375a970003a087b0999d80315bcbd361bdf"),
                               ([32767.0, 0.5, 1.5, -2.5], "a44e265a993ee975d1298c6094a9d0a7e0e3e1ffcb51b502ccf0ae9f28e28804")):
            v = Int16Vectors.from_f64(len(values), values)
            self.assertSameVectors(v, ref.from_f64(len(values), values))
            self.assertEqual(v.digest(), digest)
        e6 = Int16Vectors.from_i64(2, [1000, 3, 1000, 5, 1000, 4])
        self.assertEqual((e6.cosine(0, e6, 2, 62), e6.cosine(1, e6, 2, 62)), (4611683679732658453, 4611683679770323164))
        self.assertEqual(e6.digest(), "0bd888cd4129aa6d04568601821594a2e7cc1cf267d90f12245ffbb9cf3233b9")
        e8 = Int16Vectors.from_i64(12345, [0] * 1_234_500)
        data = e8.bytes()
        self.assertEqual((len(data), data[:16], e8.digest()), (2_469_816, b"int16 100 12345\n",
                         "2e045fa3e4699d83a25b6b158497295bbf9402ed3fb647f5905e08213c63186e"))

    def test_every_small_vector_has_the_reference_codes_scale_and_bytes(self):
        seen = 0
        for d in (1, 2, 3):
            for values in itertools.product(TEN, repeat=d):
                v, r = Int16Vectors.from_f64(d, list(values)), ref.from_f64(d, list(values))
                self.assertSameVectors(v, r)
                self.assertEqual(Int16Vectors.read(v.bytes()), v)
                # I1 to I3 stated directly.
                (m, e), row = v.scale(0), v.row(0)
                peak = max(abs(F(x)) for x in values)
                if peak == 0:
                    self.assertEqual(((m, e), row), ((0, 0), [0] * d))
                else:
                    s = F(m) * F(2) ** e
                    below = F(m - 1) * F(2) ** e if m > 1 << 23 else F((1 << 24) - 1) * F(2) ** (e - 1)
                    self.assertTrue(1 << 23 <= m < 1 << 24 and 32767 * s >= peak > 32767 * below)
                    self.assertEqual(max(map(abs, row)), 32767)
                    for x, q in zip(values, row):
                        self.assertTrue(abs(2 * (F(x) - q * s)) <= s)
                        if abs(2 * (F(x) - q * s)) == s:
                            self.assertEqual(q % 2, 0)
                    # I8: finer than int8.
                    m8, e8 = Int8Vectors.from_f64(d, list(values)).scale(0)
                    s8 = F(m8) * F(2) ** e8
                    self.assertTrue(32767 * s * (1 << 23) <= 127 * s8 * ((1 << 23) + 1))
                if all(F(x).denominator == 1 for x in values):
                    self.assertEqual(Int16Vectors.from_i64(d, [int(x) for x in values]), v)
                seen += 1
        self.assertEqual(seen, 1110)

    def test_every_small_pair_has_the_reference_similarity_bound_and_cosine(self):
        sets = {}
        for d in (1, 2):
            for values in itertools.product(TEN, repeat=d):
                sets.setdefault(d, []).append((values, Int16Vectors.from_f64(d, list(values)),
                                               ref.from_f64(d, list(values)), Int8Vectors.from_f64(d, list(values))))
        pairs = 0
        for d, items in sets.items():
            for (x, v, rv, v8), (y, w, rw, w8) in itertools.product(items, repeat=2):
                self.assertEqual(v.code_dot(0, w, 0), ref.code_dot(rv, 0, rw, 0))
                similarity, bound = v.similarity(0, w, 0), v.bound(0, w, 0)
                self.assertEqual((similarity, bound), (ref.similarity(rv, 0, rw, 0), ref.bound(rv, 0, rw, 0)))
                dot = sum(F(a) * F(b) for a, b in zip(x, y))
                self.assertTrue(abs(dot - similarity) <= bound)
                self.assertTrue(bound <= v8.bound(0, w8, 0))
                for f in (0, 31, 62):
                    self.assertEqual(answer(lambda: v.cosine(0, w, 0, f)), answer(lambda: ref.cosine(rv, 0, rw, 0, f)))
                pairs += 1
        self.assertEqual(pairs, 10_100)

    def test_seeded_vectors_over_all_of_i64_and_the_whole_range_of_f64(self):
        # Doubles whose exponents are drawn over the whole of f64, subnormals among them, as random bits; whole
        # numbers over all of i64 and small ones; the scale's rule, the codes, the bytes, and for pairs I4 and I9.
        draw = random.Random(20261225)

        def double():
            while True:
                x = struct.unpack("<d", draw.getrandbits(64).to_bytes(8, "little"))[0]
                if x == x and abs(x) != float("inf"):
                    return x

        def value(kind):
            return (double(), draw.randrange(I64_MIN, I64_MAX + 1), draw.randrange(-40000, 40001))[kind]

        pairs = 0
        for k in range(3000):
            d, kind = 1 + k % 6, k % 3
            x, y = [value(kind) for _ in range(d)], [value(kind) for _ in range(d)]
            if kind == 0:
                # A vector whose values lie within a few binades of each other, beside one spread over all of them.
                near = [math.ldexp(math.frexp(t)[0], math.frexp(x[0])[1] - draw.randrange(0, 60)) for t in y]
                made = [(Int16Vectors.from_f64(d, x), ref.from_f64(d, x), Int8Vectors.from_f64(d, x)),
                        (Int16Vectors.from_f64(d, near), ref.from_f64(d, near), Int8Vectors.from_f64(d, near))]
                exact = [[F(t) for t in x], [F(t) for t in near]]
            else:
                made = [(Int16Vectors.from_i64(d, x), ref.from_i64(d, x), Int8Vectors.from_i64(d, x)),
                        (Int16Vectors.from_i64(d, y), ref.from_i64(d, y), Int8Vectors.from_i64(d, y))]
                exact = [[F(t) for t in x], [F(t) for t in y]]
            for v, r, v8 in made:
                self.assertSameVectors(v, r)
                if any(r.flat()):
                    m16, e16 = v.scale(0)
                    m8, e8 = v8.scale(0)
                    self.assertTrue(32767 * F(m16) * F(2) ** e16 * (1 << 23) <= 127 * F(m8) * F(2) ** e8 * ((1 << 23) + 1))
            (v, r, v8), (w, rw, w8) = made
            got = answer(lambda: (v.similarity(0, w, 0), v.bound(0, w, 0)))
            self.assertEqual(got, answer(lambda: (ref.similarity(r, 0, rw, 0), ref.bound(r, 0, rw, 0))))
            if got[0] == "value":
                similarity, bound = got[1]
                dot = sum(a * b for a, b in zip(*exact))
                self.assertTrue(abs(dot - similarity) <= bound)
                eight = answer(lambda: v8.bound(0, w8, 0))
                if eight[0] == "value":
                    self.assertTrue(bound <= eight[1])
                pairs += 1
            for f in (0, 62):
                self.assertEqual(answer(lambda: v.cosine(0, w, 0, f)), answer(lambda: ref.cosine(r, 0, rw, 0, f)))
        self.assertTrue(pairs > 1000)

    def test_sparse_rows_over_three_slots_give_what_their_values_written_out_give(self):
        rows = []
        for values in itertools.product((-1, 0, 1, I64_MIN, I64_MAX), repeat=3):
            rows.append([(k, x) for k, x in enumerate(values) if x])
            rows.append([(k, x) for k, x in enumerate(values)])
        dense = [x for row in rows for x in (dict(row).get(k, 0) for k in range(3))]
        sparse = Int16Vectors.from_sparse(3, rows)
        self.assertEqual(sparse, Int16Vectors.from_i64(3, dense))
        self.assertSameVectors(sparse, ref.from_sparse(3, rows))

    def test_codes_at_both_ends_and_scales_at_the_ends_of_their_fields(self):
        scales = [(1 << 23, 0), ((1 << 24) - 1, 0), (1 << 23, ref.I32_MAX), (1 << 23, ref.I32_MIN),
                  ((1 << 24) - 1, ref.I32_MAX), ((1 << 24) - 1, ref.I32_MIN), (8388865, -38)]
        rows = [[32767, -32767], [-32767, 32767], [32767, 32767], [-32767, 0], [1, 32767]]
        made = []
        for scale, row in itertools.product(scales, rows):
            data = ref.header("int16", 1, 2) + struct.pack("<Ii", *scale) + struct.pack("<2h", *row)
            v = Int16Vectors.read(data)
            self.assertEqual((v.scale(0), v.row(0), v.bytes()), (scale, row, data))
            made.append((v, ref.read(data)))
        for (v, rv), (w, rw) in itertools.product(made, repeat=2):
            for name in ("similarity", "bound"):
                self.assertEqual(answer(lambda: getattr(v, name)(0, w, 0)),
                                 answer(lambda: getattr(ref, name)(rv, 0, rw, 0)), (v.scale(0), w.scale(0), name))
            self.assertEqual(v.cosine(0, w, 0, 62), ref.cosine(rv, 0, rw, 0, 62))
        top, low = Int16Vectors.read(made[2 * 5][0].bytes()), Int16Vectors.read(made[3 * 5][0].bytes())
        self.assertEqual(answer(lambda: top.similarity(0, top, 0)), ("refused", "Overflow"))
        self.assertEqual(answer(lambda: top.similarity(0, low, 0))[0], "value")
        # A code of -32768, a mantissa one past either end, zeros with a scale, a scale with no code.
        for scale, row in (((1 << 23, 0), [-32768, 1]), (((1 << 23) - 1, 0), [32767, 0]), ((1 << 24, 0), [32767, 0]),
                           ((0, 1), [0, 0]), ((1, 0), [0, 0]), ((0, 0), [32767, 0]), ((1 << 23, 0), [32766, 0]),
                           ((1 << 23, 0), [-32768, 32767])):
            data = ref.header("int16", 1, 2) + struct.pack("<Ii", *scale) + struct.pack("<2h", *row)
            self.assertEqual(answer(lambda: Int16Vectors.read(data)), ("refused", "OutsideDomain"), (scale, row))
            self.assertEqual(answer(lambda: ref.read(data)), ("refused", "OutsideDomain"))


class ReadAgainstTheReference(unittest.TestCase):
    def agree(self, data):
        got, want = answer(lambda: fields(Int16Vectors.read(data))), answer(lambda: ref_fields(ref.read(data)))
        self.assertEqual(got, want, data)
        if got[0] == "value":
            self.assertEqual(Int16Vectors.read(data).bytes(), data)
        return got[0]

    def test_every_single_byte_of_e1_changed_is_refused_or_read_as_itself(self):
        data = Int16Vectors.from_i64(2, [3, 4, 6, 8]).bytes()
        self.assertEqual(self.agree(data), "value")
        kinds = {"value": 0, "refused": 0}
        for at in range(len(data)):
            for byte in range(256):
                if byte != data[at]:
                    kinds[self.agree(data[:at] + bytes([byte]) + data[at + 1:])] += 1
        self.assertEqual(sum(kinds.values()), 40 * 255)
        self.assertTrue(kinds["value"] > 0 and kinds["refused"] > 0)

    def test_every_fault_of_the_header_and_the_length_is_refused(self):
        data = Int16Vectors.from_i64(2, [3, 4, 6, 8]).bytes()
        body = data[16:]
        heads = [b"int8  2 2      \n", b"Int16 2 2      \n", b"int16 02 2     \n", b"int16 2 02     \n",
                 b"int16 +2 2     \n", b"int16 -2 2     \n", b"int16\t2 2      \n", b"int16  2 2     \n",
                 b"int16 2  2     \n", b"int16 2 2     \t\n", b"int16 2 2       ", b" int16 2 2     \n",
                 b"int16 2 2\n      ", b"int16 2 0      \n", b"int16 2 3      \n", b"int16 1 2      \n",
                 b"int16 2 2               \n"]
        for head in heads:
            self.assertEqual(self.agree(head + body), "refused", head)
        for cut in (data[:-1], data[:-2], data + b"\0", data + b"\0\0", data[:16], data[:15], b"", b"\n"):
            self.assertEqual(self.agree(cut), "refused", cut)
        # E1 with its last code -32768, and with no code of 32767 in either vector.
        self.assertEqual(self.agree(data[:-2] + bytes.fromhex("0080")), "refused")
        self.assertEqual(self.agree(data.replace(bytes.fromhex("ff7f"), bytes.fromhex("fe7f"))), "refused")
        for n, dim in ((1 << 64, 1), (1, 1 << 64), (U64_MAX, 1), (1, U64_MAX), (1 << 62, 4), (U64_MAX, U64_MAX)):
            self.assertEqual(self.agree(ref.header("int16", n, dim) + body), "refused", (n, dim))
        for n, dim in ((0, 1), (0, U64_MAX), (0, 1 << 64)):
            self.agree(ref.header("int16", n, dim))


class Int16Refusals(unittest.TestCase):
    def test_what_the_constructors_refuse_in_order(self):
        nan, inf = float("nan"), float("inf")
        cases = [
            (lambda: Int16Vectors.from_i64(0, []), "OutsideDomain"),
            (lambda: Int16Vectors.from_i64(2, [1, 2, 3]), "OutsideDomain"),
            (lambda: Int16Vectors.from_f64(0, [nan]), "OutsideDomain"),
            (lambda: Int16Vectors.from_f64(2, [nan, 1.0, 2.0]), "OutsideDomain"),
            (lambda: Int16Vectors.from_f64(1, [nan]), "OutsideDomain"),
            (lambda: Int16Vectors.from_f64(1, [inf]), "OutsideDomain"),
            (lambda: Int16Vectors.from_f64(1, [-inf]), "OutsideDomain"),
            (lambda: Int16Vectors.from_sparse(0, []), "OutsideDomain"),
            (lambda: Int16Vectors.from_sparse(2, [[(2, 1)]]), "OutsideDomain"),
            (lambda: Int16Vectors.from_sparse(2, [[(1, 1), (1, 1)]]), "OutsideDomain"),
            (lambda: Int16Vectors.from_sparse(2, [[(1, 1), (0, 1)]]), "OutsideDomain"),
            (lambda: Int16Vectors.from_sparse(2, [[(U64_MAX, 1)]]), "OutsideDomain"),
            (lambda: Int16Vectors.from_sparse(U64_MAX, [[], []]), "Overflow"),
            (lambda: Int16Vectors.from_sparse(U64_MAX, [[]]), "Overflow"),
            # Refusal 3 before refusal 4: a slot at or past the dimension in a set too large to hold.
            (lambda: Int16Vectors.from_sparse(U64_MAX, [[(U64_MAX, 1)], []]), "OutsideDomain"),
        ]
        for call, variant in cases:
            self.assertEqual(answer(call), ("refused", variant))
        for dim, rows in ((0, []), (2, [[(2, 1)]]), (2, [[(1, 1), (1, 1)]]), (U64_MAX, [[], []]),
                          (U64_MAX, [[(U64_MAX, 1)], []])):
            self.assertEqual(answer(lambda: Int16Vectors.from_sparse(dim, rows)),
                             answer(lambda: ref.from_sparse(dim, rows)), (dim, rows))
        self.assertEqual(len(Int16Vectors.from_sparse(3, [])), 0)
        self.assertEqual(Int16Vectors.from_sparse(1, [[]]).scale(0), (0, 0))

    def test_what_the_accessors_and_the_cosines_refuse(self):
        v = Int16Vectors.from_i64(2, [3, 4, 0, 0, 1, -1])
        w = Int16Vectors.from_i64(3, [1, 2, 3])
        rv, rw = ref.from_i64(2, [3, 4, 0, 0, 1, -1]), ref.from_i64(3, [1, 2, 3])
        for i, j in itertools.product(range(4), repeat=2):
            for f in (0, 62, 63):
                self.assertEqual(answer(lambda: v.cosine(i, v, j, f)), answer(lambda: ref.cosine(rv, i, rv, j, f)))
            self.assertEqual(answer(lambda: v.code_dot(i, v, j)), answer(lambda: ref.code_dot(rv, i, rv, j)))
            self.assertEqual(answer(lambda: v.similarity(i, v, j)), answer(lambda: ref.similarity(rv, i, rv, j)))
            self.assertEqual(answer(lambda: v.bound(i, v, j)), answer(lambda: ref.bound(rv, i, rv, j)))
        for i in range(4):
            for f in (0, 62, 63):
                self.assertEqual(answer(lambda: v.cosines(i, v, f)), answer(lambda: ref.cosines(rv, i, rv, f)))
            self.assertEqual(answer(lambda: v.row(i)), answer(lambda: rv.codes[i] if i < 3 else ref.pair(rv, i, rv, 0)))
            self.assertEqual(answer(lambda: v.scale(i)), answer(lambda: rv.scales[i] if i < 3 else ref.pair(rv, i, rv, 0)))
        for call in (lambda: v.code_dot(0, w, 0), lambda: v.cosine(0, w, 0, 8), lambda: v.cosines(0, w, 8),
                     lambda: v.similarity(0, w, 0), lambda: v.bound(0, w, 0)):
            self.assertEqual(answer(call), ("refused", "OutsideDomain"))
        self.assertEqual(v.cosines(0, Int16Vectors.from_i64(2, []), 8), [])
        self.assertEqual(v.cosines(0, v, 62), [4611686018427387904, None, ref.cosine(rv, 0, rv, 2, 62)])


class SpaceAgainstTheReference(unittest.TestCase):
    def test_every_small_space_has_the_reference_text_bytes_and_digest(self):
        spaces = []
        for splitter, rules, family, width, coding in itertools.product(
                (None, D1, D2), (None, D1), ref.FAMILIES, (1, 2, 1024, U64_MAX), ref.CODINGS):
            s, r = Space(width, coding, family, splitter, rules), ref.space(splitter, rules, family, width, coding)
            self.assertEqual((s.splitter, s.rules, s.family, s.width, s.coding), (splitter, rules, family, width, coding))
            self.assertEqual((s.text(), s.bytes(), s.digest()), (r.text(), r.bytes(), r.digest()))
            self.assertEqual(s.bytes(), s.text().encode())
            self.assertEqual(s.digest(), hashlib.sha256(s.bytes()).hexdigest())
            spaces.append((s, (splitter, rules, family, width, coding)))
        self.assertEqual(len(spaces), 3 * 2 * 3 * 4 * 3)
        for (s, a), (t, b) in itertools.product(spaces, repeat=2):
            self.assertEqual(s.digest() == t.digest(), a == b)
            self.assertEqual(answer(lambda: s.same(t)), ("value", None) if a == b else ("refused", "OutsideDomain"))
        self.assertEqual(Space(1, "counts", "none").digest(),
                         "d2b2f9c8fa15a44f2b1d7bbbad333cf14b1cdf2d318a4c6f3d78be58b9b8b0bd")
        s2, s3 = Space(1024, "counts", "fnv1a64"), Space(1024, "counts", "fnv1a64-signed")
        try:
            s2.same(s3)
        except OutsideDomain as e:
            self.assertTrue(s2.digest() in str(e) and s3.digest() in str(e), str(e))
        else:
            self.fail("two spaces that differ were the same")

    def test_what_a_space_refuses(self):
        for args in ((0, "counts", "none"), (1, "int32", "none"), (1, "counts", "murmur"), (1, "", "none"),
                     (1, "Int8", "none"), (1, "counts", "None"), (1, "counts", "none", D1.upper()),
                     (1, "counts", "none", D1[:63]), (1, "counts", "none", D1 + "0"), (1, "counts", "none", None, "g" * 64),
                     (1, "counts", "none", None, D1[:63]), (1, "counts", "none", None, " " + D1[1:])):
            self.assertEqual(answer(lambda: Space(*args)), ("refused", "OutsideDomain"), args)
            width, coding, family = args[:3]
            rest = list(args[3:]) + [None] * (5 - len(args))
            self.assertEqual(answer(lambda: ref.space(rest[0], rest[1], family, width, coding)),
                             ("refused", "OutsideDomain"))

    def test_counts_are_the_hashed_counts_of_the_family(self):
        texts = [[], ["to", "be", "or", "not", "to", "be"], ["that", "is", "the", "question"], ["to", "be"],
                 ["\u00e9t\u00e9", "", "a", "a", "a"], [str(k) for k in range(200)]]
        for family, width, coding in itertools.product(ref.FAMILIES, (1, 2, 3, 1024, U64_MAX), ref.CODINGS):
            s, r = Space(width, coding, family), ref.space(None, None, family, width, coding)
            for tokens in texts:
                self.assertEqual(answer(lambda: s.counts(tokens)), answer(lambda: ref.counts(r, tokens)))
        s2 = Space(1024, "counts", "fnv1a64")
        self.assertEqual(s2.counts(["to", "be", "or", "not", "to", "be"]), [(164, 3), (320, 2), (842, 1)])
        self.assertEqual(Space(1024, "counts", "fnv1a64-signed").counts(["that", "is", "the", "question"]),
                         [(380, 1), (469, 1), (709, -1), (780, 1)])

    def test_a_space_holds_a_set_exactly_when_the_coding_and_the_width_agree(self):
        for coding, width, dim in itertools.product(ref.CODINGS, (1, 2, 3), (1, 2, 3)):
            s, r = Space(width, coding, "none"), ref.space(None, None, "none", width, coding)
            for vectors in ([], [1] * dim):
                self.assertEqual(answer(lambda: s.holds_int8(Int8Vectors.from_i64(dim, vectors))),
                                 answer(lambda: ref.holds(r, "int8", dim)))
                self.assertEqual(answer(lambda: s.holds_int16(Int16Vectors.from_i64(dim, vectors))),
                                 answer(lambda: ref.holds(r, "int16", dim)))


class MeetingAgainstTheReference(unittest.TestCase):
    S2 = ref.space(None, None, "fnv1a64", 1024, "counts")

    def test_every_small_meeting_the_constructor_is_handed(self):
        d = self.S2.digest()
        for shared, first, dot in itertools.product((0, 1, 2, U64_MAX), (None, 0, 3, U64_MAX),
                                                    (None, 0, -1, I128_MAX, I128_MIN)):
            got = answer(lambda: Meeting(d, shared, first, dot))
            self.assertEqual(got[0], answer(lambda: ref.meeting(d, shared, first, dot))[0], (shared, first, dot))
            if got[0] == "value":
                m, r = got[1], ref.meeting(d, shared, first, dot)
                self.assertEqual((meeting_fields(m), m.is_disjoint, m.text(), m.bytes(), m.digest()),
                                 (r.fields(), r.is_disjoint(), r.text(), r.bytes(), r.digest()))
            else:
                self.assertEqual(got, ("refused", "OutsideDomain"))
        for space in (d.upper(), d[:63], d + "0", "", "g" * 64):
            self.assertEqual(answer(lambda: Meeting(space, 0)), ("refused", "OutsideDomain"))

    def test_every_pair_of_rows_over_three_slots_both_ways(self):
        rows = []
        for values in itertools.product((-1, 0, 1), repeat=3):
            rows.append([(k, x) for k, x in enumerate(values) if x])
            rows.append([(k, x) for k, x in enumerate(values)])
        met = disjoint = zeros = forged = 0
        for width, coding in ((3, "counts"), (3, "int8"), (1024, "int16")):
            r = ref.space(None, None, "none", width, coding)
            s = built(r)
            others = [(shared, first, dot) for shared in range(4) for first in ((None,) if shared == 0 else range(3))
                      for dot in ((None,) if shared == 0 else range(-3, 4))]
            for (ia, a), (ib, b) in itertools.product(enumerate(rows), repeat=2):
                m, want = meet(s, a, s, b), ref.meet(r, a, r, b)
                self.assertEqual((meeting_fields(m), m.digest()), (want.fields(), want.digest()), (a, b))
                self.assertEqual(meeting_fields(meet(s, b, s, a)), want.fields())
                self.assertEqual(verify_meeting(s, a, s, b, m), [])
                self.assertEqual(verify_meeting(s, b, s, a, m), [])
                met += 1
                disjoint += m.is_disjoint
                zeros += (m.dot == 0)
                if coding == "counts" and ia % 2 == 0 and ib % 2 == 0:
                    for shared, first, dot in others:
                        if (shared, first, dot) != want.fields()[1:]:
                            self.assertNotEqual(verify_meeting(s, a, s, b, Meeting(want.space, shared, first, dot)), [])
                            forged += 1
                    # M7: a disjoint pair scored by the codes is a zero that nothing tells from a scored one.
                    if m.is_disjoint:
                        self.assertEqual(Int16Vectors.from_sparse(3, [a, b]).code_dot(0, Int16Vectors.from_sparse(3, [a, b]), 1), 0)
                        self.assertEqual(Int8Vectors.from_sparse(3, [a, b]).code_dot(0, Int8Vectors.from_sparse(3, [a, b]), 1), 0)
        self.assertEqual(met, 3 * 54 * 54)
        self.assertEqual(forged, 729 * 63)
        self.assertEqual(disjoint, 3 * 125 * 4)
        self.assertEqual(zeros, 3 * 120 * 4)

    def test_the_worked_meetings_and_those_past_i128(self):
        s2, s6, s7 = (built(ref.space(None, None, "fnv1a64", 1024, "counts")),
                      built(ref.space(None, None, "none", U64_MAX, "counts")),
                      built(ref.space(None, None, "fnv1a64", 1024, "int8")))
        lo, hi = I64_MIN, I64_MAX
        for s, a, b, digest in (
                (s2, [(164, 3), (320, 2), (842, 1)], [(380, 1), (469, 1), (709, 1), (780, 1)],
                 "39138856352fddb8bd7c4ca84ded865fabd491a89edaa3c3366239e7f9194f6e"),
                (s2, [(164, 3), (320, 2), (842, 1)], [(164, 1), (320, 1)],
                 "555c7f7d1409e152ec56bd21580f811bb1db2ff8cdc1b07c9da58b2d6cf268c1"),
                (s2, [], [], "39138856352fddb8bd7c4ca84ded865fabd491a89edaa3c3366239e7f9194f6e"),
                (s2, [(3, 1), (5, 1)], [(3, 1), (5, -1)], "97aa2733cfa154fa76f59af8cb5bf55403d2ed560a50b526eeaf7e75a7aab285"),
                (s2, [(3, 0), (5, 2)], [(3, 7), (5, 0)], "39138856352fddb8bd7c4ca84ded865fabd491a89edaa3c3366239e7f9194f6e"),
                (s2, [(0, lo)], [(0, lo)], "2828721aab118d0b9d5d40718065a61d20465b3d52593ce42683ff3b79e19edd"),
                (s2, [(0, lo), (1, lo)], [(0, hi), (1, hi)], "5fcc751e79ba5c2b73b79dc5d8e87949fbdc2a11193215c93095edb002eb5ba6"),
                (s2, [(0, hi), (1, hi)], [(0, hi), (1, hi)], "ec0f2e02f3ac3f3eb26daa47bb46de39005c4f229b45157fa3ba99cf48ef2dcd"),
                (s6, [(U64_MAX - 1, 1)], [(U64_MAX - 1, -1)], "762ad0bf2c583bf68e790f18e2955d689d5903904bfe5e554e2d31c917642f65"),
                (s2, [(0, lo), (1, lo), (2, 1)], [(0, lo), (1, lo), (2, -1)],
                 "aae6ea0c976023f53a70f34081de980c8af58c71eaf19767fabf85b571286d4f"),
                (s2, [(0, lo), (1, lo), (2, lo)], [(0, hi), (1, hi), (2, 2)],
                 "e1596c5cd2f47310ca3034b35b7abe82a885492ab3536a7d15e21255fc0631a3"),
                (s7, [(0, 127), (5, -3)], [(5, 2), (9, 127)], "e7fc727375980b5ece2696be722bcb255305ce81ad8f52feec053471be2d8765")):
            m = meet(s, a, s, b)
            self.assertEqual(m.digest(), digest)
            self.assertEqual(m.digest(), ref.meet(space_of(s), a, space_of(s), b).digest())
            self.assertEqual(verify_meeting(s, a, s, b, m), [])
            self.assertEqual(verify_meeting(s, b, s, a, m), [])
        for a, b in (([(0, lo), (1, lo)], [(0, lo), (1, lo)]),
                     ([(0, lo), (1, lo), (2, 1), (3, 1)], [(0, lo), (1, lo), (2, -1), (3, 1)]),
                     ([(0, lo), (1, lo), (2, lo), (3, -1)], [(0, hi), (1, hi), (2, 2), (3, 1)]),
                     ([(0, lo), (1, lo), (2, lo), (3, 1)], [(0, hi), (1, hi), (2, 2), (3, 1)])):
            want = answer(lambda: ref.meet(space_of(s2), a, space_of(s2), b).fields())
            self.assertEqual(answer(lambda: meeting_fields(meet(s2, a, s2, b))), want)
            for m in (Meeting(s2.digest(), 0), Meeting(s2.digest(), 4, 0, 1)):
                got = answer(lambda: verify_meeting(s2, a, s2, b, m))
                self.assertEqual(got, want if want[0] == "refused" else ("value", got[1]))
                self.assertTrue(want[0] == "refused" or got[1])
        # i128's own ends in the sum, reached and passed by one.
        self.assertEqual(meet(s2, [(0, lo), (1, lo), (2, 1)], s2, [(0, lo), (1, lo), (2, -1)]).dot, I128_MAX)
        self.assertEqual(meet(s2, [(0, lo), (1, lo), (2, lo)], s2, [(0, hi), (1, hi), (2, 2)]).dot, I128_MIN)

    def test_what_meet_and_its_checker_refuse_in_order(self):
        lo = I64_MIN
        s2, s3, s7 = (built(ref.space(None, None, "fnv1a64", 1024, "counts")),
                      built(ref.space(None, None, "fnv1a64-signed", 1024, "counts")),
                      built(ref.space(None, None, "fnv1a64", 1024, "int8")))
        s16 = built(ref.space(None, None, "fnv1a64", 1024, "int16"))
        true = Meeting(s2.digest(), 0)
        cases = [(s2, [], s3, []), (s2, [(5000, 1)], s7, []), (s2, [(1024, 1)], s2, []), (s2, [], s2, [(1024, 0)]),
                 (s2, [(5, 1), (3, 1)], s2, []), (s2, [(3, 1), (3, 1)], s2, []), (s7, [(0, 128)], s7, []),
                 (s7, [], s7, [(0, -128)]), (s16, [(0, -32768)], s16, []), (s16, [(0, 32768)], s16, []),
                 (s2, [(0, lo), (1, lo), (1024, 1)], s2, [(0, lo), (1, lo)]),
                 (s2, [(0, lo), (1, lo)], s2, [(0, lo), (1, lo), (1, 1)]), (s7, [(0, 127), (1, -127)], s7, [(0, 127)]),
                 (s16, [(0, 32767), (1, -32767)], s16, [(1, 32767)]), (s2, [(0, I64_MAX)], s2, [(0, lo)])]
        for sa, a, sb, b in cases:
            want = answer(lambda: ref.meet(space_of(sa), a, space_of(sb), b).fields())
            self.assertEqual(answer(lambda: meeting_fields(meet(sa, a, sb, b))), want, (a, b))
            got = answer(lambda: verify_meeting(sa, a, sb, b, true))
            self.assertEqual(got[0] == "refused", want[0] == "refused", (a, b))
            if want[0] == "refused":
                self.assertEqual(got, want)
        for sa, sb in ((s2, s3), (s2, s7), (s7, s16)):
            for call in (lambda: meet(sa, [(9999, 1)], sb, [(1, 1), (0, 1)]),
                         lambda: verify_meeting(sa, [(9999, 1)], sb, [], true)):
                try:
                    call()
                except OutsideDomain as e:
                    self.assertTrue(sa.digest() in str(e) and sb.digest() in str(e), str(e))
                else:
                    self.fail("two spaces met")

    def test_forged_meetings_are_told_and_the_true_ones_pass(self):
        s2r = ref.space(None, None, "fnv1a64", 1024, "counts")
        s2 = built(s2r)
        lo, hi = I64_MIN, I64_MAX
        for a, b in (([(164, 3), (320, 2), (842, 1)], [(164, 1), (320, 1)]), ([(3, 1), (5, 1)], [(3, 1), (5, -1)]),
                     ([(0, lo), (1, lo), (2, 1)], [(0, lo), (1, lo), (2, -1)]),
                     ([(0, lo), (1, lo), (2, lo)], [(0, hi), (1, hi), (2, 2)]),
                     ([(1, 4), (2, 9), (7, -2), (8, 1)], [(0, 5), (2, 3), (7, 1), (9, 1)])):
            m = meet(s2, a, s2, b)
            d, n, first, dot = meeting_fields(m)
            self.assertTrue(n > 0)
            both = [k for k, x in a if x and dict(b).get(k)]
            one_only = [k for k, x in a + b if k not in both]
            neither = [k for k in range(1024) if k not in dict(a) and k not in dict(b)][:1]
            other = ("0" if d[0] != "0" else "1") + d[1:]
            forged = [Meeting(other, n, first, dot), Meeting(d, n + 1, first, dot), Meeting(d, 0)]
            forged += [Meeting(d, n - 1, first, dot)] if n > 1 else []
            forged += [Meeting(d, n, k, dot) for k in both[1:] + one_only + neither]
            forged += [Meeting(d, n, first, x) for x in (dot + 1, dot - 1) if I128_MIN <= x <= I128_MAX]
            forged += [Meeting(d, n, first, -dot)] if dot not in (0, I128_MIN) else []
            for f in forged:
                self.assertNotEqual(verify_meeting(s2, a, s2, b, f), [], meeting_fields(f))
                self.assertNotEqual(ref.verify_meeting(s2r, a, s2r, b, ref.Meeting(*meeting_fields(f))), [])
            # The rows changed under the fixed value, so that the support changes.
            b_only = [(k, x) for k, x in b if k not in dict(a)]
            changed = [[(k, x) for k, x in a if k != first], [(k, 0) if k == first else (k, x) for k, x in a],
                       [(k, x + 1) if k == first else (k, x) for k, x in a]] + [sorted(a + b_only[:1])] * bool(b_only)
            for a2 in changed:
                self.assertNotEqual(verify_meeting(s2, a2, s2, b, m), [])
            # Controls: the rows exchanged, a listed zero added and taken out, a second space from the same fields.
            self.assertEqual(verify_meeting(s2, b, s2, a, m), [])
            self.assertEqual(verify_meeting(built(s2r), a, Space(1024, "counts", "fnv1a64", None, None), b, m), [])
            with_zero = sorted(a + [(1023, 0)])
            self.assertEqual(verify_meeting(s2, with_zero, s2, b, m), [])
            self.assertEqual(verify_meeting(s2, [(k, x) for k, x in with_zero if x], s2, b, m), [])
        # On a disjoint meeting: another space, and a slot claimed.
        a, b = [(164, 3), (320, 2), (842, 1)], [(380, 1), (469, 1), (709, 1), (780, 1)]
        m = meet(s2, a, s2, b)
        other = ("0" if m.space[0] != "0" else "1") + m.space[1:]
        for f in (Meeting(other, 0), Meeting(m.space, 1, 164, 0), Meeting(m.space, 1, 380, 3)):
            self.assertNotEqual(verify_meeting(s2, a, s2, b, f), [])
        self.assertEqual(verify_meeting(s2, a, s2, b, m), [])
        self.assertNotEqual(verify_meeting(s2, a + [(900, 1)], s2, b + [(900, 1)], m), [])


if __name__ == "__main__":
    unittest.main()
