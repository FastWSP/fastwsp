"""fastwsp.ground.scan: a table of names, and every place its names stand in a text of bytes, held against a plain
search; the bytes and digests are the ones Rust and JavaScript give."""
import importlib.util
import itertools
import unittest
from pathlib import Path

import fastwsp
from fastwsp import registry
from fastwsp.ground.scan import Matcher, Names, ScanState, hits_bytes, hits_digest, verify

E1 = [b"he", b"she", b"his", b"hers"]
E3 = [b"a", b"ab", b"bab", b"bc", b"bca", b"c", b"caa"]
LOWER = bytes(range(ord("a"), ord("z") + 1))
MAX_NODES = 1 << 24


def plain(names, boundary, text):
    """Every standing occurrence by a plain search, in the order of the end and then the start."""
    found = []
    for j, name in enumerate(sorted(names)):
        for s in range(len(text)):
            e = s + len(name)
            if text[s:e] == name and (s == 0 or text[s - 1] not in boundary) and (e == len(text) or text[e] not in boundary):
                found.append((s, e, j))
    return sorted(found, key=lambda h: (h[1], h[0]))


def strings(least, most):
    return [bytes(t) for n in range(least, most + 1) for t in itertools.product(b"ab", repeat=n)]


class TheTable(unittest.TestCase):
    def test_names_are_numbered_in_byte_order_whatever_order_they_came_in(self):
        t = Names(E1, 100)
        self.assertEqual((len(t), t.nodes()), (4, 10))
        for i, name in enumerate([b"he", b"hers", b"his", b"she"]):
            self.assertEqual((t.number(name), t.name(i)), (i, name))
        self.assertEqual((t.number(b"h"), t.number(b""), t.name(4), t.name(2**32 - 1)), (None, None, None, None))
        self.assertEqual(t, Names(list(reversed(E1)), 10))
        self.assertNotEqual(t, Names(E1[:3], 10))
        self.assertEqual(repr(t), "Names(len=4, nodes=10)")

    def test_the_bytes_and_the_digest_are_the_ones_every_surface_gives(self):
        t = Names(E1, 100)
        b = t.bytes()
        self.assertEqual((len(b), b[:16], b[80:]), (89, b"names 4 9      \n", b"hersisshe"))
        self.assertEqual([int.from_bytes(b[16 + 8 * i:24 + 8 * i], "little") for i in range(8)], [0, 2, 2, 2, 1, 2, 0, 3])
        self.assertEqual(t.digest(), "0bfa3ff5fcc957afc742d40d11105cbe3fa5101592e116e90524272af5f44080")
        self.assertEqual(Names.read(b, 10), t)
        none = Names([], 1)
        self.assertEqual((len(none), none.nodes(), none.bytes()), (0, 1, b"names 0 0      \n"))
        self.assertEqual(none.digest(), "18774fa27d426e5d407ce3468a3cf3229d43f0fc90a5e30ba440c6501eb9a5db")
        extreme = Names([b"\x00", b"\x00\xff", b"\xff"], 9)
        self.assertEqual(extreme.digest(), "e556c49be0e7b2fa836126b9bef150b66e207a392bac7ad931ba84ee277b48dd")

    def test_the_longest_prefix_is_the_longest_name_that_begins_the_text(self):
        t = Names(E1, 100)
        self.assertEqual([t.longest_prefix(x) for x in (b"hers and his", b"her", b"h", b"", b"ushers")],
                         [1, 0, None, None, None])

    def test_every_small_table_keeps_its_laws(self):
        pool = strings(1, 2)
        for size in range(3):
            for names in itertools.combinations(pool, size):
                t = Names(list(names), MAX_NODES)
                ordered = sorted(names)
                prefixes = {name[:n] for name in names for n in range(1, len(name) + 1)}
                self.assertEqual((len(t), t.nodes()), (len(names), len(prefixes) + 1))
                self.assertEqual([t.name(i) for i in range(len(names) + 1)], ordered + [None])
                self.assertEqual(Names.read(t.bytes(), t.nodes()), t)
                for text in strings(0, 4):
                    self.assertEqual(t.number(text), ordered.index(text) if text in ordered else None)
                    begun = [i for i, name in enumerate(ordered) if text.startswith(name)]
                    self.assertEqual(t.longest_prefix(text), max(begun, key=lambda i: len(ordered[i]), default=None))

    def test_what_is_outside_the_domain_is_refused(self):
        for names, limit in (([b""], 9), ([b"a", b"a"], 9), ([b"a"], MAX_NODES + 1), ([b"ab"], 2), ([], 0)):
            with self.assertRaises(fastwsp.OutsideDomain) as c:
                Names(names, limit)
            self.assertEqual(c.exception.operation, "a table of names")
        self.assertEqual(Names([b"ab"], 3).nodes(), 3)
        self.assertEqual(len(Names([b"a"], MAX_NODES)), 1)
        with self.assertRaises(fastwsp.Overflow):
            Names([b"a"], 2**32)
        for limit in (-1, True, 2.0):
            with self.assertRaises(fastwsp.OutsideDomain):
                Names([b"a"], limit)
        good = Names(E1, 100).bytes()
        spoiled = [good[:88], good + b" ", b"", b"names 0 0\n", b"named 0 0      \n", b"names 00 0     \n",
                   good[:16].replace(b"9", b"8") + good[16:], good[:24] + b"\x01" + good[25:],
                   b"names 1 1\n" + bytes(16) + b"a"]
        for data in spoiled:
            with self.assertRaises(fastwsp.OutsideDomain) as c:
                Names.read(data, 100)
            self.assertEqual(c.exception.operation, "a table of names read from bytes")
        for limit in (9, MAX_NODES + 1):
            with self.assertRaises(fastwsp.OutsideDomain):
                Names.read(good, limit)


