"""fastwsp.ground.pattern: regular patterns with intersection and complement, their derivatives, the automaton of
their derivatives under a budget of states, and a second matcher that takes no derivative (PATTERN-DERIVATIVE), held
against the worked numbers of its design, the worked examples of Brzozowski's paper (1964), each cited by page, and
the meaning of every small pattern; the bytes and digests are the ones Rust and JavaScript give."""
import functools
import itertools
import unittest

import fastwsp
from fastwsp import registry
from fastwsp.ground.pattern import Automaton, Pattern, check_spans, simulate

A, B, C = 97, 98, 99
MAX_STATES = 4096
U32 = 2**32 - 1


def sym(s):
    return Pattern.symbols([(s, s)])


def word(text):
    return Pattern.seq([sym(b) for b in text])


def anything():
    return Pattern.nothing().complement()


def rows(machine):
    return [line for line in machine.text().splitlines() if line.startswith("state ")]


def steps(machine, text):
    """The steps spans takes: the least budget it returns under."""
    budget = 0
    while True:
        try:
            machine.spans(text, budget)
            return budget
        except fastwsp.BudgetSpent:
            budget += 1


def texts(alphabet, longest):
    return [t for n in range(longest + 1) for t in itertools.product(alphabet, repeat=n)]


class TheValue(unittest.TestCase):
    def test_example_1_a_star_of_a_seq(self):
        p = word(b"ab").star()
        self.assertEqual(p.text(), "pattern\nclass 97-97\nclass 98-98\nseq 2\nstar\n")
        self.assertEqual((len(p.bytes()), p.nodes, p.nullable, p.kind), (43, 4, True, "star"))
        self.assertEqual(p.bytes(), p.text().encode())
        self.assertEqual(p.digest(), "f6aa237de023bb6f013250fe2ff5123db1ca6ac3e57a6570ac721549225f3bd3")
        d = p.derivative(A)
        self.assertEqual(d.text(), "pattern\nclass 98-98\nclass 97-97\nclass 98-98\nseq 2\nstar\nseq 2\n")
        self.assertEqual(d.digest(), "d2d20647a62403122777e820dcb4ca2f43cb661b0751d679faf58a5a7cfb10c4")
        self.assertFalse(d.nullable)
        self.assertEqual(p.derivative(B).text(), "pattern\nnone\n")
        self.assertEqual(p.parts, (word(b"ab"),))
        self.assertEqual(word(b"ab").parts, (sym(A), sym(B)))
        self.assertEqual(repr(p), "Pattern(kind=star, nodes=4)")

    def test_each_kind_is_the_word_of_its_line(self):
        shown = [Pattern.nothing(), Pattern.empty(), sym(A), word(b"ab"), Pattern.alt([sym(A), sym(B)]),
                 Pattern.both([sym(A), sym(B)]), anything(), sym(A).star()]
        self.assertEqual([p.kind for p in shown], ["none", "empty", "class", "seq", "alt", "both", "not", "star"])
        self.assertEqual(Pattern.both([sym(A), anything()]).kind, "class")
        self.assertEqual(sym(A).parts, ())
        self.assertEqual(anything().parts, (Pattern.nothing(),))
        self.assertEqual(Pattern.nothing().ranges, ())

    def test_example_9_the_normal_form(self):
        a, b, c = sym(A), sym(B), sym(C)
        self.assertEqual(Pattern.alt([b, a, b]), Pattern.alt([a, b]))
        self.assertEqual(hash(Pattern.alt([b, a, b])), hash(Pattern.alt([a, b])))
        self.assertEqual(Pattern.alt([a, b]).text(), "pattern\nclass 97-97\nclass 98-98\nalt 2\n")
        for p in (Pattern.alt([a, Pattern.nothing()]), Pattern.both([a, anything()]), Pattern.seq([a, Pattern.empty()]),
                  a.complement().complement()):
            self.assertEqual(p, a)
        self.assertEqual(a.star().star(), a.star())
        self.assertEqual(Pattern.seq([a, Pattern.nothing()]), Pattern.nothing())
        self.assertEqual(Pattern.both([a, Pattern.nothing()]), Pattern.nothing())
        self.assertEqual(Pattern.alt([a, anything()]), anything())
        self.assertEqual((Pattern.nothing().star(), Pattern.empty().star()), (Pattern.empty(), Pattern.empty()))
        self.assertEqual(Pattern.seq([Pattern.seq([a, b]), c]), Pattern.seq([a, b, c]))
        self.assertEqual(Pattern.alt([Pattern.alt([c, a]), b]), Pattern.alt([a, b, c]))
        self.assertEqual(Pattern.both([Pattern.both([c, a]), b]), Pattern.both([a, b, c]))
        self.assertEqual(Pattern.symbols([(5, 9), (0, 4), (10, 10), (12, 13)]).text(), "pattern\nclass 0-10 12-13\n")
        self.assertEqual(Pattern.symbols([(5, 9), (0, 4), (10, 10), (12, 13)]).ranges, ((0, 10), (12, 13)))
        self.assertEqual(Pattern.symbols([(1, 1), (0, 0), (U32, U32), (U32 - 1, U32)]).ranges, ((0, 1), (U32 - 1, U32)))
        self.assertEqual((Pattern.symbols([]), Pattern.seq([]), Pattern.alt([]), Pattern.both([])),
                         (Pattern.nothing(), Pattern.empty(), Pattern.nothing(), anything()))
        self.assertEqual(word(b"ab").star().complement().digest(),
                         "bc143c2d156f6085b9b92a9f1995f42b18b2721923a68c1e2dea7b2f598140fe")
        self.assertEqual(Pattern.alt([a, b]).nodes, 3)

    def test_example_7_the_three_smallest(self):
        three = [Pattern.nothing(), Pattern.empty(), anything()]
        self.assertEqual([p.text() for p in three], ["pattern\nnone\n", "pattern\nempty\n", "pattern\nnone\nnot\n"])
        self.assertEqual([p.digest() for p in three],
                         ["fd0ca50b1fdaa2a73795404558258165f8961f3cbef2a99f9129a103f263c331",
                          "ea52651d01318dae6a4775cc3f8a9754ee781ea31cef69e41042422ff853cf57",
                          "883d5297e7fc4791bbd4624ca17da3e7b52184789905a93848422f48cbab59e0"])
        machines = [Automaton.compile(p, 2) for p in three]
        self.assertEqual([m.states for m in machines], [1, 2, 1])
        self.assertEqual([m.matches(b"") for m in machines], [False, True, True])
        self.assertEqual([m.matches([7]) for m in machines], [False, False, True])
        self.assertEqual([m.dead_at([]) for m in machines], [0, None, None])
        self.assertEqual([m.dead_at([7]) for m in machines], [0, 1, None])
        self.assertEqual([m.spans([7, 7], 99) for m in machines], [[], [], [(0, 2)]])
        self.assertEqual([steps(m, [7, 7]) for m in machines], [0, 2, 2])
        self.assertEqual([m.longest([7], 0) for m in machines], [None, 0, 1])
        with self.assertRaises(fastwsp.BudgetSpent) as caught:
            Automaton.compile(Pattern.empty(), 1)
        self.assertEqual(caught.exception.budget, 1)
        Automaton.compile(Pattern.nothing(), 1)
        for p in three:
            with self.assertRaises(fastwsp.BudgetSpent):
                Automaton.compile(p, 0)
            self.assertIsInstance(Automaton.compile(p, MAX_STATES), Automaton)
            for budget in (MAX_STATES + 1, U32):
                with self.assertRaises(fastwsp.OutsideDomain):
                    Automaton.compile(p, budget)

    def test_example_8_the_ends_of_the_alphabet(self):
        every = Pattern.symbols([(0, U32)])
        self.assertEqual(every.text(), "pattern\nclass 0-4294967295\n")
        self.assertEqual(Automaton.compile(every, 3).cuts, (0,))
        top = Pattern.symbols([(U32, U32)])
        self.assertEqual(Automaton.compile(top, 3).cuts, (0, U32))
        p = Pattern.seq([top, every])
        machine = Automaton.compile(p, 4)
        self.assertEqual(machine.states, 4)
        self.assertTrue(machine.matches([U32, 0]) and machine.matches([U32, U32]))
        self.assertFalse(machine.matches([U32 - 1, 0]))
        t = [0, U32, U32, U32]
        self.assertEqual((machine.spans(t, 99), steps(machine, t)), ([(1, 3)], 5))
        self.assertEqual(machine.letter(U32), 1)
        self.assertTrue(simulate(p, [U32, 0]))

    def test_the_reader_reads_the_text_back_and_refuses_in_its_order(self):
        for p in (word(b"ab").star(), Pattern.symbols([(0, U32)]), anything(), Pattern.symbols([(0, 0), (2, 2)])):
            self.assertEqual(Pattern.read(p.text()), p)

        def lines(text):
            with self.assertRaises(fastwsp.GrammarError) as caught:
                Pattern.read(text)
            return [line for line, _ in caught.exception.errors]

        self.assertEqual(lines(""), [1, 1])
        self.assertEqual(lines("pattern\nnone"), [2])
        self.assertEqual(lines("pattern\nclass 5-4\n"), [2])
        self.assertEqual(lines("pattern\nclass 0-4294967296\n"), [2])
        self.assertEqual(lines("pattern\nclass 98-98\nclass 97-97\nalt 2\n"), [2])
        self.assertEqual(lines("pattern\nnone\nempty\nseq 2\n"), [3])
        self.assertEqual(lines("pattern\nnope\nnone\nwhat\n"), [2, 4])
        with self.assertRaises(fastwsp.OutsideDomain):
            Pattern.read("pattern\n" + "none\n" * 257)
        with self.assertRaises(fastwsp.OutsideDomain):
            Pattern.read("pattern\nclass" + "".join(f" {2 * i}-{2 * i}" for i in range(513)) + "\n")
        self.assertEqual(Pattern.read("pattern\n" + "class 97-97\n" * 255 + "seq 255\n").nodes, 256)


