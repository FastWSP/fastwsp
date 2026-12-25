"""fastwsp.ground.vec: int16 codes of vectors (VEC-INT16) and a space as a value, with what two rows of one space
share (VEC-SPACE), held against the worked numbers of their design, against exact arithmetic on small inputs, at the
ends of every whole number they take, and against forged meetings."""

import array
import ctypes
import hashlib
import itertools
import sys
import unittest
from fractions import Fraction as F

from fastwsp import OutsideDomain, Overflow
from fastwsp.ground.lex import hashed_counts
from fastwsp.ground.vec import Int8Vectors, Int16Vectors, Meeting, Space, meet, verify_meeting

I64_MIN, I64_MAX = -(1 << 63), (1 << 63) - 1
I128_MIN, I128_MAX = -(1 << 127), (1 << 127) - 1
U64_MAX = (1 << 64) - 1
ABC = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
EMPTY = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
S2_DIGEST = "4bb1a545fe93de2c03409f2340a03a74f3224bfaa336b41648a7647e11f7431c"
E1_BYTES = bytes.fromhex("696e743136203220322020202020200a" "01018000dcffffff01018000ddffffff" "ff5fff7fff5fff7f")


def rows(v):
    return [(v.row(i), v.scale(i)) for i in range(len(v))]


def s2():
    return Space(1024, "counts", "fnv1a64")


def holds(test, sa, a, sb, b):
    """meet's value, checked by verify_meeting and given again with the two rows exchanged."""
    m = meet(sa, a, sb, b)
    test.assertEqual(verify_meeting(sa, a, sb, b, m), [])
    test.assertEqual(meet(sb, b, sa, a), m)
    return m