class TheMatcher(unittest.TestCase):
    def test_a_name_inside_a_longer_one_is_given(self):
        m = Matcher(Names(E1, 100), b"")
        self.assertEqual(m.find(b"ushers", 3), [(1, 4, 3), (2, 4, 0), (2, 6, 1)])
        self.assertEqual(m.digest(), "c8bb3664ff82fdd9a0d33fa6c214e79dabf822da444a92d62e836452e25687d4")
        self.assertEqual((m.most_at_once(), m.boundary(), m.names()), (2, b"", Names(E1, 100)))
        self.assertEqual(m.bytes(), b"matcher\n" + bytes(32) + Names(E1, 100).bytes())
        s = m.start()
        self.assertIsInstance(s, ScanState)
        self.assertEqual((m.push(s, b"ush", 0), s.position(), repr(s)), (([], 3), 3, "ScanState(position=3)"))
        b = m.state_bytes(s)
        self.assertEqual((len(b), b[:8], b[64:]), (66, b"scan   \n", b"sh"))
        self.assertEqual(m.state_digest(s), "a83d9d2f9a6b28e3a80f4ec0bdd4e2be86baf5ce9a1c4d36b164294af10b3dbb")
        self.assertEqual(m.close(s), [])
        self.assertEqual(m, Matcher(Names(E1, 100), b""))
        self.assertNotEqual(m, Matcher(Names(E1, 100), b"x"))

    def test_the_failure_chain_gives_the_names_that_end_inside_longer_ones(self):
        t = Names(E3, 100)
        self.assertEqual(([t.number(name) for name in E3], t.nodes()), (list(range(7)), 11))
        found = Matcher(t, b"").find(b"abccab", 7)
        self.assertEqual(found, [(0, 1, 0), (0, 2, 1), (1, 3, 3), (2, 3, 5), (3, 4, 5), (4, 5, 0), (4, 6, 1)])
        self.assertEqual(verify(t, b"", b"abccab", found), [])

    def test_a_class_settles_a_hit_at_the_byte_after_it_or_at_the_close(self):
        t = Names([b"he", b"she"], 100)
        m = Matcher(t, LOWER[::-1] + b"aa")
        text = b"he she ushers he"
        s = m.start()
        self.assertEqual(m.push(s, text, 9), ([(0, 2, 0), (3, 6, 1)], 16))
        self.assertEqual((m.close(s), m.close(s), s.position()), ([(14, 16, 0)], [(14, 16, 0)], 16))
        self.assertEqual((m.boundary(), m.digest()),
                         (LOWER, "16eb1332d31ee3f511c776b0be2ada68a716c8ad708f39be075b88681c45414e"))
        b = m.state_bytes(s)
        self.assertEqual((len(b), b[64:]), (70, b"he\x01\x00\x01\x01"))
        self.assertEqual(m.state_digest(s), "c3263d4ee3356ef1eaa749d8981a3906f9d1062ed11f1bfd9060f37ab74dc218")
        self.assertEqual(Matcher(t, b"").find(text, 6),
                         [(0, 2, 0), (3, 6, 1), (4, 6, 0), (8, 11, 1), (9, 11, 0), (14, 16, 0)])
        x = Matcher(t, b"x")
        self.assertEqual((x.find(b"hex", 9), x.find(b"xhe", 9), x.find(b"she", 9)), ([], [], [(0, 3, 1), (1, 3, 0)]))

    def test_a_budget_stops_before_the_byte_that_would_pass_it_and_loses_nothing(self):
        m = Matcher(Names([b"a", b"aa", b"aaa"], 100), b"")
        self.assertEqual(m.most_at_once(), 3)
        s = m.start()
        self.assertEqual(m.push(s, b"aaaa", 2), ([(0, 1, 0)], 1))
        self.assertEqual(m.push(s, b"aaa", 2), ([(0, 2, 1), (1, 2, 0)], 1))
        before = m.state_bytes(s)
        with self.assertRaises(fastwsp.BudgetSpent) as c:
            m.push(s, b"aa", 2)
        self.assertEqual((c.exception.budget, s.position(), m.state_bytes(s)), (2, 2, before))
        self.assertEqual(m.push(s, b"aa", 3), ([(0, 3, 2), (1, 3, 1), (2, 3, 0)], 1))
        self.assertEqual(m.push(s, b"a", 3), ([(1, 4, 2), (2, 4, 1), (3, 4, 0)], 1))
        with self.assertRaises(fastwsp.BudgetSpent):
            m.find(b"aaaa", 8)
        self.assertEqual(m.find(b"aaaa", 9), plain([b"a", b"aa", b"aaa"], b"", b"aaaa"))
        self.assertEqual(len(m.find(b"aaaa", 2**32 - 1)), 9)
        with self.assertRaises(fastwsp.BudgetSpent):
            m.push(m.start(), b"a", 0)
        self.assertEqual(m.push(m.start(), b"bbb", 0), ([], 3))
        for budget in (-1, 2**32, True, 1.0):
            with self.assertRaises(fastwsp.Refused):
                m.find(b"a", budget)

    def test_every_small_scan_is_the_plain_search_however_it_is_cut(self):
        pool = strings(1, 2)
        texts = strings(0, 5)
        for size in range(3):
            for names in itertools.combinations(pool, size):
                t = Names(list(names), MAX_NODES)
                for boundary in (b"", b"a", b"b", b"ab"):
                    m = Matcher(t, boundary)
                    budget = m.most_at_once()
                    for text in texts:
                        want = plain(names, boundary, text)
                        self.assertEqual(m.find(text, 2**32 - 1), want)
                        self.assertEqual(verify(t, boundary, text, want), [])
                        whole = m.start()
                        m.push(whole, text, 2**32 - 1)
                        for cut in range(len(text) + 1):
                            state, got = m.start(), []
                            for chunk in (text[:cut], text[cut:]):
                                while chunk:
                                    hits, read = m.push(state, chunk, budget)
                                    self.assertTrue(read > 0 and len(hits) <= budget)
                                    got += hits
                                    chunk = chunk[read:]
                                state = m.read_state(m.state_bytes(state))
                            self.assertEqual(m.state_digest(state), m.state_digest(whole))
                            self.assertEqual(got + m.close(state), want, (names, boundary, text, cut))

    def test_a_state_belongs_to_one_matcher_and_reads_back_only_as_written(self):
        m = Matcher(Names(E1, 100), b"")
        for other in (Matcher(Names([b"a"], 100), b""), Matcher(Names(E1, 100), b"x")):
            s = other.start()
            for call, operation in ((lambda: m.push(s, b"he", 9), "a scan"),
                                    (lambda: m.close(s), "a scan"),
                                    (lambda: m.state_bytes(s), "a scan"),
                                    (lambda: m.state_digest(s), "a scan"),
                                    (lambda: m.read_state(other.state_bytes(s)), "a scan's state read from bytes")):
                with self.assertRaises(fastwsp.OutsideDomain) as c:
                    call()
                self.assertEqual(c.exception.operation, operation)
            self.assertEqual(s.position(), 0)
        c = Matcher(Names([b"he", b"she"], 100), LOWER)
        s = c.start()
        c.push(s, b"a he", 9)
        good = c.state_bytes(s)
        self.assertEqual(good[64:], b"he\x01\x00\x01\x01")
        for at, to in ((4, b"x"), (8, bytes([good[8] ^ 1])), (56, b"\x05"), (48, b"\x05"), (48, b"\x03"), (65, b"x"),
                       (66, b"\x02"), (69, b"\x00"), (68, b"\x00")):
            with self.assertRaises(fastwsp.OutsideDomain, msg=at):
                c.read_state(good[:at] + to + good[at + 1:])
        for data in (b"", good[:63], good[:69], good + b"\x00"):
            with self.assertRaises(fastwsp.OutsideDomain):
                c.read_state(data)

    def test_the_last_position_refuses_one_more_byte(self):
        m = Matcher(Names(E1, 100), b"")
        b = m.state_bytes(m.start())
        last = m.read_state(b[:40] + (2**64 - 1).to_bytes(8, "little") + b[48:])
        self.assertEqual(last.position(), 2**64 - 1)
        with self.assertRaises(fastwsp.Overflow) as c:
            m.push(last, b"h", 2**32 - 1)
        self.assertEqual((c.exception.operation, last.position()), ("a scan", 2**64 - 1))
        self.assertEqual(m.push(last, b"", 0), ([], 0))
        empty = m.start()
        self.assertEqual((m.push(empty, b"", 0), m.close(empty), m.find(b"", 0)), (([], 0), [], []))