class TheAutomaton(unittest.TestCase):
    def test_example_1_the_table_and_the_longest_match(self):
        p = word(b"ab").star()
        machine = Automaton.compile(p, 3)
        for t, m in ((b"", True), (b"ab", True), (b"abab", True), (b"aba", False), (b"ba", False)):
            self.assertEqual((machine.matches(t), simulate(p, t)), (m, m), t)
        self.assertEqual(machine.text(), f"pattern-automaton\npattern {p.digest()}\nstates 3\ncuts 0 97 98 99\n"
                         "state 0 accept alive 1 2 1 1\nstate 1 reject dead 1 1 1 1\nstate 2 reject alive 1 1 0 1\n")
        self.assertEqual((len(machine.bytes()), machine.bytes()), (202, machine.text().encode()))
        self.assertEqual(machine.digest(), "a17c5cd73ac4c062b49d0ad4dfc8e417c9aeb6b7d8c25b1db0795d7ee393a4ed")
        self.assertEqual((machine.pattern, machine.states, machine.cuts), (p, 3, (0, 97, 98, 99)))
        self.assertEqual(repr(machine), "Automaton(states=3, letters=4)")
        self.assertEqual(machine, Automaton.compile(p, 99))
        with self.assertRaises(fastwsp.BudgetSpent) as caught:
            Automaton.compile(p, 2)
        self.assertEqual(caught.exception.budget, 2)
        self.assertEqual([machine.longest(b"ab", 0), machine.longest(b"aba", 0), machine.longest(b"ba", 0),
                          machine.longest(b"ab", 2)], [2, 2, 0, 2])
        for start in (3, 2**64 - 1):
            with self.assertRaises(fastwsp.OutsideDomain):
                machine.longest(b"ab", start)

    def test_its_table_is_read_by_state_and_letter(self):
        machine = Automaton.compile(word(b"ab").star(), 3)
        self.assertEqual([machine.next(0, x) for x in range(4)], [1, 2, 1, 1])
        self.assertEqual(machine.next(2, 3), 1)
        self.assertEqual([machine.accepts(s) for s in range(3)], [True, False, False])
        self.assertEqual([machine.alive(s) for s in range(3)], [True, False, True])
        self.assertEqual([machine.letter(s) for s in (0, 96, 97, 98, 99, U32)], [0, 0, 1, 2, 3, 3])
        for call in (lambda: machine.next(3, 0), lambda: machine.next(0, 4), lambda: machine.next(U32, U32),
                     lambda: machine.accepts(3), lambda: machine.alive(U32)):
            with self.assertRaises(fastwsp.OutsideDomain):
                call()

    def test_example_2_and_and_not(self):
        ab = Pattern.symbols([(A, B)])
        p = Pattern.both([ab.star(), Pattern.seq([anything(), sym(B), sym(B), anything()]).complement()])
        self.assertEqual(p.text(), "pattern\nclass 97-98\nstar\nnone\nnot\nclass 98-98\nclass 98-98\nnone\nnot\nseq 4\n"
                                   "not\nboth 2\n")
        self.assertEqual((len(p.bytes()), p.nodes), (84, 11))
        self.assertEqual(p.digest(), "16092b7d125d152446233035896a21da01ef21afcad0dade4d64596c23944b7d")
        machine = Automaton.compile(p, 3)
        self.assertEqual(rows(machine), ["state 0 accept alive 1 0 2 1", "state 1 reject dead 1 1 1 1",
                                         "state 2 accept alive 1 0 1 1"])
        self.assertEqual((machine.cuts, len(machine.bytes())), ((0, 97, 98, 99), 202))
        self.assertEqual(machine.digest(), "9f7057032a314dba4be3d53dca748ae14069a22b5d977f8edbf69100e593bb57")
        for t, m in ((b"", True), (b"abab", True), (b"bab", True), (b"abba", False), (b"bb", False), (b"abc", False)):
            self.assertEqual((machine.matches(t), simulate(p, t)), (m, m), t)
        self.assertEqual([machine.dead_at(t) for t in (b"abab", b"abba", b"abc", b"bb")], [None, 3, 3, 2])
        counts = [sum(machine.matches(bytes(t)) for t in itertools.product(b"ab", repeat=n)) for n in range(11)]
        self.assertEqual(counts, [1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144])

    def test_example_3_leftmost_longest(self):
        p = Pattern.alt([sym(A), word(b"ab"), word(b"abc")])
        self.assertEqual(p.text(), "pattern\nclass 97-97\nclass 97-97\nclass 98-98\nclass 99-99\nseq 3\nclass 97-97\n"
                                   "class 98-98\nseq 2\nalt 3\n")
        self.assertEqual((len(p.bytes()), p.nodes), (98, 9))
        self.assertEqual(p.digest(), "b4587167fa478730798a7f13832ce64fd73a256a9ea167e06d111aac569f83d3")
        machine = Automaton.compile(p, 5)
        self.assertEqual((machine.states, len(machine.cuts), len(machine.bytes())), (5, 5, 274))
        self.assertEqual(machine.digest(), "877e09accbe2b852129e18d99d02fb661a8eaa00029e20c05f05257db771d35d")
        for t, want, taken in ((b"xabcabx", [(1, 4), (4, 6)], 9), (b"abcabc", [(0, 3), (3, 6)], 7),
                               (b"aaa", [(0, 1), (1, 2), (2, 3)], 5), (b"", [], 0), (b"x", [], 1), (b"ab", [(0, 2)], 2)):
            self.assertEqual((machine.spans(t, U32), steps(machine, t)), (want, taken), t)
            self.assertEqual(check_spans(p, t, want), [])

    def test_example_4_the_budget_of_steps(self):
        machine = Automaton.compile(Pattern.seq([sym(A).star(), sym(B)]), 3)
        self.assertEqual((machine.spans(b"aaab", 4), steps(machine, b"aaab")), ([(0, 4)], 4))
        self.assertEqual(machine.spans(b"aaaa", 10), [])
        with self.assertRaises(fastwsp.BudgetSpent) as caught:
            machine.spans(b"aaaa", 9)
        self.assertEqual(caught.exception.budget, 9)
        for n, taken in ((0, 0), (1, 1), (2, 3), (3, 6), (8, 36), (100, 5050)):
            self.assertEqual(steps(machine, b"a" * n), taken, n)

    def test_example_5_never_1_after_0(self):
        p = Pattern.seq([anything(), sym(0), anything(), sym(1), anything()]).complement()
        self.assertEqual(p.text(), "pattern\nnone\nnot\nclass 0-0\nnone\nnot\nclass 1-1\nnone\nnot\nseq 5\nnot\n")
        self.assertEqual((len(p.bytes()), p.nodes), (65, 10))
        self.assertEqual(p.digest(), "ffab9f2d944a2d357419f7d9f929cd567212bf1e92b30d0065ecbb0d45c93cfe")
        machine = Automaton.compile(p, 3)
        self.assertEqual(machine.cuts, (0, 1, 2))
        self.assertEqual(rows(machine), ["state 0 accept alive 1 0 0", "state 1 accept alive 1 2 1",
                                         "state 2 reject dead 2 2 2"])
        self.assertEqual(len(machine.bytes()), 191)
        self.assertEqual(machine.digest(), "d8e371b40796cdba989f1dbfe99e28f00c1c60d5c6f10a7b16c88768c46548f8")
        for t, m, dead in (([2, 0, 2, 1, 2], False, 4), ([1, 1, 2, 0, 0], True, None), ([0, 1], False, 2),
                           ([1, 0], True, None), ([], True, None)):
            self.assertEqual((machine.matches(t), simulate(p, t), machine.dead_at(t)), (m, m, dead), t)
            self.assertEqual(machine.matches(bytes(t)), m)
            self.assertEqual(machine.matches(bytearray(t)), m)

    def test_example_6_growth_meets_the_budget(self):
        ab = Pattern.symbols([(A, B)])

        def growth(k):
            return Pattern.seq([ab.star(), sym(A)] + [ab] * k)

        self.assertEqual([Automaton.compile(growth(k), MAX_STATES).states for k in range(11)],
                         [3, 5, 9, 17, 33, 65, 129, 257, 513, 1025, 2049])
        self.assertEqual((growth(3).nodes, Automaton.compile(growth(3), 17).states), (7, 17))
        with self.assertRaises(fastwsp.BudgetSpent):
            Automaton.compile(growth(3), 16)
        self.assertEqual(growth(11).nodes, 15)
        with self.assertRaises(fastwsp.BudgetSpent) as caught:
            Automaton.compile(growth(11), MAX_STATES)
        self.assertEqual(caught.exception.budget, MAX_STATES)

    def test_example_14_three_words_derived_by_their_first_letter(self):
        p = Pattern.alt([word(b"cat"), word(b"cow"), word(b"dog")])
        self.assertEqual(p.text(), "pattern\nclass 100-100\nclass 111-111\nclass 103-103\nseq 3\nclass 99-99\n"
                                   "class 111-111\nclass 119-119\nseq 3\nclass 99-99\nclass 97-97\nclass 116-116\nseq 3\n"
                                   "alt 3\n")
        self.assertEqual((len(p.bytes()), p.nodes), (152, 13))
        self.assertEqual(p.digest(), "42237a60774f972d9766c7596be94498a3745e0726ead17dfd04514257942ebf")
        d = p.derivative(99)
        self.assertEqual(d, Pattern.alt([word(b"at"), word(b"ow")]))
        self.assertEqual(d.digest(), "e824429b8769256d0b9a20f10d4f05847d8a54e807eb6f9434f0cb4ca70b3245")
        self.assertEqual((p.derivative(100), p.derivative(120)), (word(b"og"), Pattern.nothing()))
        machine = Automaton.compile(p, 8)
        self.assertEqual((machine.states, len(machine.cuts)), (8, 14))
        self.assertEqual([machine.matches(t) for t in (b"cat", b"cow", b"dog", b"at", b"ca", b"cog")],
                         [True, True, True, False, False, False])
        self.assertEqual([Automaton.compile(d, 9).matches(t) for t in (b"at", b"ow", b"og", b"cat")],
                         [True, True, False, False])
        text = b"a cat, a cow and a dog"
        self.assertEqual((machine.spans(text, 1000), steps(machine, text)), ([(2, 5), (9, 12), (19, 22)], 25))

    def test_example_15_the_cap_is_on_the_result(self):
        w = Pattern.seq([sym(A)] * 127)
        p = Pattern.seq([w.star(), sym(B).complement()])
        self.assertEqual((p.nodes, len(p.bytes())), (132, 1567))
        self.assertEqual(p.digest(), "f69754dfabb2f1ed91f5e832c8cd8f6717eb700fe0fdbb3d9a32e824edffce00")
        self.assertEqual((p.derivative(A), p.derivative(0), p.derivative(C)), (anything(),) * 3)
        self.assertEqual(p.derivative(B).text(), "pattern\nempty\nnot\n")
        machine = Automaton.compile(p, 3)
        self.assertEqual(rows(machine), ["state 0 accept alive 1 1 2 1", "state 1 accept alive 1 1 1 1",
                                         "state 2 reject alive 1 1 1 1"])
        self.assertEqual((machine.cuts, len(machine.bytes())), ((0, 97, 98, 99), 203))
        self.assertEqual(machine.digest(), "3af7e8c47e1f85850a26c4fb98f3c03053a7721b17f1fd28eea569f2a1773474")
        with self.assertRaises(fastwsp.BudgetSpent):
            Automaton.compile(p, 2)
        self.assertEqual([machine.matches(t) for t in (b"", b"a", b"b")], [True, True, False])

    def test_example_16_the_ranges_are_shared(self):
        c = Pattern.symbols([(2 * i, 2 * i) for i in range(512)])
        p = Pattern.seq([c.star()] + [c] * 15)
        self.assertEqual(p.nodes, 18)
        self.assertEqual(p.digest(), "1914fb651b480f36b76d3de03a6c2482b7b3462afe5f9d296b55abeb0e1f6d00")
        machine = Automaton.compile(p, 17)
        self.assertEqual((machine.states, len(machine.cuts), len(machine.bytes())), (17, 1024, 43_391))
        self.assertEqual(machine.digest(), "72743a72649d99732e4714735bd877cb1e037b107a1d93d15d0eb2292b67e19f")