class Int16VectorsTest(unittest.TestCase):
    def test_e1_to_the_byte_and_the_digest(self):
        v = Int16Vectors.from_i64(2, [3, 4, 6, 8])
        self.assertEqual(rows(v), [([24575, 32767], (8388865, -36)), ([24575, 32767], (8388865, -35))])
        self.assertEqual((len(v), v.dim, v.codes()), (2, 2, [24575, 32767, 24575, 32767]))
        self.assertEqual(v.bytes(), E1_BYTES)
        self.assertEqual(v.digest(), "452806e6a126d105104a10c4b20c4e5338b799691ccabbf961d797b4bdbcc920")
        self.assertEqual(v.digest(), hashlib.sha256(E1_BYTES).hexdigest())
        self.assertEqual(v.code_dot(0, v, 1), 1677606914)
        self.assertEqual((v.cosine(0, v, 1, 8), v.cosine(0, v, 1, 62)), (256, 1 << 62))
        self.assertEqual(v.similarity(0, v, 1), F(59029162642577681293825, 1180591620717411303424))
        self.assertEqual(v.bound(0, v, 1), F(8070733926009584125, 4722366482869645213696))
        self.assertLessEqual(abs(50 - v.similarity(0, v, 1)), v.bound(0, v, 1))
        w = Int8Vectors.from_i64(2, [3, 4, 6, 8])
        self.assertEqual(w.row(0), [95, 127])
        self.assertEqual(w.bound(0, w, 1), F(31809175218089845, 72057594037927936))
        self.assertLess(v.bound(0, v, 1), w.bound(0, w, 1))
        self.assertEqual(Int16Vectors.read(E1_BYTES), v)
        self.assertEqual(hash(Int16Vectors.read(E1_BYTES)), hash(v))
        self.assertEqual(repr(v), "Int16Vectors(len=2, dim=2)")
        self.assertEqual(v.cosines(0, v, 16), [65536, 65536])

    def test_e2_to_e7(self):
        one = lambda x: Int16Vectors.from_i64(1, [x])
        self.assertEqual(rows(one(1)), [([32767], (8388865, -38))])
        self.assertEqual(one(1).digest(), "a6feaaef951b7fb1017c98d9508bacf279c0f9a11abce8cbd1645d3620c35359")
        self.assertEqual(rows(one(-1)), [([-32767], (8388865, -38))])
        self.assertEqual(rows(one(0)), [([0], (0, 0))])
        self.assertEqual(one(0).bytes(), bytes.fromhex("696e743136203120312020202020200a00000000000000000000"))
        self.assertEqual(one(0).digest(), "9d6d4232f654b98bf70eec7765b50be97a0b576a387ec42620316c47680f99dc")
        self.assertEqual(rows(one(I64_MAX)), [([32767], (8388865, 25))])
        self.assertEqual(rows(one(I64_MIN)), [([-32767], (8388865, 25))])
        self.assertEqual(one(I64_MIN).digest(), "c51a9467f316d3cd294edae892d0bb01325d8d26eeac4f1fe88e615875cb902c")
        none = Int16Vectors.from_i64(3, [])
        self.assertEqual((len(none), none.dim, none.bytes().hex()), (0, 3, "696e743136203020332020202020200a"))
        self.assertEqual(none.digest(), "33be01ec13b5ccb8f73b5c5e7542e8e4656e931bb9119c9684418dbb784bed19")
        with self.assertRaisesRegex(OutsideDomain, "there is no vector 0: there are 0"):
            none.row(0)
        big = Int16Vectors.from_f64(2, [sys.float_info.max, -sys.float_info.max])
        self.assertEqual(rows(big), [([32767, -32767], (8388865, 986))])
        self.assertEqual(big.digest(), "3ce1d27864383e538925d72cf6327ebdfa53084b4c6e95bca9d2dcea0c366c77")
        with self.assertRaises(Overflow) as e:
            big.similarity(0, big, 0)
        self.assertEqual(e.exception.operation, "the similarity of int16 vectors")
        tiny = Int16Vectors.from_f64(2, [5e-324, 0.0])
        self.assertEqual(rows(tiny), [([32767, 0], (8388865, -1112))])
        self.assertEqual(tiny.digest(), "f5d946274d930f0d3741ed0c8aa5b2267945da0d4c279d086080bd688bd37425")
        tenths = Int16Vectors.from_f64(3, array.array("d", [0.1, 0.2, -0.3]))
        self.assertEqual(rows(tenths), [([10922, 21845, -32767], (10066637, -40))])
        self.assertEqual(tenths.digest(), "d9adf64e2713b8618ad9a9830d531375a970003a087b0999d80315bcbd361bdf")
        self.assertEqual(Int8Vectors.from_f64(3, [0.1, 0.2, -0.3]).row(0), [42, 85, -127])
        ties = Int16Vectors.from_f64(4, [32767.0, 0.5, 1.5, -2.5])
        self.assertEqual(rows(ties), [([32767, 0, 2, -2], (1 << 23, -23))])
        self.assertEqual(ties.digest(), "a44e265a993ee975d1298c6094a9d0a7e0e3e1ffcb51b502ccf0ae9f28e28804")
        v = Int16Vectors.from_i64(2, array.array("q", [1000, 3, 1000, 5, 1000, 4]))
        s = (16384501, -29)
        self.assertEqual(rows(v), [([32767, 98], s), ([32767, 164], s), ([32767, 131], s)])
        self.assertEqual((v.cosine(0, v, 2, 62), v.cosine(1, v, 2, 62)), (4611683679732658453, 4611683679770323164))
        self.assertEqual(v.digest(), "0bd888cd4129aa6d04568601821594a2e7cc1cf267d90f12245ffbb9cf3233b9")
        w = Int8Vectors.from_i64(2, [1000, 3, 1000, 5, 1000, 4])
        self.assertEqual((w.cosine(0, w, 2, 62), w.cosine(1, w, 2, 62)), (4611543062522320086, 1 << 62))
        e7 = Int16Vectors.from_i64(3, [I64_MAX, I64_MIN, 1])
        self.assertEqual(rows(e7), [([32767, -32767, 0], (8388865, 25))])
        self.assertEqual(e7.digest(), "ebb021b4874a43e7990bdde2515193f785819a8dcb3221d83959292ad119cbf1")

    def test_every_small_vector_keeps_its_scale_codes_and_bound(self):
        ten = [-3.0, -1.0, 0.0, 1.0, 2.0, 5.0, 0.5, -0.75, 32767.0, 32767.5]
        small = [list(v) for d in (1, 2, 3) for v in itertools.product(ten, repeat=d)]
        self.assertEqual(len(small), 1110)
        for x in small:
            v = Int16Vectors.from_f64(len(x), x)
            (m, e), q = v.scale(0), v.row(0)
            peak = max(abs(F(t)) for t in x)
            if peak == 0:
                self.assertEqual(((m, e), q), ((0, 0), [0] * len(x)))
                continue
            s = F(m) * F(2) ** e
            below = (F(2 * (1 << 23) - 1) * F(2) ** (e - 1)) if m == 1 << 23 else F(m - 1) * F(2) ** e
            self.assertTrue(1 << 23 <= m < 1 << 24 and 32767 * s >= peak > 32767 * below)
            self.assertEqual(max(map(abs, q)), 32767)
            for t, c in zip(x, q):
                self.assertLessEqual(abs(2 * (F(t) - c * s)), s)
                if abs(F(t) / s - c) == F(1, 2):
                    self.assertEqual(c % 2, 0)
        for x in (v for v in small if len(v) <= 2):
            for y in (v for v in small if len(v) == len(x)):
                a, b = Int16Vectors.from_f64(len(x), x), Int16Vectors.from_f64(len(y), y)
                dot = sum(F(p) * F(q) for p, q in zip(x, y))
                self.assertLessEqual(abs(dot - a.similarity(0, b, 0)), a.bound(0, b, 0))
                a8, b8 = Int8Vectors.from_f64(len(x), x), Int8Vectors.from_f64(len(y), y)
                self.assertLessEqual(a.bound(0, b, 0), a8.bound(0, b8, 0))

    def test_sparse_rows_powers_of_two_and_cosines(self):
        counts = hashed_counts(["the", "cat", "sat", "on", "the", "mat"], 16)
        sparse = [counts, [], [(0, I64_MIN), (5, I64_MAX)], [(3, 7), (4, 0), (15, -2)]]
        dense = [0] * (16 * len(sparse))
        for r, row in enumerate(sparse):
            for i, x in row:
                dense[16 * r + i] = x
        v = Int16Vectors.from_sparse(16, sparse)
        self.assertEqual(v, Int16Vectors.from_i64(16, dense))
        self.assertEqual(v.bytes(), Int16Vectors.from_i64(16, dense).bytes())
        self.assertEqual(len(Int16Vectors.from_sparse(4, [])), 0)
        x = [3.0, -7.0, 0.0, 12.5]
        for k in (1, 9, -4):
            w = Int16Vectors.from_f64(4, [t * 2.0 ** k for t in x])
            self.assertEqual(w.codes(), Int16Vectors.from_f64(4, x).codes())
            self.assertEqual(w.scale(0)[1], Int16Vectors.from_f64(4, x).scale(0)[1] + k)
        self.assertEqual(Int16Vectors.from_i64(1, [0]).scale(0), Int16Vectors.from_i64(1, [0 * 2]).scale(0))
        self.assertEqual(v.cosines(0, v, 30), [v.cosine(0, v, j, 30) if any(v.row(j)) else None for j in range(4)])
        self.assertEqual(Int16Vectors.from_i64(8, list(range(-4, 4))), Int16Vectors.from_f64(8, list(map(float, range(-4, 4)))))

    def test_numpy_reads_the_codes_in_place(self):
        v = Int16Vectors.from_i64(2, [3, -4, 6, 8])
        face = v.__array_interface__
        address, read_only = face["data"]
        order = "<" if sys.byteorder == "little" else ">"
        self.assertEqual((face["version"], face["shape"], face["typestr"], read_only), (3, (2, 2), order + "i2", True))
        self.assertEqual(ctypes.string_at(address, 8), struct_pack(v.codes()))

    def test_the_bytes_read_back_and_every_fault_is_refused(self):
        def changed(at, new):
            b = bytearray(E1_BYTES)
            b[at:at + len(new)] = new
            return bytes(b)
        for wrong, says in [
            (changed(38, b"\x00\x80"), "a code of -32768"),
            (changed(34, b"\xfe\x7f")[:38] + b"\xfe\x7f", "vector 0 is not canonical: no code of ±32767"),
            (E1_BYTES[:-1], "39 bytes where the header says 40"),
            (changed(16, ((1 << 23) - 1).to_bytes(4, "little")), "mantissa"),
            (changed(16, (1 << 24).to_bytes(4, "little")), "mantissa"),
            (b"int8 0 3       \n", "is not `int16"),
            (b"int16 00 3     \n", "is not `int16"),
            (b"int16 0 0      \n", "is not `int16"),
            (b"int16 0 3\n", "is not `int16"),
            (b"int16 0 3 ", "no header line"),
            (b"", "no header line"),
        ]:
            with self.assertRaisesRegex(OutsideDomain, says):
                Int16Vectors.read(wrong)
        zero = bytearray(Int16Vectors.from_i64(1, [0]).bytes())
        zero[20] = 1
        with self.assertRaisesRegex(OutsideDomain, r"a vector of zeros with the scale \(0, 1\)"):
            Int16Vectors.read(bytes(zero))
        self.assertEqual(Int16Vectors.read(b"int16 0 3      \n"), Int16Vectors.from_i64(3, []))
        top = Int16Vectors.read(changed(16, ((1 << 24) - 1).to_bytes(4, "little")))
        self.assertEqual(top.scale(0)[0], (1 << 24) - 1)
        for at in range(len(E1_BYTES)):
            b = bytearray(E1_BYTES)
            b[at] ^= 0x80
            try:
                self.assertEqual(Int16Vectors.read(bytes(b)).bytes(), bytes(b))
            except OutsideDomain:
                pass

    def test_refusals_each_by_name_and_in_order(self):
        for call, says in [
            (lambda: Int16Vectors.from_i64(0, []), "at least one dimension"),
            (lambda: Int16Vectors.from_f64(0, [float("nan")]), "at least one dimension"),
            (lambda: Int16Vectors.from_sparse(0, [[(5, 1)]]), "at least one dimension"),
            (lambda: Int16Vectors.from_i64(2, [1, 2, 3]), ": 3 values cannot be cut into vectors of dimension 2$"),
            (lambda: Int16Vectors.from_i64(2, [1]), ": 1 value cannot be cut into vectors of dimension 2$"),
            (lambda: Int16Vectors.from_f64(1, [float("inf")]), "not finite"),
            (lambda: Int16Vectors.from_f64(1, [float("-inf")]), "not finite"),
            (lambda: Int16Vectors.from_f64(1, [float("nan")]), "not finite"),
            (lambda: Int16Vectors.from_sparse(2, [[(2, 1)]]), "not below the dimension 2"),
            (lambda: Int16Vectors.from_sparse(2, [[(1, 1), (1, 1)]]), "does not come after 1"),
            (lambda: Int16Vectors.from_sparse(2, [[(U64_MAX, 1)]]), "not below"),
            (lambda: Int16Vectors.from_sparse(2, [[(-1, 1)]]), "row 0: index -1 is no index: an index is a whole number from 0$"),
            (lambda: Int16Vectors.from_sparse(2, [[], [(1 << 64, 1)]]), "row 1: index 18446744073709551616 is not below the dimension 2$"),
            (lambda: Int16Vectors.from_i64(1, [True]), "is not a whole number"),
            (lambda: Int16Vectors.from_i64(1, [1.0]), "is not a whole number"),
            (lambda: Int16Vectors.from_i64(1.0, [1]), "is not a whole number"),
            (lambda: Int16Vectors.from_i64(True, [1]), "is not a whole number"),
            (lambda: Int16Vectors.from_i64(-1, [1]), "is below 0"),
        ]:
            with self.assertRaisesRegex(OutsideDomain, says):
                call()
        for call, operation in [
            (lambda: Int16Vectors.from_i64(1, [1 << 63]), "int16 vectors"),
            (lambda: Int16Vectors.from_i64(1, [I64_MIN - 1]), "int16 vectors"),
            (lambda: Int16Vectors.from_i64(1, [1 << 127]), "an integer"),
            (lambda: Int16Vectors.from_sparse(1 << 64, [[]]), "a count"),
            (lambda: Int16Vectors.from_sparse(U64_MAX, [[], []]), "int16 vectors"),
            (lambda: Int16Vectors.from_sparse(U64_MAX, [[]]), "int16 vectors"),
            (lambda: Int16Vectors.from_sparse(2, [[(0, 1 << 63)]]), "int16 vectors"),
            (lambda: Int16Vectors.from_i64(2, [I64_MAX, I64_MAX]).similarity(0, Int16Vectors.from_i64(2, [I64_MAX, I64_MAX]), 0),
             "the similarity of int16 vectors"),
        ]:
            with self.assertRaises(Overflow) as e:
                call()
            self.assertEqual(e.exception.operation, operation)
        v, w = Int16Vectors.from_i64(2, [1, 2, 0, 0]), Int16Vectors.from_i64(3, [1, 2, 3])
        for call in (lambda: v.code_dot(0, w, 0), lambda: v.cosine(0, w, 0, 8), lambda: v.cosines(0, w, 8),
                     lambda: v.similarity(0, w, 0), lambda: v.bound(0, w, 0)):
            with self.assertRaisesRegex(OutsideDomain, "dimension 2 and one of dimension 3"):
                call()
        with self.assertRaisesRegex(OutsideDomain, "there is no vector 1: there is 1"):
            w.row(1)
        for call, says in [(lambda: v.scale(2), "no vector 2"), (lambda: v.cosine(1, v, 0, 8), "squared norms"),
                           (lambda: v.cosine(0, v, 1, 63), "squared norms"), (lambda: v.cosine(0, v, 0, 63), "63 binary"),
                           (lambda: v.cosines(1, v, 63), "all zeros"), (lambda: v.cosines(0, v, 63), "63 binary")]:
            with self.assertRaisesRegex(OutsideDomain, says):
                call()
        self.assertEqual(v.cosine(0, v, 0, 62), 1 << 62)
        small = Int16Vectors.from_f64(1, [32767.0 * 2.0 ** -52])
        self.assertEqual(small.similarity(0, small, 0), F(32767 ** 2, 1 << 104))


