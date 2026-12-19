"""The ledger's hash is SHA-256, and a session's ledger replays from Python.

fastwsp implements SHA-256 in the crate, so every platform chains the same bytes. This test holds it to a second
implementation, the standard library's, at every length from 0 to 200 bytes: both padding edges, 55/56 and 119/120,
fall inside. It also records a short oracle session through the carrier and replays it, whole and tampered, and fixes a success
rule by its digest before judging a repair with it.
"""
import asyncio
import hashlib
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction as F
import unittest

import fastwsp
from fastwsp.ground.edit import apply
from fastwsp.ground.text import render
from fastwsp.make.data import from_rule
from fastwsp.make.fault import plant
from fastwsp.measure.ledger import Ledger, Session, first_break, replay, sha256
from fastwsp.measure.oracle import Batch, Budget, Ticket
from fastwsp.measure.stat import Evidence, SuccessRule, above, judge


class Ledgers(unittest.TestCase):
    def test_sha256_is_the_standard_librarys_at_every_length_to_200(self):
        for n in range(201):
            data = bytes((7 * i + n) % 256 for i in range(n))
            self.assertEqual(sha256(data), hashlib.sha256(data).hexdigest(), n)

    def test_a_record_is_its_length_prefixed_fields(self):
        ledger = Ledger()
        ledger.append("evaluate", [("in.candidate", "x"), ("out.score", "5/8")], streams="oracle.batch@0..8")
        self.assertEqual(ledger.records[0], b"kind 8\nevaluate\nprev 64\n" + b"0" * 64 +
                         b"\nstreams 17\noracle.batch@0..8\nin.candidate 1\nx\nout.score 3\n5/8\n")
        ledger.end()
        self.assertEqual(ledger.head, hashlib.sha256(ledger.records[1]).hexdigest())
        with self.assertRaises(fastwsp.OutsideDomain):
            ledger.end()

    def test_a_session_replays_and_a_change_is_found(self):
        d5 = from_rule("D5").reference
        session = Session("D5", 20261204, Budget(2), batch=Batch(8))
        self.assertEqual(session.evaluate(render(d5)), (1, []))
        self.assertEqual(session.evaluate(render(apply(d5, "L1.W[0, 0] = 10000000")))[1], ["bound"])
        self.assertEqual(session.evaluate("not a network"), (None, ["shape"]))
        session.evaluate(render(d5))
        with self.assertRaises(fastwsp.BudgetSpent):
            session.evaluate(render(d5))
        self.assertEqual(session.report(render(d5)), 1)
        records = session.finish().records
        self.assertEqual((len(records), first_break(records), replay(records)), (8, None, None))
        self.assertEqual(replay(records[:-1]), ("end", None))
        changed = list(records)
        changed[1] = changed[1].replace(b"out.score 1\n1\n", b"out.score 1\n0\n")
        self.assertEqual((first_break(changed), replay(changed)), (2, (1, "out.score")))
        with self.assertRaises(fastwsp.OutsideDomain):
            session.finish()


    def test_a_success_rule_is_fixed_by_its_digest_before_it_judges(self):
        rule = SuccessRule("P2", budget=50)
        self.assertEqual(rule.text, "rule P2\nrepeats 3\nbudget 50\nfloor 1/2\nover-placebo 1/4\nover-search 2\n")
        self.assertEqual(rule.digest(), hashlib.sha256(rule.text.encode()).hexdigest())
        self.assertEqual(rule.digest(), "9b16213dabb259d49a3349ea1734a64a51221f645c557f61b00ec4ae751d9fcc")
        rule = SuccessRule("P2", budget=5)
        search = [([1, 1, 0, 0], 5)] * 3
        evidence = Evidence.repair(4, 1, 4, [([1, 1, 1, 1], 5), ([1, 1, 1, 0], 4), ([1, 1, 1, 0], 5)], search,
                                   [[1, 0, 0, 0], [0, 1, 0, 0]])
        self.assertEqual(judge(rule, evidence, rule.digest()), ("partial", [], (F(7, 9), F(0), F(4, 9), F(1, 81))))
        with self.assertRaises(fastwsp.OutsideDomain):
            judge(rule, evidence, SuccessRule("P2", budget=50).digest())
        with self.assertRaises(fastwsp.OutsideDomain):
            SuccessRule("P2", budget=5, over_placebo=F(3, 2))
        with self.assertRaises(fastwsp.InexactRefused):
            SuccessRule("P2", budget=5, floor=0.5)
        self.assertFalse(above([F(3, 10), F(1, 10)], 2))

    def test_p6_is_kept_right_against_the_random_pick(self):
        rule, third = SuccessRule("P6"), F(1, 3)
        self.assertEqual(rule.text, "rule P6\nrepeats 3\n")

        def v(reps):
            return judge(rule, Evidence.choose(reps), rule.digest())

        self.assertEqual(v([(True, True, third)] * 3), ("success", [], (3, 3, 1)))
        self.assertEqual(v([(True, True, third)] * 2 + [(True, False, third)]), ("partial", [], (2, 3, 1)))
        self.assertEqual(v([(True, True, third)] + [(True, False, third)] * 2),
                         ("failed", [("over-random", "kept right in 1 of 3 repeats, not above the random pick's 1")],
                          (1, 3, 1)))
        self.assertEqual(v([(True, True, F(1, 2))] + [(True, True, F(1, 4))] * 2 + [(True, False, F(1, 4))]),
                         ("partial", [], (3, 4, F(5, 4))))
        for bad in ([(True, True, third)] * 2, [(False, False, third)] + [(True, True, third)] * 2,
                    [(True, True, 0)] + [(True, True, third)] * 2):
            with self.assertRaises(fastwsp.OutsideDomain):
                v(bad)

    def test_a_session_can_fix_its_rule_in_the_header(self):
        rule = SuccessRule("P2", budget=2)
        session = Session("D5", 20261204, Budget(2), batch=Batch(8), rule=rule)
        ledger = session.finish()
        self.assertTrue(ledger.records[0].endswith(b"in.rule %d\n%s\n" % (len(rule.text), rule.text.encode())))
        self.assertIsNone(replay(ledger.records))

    def test_a_session_can_fix_its_view_and_the_calls_before(self):
        view = "dda9966beaf90ba50a9c2d11691a58a67f5e6df21a56a88be452313ddb3f64ea"
        ledger = Session("D5", 20261204, Budget(0), view=view, before=3).finish()
        self.assertTrue(ledger.records[0].endswith(b"in.view 64\n%s\nin.before 1\n3\n" % view.encode()))
        self.assertIsNone(replay(ledger.records))
        with self.assertRaises(fastwsp.OutsideDomain):
            Session("D5", 20261204, Budget(0), view="abc")
        with self.assertRaises(fastwsp.OutsideDomain):
            Session("D5", 20261204, Budget(0), before=-1)


    def test_offers_committed_in_any_order_write_the_ledger_of_the_same_answers_one_by_one(self):
        d5 = from_rule("D5").reference
        hot = render(plant(d5, "hot_unit", unit=3))
        answers = [render(d5), hot, render(apply(d5, "L1.W[0, 0] = 10000000")), "not a network", hot]

        def opened():
            return Session("D5", 20261204, Budget(2), batch=Batch(8))

        def scored(session, ticket):
            try:
                return session.score(ticket)
            except fastwsp.Refused as refusal:
                return type(refusal).__name__

        plain = opened()
        for a in answers:
            try:
                plain.evaluate(a)
            except fastwsp.BudgetSpent:
                pass
        plain.report(render(d5))
        want = plain.finish().bytes()
        # One call at a time.
        s = opened()
        for a in answers:
            ticket = s.offer(a)
            scored(s, ticket)
            self.assertEqual(s.commit(ticket), 1)
        s.report(render(d5))
        self.assertEqual(s.finish().bytes(), want)
        # Many at once: every answer offered, scored on threads, committed as the scores land.
        s = opened()
        tickets = [s.offer(a) for a in answers]
        self.assertIsInstance(tickets[0], Ticket)
        self.assertEqual([(t.offer, t.call) for t in tickets], [(0, 1), (1, 2), (2, None), (3, None), (4, None)])
        with ThreadPoolExecutor(4) as pool:
            results = list(pool.map(lambda t: scored(s, t), reversed(tickets)))[::-1]
        self.assertEqual(results, [(1, []), (F(1, 2), []), (None, ["bound"]), (None, ["shape"]), "BudgetSpent"])
        self.assertEqual([s.commit(t) for t in (tickets[4], tickets[2], tickets[0], tickets[3], tickets[1])],
                         [0, 0, 1, 0, 4])
        s.report(render(d5))
        self.assertEqual(s.finish().bytes(), want)

        # And as tasks of one event loop, each answered after a wait of its own.
        async def drive():
            s = opened()
            tickets = [s.offer(a) for a in answers]

            async def one(i):
                for _ in range(len(tickets) - i):
                    await asyncio.sleep(0)
                scored(s, tickets[i])
                return s.commit(tickets[i])

            chained = await asyncio.gather(*(one(i) for i in range(len(tickets))))
            s.report(render(d5))
            return chained, s.finish().bytes()

        chained, got = asyncio.run(drive())
        self.assertEqual((sorted(chained), got), ([0, 0, 0, 0, 5], want))
        # A ticket is committed once, and a report waits for every offer.
        s = opened()
        first, second = s.offer(answers[0]), s.offer(answers[1])
        with self.assertRaises(fastwsp.OutsideDomain):
            s.report(render(d5))
        self.assertEqual(s.commit(second), 0)
        with self.assertRaises(fastwsp.OutsideDomain):
            s.commit(second)
        # A ticket never scored is scored when it is committed, and finishing commits what waits.
        self.assertEqual(s.commit(first), 2)
        s.offer(answers[2])
        self.assertEqual(len(s.finish().records), 5)


if __name__ == "__main__":
    unittest.main()