class TheCaps(unittest.TestCase):
    def test_example_10_the_caps_on_ranges_and_letters(self):
        c = Pattern.symbols([(2 * i, 2 * i) for i in range(512)])
        machine = Automaton.compile(c, 3)
        self.assertEqual((len(machine.cuts), machine.states), (1024, 3))
        with self.assertRaises(fastwsp.OutsideDomain):
            Pattern.symbols([(2 * i, 2 * i) for i in range(513)])
        more = Pattern.alt([c, sym(1023)])
        self.assertEqual(more.nodes, 3)
        with self.assertRaises(fastwsp.OutsideDomain):
            Automaton.compile(more, 3)
        with self.assertRaises(fastwsp.OutsideDomain):
            Pattern.symbols([(5, 4)])

    def test_example_11_the_cap_met_by_a_derivative(self):
        def twice(m):
            w = Pattern.seq([sym(A)] * m)
            return Pattern.seq([w.star(), w.star()])

        self.assertEqual((twice(40).nodes, twice(40).derivative(A).nodes, Automaton.compile(twice(40), 100).states),
                         (85, 207, 42))
        self.assertEqual(twice(50).nodes, 105)
        for call in (lambda: twice(50).derivative(A), lambda: Automaton.compile(twice(50), MAX_STATES)):
            with self.assertRaises(fastwsp.OutsideDomain):
                call()

    def test_example_12_the_cap_on_nodes_and_the_deepest_pattern(self):
        self.assertEqual(Pattern.seq([sym(A)] * 255).nodes, 256)
        with self.assertRaises(fastwsp.OutsideDomain):
            Pattern.seq([sym(A)] * 256)
        deep = sym(A)
        for i in range(255):
            deep = deep.star() if i % 2 == 0 else deep.complement()
        self.assertEqual((deep.nodes, deep.kind), (256, "star"))
        self.assertEqual(deep.star(), deep)
        for call in (deep.complement, lambda: Automaton.compile(deep, MAX_STATES)):
            with self.assertRaises(fastwsp.OutsideDomain):
                call()
        self.assertEqual(Pattern.read(deep.text()), deep)
        self.assertEqual([simulate(deep, t) for t in (b"", b"aaa", b"ab")], [True, False, True])
        self.assertEqual((check_spans(deep, b"aaa", []), check_spans(deep, b"ab", [(0, 2)])), ([], []))
        self.assertEqual(len(deep.digest()), 64)

    def test_example_13_the_second_matchers_cap(self):
        a = sym(A)
        self.assertTrue(simulate(a, b"a") and not simulate(a, b"a" * 2047))
        for call in (lambda: simulate(a, b"a" * 2048), lambda: check_spans(a, b"a" * 2048, [])):
            with self.assertRaises(fastwsp.OutsideDomain):
                call()
        four = word(b"ab").star()
        self.assertEqual(four.nodes, 4)
        self.assertFalse(simulate(four, b"a" * 1023))
        with self.assertRaises(fastwsp.OutsideDomain):
            simulate(four, b"a" * 1024)