def struct_pack(codes):
    import struct
    return struct.pack("=%dh" % len(codes), *codes)


class SpaceTest(unittest.TestCase):
    def test_s1_to_s7(self):
        s1 = Space(1, "counts", "none")
        self.assertEqual(s1.text(), "vec-space\nsplitter none\nrules none\nfamily none\nwidth 1\ncoding counts\n")
        self.assertEqual((len(s1.bytes()), s1.digest()), (69, "d2b2f9c8fa15a44f2b1d7bbbad333cf14b1cdf2d318a4c6f3d78be58b9b8b0bd"))
        self.assertEqual(s1.digest(), hashlib.sha256(s1.bytes()).hexdigest())
        s3 = Space(1024, "counts", "fnv1a64-signed")
        s4 = Space(1024, "int16", "fnv1a64-signed", splitter=ABC, rules=EMPTY)
        s5 = Space(384, "int8", "none", rules=ABC)
        s6 = Space(U64_MAX, "counts", "none")
        s7 = Space(1024, "int8", "fnv1a64")
        for s, n, d in [(s2(), 75, S2_DIGEST), (s3, 82, "e49c357abac55a354604ff60fd5383d2a723aa4f0ee1f5195e1aee4a1b53eef5"),
                        (s4, 201, "7dcbd274a2d929d906dd096160e0e81efe903ff55200177a6fbdb09b3d13afd7"),
                        (s5, 129, "3940f32fb3df46ef1060a3cf556c90006665576277c967ac5518bb9c86d071f4"),
                        (s6, 88, "9a24990f9daf26e8b0ba41284b1303e0b90ea385b69c26bee4fe217ef22346a7"),
                        (s7, 73, "bddab7df003a13be05232ffae1c33e19f38c3a280afea97aba8c6ad27e236a79")]:
            self.assertEqual((len(s.bytes()), s.digest()), (n, d))
        self.assertEqual((s4.splitter, s4.rules, s4.family, s4.width, s4.coding), (ABC, EMPTY, "fnv1a64-signed", 1024, "int16"))
        self.assertEqual((s5.splitter, s5.rules, s6.width), (None, ABC, U64_MAX))
        self.assertEqual(repr(s7), "Space(width=1024, coding=int8, family=fnv1a64)")
        self.assertIsNone(s2().same(Space(1024, "counts", "fnv1a64")))
        self.assertEqual(s2(), Space(1024, "counts", "fnv1a64"))
        self.assertEqual(hash(s2()), hash(Space(1024, "counts", "fnv1a64")))
        for other in (s3, s7, Space(2048, "counts", "fnv1a64")):
            with self.assertRaisesRegex(OutsideDomain, S2_DIGEST + ".*" + other.digest()):
                s2().same(other)

    def test_what_a_space_refuses(self):
        for args, says in [((1, "int32", "none"), "is not a coding"), ((1, "Int8", "none"), "is not a coding"),
                           ((1, "", "none"), "is not a coding"), ((1, "counts", "murmur"), "is not a family"),
                           ((1, "counts", ""), "is not a family"), ((0, "counts", "none"), "a width of 0"),
                           ((-1, "counts", "none"), "is below 0"), ((1.0, "counts", "none"), "is not a whole number"),
                           ((True, "counts", "none"), "is not a whole number")]:
            with self.assertRaisesRegex(OutsideDomain, says):
                Space(*args)
        for kw, says in [({"splitter": ABC.upper()}, "the splitter"), ({"rules": ABC[1:]}, "the rules"),
                         ({"rules": ABC + "0"}, "the rules")]:
            with self.assertRaisesRegex(OutsideDomain, says):
                Space(1, "counts", "none", **kw)
        with self.assertRaises(Overflow):
            Space(1 << 64, "counts", "none")
        with self.assertRaises(TypeError):
            Space(1024)

    def test_counts_and_holds(self):
        first, second = ["to", "be", "or", "not", "to", "be"], ["that", "is", "the", "question"]
        self.assertEqual(s2().counts(first), [(164, 3), (320, 2), (842, 1)])
        self.assertEqual(s2().counts(second), [(380, 1), (469, 1), (709, 1), (780, 1)])
        self.assertEqual(s2().counts(["to", "be"]), [(164, 1), (320, 1)])
        signed = Space(1024, "counts", "fnv1a64-signed")
        self.assertEqual(signed.counts(second), [(380, 1), (469, 1), (709, -1), (780, 1)])
        self.assertEqual(signed.counts(second), hashed_counts(second, 1024, True))
        self.assertEqual(s2().counts([]), [])
        with self.assertRaisesRegex(OutsideDomain, "the family none"):
            Space(1, "counts", "none").counts(first)
        s8, s16 = Space(2, "int8", "fnv1a64"), Space(2, "int16", "fnv1a64")
        self.assertIsNone(s8.holds_int8(Int8Vectors.from_i64(2, [1, 2])))
        self.assertIsNone(s16.holds_int16(Int16Vectors.from_i64(2, [])))
        for call, says in [(lambda: s8.holds_int16(Int16Vectors.from_i64(2, [1, 2])), "coding is int8"),
                           (lambda: s16.holds_int8(Int8Vectors.from_i64(2, [1, 2])), "coding is int16"),
                           (lambda: s8.holds_int8(Int8Vectors.from_i64(3, [1, 2, 3])), "dimension 3 in a space of width 2")]:
            with self.assertRaisesRegex(OutsideDomain, says):
                call()


