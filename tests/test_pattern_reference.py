"""The pattern module against a plain reference written apart (`tests/reference/pattern.py`, standard library only).

Three kinds of test, each on the built package as a black box. Every small tree of constructor calls, with the
reference's value, bytes, derivatives, automaton and walks beside the package's, and the meaning of the tree as it
was written, found by sets of places and no derivative, beside every answer the package gives on every small text.
Forged answers: every list of spans on the small texts put to the checker, which accepts the true one alone, and
every text one bit or one line away from a pattern's text put to the reader, which reads it exactly when it is a
pattern's own text and otherwise names the lines the reference names. And the ends of the alphabet and of each
budget, refused in the order the reference refuses them.
"""
import importlib.util
import itertools
import unittest
from pathlib import Path

import fastwsp
from fastwsp.ground.pattern import Automaton, Pattern, check_spans, simulate

_spec = importlib.util.spec_from_file_location("pattern_reference", Path(__file__).parent / "reference" / "pattern.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

TOP = 2**32 - 1
A, B, C = 97, 98, 99
LEAVES = (("none",), ("empty",), ("class", ((A, A),)), ("class", ((B, B),)), ("class", ((A, B),)))
EDGE_LEAVES = (
    ("none",),
    ("empty",),
    ("class", ((0, 0),)),
    ("class", ((TOP, TOP),)),
    ("class", ((0, TOP),)),
    ("class", ((1, TOP - 1),)),
)


def trees(size, leaves=LEAVES, memo=None):
    """Every tree of exactly `size` nodes: the leaves, `not` and `star` of one part, `seq`, `alt`, `both` of two."""
    memo = {} if memo is None else memo
    if size in memo:
        return memo[size]
    out = []
    if size == 1:
        out.extend(leaves)
    else:
        for r in trees(size - 1, leaves, memo):
            out.append(("not", r))
            out.append(("star", r))
        for k in ("seq", "alt", "both"):
            for left in range(1, size - 1):
                for x in trees(left, leaves, memo):
                    for y in trees(size - 1 - left, leaves, memo):
                        out.append((k, (x, y)))
    memo[size] = out
    return out


def texts(alphabet, lengths):
    return [list(t) for n in lengths for t in itertools.product(alphabet, repeat=n)]


SMALL = [t for size in range(1, 5) for t in trees(size)]
FIVE = trees(5)
TEXTS = texts((A, B, C), range(6)) + texts((A, B), (6, 7))
SHORT = texts((A, B, C), range(5))


def make(tree):
    """The package's value for a tree, by its constructors, in the order the tree was written."""
    k = tree[0]
    if k == "none":
        return Pattern.nothing()
    if k == "empty":
        return Pattern.empty()
    if k == "class":
        return Pattern.symbols(list(tree[1]))
    if k in ("seq", "alt", "both"):
        return getattr(Pattern, k)([make(m) for m in tree[1]])
    inner = make(tree[1])
    return inner.complement() if k == "not" else inner.star()


def turned(tree):
    """The same tree with the members of every `alt` and `both` handed over in the other order: the same value."""
    k = tree[0]
    if k in ("seq", "alt", "both"):
        members = tuple(turned(m) for m in tree[1])
        return (k, members if k == "seq" else members[::-1])
    if k in ("not", "star"):
        return (k, turned(tree[1]))
    return tree


def refusal(call):
    """What a call gives, as the reference names it: ("value", v), or the kind of refusal and its detail."""
    try:
        return ("value", call())
    except fastwsp.BudgetSpent as e:
        return ("budget", e.budget)
    except fastwsp.GrammarError as e:
        return ("grammar", sorted({line for line, _ in e.errors}))
    except fastwsp.OutsideDomain:
        return ("outside", None)


def expected(call):
    try:
        return ("value", call())
    except ref.Refusal as e:
        return (e.kind, e.lines if e.kind == "grammar" else e.budget)


def distinct(tree_list):
    """The distinct values of a list of trees: text -> (the package's value, the reference's value)."""
    out = {}
    for tree in tree_list:
        v = ref.build(tree)
        out.setdefault(ref.text(v), (make(tree), v))
    return out


VALUES = distinct(SMALL)
# The SHA-256 of the texts of the 196 values, in the order of the texts, each followed by its automaton's text.
SMALL_DIGEST = "eea0a4293c0e3fe689ddaf604f8dc3151fdab16b4f74914cecfd77177852ed49"


def node_view(p):
    """A package pattern read back through its public properties as the reference's tuple."""
    k = p.kind
    if k in ("none", "empty"):
        return (k,)
    if k == "class":
        return ("class", tuple(p.ranges))
    if k in ("seq", "alt", "both"):
        return (k, tuple(node_view(m) for m in p.parts))
    (r,) = p.parts
    return (k, node_view(r))


class TestValues(unittest.TestCase):
    def test_the_sizes_of_the_small_run(self):
        self.assertEqual([len(trees(n)) for n in range(1, 6)], [5, 10, 95, 490, 4130])
        self.assertEqual((len(SMALL), len(VALUES), len(TEXTS)), (600, 196, 556))

    def test_every_small_tree_gives_the_reference_value(self):
        for tree in SMALL:
            p, v = make(tree), ref.build(tree)
            self.assertEqual(p.text(), ref.text(v), tree)
            self.assertEqual(p.bytes(), ref.text(v).encode(), tree)
            self.assertEqual(p.digest(), ref.digest(v), tree)
            self.assertEqual((p.nodes, p.nullable, p.kind), (ref.nodes(v), ref.nullable(v), v[0]), tree)
            self.assertEqual(node_view(p), v, tree)
            self.assertEqual(Pattern.read(p.text()), p, tree)
            self.assertEqual(make(turned(tree)), p, tree)

    def test_every_tree_means_on_every_text_what_it_was_written_to_mean(self):
        """N6 and M3: the tree as written, by sets of places, against the second matcher and the automaton."""
        automata = {key: Automaton.compile(p, 4096) for key, (p, _) in VALUES.items()}
        answers = {key: [(simulate(p, t), automata[key].matches(t)) for t in TEXTS] for key, (p, _) in VALUES.items()}
        for tree in SMALL:
            key = ref.text(ref.build(tree))
            for t, (second, automaton) in zip(TEXTS, answers[key]):
                meant = ref.matches(tree, t)
                self.assertEqual((second, automaton), (meant, meant), (tree, t))

    def test_trees_of_five_nodes(self):
        values = distinct(FIVE)
        found = {}
        for key, (p, _) in values.items():
            a = Automaton.compile(p, 4096)
            found[key] = [(a.matches(t), simulate(p, t), a.spans(t, 2**32 - 1)) for t in SHORT]
        for tree in FIVE:
            key = ref.text(ref.build(tree))
            for t, got in zip(SHORT, found[key]):
                table = ref.ends(tree, t)
                meant = len(t) in table[0]
                self.assertEqual(got, (meant, meant, ref.spans_of(table, len(t))), (tree, t))


class TestDerivatives(unittest.TestCase):
    def test_every_derivative_is_the_reference_one_and_means_the_rest(self):
        """D1: the derivative by a is what is left of every text that begins with a."""
        rests = texts((A, B, C), range(4))
        for key, (p, v) in VALUES.items():
            self.assertEqual(simulate(p, []), p.nullable, key)
            for a in (0, A, B, C, TOP):
                d, dv = p.derivative(a), ref.derivative(v, a)
                self.assertEqual(d.text(), ref.text(dv), (key, a))
                for w in rests:
                    meant = ref.matches(v, [a] + w)
                    self.assertEqual((simulate(d, w), ref.matches(dv, w)), (meant, meant), (key, a, w))


class TestAutomata(unittest.TestCase):
    def test_every_automaton_has_the_reference_bytes_and_budget(self):
        """M1 and M2."""
        for key, (p, v) in VALUES.items():
            want = ref.Automaton(v, 4096)
            a = Automaton.compile(p, want.states)
            self.assertEqual(a.text(), want.text(), key)
            self.assertEqual(a.bytes(), want.text().encode(), key)
            self.assertEqual(a.digest(), ref.hashlib.sha256(want.text().encode()).hexdigest(), key)
            self.assertEqual((a.states, list(a.cuts), a.pattern), (want.states, want.cuts, p), key)
            self.assertEqual(refusal(lambda: Automaton.compile(p, want.states - 1)), ("budget", want.states - 1), key)
            for q in range(want.states):
                self.assertEqual((a.accepts(q), a.alive(q)), (want.accept[q], want.alive[q]), (key, q))
                for letter in range(len(want.cuts)):
                    self.assertEqual(a.next(q, letter), want.table[q][letter], (key, q, letter))
            for symbol in {0, 1, A - 1, A, B, C, C + 1, TOP - 1, TOP}:
                self.assertEqual(a.letter(symbol), want.letter(symbol), (key, symbol))

    def test_the_bytes_of_every_small_value_and_automaton_in_one_digest(self):
        """M11: the 196 values in the order of their texts, each text followed by its automaton's, hashed whole; the
        reference gives this digest, and tests/test_js_pattern.mjs holds JavaScript to the same one."""
        want = ref.hashlib.sha256()
        got = ref.hashlib.sha256()
        for key in sorted(VALUES):
            p, v = VALUES[key]
            want.update((ref.text(v) + ref.Automaton(v, 4096).text()).encode())
            got.update(p.bytes() + Automaton.compile(p, 4096).bytes())
        self.assertEqual(want.hexdigest(), SMALL_DIGEST)
        self.assertEqual(got.hexdigest(), SMALL_DIGEST)

    def test_every_budget_is_refused_as_the_reference_refuses_it(self):
        for key, (p, v) in VALUES.items():
            states = ref.Automaton(v, 4096).states
            for budget in sorted({0, 1, 2, states - 1, states, states + 1, 4095, 4096, 4097, TOP}):
                if budget < 0:
                    continue
                got = refusal(lambda: Automaton.compile(p, budget).text())
                want = expected(lambda: ref.Automaton(v, budget).text())
                self.assertEqual(got, want, (key, budget))


class TestWalks(unittest.TestCase):
    def test_longest_spans_steps_and_dead_ends_on_every_small_text(self):
        """M4 to M8, the places read off the meaning by sets, the steps and the dead ends off the reference's own
        automaton, and every budget of steps at its edge."""
        for key, (p, v) in VALUES.items():
            a, want = Automaton.compile(p, 4096), ref.Automaton(v, 4096)
            for t in TEXTS:
                n = len(t)
                table = ref.ends(v, t)
                for s in range(n + 1):
                    self.assertEqual(a.longest(t, s), ref.longest_from(table, s), (key, t, s))
                self.assertEqual(refusal(lambda: a.longest(t, n + 1)), ("outside", None), (key, t))
                self.assertEqual(a.dead_at(t), want.dead_at(t), (key, t))
                spans, steps = want.spans(t)
                self.assertEqual(spans, ref.spans_of(table, n), (key, t))
                self.assertEqual(a.spans(t, steps), spans, (key, t))
                if steps:
                    self.assertEqual(refusal(lambda: a.spans(t, steps - 1)), ("budget", steps - 1), (key, t))
                self.assertEqual(check_spans(p, t, spans), [], (key, t))

    def test_dead_ends_against_a_search_of_every_continuation(self):
        """M5 without the reference's automaton: a prefix of at most one symbol can be completed exactly when some
        continuation of at most four symbols completes it, enough here because no automaton has more than five
        states."""
        for key, (p, v) in VALUES.items():
            a = Automaton.compile(p, 4096)
            self.assertLessEqual(a.states, 5, key)
            done = {}
            for x in texts((A, B, C), range(6)):
                done[tuple(x)] = ref.matches(v, x)

            def open_(u):
                return any(done[tuple(u) + w] for m in range(5) for w in itertools.product((A, B, C), repeat=m))

            for u in texts((A, B, C), range(2)):
                prefixes = [u[:k] for k in range(len(u) + 1)]
                want = next((k for k, x in enumerate(prefixes) if not open_(x)), None)
                self.assertEqual(a.dead_at(u), want, (key, u))
                if a.matches(u):
                    self.assertIsNone(a.dead_at(u), (key, u))

    def test_the_ends_of_the_alphabet(self):
        """Symbols 0 and 2^32 - 1, and a class that holds every symbol but those two."""
        edge = [t for size in range(1, 4) for t in trees(size, EDGE_LEAVES, {})]
        alphabet = (0, 1, TOP - 1, TOP)
        words = texts(alphabet, range(4))
        for key, (p, v) in distinct(edge).items():
            a, want = Automaton.compile(p, 4096), ref.Automaton(v, 4096)
            self.assertEqual(a.text(), want.text(), key)
            for t in words:
                table = ref.ends(v, t)
                self.assertEqual((a.matches(t), simulate(p, t)), (len(t) in table[0],) * 2, (key, t))
                self.assertEqual(a.dead_at(t), want.dead_at(t), (key, t))
                self.assertEqual([a.longest(t, s) for s in range(len(t) + 1)],
                                 [ref.longest_from(table, s) for s in range(len(t) + 1)], (key, t))
                spans, steps = want.spans(t)
                self.assertEqual(a.spans(t, steps), spans, (key, t))
                self.assertEqual(check_spans(p, t, spans), [], (key, t))
            for symbol in (0, 1, TOP - 1, TOP):
                self.assertEqual(p.derivative(symbol).text(), ref.text(ref.derivative(v, symbol)), (key, symbol))


class TestCaps(unittest.TestCase):
    def test_each_cap_and_one_past_it_as_the_reference_has_them(self):
        """The caps on nodes met by a constructor, by a derivative and by a state, the deepest pattern among them,
        and the caps of the reader, each refused or answered as the reference refuses or answers it."""
        a, b = ("class", ((A, A),)), ("class", ((B, B),))
        deep = a
        for i in range(255):
            deep = ("star" if i % 2 == 0 else "not", deep)

        def twice(m):
            w = ("seq", (a,) * m)
            return ("seq", (("star", w), ("star", w)))

        cases = [("seq", (a,) * 255), ("seq", (a,) * 256), deep, ("star", deep), ("not", deep), twice(40),
                 twice(50), ("seq", (("star", ("seq", (a,) * 127)), ("not", b)))]
        for tree in cases:
            got = refusal(lambda: make(tree).text())
            self.assertEqual(got, expected(lambda: ref.text(ref.build(tree))), tree[0])
            if got[0] != "value":
                continue
            p, v = make(tree), ref.build(tree)
            self.assertEqual(Pattern.read(p.text()), p)
            for symbol in (0, A, B):
                self.assertEqual(refusal(lambda: p.derivative(symbol).text()),
                                 expected(lambda: ref.text(ref.derivative(v, symbol))), (tree[0], symbol))
            self.assertEqual(refusal(lambda: Automaton.compile(p, 4096).text()),
                             expected(lambda: ref.Automaton(v, 4096).text()), tree[0])
        ranges = " ".join(f"{2 * i}-{2 * i}" for i in range(513))
        for text in ("pattern\n" + "none\n" * 257, "pattern\n" + "none\n" * 256, "pattern\nclass " + ranges + "\n",
                     "pattern\nclass " + ranges.rsplit(" ", 1)[0] + "\n", "nonsense\n" + "none\n" * 257,
                     "pattern\n" + "none\n" * 256 + "none", "pattern\nclass " + " ".join(["x"] * 600) + "\n"):
            self.assertEqual(refusal(lambda: Pattern.read(text).text()), expected(lambda: ref.text(ref.read(text))))

    def test_larger_automata_have_the_reference_bytes(self):
        """The growth of the states with each class added, up to 65 states, and patterns of three words, against
        the reference's own derivatives."""
        ab = ("class", ((A, B),))
        for k in range(6):
            tree = ("seq", (("star", ab), ("class", ((A, A),))) + (ab,) * k)
            want = ref.Automaton(ref.build(tree), 4096)
            a = Automaton.compile(make(tree), want.states)
            self.assertEqual((a.states, a.text()), (2 ** (k + 1) + 1, want.text()), k)
            self.assertEqual(refusal(lambda: Automaton.compile(make(tree), want.states - 1)),
                             ("budget", want.states - 1))
        words = ("seq", tuple(("class", ((x, x),)) for x in b"cat")), \
            ("seq", tuple(("class", ((x, x),)) for x in b"cow")), ("seq", tuple(("class", ((x, x),)) for x in b"dog"))
        for tree in (("alt", words), ("both", (("star", ("class", ((A, 122),))), ("not", ("alt", words)))),
                     ("star", ("alt", words))):
            v = ref.build(tree)
            a = Automaton.compile(make(tree), 4096)
            self.assertEqual(a.text(), ref.Automaton(v, 4096).text())
            line = list(b"a cat, a cow and a dog")
            spans, steps = ref.Automaton(v, 4096).spans(line)
            self.assertEqual((a.spans(line, steps), spans), (spans, ref.spans_of(ref.ends(tree, line), len(line))))


def lists_of_spans(n):
    """Every list of non-empty spans in order within a text of n symbols."""
    out = [[]]
    for s in range(n):
        for e in range(s + 1, n + 1):
            out.extend([(s, e)] + rest for rest in lists_of_spans_from(e, n))
    return out


_FROM = {}


def lists_of_spans_from(start, n):
    if (start, n) not in _FROM:
        out = [[]]
        for s in range(start, n):
            for e in range(s + 1, n + 1):
                out.extend([(s, e)] + rest for rest in lists_of_spans_from(e, n))
        _FROM[start, n] = out
    return _FROM[start, n]


class TestForged(unittest.TestCase):
    def test_the_checker_accepts_one_list_of_spans_alone(self):
        """M8 and the note on the checker: of every list of non-empty spans in order, the true one alone holds; and
        the true one holds against the same pattern built with its members handed over in another order."""
        self.assertEqual([len(lists_of_spans(n)) for n in range(5)], [1, 2, 5, 13, 34])
        for key, (p, v) in VALUES.items():
            for t in SHORT:
                table = ref.ends(v, t)
                truth = ref.spans_of(table, len(t))
                accepted = [x for x in lists_of_spans(len(t)) if not check_spans(p, t, x)]
                self.assertEqual(accepted, [truth], (key, t))
                for x in lists_of_spans(len(t))[:8]:
                    self.assertEqual(ref.spans_hold(table, len(t), x), x == truth, (key, t, x))
        for tree in SMALL:
            p, q = make(tree), make(turned(tree))
            for t in SHORT[:40]:
                truth = ref.spans_of(ref.ends(tree, t), len(t))
                self.assertEqual((check_spans(p, t, truth), check_spans(q, t, truth)), ([], []), (tree, t))

    def test_a_list_out_of_place_is_answered_with_one_reason(self):
        """Step 1 of the checker: membership before arithmetic, and a list that fails it has one reason."""
        p = make(("star", ("class", ((A, B),))))
        t = [A, B, A]
        for forged in ([(0, 0)], [(1, 1)], [(2, 1)], [(0, 4)], [(3, 4)], [(0, 2), (1, 3)], [(1, 3), (0, 1)],
                       [(0, 3), (0, 3)], [(0, 2), (2, 2)], [(0, 2**32)], [(2**32, 2**32 + 1)]):
            reasons = check_spans(p, t, forged)
            self.assertEqual(len(reasons), 1, (forged, reasons))
        self.assertEqual(check_spans(p, t, [(0, 3)]), [])

    def test_the_reader_reads_a_pattern_text_alone(self):
        """Every text one bit away from a pattern's text, and every text with one line dropped, doubled or swapped
        with the next: read exactly when the reference reads it, and refused on the lines the reference names."""
        for key in VALUES:
            forged = set()
            raw = key.encode("ascii")
            for i in range(len(raw)):
                for bit in range(7):
                    changed = bytearray(raw)
                    changed[i] ^= 1 << bit
                    forged.add(changed.decode("ascii"))
            rows = key.split("\n")[:-1]
            for i in range(len(rows)):
                forged.add("".join(x + "\n" for x in rows[:i] + rows[i + 1 :]))
                forged.add("".join(x + "\n" for x in rows[: i + 1] + rows[i:]))
                if i + 1 < len(rows):
                    swapped = rows[:i] + [rows[i + 1], rows[i]] + rows[i + 2 :]
                    forged.add("".join(x + "\n" for x in swapped))
            forged.add(key[:-1])
            forged.add(key + "\n")
            for text in sorted(forged):
                got = refusal(lambda: Pattern.read(text).text())
                want = expected(lambda: ref.text(ref.read(text)))
                self.assertEqual(got, want, repr(text))
                if got[0] == "value":
                    self.assertEqual(got[1], text)


if __name__ == "__main__":
    unittest.main()