class TheChecker(unittest.TestCase):
    def test_it_tests_membership_first(self):
        a = sym(A)
        for bad in ([(0, 0)], [(1, 0)], [(0, 3)], [(0, 1), (0, 1)], [(2**64 - 1, 2**64 - 1)]):
            self.assertEqual(len(check_spans(a, b"aa", bad)), 1, bad)
        self.assertEqual(check_spans(a, b"aa", [(0, 1), (1, 2)]), [])
        self.assertEqual((len(check_spans(a, b"aa", [(0, 1)])), len(check_spans(a, b"aa", []))), (1, 2))
        self.assertTrue(all(isinstance(r, str) for r in check_spans(a, b"aa", [])))

    def test_every_list_of_spans_but_one_is_refused(self):
        p = Pattern.alt([sym(A), word(b"ab"), word(b"abc")])
        machine = Automaton.compile(p, 9)
        for w in texts((A, B, C), 3):
            pieces = [(s, e) for s in range(len(w)) for e in range(s + 1, len(w) + 1)]
            lists = [[]]
            for piece in pieces:
                lists += [l + [piece] for l in lists if not l or l[-1][1] <= piece[0]]
            accepted = [l for l in lists if not check_spans(p, w, l)]
            self.assertEqual(accepted, [machine.spans(w, U32)], w)

    def test_the_order_of_parts_given_does_not_change_the_value(self):
        parts = [sym(C), word(b"ab"), sym(A).star(), sym(B).complement(), Pattern.symbols([(A, C)])]
        self.assertEqual(Pattern.alt(parts), Pattern.alt(parts[::-1]))
        self.assertEqual(Pattern.both(parts).digest(), Pattern.both(parts[::-1]).digest())
        spans = Automaton.compile(Pattern.alt(parts), 99).spans(b"abcab", 99)
        self.assertEqual(check_spans(Pattern.alt(parts[::-1]), b"abcab", spans), [])


