"""fastwsp.measure.rank, the best match: a match that can say nothing, or these tie, with the sum each term carried,
checked against the collection's counts alone, and every refusal by its name."""
import itertools
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.ground.pick import Decision, Rule, decide
from fastwsp.measure.rank import Collection, Match, best_match, match_slack, match_terms, verify_match

TOP, LOW = 2**127 - 1, -2**127
K1, B = F(6, 5), F(3, 4)
D3 = [[0, 1, 1], [1, 2], [2, 2, 3]]
D5 = [[0, 1], [0, 1], [2], [3], [4]]
D8 = [[0, 0, 5], [0, 5, 5, 5, 5, 5], [1], [2], [3], [4], [6], [7]]
ABOVE = Rule(0, above=0)
# What is not a count, with the refusal the reader of a whole number gives it.
NOT_COUNTS = ((1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (-1, fastwsp.OutsideDomain),
              (2**64, fastwsp.Overflow), (TOP, fastwsp.Overflow), (LOW, fastwsp.OutsideDomain))


def collection(documents):
    c = Collection()
    for d in documents:
        c.add(d)
    return c


def matched(documents, query, places, rule, k1=K1, b=B, among=None):
    c = collection(documents)
    among = documents if among is None else among
    m = best_match(c, query, among, k1, b, places, rule)
    assert verify_match(c, query, among, k1, b, places, rule, m) == [], m.text()
    assert m.bytes() == m.text().encode() and Match(m.slack, m.decision, m.carried) == m
    return m


class WorkedExamples(unittest.TestCase):
    def held(self, m, size, digest):
        self.assertEqual((len(m.bytes()), m.digest()), (size, digest))

    def test_one_document_leads_and_the_text_is_the_one_form(self):
        m = matched(D3, [0], 16, ABOVE)
        self.assertEqual(m.text(), "rank-match\nslack 3\npick-decision\nabove 0\nat-least none\nmargin 3\noptions 3\n"
                                   "best 20885\nverdict chosen\ntied 0\ngap 20885\ncarried 0 0:20885\n")
        self.held(m, 135, "99fc4ed9430db01a867287be76a560c5d1180f66cef2bccff30f0cae09a7b726")
        self.assertEqual((m.slack, m.scores, m.carried), (3, (20885,), (((0, 20885),),)))
        d = m.decision
        self.assertIsInstance(d, Decision)
        self.assertEqual((d.verdict, d.choice, d.gap, d.best, d.tied, d.options), ("chosen", 0, 20885, 20885, (0,), 3))
        self.assertEqual((d.rule.margin, d.rule.above, d.rule.at_least), (3, 0, None))
        self.assertEqual(repr(m), 'Match(digest="99fc4ed9430db01a867287be76a560c5d1180f66cef2bccff30f0cae09a7b726")')
        self.assertIsInstance(m.bytes(), bytes)

    def test_a_term_in_half_the_collection_or_more_adds_nothing(self):
        c = collection(D3)
        self.assertEqual([c.bm25([1], d, K1, B, 16) for d in D3], [-29162, -24455, 0])
        m = matched(D3, [1], 16, ABOVE)
        self.assertEqual((m.slack, m.decision.verdict, m.decision.tied, m.decision.gap, m.scores, m.carried),
                         (0, "nothing", (), None, (), ()))
        self.held(m, 116, "e21f1da562dcdfc3c923812ff3d4eb21107d615284a68d12bb0689851a9f3d62")
        m = matched(D3, [1], 16, Rule())
        self.assertEqual((m.decision.best, m.decision.verdict, m.decision.tied, m.decision.gap), (0, "tied", (0, 1, 2), None))
        self.assertEqual((m.carried, m.scores), (((), (), ()), (0, 0, 0)))
        self.assertTrue(m.text().endswith("carried 0 none\ncarried 1 none\ncarried 2 none\n"))
        self.held(m, 162, "f9f434a2c18ea4518cbf1f5ac0d7432a40c54c85366512dd613e3758b562995d")

    def test_equal_documents_tie_and_a_lead_inside_the_slack_is_not_read(self):
        m = matched(D5, [0], 16, ABOVE)
        self.assertEqual((m.decision.verdict, m.decision.tied, m.decision.gap, m.decision.choice), ("tied", (0, 1), 12302, None))
        self.assertEqual((m.carried, m.scores), ((((0, 12302),), ((0, 12302),)), (12302, 12302)))
        self.held(m, 153, "159542872212874675e70bba782e28d54a3e71e9986b9f42b0fb18ab6a927579")
        m = matched(D8, [0], 1, ABOVE)
        self.assertEqual((m.slack, m.decision.verdict, m.decision.tied, m.decision.gap), (3, "tied", tuple(range(8)), None))
        self.assertEqual(m.carried, (((0, 1),),) + ((),) * 7)
        self.held(m, 243, "51484561c50f7dc7587f401a7eeeebe79937b022957bb037f7930f5abe41f5c0")
        m = matched(D8, [0], 16, ABOVE)
        self.assertEqual((m.decision.verdict, m.decision.choice, m.decision.gap, m.scores), ("chosen", 0, 26699, (48311,)))
        self.held(m, 135, "9ec617481ed62a8b0532508197b92e7757572735b48dda5e11feaf5750a0ccb2")

    def test_no_documents_and_an_empty_query_are_answers(self):
        m = matched(D3, [0], 16, ABOVE, among=[])
        self.assertEqual((m.slack, m.decision.options, m.decision.best, m.decision.verdict), (3, 0, None, "nothing"))
        self.held(m, 119, "85770a2d20463a658df5910f829a876a319addc453023eb3e034a77e7fcb8cb3")
        m = matched(D3, [], 16, ABOVE)
        self.assertEqual((m.slack, m.decision.verdict), (0, "nothing"))
        self.held(m, 116, "e21f1da562dcdfc3c923812ff3d4eb21107d615284a68d12bb0689851a9f3d62")

    def test_two_documents_tie_each_carried_by_another_term(self):
        c = collection(D3)
        self.assertEqual([c.bm25([3, 1, 0], d, K1, B, 16) for d in D3], [-8277, -24455, 20885])
        m = matched(D3, [3, 1, 0], 16, Rule(0, at_least=1))
        self.assertEqual((m.slack, m.decision.verdict, m.decision.tied, m.decision.gap), (6, "tied", (0, 2), 20885))
        self.assertEqual((m.carried, m.scores), ((((0, 20885),), ((3, 20885),)), (20885, 20885)))
        self.held(m, 153, "ac53280fe928f2da7470a65129c335dd5b9c539d3cd3e8975725d37f4d2d3887")

    def test_the_most_and_the_fewest_binary_places(self):
        m = matched(D3, [0, 0, 3], 48, Rule(F(1, 2), above=0), k1=0, b=0)
        self.assertEqual((m.slack, m.decision.rule.margin, m.decision.verdict, m.decision.choice, m.decision.gap),
                         (9, F(19, 2), "chosen", 0, 207437373454487))
        self.assertEqual(m.carried, (((0, 414874746908974),),))
        self.held(m, 168, "33fdbb274e1631eb63864d1ca89338bd58c8a31d2cc2e5159f75bff02c2fd97c")
        m = matched(D3, [0, 0, 3], 0, ABOVE)
        self.assertEqual((m.slack, m.decision.rule.margin, m.decision.verdict, m.decision.best), (9, 9, "nothing", 0))
        self.held(m, 116, "e9b19505f73f4ca3f54aacc89315797ea9f5c03adc9f0f75e5af81f1be904ef8")

    def test_a_live_term_whose_part_is_nothing_is_left_out(self):
        c = collection(D3)
        self.assertEqual(match_terms(c, [0], [0, 1, 1], 2**100, B, 48), [])
        self.assertEqual(match_slack(c, [0]), 3)
        self.assertEqual(match_terms(c, [0], [0, 1, 1], K1, B, 16), [(0, 20885)])
        self.assertEqual(match_terms(c, [0], [1, 2], K1, B, 16), [])


class Laws(unittest.TestCase):
    QUERIES = ([], [0], [1], [0, 0, 3], [3, 1, 0], [5, 0, 5], [7, 7], [2, 0])
    SETTINGS = ((0, 0, 0), (K1, B, 0), (K1, B, 16), (2, 1, 48), (K1, 0, 16), (0, 1, 16))

    def test_a_score_is_the_sum_of_each_term_floored_at_nothing_and_never_below_bm25(self):
        for documents in (D3, D5, D8):
            c = collection(documents)
            for query, (k1, b, places), d in itertools.product(self.QUERIES, self.SETTINGS, documents):
                terms = match_terms(c, query, d, k1, b, places)
                parts = [(t, query.count(t) * max(c.bm25([t], d, k1, b, places), 0)) for t in sorted(set(query)) if t in d]
                self.assertEqual(terms, [(t, s) for t, s in parts if s > 0], (documents, query, d))
                score = sum(s for _, s in terms)
                self.assertGreaterEqual(score, max(c.bm25(query, d, k1, b, places), 0))
                if len(query) == 1:
                    self.assertEqual(score, max(c.bm25(query, d, k1, b, places), 0))
                self.assertTrue(all(type(t) is int and type(s) is int for t, s in terms))

    def test_the_slack_is_three_a_place_whose_term_can_add(self):
        for documents in (D3, D5, D8):
            c = collection(documents)
            for query in self.QUERIES:
                live = sum(1 for t in query if 2 * c.containing(t) < c.documents)
                self.assertEqual(match_slack(c, query), 3 * live, (documents, query))
        self.assertEqual((match_slack(Collection(), [0, 1]), match_slack(collection(D3), [])), (0, 0))

    def test_the_decision_is_the_one_over_the_scores_under_the_widened_rule(self):
        rules = (ABOVE, Rule(), Rule(F(1, 2)), Rule(0, at_least=1), Rule(5, above=20000))
        for documents in (D3, D5, D8):
            c = collection(documents)
            for query, (k1, b, places), rule in itertools.product(self.QUERIES, self.SETTINGS, rules):
                m = matched(documents, query, places, rule, k1, b)
                carried = [match_terms(c, query, d, k1, b, places) for d in documents]
                scores = [sum(s for _, s in terms) for terms in carried]
                widened = Rule(rule.margin + m.slack, above=rule.above, at_least=rule.at_least)
                self.assertEqual(m.slack, match_slack(c, query))
                self.assertEqual(m.decision, decide(scores, widened))
                tied = m.decision.tied
                self.assertEqual(m.carried, tuple(tuple(carried[i]) for i in tied))
                self.assertEqual(m.scores, tuple(scores[i] for i in tied))
                for i, score in enumerate(scores):
                    if tied:
                        self.assertEqual(i in tied, m.decision.best - score <= rule.margin + m.slack)

    def test_the_order_of_the_documents_and_of_the_query_changes_nothing_else(self):
        rule = Rule(0, at_least=1)
        whole = matched(D3, [3, 1, 0], 16, rule)
        for order in itertools.permutations(range(3)):
            m = matched(D3, [3, 1, 0], 16, rule, among=[D3[i] for i in order])
            self.assertEqual(m.decision.tied, tuple(at for at, i in enumerate(order) if i in (0, 2)))
            self.assertEqual(m.carried, tuple(((0, 20885),) if order[at] == 0 else ((3, 20885),) for at in m.decision.tied))
            self.assertEqual((m.slack, m.decision.best, m.decision.gap, m.decision.rule), (6, 20885, 20885, whole.decision.rule))
        for query in itertools.permutations([3, 1, 0]):
            self.assertEqual(matched(D3, list(query), 16, rule).digest(), whole.digest())
        self.assertEqual(match_terms(collection(D3), [1, 2], [1, 2, 9, 9, 9], K1, B, 16), [])

    def test_a_match_that_differs_is_named_by_the_checker(self):
        c, query, rule = collection(D3), [3, 1, 0], Rule(0, at_least=1)
        m = best_match(c, query, D3, K1, B, 16, rule)
        d = m.decision

        def reasons(found, documents=D3, under=rule):
            return verify_match(c, query, documents, K1, B, 16, under, found)

        self.assertEqual(reasons(Match(m.slack, d, m.carried)), [])
        forged = (Match(m.slack + 3, d, m.carried), Match(0, d, m.carried),
                  Match(m.slack, d, [[(0, 20884)], [(3, 20885)]]), Match(m.slack, d, [[(1, 20885)], [(3, 20885)]]),
                  Match(m.slack, d, [[(0, 20885)], []]),
                  Match(m.slack, Decision(Rule(7, at_least=1), 3, 20885, [0, 2], 20885), m.carried),
                  Match(m.slack, Decision(Rule(6, above=1), 3, 20885, [0, 2], 20885), m.carried),
                  Match(m.slack, Decision(d.rule, 3, 20885, [0, 2], 20884), m.carried),
                  Match(m.slack, Decision(d.rule, 4, 20885, [0, 2], 20885), m.carried))
        for found in forged:
            self.assertNotEqual(found, m)
            said = reasons(found)
            self.assertTrue(said and all(isinstance(reason, str) and reason for reason in said), found.text())
        self.assertTrue(reasons(m, documents=D3[:2]) and reasons(m, under=ABOVE))
        # Term 1 cannot add (it is in two documents of three): left out, the match is the same; term 1 alone is not.
        self.assertEqual(verify_match(c, [3, 0], D3, K1, B, 16, rule, m), [])
        self.assertTrue(verify_match(c, [3], D3, K1, B, 16, rule, m))
        self.assertTrue(verify_match(c, query, D3, K1, B, 15, rule, m))


class Refusals(unittest.TestCase):
    def refused(self, error, call, *args):
        with self.assertRaises(error) as caught:
            call(*args)
        self.assertIsInstance(caught.exception, fastwsp.Refused)
        return caught.exception

    def test_what_bm25_refuses_is_refused_in_its_order_with_or_without_documents(self):
        c, found = collection(D3), best_match(collection(D3), [0], D3, K1, B, 16, ABOVE)
        for held, k1, b, places in ((Collection(), K1, B, 16), (c, -1, B, 16), (c, K1, F(3, 2), 16), (c, K1, B, 49),
                                    (c, K1, B, 62), (Collection(), -1, F(3, 2), 62)):
            self.refused(fastwsp.OutsideDomain, match_terms, held, [0], [0], k1, b, places)
            for documents in (D3, []):
                self.refused(fastwsp.OutsideDomain, best_match, held, [0], documents, k1, b, places, ABOVE)
                self.refused(fastwsp.OutsideDomain, verify_match, held, [0], documents, k1, b, places, ABOVE, found)
        empty = Collection()
        empty.add([])
        self.refused(fastwsp.OutsideDomain, match_terms, empty, [0], [0], 1, 1, 16)
        self.refused(fastwsp.OutsideDomain, best_match, empty, [0], [[0]], 1, 1, 16, ABOVE)
        self.assertEqual(match_terms(empty, [0], [1], 1, 1, 16), [])
        self.assertEqual(self.refused(fastwsp.OutsideDomain, best_match, c, [0], D3, K1, B, 49, ABOVE).operation is None, False)

    def test_the_three_sizes_hold_at_the_limit_and_refuse_one_past_it(self):
        c, found = collection(D3), best_match(collection(D3), [0], D3, K1, B, 16, ABOVE)
        long, longest = [0] * 65537, [0] * 65536
        self.refused(fastwsp.OutsideDomain, match_slack, c, long)
        self.refused(fastwsp.OutsideDomain, match_terms, c, long, [0], K1, B, 16)
        self.refused(fastwsp.OutsideDomain, best_match, c, long, D3, K1, B, 16, ABOVE)
        self.refused(fastwsp.OutsideDomain, verify_match, c, long, D3, K1, B, 16, ABOVE, found)
        self.assertEqual(match_slack(c, longest), 3 * 65536)
        self.assertEqual(match_terms(c, longest, [0, 1, 1], K1, B, 16), [(0, 65536 * 20885)])
        m = matched(D3, longest, 16, ABOVE)
        self.assertEqual((m.slack, m.scores, m.decision.choice), (196608, (65536 * 20885,), 0))
        self.refused(fastwsp.OutsideDomain, best_match, c, [0], [[]] * 65537, K1, B, 16, ABOVE)
        self.refused(fastwsp.OutsideDomain, verify_match, c, [0], [[]] * 65537, K1, B, 16, ABOVE, found)
        m = best_match(c, [0], [[]] * 65536, K1, B, 16, Rule())
        self.assertEqual((m.decision.options, len(m.decision.tied), m.carried), (65536, 65536, ((),) * 65536))
        self.assertEqual(verify_match(c, [0], [[]] * 65536, K1, B, 16, Rule(), m), [])
        five = collection([[0, 1, 2, 3, 4], [5], [6]])
        self.assertEqual(match_slack(five, [0, 1, 2, 3, 4]), 15)
        self.refused(fastwsp.OutsideDomain, best_match, five, [0, 1, 2, 3, 4], [[0, 1, 2, 3, 4]] * 65536, K1, B, 16, Rule())
        m = best_match(five, [0, 1, 2, 3], [[0, 1, 2, 3, 4]] * 65536, K1, B, 16, Rule())
        self.assertEqual((len(m.carried), {len(pairs) for pairs in m.carried}), (65536, {4}))

    def test_a_sum_or_a_margin_that_does_not_fit_is_an_overflow(self):
        c = collection(D3)
        self.refused(fastwsp.Overflow, best_match, c, [0], D3, K1, B, 16, Rule(TOP, above=0))
        self.assertEqual(best_match(c, [1], D3, K1, B, 16, Rule(TOP, above=0)).decision.rule.margin, TOP)
        self.refused(fastwsp.Overflow, match_terms, c, [0], [0, 1, 1], TOP, B, 16)
        self.refused(fastwsp.Overflow, match_terms, c, [0], [1, 2], TOP, B, 16)
        self.refused(fastwsp.Overflow, best_match, c, [0], D3, TOP, B, 16, ABOVE)
        self.assertEqual(match_terms(c, [0], [0, 1, 1], F(1, 2**100 + 1), B, 16), [(0, 48296)])
        self.refused(fastwsp.Overflow, best_match, c, [0], D3, K1, B, 16, Rule(F(1, 2**120 + 1), above=0))

    def test_a_match_refuses_parts_that_cannot_stand_together(self):
        one = Decision(Rule(3, above=0), 3, 20885, [0], 20885)
        self.assertEqual(Match(3, one, [[(0, 20885)]]).scores, (20885,))
        for carried in ([], [[], []], [[(0, 0)]], [[(0, LOW)]], [[(0, -1)]], [[(1, 5), (0, 5)]], [[(0, 5), (0, 5)]]):
            self.refused(fastwsp.OutsideDomain, Match, 3, one, carried)
        self.refused(fastwsp.Overflow, Match, 3, one, [[(0, TOP), (1, 1)]])
        self.refused(fastwsp.OutsideDomain, Match, 3, Decision(Rule(0, above=0), 65537, 0, [], None), [])
        top = Match(2**64 - 1, one, [[(2**64 - 1, TOP)]])
        self.assertEqual((top.slack, top.carried, top.scores), (2**64 - 1, (((2**64 - 1, TOP),),), (TOP,)))
        self.assertTrue(top.text().startswith("rank-match\nslack 18446744073709551615\n"))
        self.assertTrue(top.text().endswith(f"carried 0 18446744073709551615:{TOP}\n"))

    def test_a_term_at_the_largest_index_is_read(self):
        c, last = collection(D3), 2**64 - 1
        ((term, part),) = match_terms(c, [last], [last], K1, B, 16)
        self.assertEqual((term, part > 0, match_slack(c, [last])), (last, True, 3))
        m = matched(D3, [last], 16, ABOVE, among=[[last], [0]])
        self.assertEqual((m.decision.choice, m.carried), (0, (((last, part),),)))

    def test_a_float_is_inexact_and_what_is_not_a_count_is_refused_by_its_name(self):
        c, found = collection(D3), best_match(collection(D3), [0], D3, K1, B, 16, ABOVE)
        for k1, b in ((1.2, B), (K1, 0.75), (1.0, 1.0)):
            self.refused(fastwsp.InexactRefused, match_terms, c, [0], [0], k1, b, 16)
            self.refused(fastwsp.InexactRefused, best_match, c, [0], D3, k1, b, 16, ABOVE)
            self.refused(fastwsp.InexactRefused, verify_match, c, [0], D3, k1, b, 16, ABOVE, found)
        for bad, error in NOT_COUNTS:
            self.refused(error, match_slack, c, [bad])
            self.refused(error, match_terms, c, [bad], [0], K1, B, 16)
            self.refused(error, match_terms, c, [0], [bad], K1, B, 16)
            self.refused(error, match_terms, c, [0], [0], K1, B, bad)
            self.refused(error, best_match, c, [0], [[bad]], K1, B, 16, ABOVE)
            self.refused(error, best_match, c, [0], D3, K1, B, bad, ABOVE)
            self.refused(error, verify_match, c, [bad], D3, K1, B, 16, ABOVE, found)
            self.refused(error, Match, bad, found.decision, found.carried)
            self.refused(error, Match, 3, found.decision, [[(bad, 20885)]])
        for bad, error in ((1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (2**127, fastwsp.Overflow),
                           (LOW - 1, fastwsp.Overflow)):
            self.refused(error, Match, 3, found.decision, [[(0, bad)]])
        with self.assertRaises(TypeError):
            best_match(c, [0], D3, K1, B, 16, None)
        with self.assertRaises(TypeError):
            verify_match(c, [0], D3, K1, B, 16, ABOVE, found.decision)


if __name__ == "__main__":
    unittest.main()


def load_reference():
    """The reference, loaded by its path: it is no part of any package."""
    import importlib.util
    from pathlib import Path

    spec = importlib.util.spec_from_file_location("reference_rank_match", Path(__file__).resolve().parent / "reference" / "rank_match.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


EPS = __import__("decimal").Decimal(10) ** -30


class Reference(unittest.TestCase):
    """The built package held to a plain reference written apart from the crate, from the laws alone
    (tests/reference/rank_match.py, the standard library only)."""

    ref = load_reference()
    PARAMS = ((0, 0, 0), (K1, B, 0), (K1, B, 16), (2, 1, 48))
    RULES = ((F(0), None, F(0)), (None, None, F(1, 2)), (None, 1, F(0)))

    def expected(self, documents, query, among, k1, b, places, rule):
        ref = self.ref
        c = collection(documents)
        part = lambda t, d: int(c.bm25([t], d, k1, b, places))
        carried_all = [ref.terms(part, query, d) for d in among]
        scores = [sum(v for _, v in pairs) for pairs in carried_all]
        s = ref.slack(documents, query)
        above, at_least, margin = rule
        decision = ref.decide(scores, above, at_least, margin + s)
        carried = [carried_all[i] for i in decision[2]]
        return s, scores, decision, carried, ref.text(s, above, at_least, margin + s, decision, carried)

    def test_every_small_collection_matched_against_itself_is_the_reference(self):
        """Every collection of 1 to 3 documents, each of 0 to 2 terms from {0, 1}, with every query of 0 to 2 terms
        from {0, 1, 2}, under four sets of parameters and three rules: the text, the pairs, the checker, and the
        computed score against the real one."""
        docs = [list(d) for k in range(3) for d in itertools.product((0, 1), repeat=k)]
        queries = [list(q) for k in range(3) for q in itertools.product((0, 1, 2), repeat=k)]
        count = 0
        for size in (1, 2, 3):
            for documents in itertools.product(docs, repeat=size):
                documents = [list(d) for d in documents]
                c = collection(documents)
                for query in queries:
                    for k1, b, places in self.PARAMS:
                        reals = [self.ref.real(documents, query, d, k1, b, places) for d in documents]
                        for above, at_least, margin in self.RULES:
                            rule = Rule(margin, above=above, at_least=at_least)
                            s, scores, decision, carried, text = self.expected(
                                documents, query, documents, k1, b, places, (above, at_least, margin))
                            m = best_match(c, query, documents, k1, b, places, rule)
                            self.assertEqual(m.text(), text, (documents, query, k1, b, places))
                            self.assertEqual(m.slack, s)
                            self.assertEqual(list(m.carried), [tuple(p) for p in carried])
                            self.assertEqual(verify_match(c, query, documents, k1, b, places, rule, m), [])
                            count += 1
                        for d, score, r in zip(documents, scores, reals):
                            self.assertEqual(match_slack(c, query), s)
                            if s == 0:
                                self.assertEqual((score, r), (0, 0))
                            else:
                                self.assertTrue(score <= r + EPS and r < score + s, (documents, query, d, score, r))
        self.assertEqual(count, 399 * 13 * 4 * 3)

    def forgeries(self, m):
        """Every match that differs from `m` in one part: the slack, the decision's rule, options, best, tied or gap,
        or one carried pair."""
        d = m.decision
        r = d.rule
        rule = lambda margin: Rule(margin, above=r.above, at_least=r.at_least)
        out = []
        if m.slack >= 3:
            out.append(("slack", lambda: Match(m.slack - 3, d, m.carried)))
        out.append(("slack", lambda: Match(m.slack + 3, d, m.carried)))
        out.append(("margin", lambda: Match(m.slack, Decision(rule(r.margin + 1), d.options, d.best, d.tied, d.gap), m.carried)))
        out.append(("floor", lambda: Match(m.slack, Decision(Rule(r.margin, above=None, at_least=F(-1)), d.options, d.best, d.tied, d.gap), m.carried)))
        if d.best is not None:
            out.append(("best", lambda: Match(m.slack, Decision(r, d.options, d.best + 1, d.tied, d.gap), m.carried)))
        if d.gap is not None:
            out.append(("gap", lambda: Match(m.slack, Decision(r, d.options, d.best, d.tied, d.gap + 1), m.carried)))
        for j, pairs in enumerate(m.carried):
            for k, (t, v) in enumerate(pairs):
                bumped = [list(p) for p in m.carried]
                bumped[j] = list(bumped[j])
                bumped[j][k] = (t, v + 1)
                out.append(("pair", lambda b=bumped: Match(m.slack, d, b)))
        if len(d.tied) > 1:
            out.append(("tied", lambda: Match(m.slack, Decision(r, d.options, d.best, d.tied[:1], d.gap), m.carried[:1])))
        return out

    def test_a_forged_match_is_named_and_the_true_one_passes(self):
        """Each forged match that the constructor takes is not empty under the checker; the true one is."""
        cases = [(D3, [0], 16, ABOVE), (D5, [0], 16, ABOVE), (D3, [3, 1, 0], 16, Rule(0, at_least=1)),
                 (D8, [0], 1, ABOVE), (D3, [1], 16, Rule(0)), (D8, [0], 16, ABOVE)]
        forged = 0
        for documents, query, places, rule in cases:
            c = collection(documents)
            m = best_match(c, query, documents, K1, B, places, rule)
            self.assertEqual(verify_match(c, query, documents, K1, B, places, rule, m), [], "the control passes")
            for what, make in self.forgeries(m):
                try:
                    f = make()
                except (fastwsp.OutsideDomain, fastwsp.Overflow):
                    continue
                self.assertNotEqual(verify_match(c, query, documents, K1, B, places, rule, f), [], (what, f.text()))
                forged += 1
            # The same match is not the match of another query, of other documents or of other places.
            self.assertNotEqual(verify_match(c, query + [2], documents, K1, B, places, rule, m), []) if slack_differs(c, query) else None
        self.assertGreater(forged, 20)


def slack_differs(c, query):
    return match_slack(c, query + [2]) != match_slack(c, query)