class MeetingTest(unittest.TestCase):
    def test_m1_to_m7_and_the_zero_they_name(self):
        s = s2()
        c1, c2, c3 = s.counts(["to", "be", "or", "not", "to", "be"]), s.counts(["that", "is", "the", "question"]), s.counts(["to", "be"])
        m1 = holds(self, s, c1, s, c2)
        self.assertEqual((m1.space, m1.shared, m1.first, m1.dot, m1.is_disjoint), (S2_DIGEST, 0, None, None, True))
        self.assertEqual(m1.text(), f"vec-meeting\nspace {S2_DIGEST}\nverdict disjoint\nshared 0\nfirst none\ndot none\n")
        self.assertEqual((len(m1.bytes()), m1.digest()), (129, "39138856352fddb8bd7c4ca84ded865fabd491a89edaa3c3366239e7f9194f6e"))
        self.assertEqual(m1, Meeting(S2_DIGEST, 0))
        m2 = holds(self, s, c1, s, c3)
        self.assertEqual((m2.shared, m2.first, m2.dot, m2.is_disjoint), (2, 164, 5, False))
        self.assertEqual((len(m2.bytes()), m2.digest()), (123, "555c7f7d1409e152ec56bd21580f811bb1db2ff8cdc1b07c9da58b2d6cf268c1"))
        self.assertEqual(repr(m2), "Meeting(shared=2, first=164, dot=5)")
        self.assertEqual(repr(Meeting(S2_DIGEST, 0)), "Meeting(shared=0, first=None, dot=None)")
        for a, b in [([], []), ([], c1), ([(3, 0), (5, 2)], [(3, 7), (5, 0)])]:
            self.assertEqual(holds(self, s, a, s, b), m1)
        m5 = holds(self, s, [(3, 1), (5, 1)], s, [(3, 1), (5, -1)])
        self.assertEqual((m5.shared, m5.first, m5.dot, m5.is_disjoint), (2, 3, 0, False))
        self.assertEqual(m5.digest(), "97aa2733cfa154fa76f59af8cb5bf55403d2ed560a50b526eeaf7e75a7aab285")
        m7 = holds(self, s, [(0, I64_MIN)], s, [(0, I64_MIN)])
        self.assertEqual((m7.dot, m7.digest()), (1 << 126, "2828721aab118d0b9d5d40718065a61d20465b3d52593ce42683ff3b79e19edd"))
        v = Int16Vectors.from_sparse(1024, [c1, c2])
        self.assertEqual((v.code_dot(0, v, 1), v.cosine(0, v, 1, 62)), (0, 0))
        w = Int8Vectors.from_sparse(1024, [c1, c2])
        self.assertEqual(w.code_dot(0, w, 1), 0)

    def test_the_ends_of_i128_and_of_the_width(self):
        s = s2()
        two_min = [(0, I64_MIN), (1, I64_MIN)]
        with self.assertRaises(Overflow) as e:
            meet(s, two_min, s, two_min)
        self.assertEqual(e.exception.operation, "a meeting of two vectors")
        m9 = holds(self, s, two_min, s, [(0, I64_MAX), (1, I64_MAX)])
        self.assertEqual((m9.dot, m9.digest()), (-170141183460469231713240559642174554112,
                                                  "5fcc751e79ba5c2b73b79dc5d8e87949fbdc2a11193215c93095edb002eb5ba6"))
        m10 = holds(self, s, [(0, I64_MAX), (1, I64_MAX)], s, [(0, I64_MAX), (1, I64_MAX)])
        self.assertEqual((m10.dot, m10.digest()), (170141183460469231694793815568465002498,
                                                   "ec0f2e02f3ac3f3eb26daa47bb46de39005c4f229b45157fa3ba99cf48ef2dcd"))
        a13, b13 = [(0, I64_MIN), (1, I64_MIN), (2, 1)], [(0, I64_MIN), (1, I64_MIN), (2, -1)]
        m13 = holds(self, s, a13, s, b13)
        self.assertEqual((m13.shared, m13.first, m13.dot), (3, 0, I128_MAX))
        self.assertEqual((len(m13.bytes()), m13.digest()), (159, "aae6ea0c976023f53a70f34081de980c8af58c71eaf19767fabf85b571286d4f"))
        a14, b14 = [(0, I64_MIN), (1, I64_MIN), (2, I64_MIN)], [(0, I64_MAX), (1, I64_MAX), (2, 2)]
        m14 = holds(self, s, a14, s, b14)
        self.assertEqual((m14.dot, len(m14.bytes()), m14.digest()),
                         (I128_MIN, 160, "e1596c5cd2f47310ca3034b35b7abe82a885492ab3536a7d15e21255fc0631a3"))
        for a, b, m in [(a13 + [(3, 1)], b13 + [(3, 1)], m13), (a14 + [(3, -1)], b14 + [(3, 1)], m14), (two_min, two_min, m10)]:
            with self.assertRaises(Overflow):
                meet(s, a, s, b)
            with self.assertRaises(Overflow):
                verify_meeting(s, a, s, b, m)
        s6 = Space(U64_MAX, "counts", "none")
        m11 = holds(self, s6, [(U64_MAX - 1, 1)], s6, [(U64_MAX - 1, -1)])
        self.assertEqual((m11.shared, m11.first, m11.dot, len(m11.bytes())), (1, U64_MAX - 1, -1, 141))
        self.assertEqual(m11.digest(), "762ad0bf2c583bf68e790f18e2955d689d5903904bfe5e554e2d31c917642f65")
        with self.assertRaisesRegex(OutsideDomain, "slot 18446744073709551615 is not below"):
            meet(s6, [(U64_MAX, 1)], s6, [])
        s7 = Space(1024, "int8", "fnv1a64")
        m15 = holds(self, s7, [(0, 127), (5, -3)], s7, [(5, 2), (9, 127)])
        self.assertEqual((m15.shared, m15.first, m15.dot, m15.digest()),
                         (1, 5, -6, "e7fc727375980b5ece2696be722bcb255305ce81ad8f52feec053471be2d8765"))
        for d, n, digest in [(Meeting(S2_DIGEST, 1, 0, I128_MAX), 159, "3001bd8ac168fa4935d046097a114576c814d4eb42d6597e5f5515646fa692ef"),
                             (Meeting(S2_DIGEST, 1, 0, I128_MIN), 160, "a669b47f15a232004c9c52fc6695e60638be8991a68c6b62b0fea3f71f1c6d85"),
                             (Meeting(S2_DIGEST, U64_MAX, U64_MAX, 0), 159, "cf004b0205459fbed8cdd52d444693c96894087055c5ad1dcd898be3c17c693a")]:
            self.assertEqual((len(d.bytes()), d.digest()), (n, digest))
            self.assertNotEqual(verify_meeting(s, [(0, 1)], s, [(0, 1)], d), [])

    def test_refusals_each_by_name_and_in_order(self):
        s, s3, s7, s16 = s2(), Space(1024, "counts", "fnv1a64-signed"), Space(1024, "int8", "fnv1a64"), Space(1024, "int16", "fnv1a64")
        m0 = Meeting(S2_DIGEST, 0)
        for other in (s3, s7):
            for call in (lambda: meet(s, [(5000, 1), (1, 1)], other, []), lambda: verify_meeting(s, [], other, [(5000, 1)], m0)):
                with self.assertRaisesRegex(OutsideDomain, S2_DIGEST + ".*" + other.digest()):
                    call()
        for sp, a, b, says in [(s, [(1024, 0)], [], "row a, entry 0: slot 1024 is not below the width 1024"),
                               (s, [(5, 1), (3, 1)], [], "row a, entry 1: slot 3 does not come after 5"),
                               (s, [(1, 1)], [(2, 1), (1024, 1)], "row b, entry 1: slot 1024"),
                               (s7, [(0, 127), (1, 128)], [], "the value 128 passes the coding's top, 127"),
                               (s16, [], [(0, -32768)], "row b, entry 0: the value -32768 passes the coding's top, 32767"),
                               (s, [(-1, 1)], [], "row a, entry 0: slot -1 is no slot: a slot is a whole number from 0$"),
                               (s, [], [(1 << 64, 1)], "row b, entry 0: slot 18446744073709551616 is past every width$"),
                               (s, [(0, 1.0)], [], "is not a whole number"), (s, [(True, 1)], [], "is not a whole number")]:
            with self.assertRaisesRegex(OutsideDomain, says):
                meet(sp, a, sp, b)
            with self.assertRaises(OutsideDomain):
                verify_meeting(sp, a, sp, b, m0)
        for a in ([(0, 1 << 63)], [(1 << 127, 1)], [(0, I64_MIN - 1)]):
            with self.assertRaises(Overflow):
                meet(s, a, s, [])
        holds(self, s16, [(0, -32767), (1, 32767)], s16, [(1, 1)])
        for args, says in [((S2_DIGEST.upper(), 0), "not a digest"), ((S2_DIGEST[1:], 1, 3, 1), "not a digest"),
                           ((S2_DIGEST, 0, 3), "no shared slot"), ((S2_DIGEST, 0, None, 0), "no shared slot"),
                           ((S2_DIGEST, 1, 3), ": 1 shared slot with no first slot or no dot product$"),
                           ((S2_DIGEST, 2, None, 5), ": 2 shared slots with no first slot or no dot product$"),
                           ((S2_DIGEST, -1), "is below 0"), ((S2_DIGEST, True), "is not a whole number"),
                           ((S2_DIGEST, 1.0, 0, 0), "is not a whole number"), ((S2_DIGEST, 1, 0, 1.0), "is not a whole number")]:
            with self.assertRaisesRegex(OutsideDomain, says):
                Meeting(*args)
        for args in ((S2_DIGEST, 1 << 64, 0, 0), (S2_DIGEST, 1, 1 << 64, 0), (S2_DIGEST, 1, 0, 1 << 127), (S2_DIGEST, 1, 0, I128_MIN - 1)):
            with self.assertRaises(Overflow):
                Meeting(*args)
        self.assertEqual(Meeting(S2_DIGEST, U64_MAX, 0, I128_MIN).dot, I128_MIN)

    def test_every_small_pair_meets_as_its_vectors_say(self):
        s = Space(3, "counts", "none")
        full = list(itertools.product((-1, 0, 1), repeat=3))
        disjoint = zeros = 0
        for x in full:
            for y in full:
                both = [k for k in range(3) if x[k] and y[k]]
                dot = sum(x[k] * y[k] for k in range(3))
                want = Meeting(s.digest(), len(both), both[0], dot) if both else Meeting(s.digest(), 0)
                dropped = lambda v: [(k, v[k]) for k in range(3) if v[k]]
                listed = lambda v: [(k, v[k]) for k in range(3)]
                for a, b in [(dropped(x), dropped(y)), (listed(x), listed(y))]:
                    self.assertEqual(holds(self, s, a, s, b), want)
                disjoint += not both
                zeros += bool(both) and dot == 0
        self.assertEqual((disjoint, zeros), (125, 120))

    def test_forged_meetings_are_each_refused_and_true_ones_pass(self):
        s = s2()
        a, b, c = [(164, 3), (320, 2), (842, 1)], [(164, 1), (320, 1)], [(380, 1), (469, 1), (709, 1), (780, 1)]
        m2 = holds(self, s, a, s, b)
        other = S2_DIGEST[:-1] + "d"
        for m in [Meeting(other, 2, 164, 5), Meeting(S2_DIGEST, 3, 164, 5), Meeting(S2_DIGEST, 1, 164, 5),
                  Meeting(S2_DIGEST, 2, 320, 5), Meeting(S2_DIGEST, 2, 842, 5), Meeting(S2_DIGEST, 2, 0, 5),
                  Meeting(S2_DIGEST, 2, 164, 6), Meeting(S2_DIGEST, 2, 164, 4), Meeting(S2_DIGEST, 2, 164, -5),
                  Meeting(S2_DIGEST, 0)]:
            self.assertNotEqual(verify_meeting(s, a, s, b, m), [], m)
        for m in (Meeting(other, 0), Meeting(S2_DIGEST, 1, 164, 0)):
            self.assertNotEqual(verify_meeting(s, a, s, c, m), [])
        for a2, b2 in [(a, b + [(842, 1)]), (a, [(164, 1)]), (a, [(164, 0), (320, 1)]), ([(164, 3), (842, 1)], b)]:
            self.assertNotEqual(verify_meeting(s, a2, s, b2, m2), [])
        self.assertEqual(verify_meeting(s, b, s, a, m2), [])
        self.assertEqual(verify_meeting(s, [(164, 3), (320, 2), (500, 0), (842, 1)], s, b, m2), [])
        self.assertEqual(verify_meeting(s, a, Space(1024, "counts", "fnv1a64"), b, m2), [])


if __name__ == "__main__":
    unittest.main()