class ThePaper(unittest.TestCase):
    """Brzozowski, "Derivatives of Regular Expressions" (1964), its own worked examples, each by its page. Its
    alphabet is {0, 1}; here every symbol of 32 bits lies in a letter, so a third letter, every symbol from 2, stands
    beside the paper's two, and its universal set I is the complement of none."""

    def test_p486_the_two_states_of_0_or_1_star_then_1(self):
        r = Pattern.seq([Pattern.alt([sym(0), sym(1)]).star(), sym(1)])
        machine = Automaton.compile(r, 9)
        self.assertEqual(machine.cuts, (0, 1, 2))
        self.assertEqual((r.derivative(0), r.derivative(1)), (r, Pattern.alt([r, Pattern.empty()])))
        self.assertEqual(rows(machine), ["state 0 reject alive 0 1 2", "state 1 accept alive 0 1 2",
                                         "state 2 reject dead 2 2 2"])

    def test_p488_the_derivative_of_0_or_1_star_then_01_by_1_is_itself(self):
        r = Pattern.seq([Pattern.alt([sym(0), sym(1)]).star(), sym(0), sym(1)])
        self.assertEqual(r.derivative(1), r)

    def test_pp488_489_two_zeros_but_not_ending_in_01_has_six_states(self):
        i = anything()
        p, q = Pattern.seq([i, sym(0), sym(0), i]), Pattern.seq([i, sym(0), sym(1)])
        r = Pattern.both([p, q.complement()])
        machine = Automaton.compile(r, 9)
        self.assertEqual(rows(machine), ["state 0 reject alive 1 0 0", "state 1 reject alive 2 3 0",
                                         "state 2 accept alive 2 4 5", "state 3 reject alive 1 0 0",
                                         "state 4 reject alive 2 5 5", "state 5 accept alive 2 5 5"])

        def d(s):
            return functools.reduce(lambda x, a: x.derivative(a), s, r)

        self.assertEqual(d([0]), Pattern.both([Pattern.alt([p, Pattern.seq([sym(0), i])]),
                                               Pattern.alt([q, sym(1)]).complement()]))
        self.assertEqual(d([0, 0]), Pattern.alt([q, sym(1)]).complement())
        self.assertEqual(d([0, 1]), Pattern.both([p, Pattern.alt([q, Pattern.empty()]).complement()]))
        self.assertEqual(d([0, 0, 1]), Pattern.alt([q, Pattern.empty()]).complement())
        self.assertEqual(d([0, 0, 1, 1]), q.complement())
        # q_λ and q_01 are indistinguishable (p. 489); the normal form keeps them apart.
        self.assertEqual(rows(machine)[0][8:], rows(machine)[3][8:])

    def test_p482_three_ones_but_not_ending_in_01_nor_ones_only(self):
        i, one = anything(), sym(1)
        r = Pattern.both([Pattern.seq([i, one, one, one, i]),
                          Pattern.alt([Pattern.seq([i, sym(0), one]), Pattern.seq([one, one.star()])]).complement()])
        machine = Automaton.compile(r, 99)
        for t in texts((0, 1), 10):
            said = "111" in "".join(map(str, t)) and t[-2:] != (0, 1) and not all(s == 1 for s in t)
            self.assertEqual(machine.matches(list(t)), said, t)

    def test_p493_phi_lambda_and_a_symbol_have_1_2_and_3_derivatives(self):
        three = (Pattern.nothing(), Pattern.empty(), sym(0))
        self.assertEqual([Automaton.compile(p, 9).states for p in three], [1, 2, 3])


