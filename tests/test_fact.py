"""fastwsp.ground.fact: a set of typed statements over the numbers of a table of names, and two such sets joined
with nothing overwritten (FACT-STORE, FACT-MERGE), held against the worked numbers of its design, against a plain
reference written apart (tests/reference/fact.py) on every small input, and against forged certificates."""

import importlib.util
import itertools
import unittest
from fractions import Fraction as F
from pathlib import Path

import fastwsp
from fastwsp.ground.fact import Store, findings_bytes, findings_digest, merge, verify, verify_merge
from fastwsp.ground.scan import Names


def reference():
    """tests/reference/fact.py, loaded by its path: a plain reference written apart from the library."""
    spec = importlib.util.spec_from_file_location("reference_fact", Path(__file__).parent / "reference" / "fact.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


R = reference()
T = Names([b"she", b"his", b"hers", b"he"], 64)
TWO = Names([b"a", b"b"], 64)
MIN, MAX = R.I128
KINDS = R.KINDS
F1 = (0, 1, "name", 2, False, 3, F(1))
F2 = (0, 1, "name", 3, False, 3, F(1, 2))
F3 = (0, 1, "name", 2, True, 2, F(3, 4))
F4 = (0, 1, "name", 2, False, 2, F(1))
EXTREMES = [-1, 1 << 32, 1 << 64, MIN, MAX]


def built(names, single, limit, facts):
    s = Store(names, single, limit)
    for f in facts:
        s.insert(f)
    return s


def mirror(names, single, limit, facts):
    r = R.new(names.bytes(), len(names), single, limit)
    for f in facts:
        R.insert(r, f)
    return r


def every_finding(s):
    return {k: s.findings(k, 0, 1 << 16) for k in KINDS}


def universe8():
    """Subject 0, relation 0, a name 0 or 1, denied or not, source 0 or 1: every kind of finding can arise."""
    return [(0, 0, "name", v, d, src, F(1)) for v in (0, 1) for d in (False, True) for src in (0, 1)]


def universe16():
    """The sixteen statements over two names: relation 0 or 1, a name 0 or 1, denied or not, source 0 or 1."""
    return [(0, r, "name", v, d, src, F(1)) for r in (0, 1) for v in (0, 1) for d in (False, True) for src in (0, 1)]


def subsets(items):
    for mask in range(1 << len(items)):
        yield mask, [x for i, x in enumerate(items) if mask >> i & 1]


class WorkedNumbers(unittest.TestCase):
    """The worked examples of the design, each computed by the plain reference too."""

    def test_the_empty_store_e1(self):
        s = Store(T, [], 10)
        self.assertEqual((len(s.bytes()), s.digest()),
                         (56, "87838414c1823c68219d8c9486fe4f3479288ac5464fa12fe54c653b7a29200b"))
        self.assertEqual([s.count(k) for k in KINDS], [0, 0, 0])
        self.assertEqual((s.names_count(), s.names_digest(), s.limit(), len(s)), (4, T.digest(), 10, 0))

    def test_every_order_of_arrival_gives_e2(self):
        digests = set()
        for order in itertools.permutations([F1, F2, F3, F4]):
            s = built(T, [1], 10, order)
            digests.add((len(s.bytes()), s.digest()))
        self.assertEqual(digests, {(416, "4083dd832dbb7a0891421b37d47e4fd8c335643451ce1b82eec8e58bc130fbb5")})
        s = built(T, [1], 10, [F1, F2, F3, F4])
        self.assertEqual([s.get(i) for i in range(5)], [F4, F1, F3, F2, None])
        self.assertEqual(every_finding(s), {"agrees": [("agrees", F4, F1)],
                                            "denied": [("denied", F4, F3), ("denied", F1, F3)],
                                            "two_values": [("two_values", F4, F2), ("two_values", F1, F2)]})
        self.assertEqual([s.count(k) for k in KINDS], [1, 2, 2])
        self.assertEqual([built(T, [], 10, [F1, F2, F3, F4]).count(k) for k in KINDS], [1, 2, 0])
        self.assertEqual((s.range(0, 1), s.range(1), s.range(0), s.range(0, 0)), ((0, 4), (4, 4), (0, 4), (0, 0)))

    def test_a_merge_e3(self):
        a, b = built(T, [1], 10, [F1, F2]), built(T, [], 10, [F3, F4])
        self.assertEqual((len(a.bytes()), a.digest()),
                         (240, "cb59ee8940595aff40b5c53d0042de060d92d8ce5bb1fe1960f3368c56f37afc"))
        self.assertEqual((len(b.bytes()), b.digest()),
                         (232, "5f65dc3c8ebe4d562e7ea8f00d3d1e866e957d7d52ca59f909d3acfeffe7536f"))
        self.assertEqual([a.count(k) for k in KINDS] + [b.count(k) for k in KINDS], [0, 0, 1, 0, 1, 0])
        e2 = "4083dd832dbb7a0891421b37d47e4fd8c335643451ce1b82eec8e58bc130fbb5"
        self.assertEqual((merge(a, b).digest(), merge(b, a).digest(), merge(a, a).digest()), (e2, e2, a.digest()))
        m = merge(a, b)
        self.assertEqual((m.contains(F1), m.contains(F3), m.single(), m.limit()), (True, True, [1], 10))
        self.assertEqual(verify_merge(a, b, m), [])

    def test_the_extremes_e4(self):
        x = [(3, 3, "whole", MIN, True, 0, F(0)), (3, 3, "whole", MAX, False, 0, F(1)),
             (3, 3, "whole", 0, False, 0, F(1, MAX)), (3, 3, "name", 3, False, 0, F(MAX - 1, MAX)),
             (3, 3, "whole", -1, False, 0, F(1))]
        s = built(T, [3], 10, x)
        self.assertEqual((len(s.bytes()), s.digest()),
                         (504, "5e1167f39aa84b0d3621811f52d04531a925c503a36ddc32613b14d57f1ce1af"))
        self.assertEqual([s.get(i) for i in range(5)], [x[3], x[0], x[4], x[2], x[1]])
        self.assertEqual([(g[1], g[2]) for g in s.findings("two_values", 0, 9)],
                         [(x[3], x[4]), (x[3], x[2]), (x[3], x[1]), (x[4], x[2]), (x[4], x[1]), (x[2], x[1])])
        self.assertEqual([s.count(k) for k in KINDS], [0, 0, 6])
        self.assertEqual(Store.read(s.bytes(), T, 10), s)

    def test_the_order_of_sureness_is_of_the_pair_e5(self):
        x = [(1, 0, "name", 0, False, 0, q) for q in (F(1, 2), F(1, 3), F(2, 3))]
        s = built(T, [], 10, reversed(x))
        self.assertEqual((len(s.bytes()), s.digest(), [s.get(i) for i in range(3)]),
                         (320, "b5e08c6414ad5ab55a568520faa4647adf8dc44ba6e9917d20c11a7b2f3bccb5", x))
        self.assertEqual([built(T, [0], 10, x).count(k) for k in KINDS], [0, 0, 0])

    def test_paging_e6(self):
        s = built(T, [1], 10, [F1, F2, F3, F4])
        self.assertEqual(s.findings("denied", 0, 1), [("denied", F4, F3)])
        self.assertEqual(s.findings("denied", 1, 1), [("denied", F1, F3)])
        self.assertEqual((s.findings("denied", 2, 9), s.findings("denied", (1 << 64) - 1, 1 << 16),
                          s.findings("two_values", 0, 0)), ([], [], []))
        with self.assertRaises(fastwsp.OutsideDomain):
            s.findings("denied", 0, (1 << 16) + 1)

    def test_the_refusals_e7(self):
        with self.assertRaises(fastwsp.OutsideDomain):
            Store(T, [], 10).insert((0, 0, "whole", 0, False, 0, F(3, 2)))
        s = Store(T, [], 10)
        for bad in [(4, 0, "name", 0, False, 0, F(1)), (0, 0, "name", 4, False, 0, F(1)),
                    (0, 4, "name", 0, False, 0, F(1)), (0, 0, "name", 0, False, 4, F(1)),
                    (0, 0, "name", 0, False, 0, F(-1, 2))]:
            with self.assertRaises(fastwsp.OutsideDomain):
                s.insert(bad)
            self.assertEqual(len(s), 0)
        self.assertTrue(s.insert((0, 0, "whole", 4, False, 0, F(1))))
        for single, limit in (([1], (1 << 22) + 1), ([4], 10)):
            with self.assertRaises(fastwsp.OutsideDomain):
                Store(T, single, limit)
        self.assertEqual(Store(T, [2, 1, 2], 10).single(), [1, 2])
        one = Store(T, [], 1)
        self.assertEqual((one.insert(F1), one.insert(F1)), (True, False))
        with self.assertRaises(fastwsp.OutsideDomain):
            one.insert(F2)
        with self.assertRaises(fastwsp.OutsideDomain):
            Store(T, [], 0).insert(F1)
        with self.assertRaises(fastwsp.OutsideDomain):
            Store(Names([], 64), [], 10).insert((0, 0, "whole", 0, False, 0, F(1)))
        self.assertEqual(one.get((1 << 64) - 1), None)
        e2 = built(T, [1], 10, [F1, F2, F3, F4])
        true = e2.findings("denied", 0, 9)
        with self.assertRaises(fastwsp.BudgetSpent) as c:
            verify(e2, "denied", true, 5)
        self.assertEqual(c.exception.budget, 5)
        self.assertEqual(verify(e2, "denied", true, 6), [])
        self.assertNotEqual(verify(e2, "denied", list(reversed(true)), 6), [])
        bad = bytearray(e2.bytes())
        at = 16 + 40 + 8
        bad[at:at + 88], bad[at + 88:at + 176] = bad[at + 88:at + 176], bad[at:at + 88]
        with self.assertRaises(fastwsp.OutsideDomain):
            Store.read(bytes(bad), T, 10)
        with self.assertRaises(fastwsp.OutsideDomain):
            merge(Store(Names([b"a"], 8), [], 1), Store(T, [], 1))
        with self.assertRaises(fastwsp.OutsideDomain):
            merge(built(T, [], 1, [F1]), built(T, [], 1, [F2]))


class Extremes(unittest.TestCase):
    """Each whole number crossing the binding at -1, 2^32, 2^64 and the ends of i128, and the refusal each gives."""

    def test_every_number_of_a_statement_at_the_extremes(self):
        s = Store(T, [], 10)
        for x in EXTREMES:
            for at in (0, 1, 3, 5):
                f = list(F1)
                f[at] = x
                with self.assertRaises(fastwsp.Refused):
                    s.insert(tuple(f))
        for v in (MIN, MAX, 0, -1):
            self.assertTrue(s.insert((0, 0, "whole", v, False, 0, F(1))))
        for v in (MIN - 1, MAX + 1):
            with self.assertRaises(fastwsp.Refused):
                s.insert((0, 0, "whole", v, False, 0, F(1)))
        self.assertEqual(len(s), 4)
        self.assertEqual(Store.read(s.bytes(), T, 10), s)

    def test_every_count_of_the_store_at_the_extremes(self):
        s = built(T, [1], 10, [F1, F2, F3, F4])
        for x in EXTREMES:
            with self.assertRaises(fastwsp.Refused):
                Store(T, [], x)
            with self.assertRaises(fastwsp.Refused):
                Store(T, [x], 10)
            with self.assertRaises(fastwsp.Refused):
                Store.read(s.bytes(), T, x)
            with self.assertRaises(fastwsp.Refused):
                s.findings("denied", 0, x)
            with self.assertRaises(fastwsp.Refused):
                s.range(x)
            if x == 1 << 32:
                self.assertEqual(s.get(x), None)
            else:
                with self.assertRaises(fastwsp.Refused):
                    s.get(x)
        for skip in (1 << 32, (1 << 64) - 1):
            self.assertEqual(s.findings("denied", skip, 9), [])
        for skip in (-1, 1 << 64, MIN, MAX):
            with self.assertRaises(fastwsp.Refused):
                s.findings("denied", skip, 9)
        for budget in (-1, 1 << 32, 1 << 64, MIN, MAX):
            with self.assertRaises(fastwsp.Refused):
                verify(s, "denied", [], budget)
        self.assertEqual(verify(s, "denied", s.findings("denied", 0, 9), (1 << 32) - 1), [])
        with self.assertRaises(fastwsp.OutsideDomain):
            Store(T, [], (1 << 22) + 1)
        self.assertEqual(Store(T, [], 1 << 22).limit(), 1 << 22)

    def test_what_the_binding_refuses_before_the_core(self):
        s = Store(T, [], 10)
        for bad in [(0, 0, "whole", 1.0, False, 0, F(1)), (0, 0, "whole", 0, False, 0, 0.5)]:
            with self.assertRaises(fastwsp.InexactRefused):
                s.insert(bad)
        for bad in [(0, 0, "text", 0, False, 0, F(1)), (0, 0, "name", 0, 1, 0, F(1)), (0, 0, "name", 0, False, 0),
                    "no tuple"]:
            with self.assertRaises(fastwsp.OutsideDomain):
                s.insert(bad)
        for word in ("agree", "", "Denied"):
            with self.assertRaises(fastwsp.OutsideDomain):
                s.count(word)
        self.assertTrue(s.insert((0, 0, "whole", 0, False, 0, F(1, 2))))
        self.assertEqual(s.get(0), (0, 0, "whole", 0, False, 0, F(1, 2)))


class Reference(unittest.TestCase):
    """The built package held against the plain reference, on every small input."""

    def check_store(self, s, r):
        facts = r.ordered()
        self.assertEqual((s.bytes(), s.digest(), len(s), s.single()), (r.bytes(), r.digest(), len(facts),
                                                                         sorted(r.single)))
        self.assertEqual([s.get(i) for i in range(len(facts) + 1)], facts + [None])
        for k in KINDS:
            truth = R.findings(r, k)
            self.assertEqual((s.count(k), s.findings(k, 0, 1 << 16)), (len(truth), truth), k)
            self.assertEqual(verify(s, k, truth, 1 << 20), [], k)

    def test_every_store_over_eight_statements_and_every_single(self):
        stores = 0
        for _, facts in subsets(universe8()):
            for single in ([], [0], [1], [0, 1]):
                self.check_store(built(TWO, single, 16, facts), mirror(TWO, single, 16, facts))
                stores += 1
        self.assertEqual(stores, 1024)

    def test_every_seventh_store_over_sixteen_statements(self):
        u = universe16()
        for mask, facts in itertools.islice(subsets(u), 0, None, 7):
            single = [[], [0], [1], [0, 1]][mask % 4]
            s, r = built(TWO, single, 16, facts), mirror(TWO, single, 16, facts)
            self.assertEqual((s.digest(), [s.count(k) for k in KINDS]),
                             (r.digest(), [len(R.findings(r, k)) for k in KINDS]), mask)
            if mask % 49 == 0:
                self.check_store(s, r)

    def test_every_order_of_arrival_of_at_most_four_statements(self):
        u = universe8()
        for size in range(5):
            for chosen in itertools.combinations(u, size):
                digests = {built(TWO, [0], 16, order).digest() for order in itertools.permutations(chosen)}
                self.assertEqual(digests, {mirror(TWO, [0], 16, chosen).digest()}, chosen)

    def test_every_page_of_a_store(self):
        facts = universe8()
        s, r = built(TWO, [0], 16, facts), mirror(TWO, [0], 16, facts)
        for k in KINDS:
            total = s.count(k)
            self.assertGreater(total, 3, k)
            for skip in range(total + 2):
                for most in range(total + 2):
                    self.assertEqual(s.findings(k, skip, most), R.page(r, k, skip, most), (k, skip, most))

    def test_every_merge_of_two_stores_over_five_statements(self):
        u = universe8()[:5]
        stores = [(facts, [[], [0], [1]][mask % 3], max(len(facts), mask % 6)) for mask, facts in subsets(u)]
        for (fa, sa, la), (fb, sb, lb) in itertools.product(stores, repeat=2):
            a, b = built(TWO, sa, la, fa), built(TWO, sb, lb, fb)
            ra, rb = mirror(TWO, sa, la, fa), mirror(TWO, sb, lb, fb)
            rm = R.merge(ra, rb)
            if rm is None:
                with self.assertRaises(fastwsp.OutsideDomain):
                    merge(a, b)
                continue
            m = merge(a, b)
            self.assertEqual((m.bytes(), m.limit()), (rm.bytes(), rm.limit))
            self.assertEqual(merge(b, a).bytes(), m.bytes())
            self.assertEqual(verify_merge(a, b, m), [])
            self.assertEqual(merge(a, a).bytes(), a.bytes())
            for k in KINDS:
                self.assertTrue(set(a.findings(k, 0, 99)) <= set(m.findings(k, 0, 99)))

    def test_every_grouping_of_three_stores_over_three_statements(self):
        u = universe8()[1:4]
        stores = [built(TWO, [0] if mask & 1 else [], 9, facts) for mask, facts in subsets(u)]
        for a, b, c in itertools.product(stores, repeat=3):
            self.assertEqual(merge(merge(a, b), c).bytes(), merge(a, merge(b, c)).bytes())

    def test_every_change_of_one_bit_of_the_bytes_is_read_as_the_reference_reads_it(self):
        x = [F1, F2, F3, F4, (3, 3, "whole", MIN, True, 0, F(0)), (3, 3, "whole", MAX, False, 1, F(1, MAX))]
        s = built(T, [1, 3], 10, x)
        data, read = s.bytes(), 0
        for at in range(len(data)):
            for bit in (0, 1, 6, 7):
                changed = bytearray(data)
                changed[at] ^= 1 << bit
                r = R.read(bytes(changed), T.bytes(), len(T), 10)
                try:
                    got = Store.read(bytes(changed), T, 10)
                except fastwsp.OutsideDomain:
                    got = None
                self.assertEqual(got is None, r is None, (at, bit))
                if got is not None:
                    read += 1
                    self.assertEqual(got.bytes(), bytes(changed))
        self.assertGreater(read, 0)
        for end in range(len(data)):
            with self.assertRaises(fastwsp.OutsideDomain):
                Store.read(data[:end], T, 10)
        for limit in (0, 5):
            with self.assertRaises(fastwsp.OutsideDomain):
                Store.read(data, T, limit)
        self.assertEqual((Store.read(data, T, 6).limit(), Store.read(data, T, 6)), (6, s))
        self.assertEqual(data[:16], b"facts 6 2      \n")
        for head in (b"facts 06 2     \n", b"fact  6 2      \n", b"facts 6 2       \n"[:16] + b" " * 8,
                     b"facts 6 2 " + b" " * 13 + b"\n", b"facts 6 2\x00     \n", b"facts  6 2     \n",
                     b"facts 6 2      \r"):
            with self.assertRaises(fastwsp.OutsideDomain):
                Store.read(head + data[16:], T, 10)
        with self.assertRaises(fastwsp.OutsideDomain):
            Store.read(data, TWO, 10)


class Forgeries(unittest.TestCase):
    """Forged certificates, each refused, with a control that the true one passes."""

    def store(self):
        return built(TWO, [0], 16, universe8())

    def test_every_forged_list_of_findings_is_refused(self):
        s = self.store()
        r = mirror(TWO, [0], 16, universe8())
        for k in KINDS:
            true = s.findings(k, 0, 99)
            self.assertEqual(verify(s, k, true, 1 << 20), [])
            other = built(TWO, [0], 16, list(reversed(universe8())))
            self.assertEqual(verify(other, k, true, 1 << 20), [])
            forged = []
            for i in range(len(true)):
                forged.append(true[:i] + true[i + 1:])
                forged.append(true[:i + 1] + true[i:])
                forged.append(true[:i] + [(true[i][0], true[i][2], true[i][1])] + true[i + 1:])
                for other_kind in KINDS:
                    if other_kind != k:
                        forged.append(true[:i] + [(other_kind,) + true[i][1:]] + true[i + 1:])
                if i + 1 < len(true):
                    forged.append(true[:i] + [true[i + 1], true[i]] + true[i + 2:])
                for w in (1, 2):
                    for part, new in ((0, 1), (1, 1), (2, "whole"), (3, 7), (4, None), (5, 1), (6, F(1, 2))):
                        f = list(true[i][w])
                        f[part] = (not f[4]) if new is None else (f[3] ^ 1 if part == 3 else new)
                        g = list(true[i])
                        g[w] = tuple(f)
                        if tuple(f) != true[i][w]:
                            forged.append(true[:i] + [tuple(g)] + true[i + 1:])
            for list_ in forged:
                self.assertEqual(R.verify(r, k, list_, 1 << 20), "refuse", (k, list_))
                self.assertNotEqual(verify(s, k, list_, 1 << 20), [], (k, list_))
                self.assertLessEqual(len(verify(s, k, list_, 1 << 20)), 8)

    def test_every_forged_merge_is_refused(self):
        u = universe8()
        a, b = built(TWO, [0], 16, u[:5]), built(TWO, [], 16, u[3:])
        m = merge(a, b)
        self.assertEqual(verify_merge(a, b, m), [])
        self.assertEqual(verify_merge(b, a, built(TWO, [0], 9, list(reversed(u)))), [])
        forged = [built(TWO, [0], 16, u[:i] + u[i + 1:]) for i in range(len(u))]
        forged += [built(TWO, [0], 16, u + [(0, 1, "name", 0, False, 0, F(1))])]
        forged += [built(TWO, [0], 16, [f if j != i else f[:6] + (F(1, 2),) for j, f in enumerate(u)])
                   for i in range(len(u))]
        forged += [built(TWO, [], 16, u), built(TWO, [0, 1], 16, u), built(T, [0], 16, [])]
        for x in forged:
            self.assertNotEqual(verify_merge(a, b, x), [])
        self.assertNotEqual(verify_merge(a, built(T, [], 16, []), m), [])


class Bytes(unittest.TestCase):
    """The bytes of a list of findings, as the reference writes them."""

    def test_the_bytes_of_every_list_of_findings(self):
        s = built(TWO, [0], 16, universe8())
        for k in KINDS:
            true = s.findings(k, 0, 99)
            for cut in range(len(true) + 1):
                self.assertEqual(findings_bytes(true[:cut]), R.findings_bytes(true[:cut]))
            self.assertEqual(findings_digest(true), R.hashlib.sha256(R.findings_bytes(true)).hexdigest())
        self.assertEqual(findings_bytes([]), b"findings 0     \n")


if __name__ == "__main__":
    unittest.main()