class TheChecker(unittest.TestCase):
    def test_every_spoiled_list_is_refused_and_the_true_one_passes(self):
        t = Names([b"he", b"she"], 100)
        text = b"he she ushers he"
        found = Matcher(t, LOWER).find(text, 9)
        self.assertEqual(found, [(0, 2, 0), (3, 6, 1), (14, 16, 0)])
        self.assertEqual(verify(t, LOWER, text, found), [])
        self.assertEqual(verify(Names([b"she", b"he"], 100), LOWER[::-1] + b"zz", text, found), [])
        spoiled = [found[1:], found[:2], [found[0]] + found, [found[1], found[0], found[2]],
                   found[:2] + [(9, 11, 0)] + found[2:]]
        for i, (s, e, j) in enumerate(found):
            for forged in ((s + 1, e, j), (s, e + 1, j), (s, e, j ^ 1), (s, e, 2), (e, s, j)):
                spoiled.append(found[:i] + [forged] + found[i + 1:])
            other = bytearray(text)
            other[s] = ord("z")
            self.assertNotEqual(verify(t, LOWER, bytes(other), found), [])
        for hits in spoiled:
            self.assertNotEqual(verify(t, LOWER, text, hits), [], hits)
        self.assertEqual(len(verify(t, LOWER, text, [(0, 1, 9)] * 20)), 8)
        far = [(2**64 - 1, 2**64 - 1, 2**32 - 1)]
        self.assertEqual((len(verify(t, b"", b"he", far)), verify(t, b"", b"", [])), (1, []))
        for hit in ((2**64, 0, 0), (0, 1, 2**32), (-1, 1, 0)):
            with self.assertRaises(fastwsp.Refused):
                verify(t, b"", b"he", [hit])

    def test_the_bytes_of_a_list_of_hits(self):
        self.assertEqual(hits_bytes([]), b"hits 0 \n")
        hits = [(1, 4, 3), (2**64 - 1, 0, 2**32 - 1)]
        b = hits_bytes(hits)
        self.assertEqual((b[:8], len(b)), (b"hits 2 \n", 56))
        self.assertEqual([int.from_bytes(b[8 + 8 * i:16 + 8 * i], "little") for i in range(6)],
                         [1, 4, 3, 2**64 - 1, 0, 2**32 - 1])
        self.assertEqual(hits_digest([(1, 4, 3), (2, 4, 0), (2, 6, 1)]),
                         "9f219310abfb98ffb3ff8a6d1be3e3e4405392d4f909d2edd9a3d577ecc03202")
        self.assertNotEqual(hits_digest(hits), hits_digest(hits[:1]))