# The laws on every small pattern: every tree of at most 3 nodes over five leaves and five operators, as written,
# against every text of length 0 to 3 over 97, 98 and 99 (the Rust tests take the trees of 4 nodes).
LEAVES = ("none", "empty", "a", "b", "ab")


def trees(size):
    if size == 1:
        return [("leaf", k) for k in LEAVES]
    out = [(op, t) for t in trees(size - 1) for op in ("not", "star")]
    for left in range(1, size - 1):
        out += [(op, l, r) for l in trees(left) for r in trees(size - 1 - left) for op in ("seq", "alt", "both")]
    return out


def build(t):
    if t[0] == "leaf":
        return {"none": Pattern.nothing(), "empty": Pattern.empty(), "a": sym(A), "b": sym(B),
                "ab": Pattern.symbols([(A, B)])}[t[1]]
    if t[0] in ("not", "star"):
        inner = build(t[1])
        return inner.complement() if t[0] == "not" else inner.star()
    return getattr(Pattern, t[0])([build(t[1]), build(t[2])])


@functools.lru_cache(maxsize=None)
def means(t, w):
    """The meaning, on the tree as written."""
    if t[0] == "leaf":
        return {"none": False, "empty": w == (), "a": w == (A,), "b": w == (B,), "ab": len(w) == 1 and w[0] in (A, B)}[t[1]]
    if t[0] == "not":
        return not means(t[1], w)
    if t[0] == "star":
        return w == () or any(means(t[1], w[:m]) and means(t, w[m:]) for m in range(1, len(w) + 1))
    if t[0] == "seq":
        return any(means(t[1], w[:m]) and means(t[2], w[m:]) for m in range(len(w) + 1))
    if t[0] == "alt":
        return means(t[1], w) or means(t[2], w)
    return means(t[1], w) and means(t[2], w)