class TheExtremes(unittest.TestCase):
    def test_each_whole_number_that_crosses_is_taken_or_refused_by_name(self):
        t = Names([b"he", b"she"], 100)
        m = Matcher(t, b"")
        low, high = -(2**127), 2**127 - 1
        # 32 bits: the limit, the budget, the number given to name and a hit's pattern.
        small = {-1: fastwsp.OutsideDomain, 2**32: fastwsp.Overflow, 2**64: fastwsp.Overflow,
                 low: fastwsp.OutsideDomain, high: fastwsp.Overflow}
        for value, refusal in small.items():
            for call in (lambda: Names([b"a"], value), lambda: Names.read(t.bytes(), value),
                         lambda: m.find(b"he", value), lambda: m.push(m.start(), b"he", value), lambda: t.name(value),
                         lambda: verify(t, b"", b"he", [(0, 2, value)]), lambda: hits_bytes([(0, 2, value)]),
                         lambda: hits_digest([(0, 2, value)])):
                with self.assertRaises(refusal, msg=value):
                    call()
        # 64 bits: a hit's start and end, where 2^32 fits.
        wide = {-1: fastwsp.OutsideDomain, 2**64: fastwsp.Overflow, low: fastwsp.OutsideDomain, high: fastwsp.Overflow}
        for value, refusal in wide.items():
            for hit in ((value, 2, 0), (0, value, 0)):
                for call in (lambda: verify(t, b"", b"he", [hit]), lambda: hits_bytes([hit]), lambda: hits_digest([hit])):
                    with self.assertRaises(refusal, msg=value):
                        call()
        self.assertEqual(len(verify(t, b"", b"he", [(2**32, 2**32 + 2, 0)])), 1)
        self.assertEqual(len(hits_bytes([(2**32, 2**64 - 1, 2**32 - 1)])), 32)
        self.assertEqual((t.name(2**32 - 1), m.find(b"he", 2**32 - 1)), (None, [(0, 2, 0)]))