class TheLaws(unittest.TestCase):
    def test_the_laws_hold_on_every_small_pattern(self):
        every = [t for size in (1, 2, 3) for t in trees(size)]
        self.assertEqual(len(every), 110)
        words, continuations = texts((A, B, C), 3), texts((A, B, C), 4)
        for t in every:
            p = build(t)
            self.assertEqual(Pattern.read(p.text()), p)
            machine = Automaton.compile(p, 9)
            for w in words:
                meant = means(t, w)
                self.assertEqual((simulate(p, w), machine.matches(w)), (meant, meant), (t, w))
                self.assertEqual(functools.reduce(lambda x, a: x.derivative(a), w, p).nullable, meant)
                for s in range(len(w) + 1):
                    want = next((e for e in range(len(w), s - 1, -1) if means(t, w[s:e])), None)
                    self.assertEqual(machine.longest(w, s), want, (t, w, s))
                dead = next((k for k in range(len(w) + 1) if not any(means(t, w[:k] + u) for u in continuations)), None)
                self.assertEqual(machine.dead_at(w), dead, (t, w))
                want, q = [], 0
                while q < len(w):
                    e = next((e for e in range(len(w), q, -1) if means(t, w[q:e])), None)
                    if e is None:
                        q += 1
                    else:
                        want.append((q, e))
                        q = e
                self.assertEqual(machine.spans(w, U32), want, (t, w))
                self.assertEqual(check_spans(p, w, want), [])


class TheBinding(unittest.TestCase):
    def test_a_text_is_bytes_a_bytearray_or_a_sequence_of_whole_numbers(self):
        machine = Automaton.compile(word(b"ab").star(), 3)
        for t in (b"abab", bytearray(b"abab"), [A, B, A, B], (A, B, A, B), memoryview(b"abab").tolist()):
            self.assertTrue(machine.matches(t), t)
            self.assertEqual(machine.spans(t, 99), [(0, 4)])
        for bad in ("abab", 7, None, [A, "b"]):
            with self.assertRaises((fastwsp.OutsideDomain, TypeError)):
                machine.matches(bad)
        with self.assertRaises(fastwsp.OutsideDomain):
            machine.matches("abab")
        with self.assertRaises(fastwsp.OutsideDomain):
            simulate(sym(A), "a")

    def test_each_whole_number_that_crosses_is_taken_or_refused_by_name(self):
        p = word(b"ab").star()
        machine = Automaton.compile(p, 3)
        low, high = -(2**127), 2**127 - 1
        # 32 bits: a symbol, a state, a letter, a budget.
        # A list, not a dict: True and 1.0 are one key.
        small = [(1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (-1, fastwsp.OutsideDomain),
                 (2**32, fastwsp.Overflow), (2**64 - 1, fastwsp.Overflow), (high, fastwsp.Overflow),
                 (low, fastwsp.OutsideDomain)]
        for value, refusal in small:
            for call in (lambda: Pattern.symbols([(value, 5)]), lambda: Pattern.symbols([(0, value)]),
                         lambda: p.derivative(value), lambda: machine.letter(value), lambda: machine.next(value, 0),
                         lambda: machine.next(0, value), lambda: machine.accepts(value), lambda: machine.alive(value),
                         lambda: Automaton.compile(p, value), lambda: machine.spans(b"ab", value),
                         lambda: machine.matches([value]), lambda: simulate(p, [value])):
                with self.assertRaises(refusal, msg=repr(value)):
                    call()
        # The width of an index: a start and a span's ends, where 2^64 - 1 fits and is past the text.
        wide = [(1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (-1, fastwsp.OutsideDomain),
                (high, fastwsp.Overflow), (low, fastwsp.OutsideDomain)]
        for value, refusal in wide:
            for call in (lambda: machine.longest(b"ab", value), lambda: check_spans(p, b"ab", [(value, 2)]),
                         lambda: check_spans(p, b"ab", [(0, value)])):
                with self.assertRaises(refusal, msg=repr(value)):
                    call()
        for value in (2**32, 2**64 - 1):
            with self.assertRaises(fastwsp.OutsideDomain):
                machine.longest(b"ab", value)
            self.assertEqual(len(check_spans(p, b"ab", [(0, value)])), 1)
        self.assertEqual((machine.letter(U32), Automaton.compile(p, MAX_STATES).states, machine.spans(b"ab", U32)),
                         (3, 3, [(0, 2)]))

    def test_the_parts_are_patterns_and_nothing_else(self):
        for bad in ([sym(A), "a"], [sym(A), 97], "ab", None):
            with self.assertRaises(TypeError):
                Pattern.seq(bad)
        # A range and a span are tuples of two, read as every pair the package takes is read.
        shapes = [([(1, 2, 3)], ValueError), ([(1,)], ValueError), ([5], TypeError), ("ab", TypeError),
                  ([[1, 2]], TypeError), ([("a", 2)], fastwsp.OutsideDomain), ([(1, None)], fastwsp.OutsideDomain)]
        p = sym(A)
        for bad, refusal in shapes:
            for call in (lambda: Pattern.symbols(bad), lambda: check_spans(p, b"ab", bad)):
                with self.assertRaises(refusal, msg=repr(bad)) as caught:
                    call()
                self.assertIs(type(caught.exception), refusal, repr(bad))


class TheCredit(unittest.TestCase):
    def test_the_capability_is_credited_to_the_paper_read_by_page(self):
        c = next(c for c in registry.capabilities() if c.code == "PATTERN-DERIVATIVE")
        self.assertEqual((c.credit, c.relation, c.module, c.stratum),
                         ("Brzozowski 1964; Owens, Reppy & Turon 2009", "extended", "pattern", "ground"))
        for page in ("p. 483", "pp. 482–483", "p. 484", "p. 486", "p. 488", "p. 489"):
            self.assertIn(page, f"{c.method} {c.departure}")
        self.assertIn("their paper not read here", c.departure)
        self.assertEqual(c.entry, ("pattern::Pattern", "pattern::Kind", "pattern::Automaton",
                                   "pattern::Automaton::compile", "pattern::simulate", "pattern::check_spans",
                                   "pattern::MAX_NODES", "pattern::MAX_RANGES", "pattern::MAX_LETTERS",
                                   "pattern::MAX_STATES", "pattern::MAX_CELLS"))


if __name__ == "__main__":
    unittest.main()