def reference():
    """tests/reference/scan.py, loaded by its path: a plain reference written apart from the library."""
    spec = importlib.util.spec_from_file_location("reference_scan", Path(__file__).parent / "reference" / "scan.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


R = reference()
CLASSES = (b"", b"a", b"b", b"ab")


def tables(most):
    """Every set of at most `most` distinct names of 1 to 3 bytes over two letters: 470 sets at 3."""
    pool = strings(1, 3)
    for size in range(most + 1):
        yield from itertools.combinations(pool, size)


class Reference(unittest.TestCase):
    """The built package held against the plain reference, on every small input."""

    def test_every_small_table_is_the_one_the_reference_gives(self):
        texts, count = strings(0, 7), 0
        for given in tables(3):
            count += 1
            names = R.ordered(list(given))
            t = Names(list(reversed(given)), MAX_NODES)
            data = R.names_bytes(names)
            self.assertEqual((len(t), t.nodes(), t.bytes(), t.digest()),
                             (len(names), R.nodes(names), data, R.digest(data)), given)
            self.assertEqual([t.name(i) for i in range(len(names) + 1)], names + [None])
            self.assertEqual(all(t.name(i) < t.name(i + 1) for i in range(len(names) - 1)), True)
            for x in texts:
                self.assertEqual((t.number(x), t.longest_prefix(x)), (R.number(names, x), R.longest_prefix(names, x)),
                                 (given, x))
            self.assertEqual((Names(list(given), R.nodes(names)), Names.read(data, R.nodes(names))), (t, t))
            for call in (lambda: Names(list(given), R.nodes(names) - 1), lambda: Names.read(data, R.nodes(names) - 1)):
                with self.assertRaises(fastwsp.OutsideDomain):
                    call()
        self.assertEqual(count, 470)

    def test_bytes_are_read_as_a_table_exactly_where_the_reference_reads_them(self):
        read = refused = 0
        for given in tables(2):
            data = R.names_bytes(R.ordered(list(given)))
            forged = [data[:n] for n in range(len(data))] + [data + b"\x00", data + data[-1:]]
            for at in range(len(data)):
                for to in {data[at] ^ 1, (data[at] + 1) % 256, (data[at] - 1) % 256, 0, 1, 2, 3, 10, 32, 48, 49, 97, 98, 255}:
                    if to != data[at]:
                        forged.append(data[:at] + bytes([to]) + data[at + 1:])
            for b in forged:
                want = R.names_read(b)
                if want is not None and R.nodes(want) > MAX_NODES:
                    want = None
                if want is None:
                    refused += 1
                    with self.assertRaises(fastwsp.OutsideDomain, msg=(given, b)):
                        Names.read(b, MAX_NODES)
                else:
                    read += 1
                    t = Names.read(b, MAX_NODES)
                    self.assertEqual((t.bytes(), [t.name(i) for i in range(len(t))]), (b, want), (given, b))
        self.assertTrue(read > 1000 and refused > 10000, (read, refused))

    def scans(self, most_names, most_text):
        """Every table, class and text to the sizes given: the whole scan, and every cut in two with the state
        handed over as bytes, against the reference. Returns how many scans were held."""
        texts, count = strings(0, most_text), 0
        for given in tables(most_names):
            names = R.ordered(list(given))
            t = Names(list(given), MAX_NODES)
            for boundary in CLASSES:
                m = Matcher(t, boundary[::-1] + boundary)
                budget = R.most_at_once(names)
                self.assertEqual((m.bytes(), m.digest(), m.most_at_once(), m.boundary()),
                                 (R.matcher_bytes(names, boundary), R.digest(R.matcher_bytes(names, boundary)), budget,
                                  bytes(sorted(set(boundary)))), (given, boundary))
                states = {x: R.state_bytes(names, boundary, x) for x in texts}
                for text in texts:
                    count += 1
                    at = (given, boundary, text)
                    want = R.occurrences(names, boundary, text)
                    self.assertEqual(m.find(text, len(want)), want, at)
                    self.assertEqual(verify(t, boundary, text, want), [], at)
                    if want:
                        with self.assertRaises(fastwsp.BudgetSpent, msg=at):
                            m.find(text, len(want) - 1)
                    last = R.closing(names, boundary, text)
                    for cut in range(len(text) + 1):
                        state, got = m.start(), []
                        for whole, chunk in ((text[:cut], text[:cut]), (text, text[cut:])):
                            while chunk:
                                hits, read = m.push(state, chunk, budget)
                                self.assertTrue(0 < read <= len(chunk) and len(hits) <= budget, at)
                                got += hits
                                chunk = chunk[read:]
                            self.assertEqual(m.state_bytes(state), states[whole], (at, cut))
                            state = m.read_state(m.state_bytes(state))
                        self.assertEqual((m.state_bytes(state), state.position(), m.close(state), got + last),
                                         (states[text], len(text), last, want), (at, cut))
        return count

    def test_every_small_scan_is_the_one_the_reference_gives_however_it_is_cut(self):
        self.assertEqual(self.scans(3, 5), 470 * 4 * 63)

    def test_each_push_gives_what_the_reference_gives_under_every_budget(self):
        texts = strings(0, 5)
        for given in tables(2):
            names = R.ordered(list(given))
            t = Names(list(given), MAX_NODES)
            for boundary in CLASSES:
                m = Matcher(t, boundary)
                for budget in range(R.most_at_once(names) + 2):
                    for text in texts:
                        state, done, at = m.start(), 0, (given, boundary, budget, text)
                        while done < len(text):
                            want = R.push(names, boundary, text[:done], text[done:], budget)
                            if want is None:
                                before = m.state_bytes(state)
                                with self.assertRaises(fastwsp.BudgetSpent, msg=at) as c:
                                    m.push(state, text[done:], budget)
                                self.assertEqual((c.exception.budget, m.state_bytes(state)), (budget, before), at)
                                self.assertTrue(budget < R.most_at_once(names), at)
                                break
                            self.assertEqual(m.push(state, text[done:], budget), want, at)
                            done += want[1]
                            self.assertEqual(m.state_bytes(state), R.state_bytes(names, boundary, text[:done]), at)

    def test_bytes_are_read_as_a_state_exactly_where_the_reference_reads_them(self):
        read = refused = 0
        for given in ((), (b"a",), (b"ab",), (b"a", b"ab"), (b"ab", b"b"), (b"aba", b"b"), (b"a", b"ba", b"bab")):
            names = R.ordered(list(given))
            for boundary in CLASSES:
                m = Matcher(Names(list(given), MAX_NODES), boundary)
                for text in strings(0, 4):
                    data = R.state_bytes(names, boundary, text)
                    forged = [data, data[:-1], data + b"\x00", data + b"\x01", data + b"a"]
                    for at in list(range(8)) + list(range(39, len(data))):
                        for to in {data[at] ^ 1, (data[at] + 1) % 256, (data[at] - 1) % 256, 0, 1, 2, 97, 98, 255}:
                            if to != data[at]:
                                forged.append(data[:at] + bytes([to]) + data[at + 1:])
                    for b in forged:
                        if R.state_reads(names, boundary, b):
                            read += 1
                            state = m.read_state(b)
                            self.assertEqual((m.state_bytes(state), state.position()),
                                             (b, int.from_bytes(b[40:48], "little")), (given, boundary, text, b))
                            m.close(state)
                            for chunk in (b"a", b"b", b"abab"):
                                again = m.read_state(b)
                                try:
                                    m.push(again, chunk, 2**32 - 1)
                                except fastwsp.Overflow:
                                    self.assertEqual(m.state_bytes(again), b)
                        else:
                            refused += 1
                            with self.assertRaises(fastwsp.OutsideDomain, msg=(given, boundary, text, b)):
                                m.read_state(b)
        self.assertTrue(read > 1000 and refused > 10000, (read, refused))

    def test_a_state_is_read_by_the_stated_refusals_and_is_not_held_to_be_one_a_scan_reaches(self):
        # The one name `a` under the class of `a`: after one byte a scan stands at `a` with that byte inside the
        # class, or at the root with it outside. The root with the byte inside is written by no scan, and it is read:
        # the reader holds the stated refusals, and what it reads it writes back byte for byte.
        names, boundary = [b"a"], b"a"
        m = Matcher(Names(names, MAX_NODES), boundary)
        written = set()
        for byte in range(256):
            state = m.start()
            m.push(state, bytes([byte]), 9)
            written.add(m.state_bytes(state))
        self.assertEqual(written, {R.state_bytes(names, boundary, b"a"), R.state_bytes(names, boundary, b"b")})
        good = R.state_bytes(names, boundary, b"b")
        self.assertEqual((good[48:56], good[64:]), (bytes(8), b"\x00\x00"))
        forged = good[:-1] + b"\x01"
        self.assertNotIn(forged, written)
        self.assertTrue(R.state_reads(names, boundary, forged))
        state = m.read_state(forged)
        self.assertEqual((m.state_bytes(state), state.position(), m.close(state)), (forged, 1, []))
        self.assertEqual(m.push(state, b"ab", 9), ([], 2))
        self.assertEqual(m.state_bytes(state), R.state_bytes(names, boundary, b"aab"))

    def test_a_scan_that_ends_at_the_last_position_gives_the_reference_s_hits_moved_there(self):
        top, names = 2**64 - 1, R.ordered([b"a", b"ba", b"aba"])
        for boundary in (b"", b"a", b"b", b"x"):
            m = Matcher(Names(names, 100), boundary)
            w = R.window(names, boundary)
            head = b"scan   \n" + bytes.fromhex(R.digest(R.matcher_bytes(names, boundary)))
            for text in (b"", b"a", b"ba", b"aba", b"abab"):
                # The root, with every byte of the window outside the class, as after a byte no name holds.
                move = top - len(text)
                data = head + R.u64(move) + R.u64(0) + R.u64(w) + bytes(w)
                state = m.read_state(data)
                self.assertEqual(m.state_bytes(state), data)
                hits, read = m.push(state, text, 2**32 - 1)
                want = [(s - 1 + move, e - 1 + move, j) for s, e, j in R.occurrences(names, boundary, b"z" + text)]
                self.assertEqual((hits + m.close(state), read, state.position()), (want, len(text), top),
                                 (boundary, text))
                self.assertEqual(verify(Names(names, 100), boundary, text, [(s - move, e - move, j) for s, e, j in want]), [])
                before = m.state_bytes(state)
                for chunk in (b"a", b"ab"):
                    with self.assertRaises(fastwsp.Overflow):
                        m.push(state, chunk, 9)
                self.assertEqual((m.state_bytes(state), m.push(state, b"", 0)), (before, ([], 0)))
            # A chunk that would pass the last position is refused whole, whatever the budget would have stopped.
            state = m.read_state(head + R.u64(top - 1) + R.u64(0) + R.u64(w) + bytes(w))
            with self.assertRaises(fastwsp.Overflow):
                m.push(state, b"ab", 0)
            self.assertEqual(state.position(), top - 1)

    def test_a_list_of_hits_passes_exactly_where_it_is_the_true_one(self):
        passed = refused = 0
        for given in tables(2):
            names = R.ordered(list(given))
            t = Names(list(given), MAX_NODES)
            turned = Names(list(reversed(given)), MAX_NODES)
            for boundary in CLASSES:
                for text in strings(0, 4):
                    want = R.occurrences(names, boundary, text)
                    every = R.occurrences(names, b"", text)
                    self.assertEqual(verify(turned, boundary[::-1] + boundary[:1], text, want), [])
                    forged = [want[:i] + want[i + 1:] for i in range(len(want))]
                    forged += [want[:i] + [want[i]] + want[i:] for i in range(len(want))]
                    forged += [want[:i] + [want[j]] + want[i + 1:j] + [want[i]] + want[j + 1:]
                               for i in range(len(want)) for j in range(i + 1, len(want))]
                    if len(every) <= 7:
                        forged += [[h for n, h in enumerate(every) if mask >> n & 1] for mask in range(1 << len(every))]
                    for i, (s, e, j) in enumerate(want):
                        for hit in ((s + 1, e, j), (s - 1, e, j), (s, e + 1, j), (s, e - 1, j), (s + 1, e + 1, j),
                                    (s, e, j + 1), (s, e, j - 1), (s, e, len(names)), (e, s, j), (s, s, j),
                                    (0, e, j), (s, len(text), j), (2**64 - 1, e, j), (s, 2**64 - 1, j),
                                    (s, e, 2**32 - 1), (2**64 - 1, 2**64 - 1, 2**32 - 1), (s + 2**63, e + 2**63, j)):
                            if min(hit) >= 0 and max(hit[:2]) < 2**64:
                                forged.append(want[:i] + [hit] + want[i + 1:])
                    for hits in forged:
                        reasons = verify(t, boundary, text, hits)
                        self.assertEqual(reasons == [], hits == want, (given, boundary, text, hits, reasons))
                        self.assertTrue(len(reasons) <= 8)
                        passed, refused = passed + (hits == want), refused + (hits != want)
                    for s, e, j in want:
                        for at in range(s, e):
                            other = text[:at] + bytes([text[at] ^ 3]) + text[at + 1:]
                            self.assertNotEqual(verify(t, boundary, other, want), [], (given, boundary, text, at))
                    for at in range(len(text)):
                        other = text[:at] + bytes([text[at] ^ 3]) + text[at + 1:]
                        self.assertEqual(verify(t, boundary, other, want) == [],
                                         want == R.occurrences(names, boundary, other), (given, boundary, text, at))
        self.assertTrue(passed > 1000 and refused > 100000, (passed, refused))

    def test_the_bytes_of_a_list_of_hits_are_the_ones_the_reference_gives(self):
        for hits in ([], [(0, 1, 0)], [(1, 4, 3), (2, 4, 0), (2, 6, 1)], [(2**64 - 1, 0, 2**32 - 1)] * 10,
                     [(n, n * n, n % 7) for n in range(123)]):
            self.assertEqual((hits_bytes(hits), hits_digest(hits)), (R.hits_bytes(hits), R.digest(R.hits_bytes(hits))))


# Aho & Corasick 1975, Fig. 1 (p. 334): each state of the machine for he, she, his and hers by the string that
# represents it (p. 337), in the order Algorithm 2 enters them (p. 336).
STATES = [b"", b"h", b"he", b"s", b"sh", b"she", b"hi", b"his", b"her", b"hers"]


def standing_in(m, s):
    """The string that represents the state a scan stands in: the suffix the state's bytes carry."""
    b = m.state_bytes(s)
    return b[64:64 + int.from_bytes(b[48:56], "little")]


def after(m, *chunks):
    s = m.start()
    for chunk in chunks:
        m.push(s, chunk, 2**32 - 1)
    return standing_in(m, s)


class ThePapers(unittest.TestCase):
    def test_aho_and_corasick_figure_1_on_page_334(self):
        m = Matcher(Names(E1, 100), b"")
        self.assertEqual(m.names().nodes(), len(STATES))
        # (a) Each state is reached by its string, and from state 0 every symbol but h and s leads back to 0.
        for u in STATES:
            self.assertEqual(after(m, u), u)
        self.assertEqual([b for b in range(256) if after(m, bytes([b])) != b""], list(b"hs"))
        # (b) The failure function: f(s) is the state of the longest proper suffix that begins a keyword (Lemma 1,
        # p. 337), which the machine reaches on the string less its first symbol.
        for s, f in zip(range(1, 10), [0, 0, 0, 1, 2, 0, 3, 0, 3]):
            self.assertEqual(after(m, STATES[s][1:]), STATES[f], s)
        # (c) The output function: the keywords that end where the state's string ends.
        output = {2: [b"he"], 5: [b"she", b"he"], 7: [b"his"], 9: [b"hers"]}
        for s, u in enumerate(STATES):
            ending = [m.names().name(j) for start, end, j in m.find(u, 9) if end == len(u)]
            self.assertEqual(ending, output.get(s, []), s)

    def test_aho_and_corasick_figure_2_on_page_334_and_figure_3_on_page_339(self):
        m = Matcher(Names(E1, 100), b"")
        text = b"ushers"
        self.assertEqual([after(m, text[:i]) for i in range(7)], [STATES[s] for s in (0, 0, 3, 4, 5, 8, 9)])
        # "she" and "he" at the end of position four.
        self.assertEqual(m.find(text, 3), [(1, 4, 3), (2, 4, 0), (2, 6, 1)])
        # Fig. 3: the next move of each state on each symbol, the dot standing for every symbol not named above it.
        moves = [((0,), {b"h": 1, b"s": 3}), ((1,), {b"e": 2, b"i": 6, b"h": 1, b"s": 3}),
                 ((9, 7, 3), {b"h": 4, b"s": 3}), ((5, 2), {b"r": 8, b"h": 1, b"s": 3}),
                 ((6,), {b"s": 7, b"h": 1}), ((4,), {b"e": 5, b"i": 6, b"h": 1, b"s": 3}), ((8,), {b"s": 9, b"h": 1})]
        cells = 0
        for states, named in moves:
            for s in states:
                for b in range(256):
                    self.assertEqual(after(m, STATES[s], bytes([b])), STATES[named.get(bytes([b]), 0)], (s, b))
                    cells += 1
        self.assertEqual(cells, 10 * 256)

    def test_fredkin_figure_1_on_page_490(self):
        # DAB, BAD, BADE, BE, BED, BEAD, CAB, CAD and A, in the portal register and sixteen more.
        words = [b"DAB", b"BAD", b"BADE", b"BE", b"BED", b"BEAD", b"CAB", b"CAD", b"A"]
        t = Names(words, 17)
        self.assertEqual((len(t), t.nodes()), (9, 17))
        self.assertEqual([t.number(w) for w in sorted(words)], list(range(9)))
        # "DE... and A..., for example, do not have paths in Fig. 1" (p. 491), and a path that ends at no word is none.
        for other in (b"B", b"BA", b"BEA", b"C", b"CA", b"D", b"DA", b"DE", b"AB", b"BEDS", b"E"):
            self.assertIsNone(t.number(other), other)
        self.assertEqual(t.longest_prefix(b"BEADS"), t.number(b"BEAD"))
        with self.assertRaises(fastwsp.OutsideDomain):
            Names(words, 16)


class TheCredit(unittest.TestCase):
    def test_each_capability_is_credited_to_the_paper_read_by_page(self):
        found = {c.code: c for c in registry.capabilities() if c.code.startswith("SCAN-")}
        self.assertEqual({code: (c.credit, c.relation) for code, c in found.items()},
                         {"SCAN-TRIE": ("Fredkin 1960", "extended"),
                          "SCAN-AHO-CORASICK": ("Aho & Corasick 1975", "extended")})
        for code, c in found.items():
            read = f"{c.method} {c.departure}"
            self.assertIn("p. ", read, code)
            for unread in ("not yet read", "abstract", "dictionary", "from the definition", "from its definition"):
                self.assertNotIn(unread, read, code)


if __name__ == "__main__":
    unittest.main()
