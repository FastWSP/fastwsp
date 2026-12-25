"""The ledger's hash is SHA-256, and a session's ledger replays from Python.

fastwsp implements SHA-256 in the crate, so every platform chains the same bytes. This test holds it to a second
implementation, the standard library's, at every length from 0 to 200 bytes: both padding edges, 55/56 and 119/120,
fall inside. It also records a short oracle session through the carrier and replays it, whole and tampered, and fixes a success
rule by its digest before judging a repair with it. Then a check recorded (LEDGER-CLAIM), the ruling in force for a key
(LEDGER-SUPERSEDE) and the calls that fell where two routes differ (LEDGER-EXPOSURE), each on the built package: its
worked examples to the byte and the digest, its laws, its forged values and its refusals.
"""
import asyncio
import hashlib
import itertools
from concurrent.futures import ThreadPoolExecutor
from fractions import Fraction as F
import unittest

import fastwsp
from fastwsp.ground.edit import apply
from fastwsp.ground.text import render
from fastwsp.make.data import from_rule
from fastwsp.make.fault import plant
from fastwsp.measure.ledger import (Chain, Claim, Exposure, Ledger, Ruling, Session, Succession, exposure, first_break,
                                    in_force, replay, sha256, verify_claim, verify_exposure, verify_in_force)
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


ZERO = "0" * 64
EMPTY = "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
A = "270787297be224f1d06403db1c5bd33c79995fdb7ed414ba58f3660b3acd82f1"
B = "51d32302b8c93e30ce48bfa3e3ca734bd47c2fe081153bc26debf9692cdc4630"
C = "4e0d6785d4a49d16204dd5409c9ffe72605e554bc5c560a1733503d7abd326c4"
D = "0292bb7115ad7bb7a56443556794d307393706784c2683235535cb98547d0c0f"
E = "8b2a519d2ccc33c81644401f0d62cd7616b674987da29d8e966c0ac41f7c26d1"
F_ = "61a167dc6b939351dce0f0597528675c5a2dca8a29e86c302621caa70c9ed110"
G = "5704dc3735d02808e6ccd259632320ded3c5b85428800d194af59a25ac7e2a9b"


def rulings():
    return [Ruling("rate", ZERO, "1/4"), Ruling("rate", A, "1/5"), Ruling("rate", A, "1/6"), Ruling("rate", B, "1/8"),
            Ruling("other", ZERO, "x"), Ruling("rate", E, "1/7"), Ruling("rate", ZERO, "1/3")]


class Claims(unittest.TestCase):
    def test_the_worked_examples_c1_to_c5(self):
        c1 = Claim(b"2 + 2 = 4", b"", "sum", "holds")
        self.assertEqual((c1.claim_bytes, c1.certificate, c1.certificate_bytes, c1.verdict, c1.reasons),
                         (9, EMPTY, 0, "holds", ()))
        self.assertEqual(c1.claim, hashlib.sha256(b"2 + 2 = 4").hexdigest())
        self.assertEqual(len(c1.bytes()), 355)
        self.assertEqual(c1.digest(), "712b834b28c3c1f3eadfc220fef14df9c74a878524874b5d98723793364beec9")
        self.assertEqual(c1.kind, "claim")
        self.assertEqual(c1.fields()[-3:], [("in.checker", "sum"), ("out.verdict", "holds"), ("out.reasons", "0")])
        c2 = Claim(b"every row is met", b"x 1/2\ngap 1/3\n", "lp::verify_feasible", "refused",
                   ["row 2 is not met", "the gap is not\nabove zero"])
        self.assertEqual((len(c2.bytes()), c2.digest()),
                         (451, "b42f9b529e1ab1d82973943fef82c29c27aba708e37f477185c1c6df7add48ac"))
        self.assertTrue(c2.bytes().endswith(b"out.reason.1 25\nthe gap is not\nabove zero\n"))
        c3 = Claim(b"", b"", "c", "unevaluated", ("Overflow",))
        self.assertEqual((c3.claim, len(c3.bytes()), c3.digest()),
                         (EMPTY, 384, "ddd9203641058faa14c86558bd22bc3058a5df3669f32b5b81f3a32172a61da7"))
        c4 = Claim(b"a shape", b"no node", "shape", "nothing")
        self.assertEqual((len(c4.bytes()), c4.digest()),
                         (359, "986019719ad9ea6800aa567ece0174565d7abd60a72b14a2d67e27486ccdf86b"))
        chain = Chain()
        first = chain.append(c1.kind, c1.fields())
        self.assertEqual(first, c1.bytes())
        second = chain.append(c2.kind, c2.fields())
        self.assertEqual(chain.head, "7f075f1d4a69732a30a76c9f647d8e5d11f1cf2bbcb3281df305d047faa7fa73")
        end = chain.end()
        self.assertEqual(chain.head, "028ac708354e3a368a3df109e00db20d0420ffb0c3b5cf39bf0d25fd5a9ed491")
        self.assertIsNone(first_break([first, second, end]))
        self.assertEqual(verify_claim(first, b"2 + 2 = 4", b"", "sum", "holds", []), [])
        self.assertEqual(verify_claim(second, b"every row is met", b"x 1/2\ngap 1/3\n", "lp::verify_feasible",
                                      "refused", c2.reasons), [])
        self.assertEqual(c1, Claim(b"2 + 2 = 4", b"", "sum", "holds", []))

    def test_a_changed_byte_or_field_is_found_and_another_prev_is_not(self):
        c = Claim(b"2 + 2 = 4", b"cert", "sum", "refused", ["one"])
        record = c.bytes()
        args = (b"2 + 2 = 4", b"cert", "sum", "refused", ["one"])
        self.assertEqual(verify_claim(record, *args), [])
        self.assertEqual(verify_claim(record.replace(ZERO.encode(), A.encode()), *args), [])
        self.assertNotEqual(verify_claim(record, b"2 + 2 = 5", *args[1:]), [])
        self.assertNotEqual(verify_claim(record, args[0], b"cert.", *args[2:]), [])
        self.assertNotEqual(verify_claim(record, *args[:2], "sun", *args[3:]), [])
        self.assertNotEqual(verify_claim(record, *args[:3], "unevaluated", ["one"]), [])
        self.assertNotEqual(verify_claim(record, *args[:4], ["two"]), [])
        self.assertNotEqual(verify_claim(record, *args[:4], ["one", "two"]), [])
        self.assertNotEqual(verify_claim(record.replace(b"kind 5", b"kind 05"), *args), [])
        self.assertNotEqual(verify_claim(record[:-1], *args), [])
        self.assertNotEqual(verify_claim(b"", *args), [])

    def test_each_refusal(self):
        for word in ("true", "Holds", ""):
            with self.assertRaises(fastwsp.OutsideDomain):
                Claim(b"", b"", "c", word)
        with self.assertRaises(fastwsp.OutsideDomain):
            Claim(b"", b"", "", "holds")
        with self.assertRaises(fastwsp.OutsideDomain):
            Claim(b"", b"", "c", "refused", ["r"] * 4097)
        with self.assertRaises(fastwsp.OutsideDomain):
            Claim(b"", b"", "c", "refused", ["r" * (1 << 20)])
        Claim(b"", b"", "c", "refused", ["r" * ((1 << 20) - 1)])
        Claim(b"", b"", "c", "refused", ["r"] * 4096)
        for verdict, reasons in (("holds", ["x"]), ("nothing", ["x"]), ("refused", []), ("unevaluated", [])):
            with self.assertRaises(fastwsp.OutsideDomain):
                Claim(b"", b"", "c", verdict, reasons)
        with self.assertRaises(fastwsp.OutsideDomain):
            verify_claim(b"", b"", b"", "", "holds", [])
        self.assertNotEqual(verify_claim(b"", b"", b"", "c", "holds", ["x"]), [])


class Rulings(unittest.TestCase):
    def test_the_rulings_their_ids_and_reading_back(self):
        r = rulings()
        self.assertEqual([x.id for x in r], [A, B, C, D, E, F_, G])
        self.assertEqual(r[0].bytes(), f"kind 6\nruling\nprev 64\n{ZERO}\nstreams 1\n-\nin.key 4\nrate\nin.body 3\n1/4\n".encode())
        self.assertEqual(r[0].id, hashlib.sha256(r[0].bytes()).hexdigest())
        back = Ruling.read(r[1].bytes())
        self.assertEqual((back.key, back.replaces, back.body, back.id), ("rate", A, "1/5", B))
        self.assertEqual(back, r[1])
        for bad in (b"", r[0].bytes()[:-1], r[0].bytes().replace(b"in.body 3", b"in.body 03"),
                    Claim(b"", b"", "c", "holds").bytes()):
            with self.assertRaises(fastwsp.OutsideDomain):
                Ruling.read(bad)
        for key, replaces in (("", ZERO), ("k", ""), ("k", "-"), ("k", ZERO[1:]), ("k", A.upper())):
            with self.assertRaises(fastwsp.OutsideDomain):
                Ruling(key, replaces, "b")

    def test_the_successions_s1_to_s8(self):
        r1, r2, r3, r4, r5, r6, r7 = rulings()

        def answer(lst, key="rate"):
            s = in_force(lst, key)
            self.assertEqual(verify_in_force(lst, key, s), [])
            return s
        s1 = answer([])
        self.assertEqual((s1.standing, s1.replaces, s1.ids, s1.in_force, len(s1.bytes()), s1.digest()),
                         ("absent", None, (), None, 169,
                          "324afda2b59eeeee99b1e3264a3597da98a4796fa287cb4becfeeb3375a8bae2"))
        self.assertEqual(answer([r1]).digest(), "b65bda66c4738fcabf9666b76b58cd0abaa4274a909962415281b27dfd0a4cbd")
        for lst in ([r1, r2], [r2, r1], [r1, r2, r1]):
            s3 = answer(lst)
            self.assertEqual((s3.ids, s3.in_force, s3.digest()),
                             ((A, B), B, "1467da4582620a8bed5c562c6a898e3a80f8d29e38e824b8452001c144427149"))
        self.assertEqual(answer([r4, r1, r2]).digest(), "1db28569a90556dd2f2effc0ce135f6c8f1ef142516725bdad876d9c8b80a8f3")
        for lst in ([r1, r2, r3], [r2, r3]):
            s5 = answer(lst)
            self.assertEqual((s5.standing, s5.replaces, s5.ids, s5.digest()),
                             ("fork", A, (C, B), "893ff7714930bd2f2b9d6d1fa16158fcab994ce3b7cba8869446a37d7ebb6bc0"))
        self.assertEqual(answer([r2]).digest(), "6ab5d96b7d6d2d641054a34702a819d6416c9f8fe57f2c6d400c4eb19d1979f8")
        for lst in ([r1, r7], [r1, r2, r3, r4, r7]):
            self.assertEqual(answer(lst).digest(), "9f74bf16e2e9660d678f992345acece2a0be71bee287f571d42fd01aceef598e")
        for lst in ([r1, r6, r5], [r1, r2, r4, r6, r5]):
            s8 = answer(lst)
            self.assertEqual((s8.standing, s8.replaces, s8.ids), ("missing", E, (F_,)))
        self.assertEqual(answer([r1, r6, r5], "other").digest(),
                         "2e3b4186fffceb297e99dd2b449a4efc8d3cb0c2ec3de402d6dc83be9516be65")

    def test_any_order_and_any_repeat_answer_alike(self):
        r = rulings()
        for n in range(4):
            for picked in itertools.permutations(r, n):
                lst = list(picked)
                for key in ("rate", "other"):
                    want = in_force(sorted(lst, key=lambda x: x.id), key).bytes()
                    self.assertEqual(in_force(lst, key).bytes(), want)
                    self.assertEqual(in_force(lst + lst, key).bytes(), want)

    def test_forged_successions_are_found(self):
        r1, r2, r3, r4, r5, r6, r7 = rulings()
        lst = [r1, r2, r4]
        for forged in (Succession("rate", "chain", None, [A, B]), Succession("rate", "chain", None, [B, D]),
                       Succession("rate", "chain", None, [A, D, B]), Succession("rate", "absent", None, []),
                       Succession("rate", "fork", A, [C, B]), Succession("rate", "missing", A, [B]),
                       Succession("other", "chain", None, [A, B, D])):
            self.assertNotEqual(verify_in_force(lst, "rate", forged), [], forged)
        self.assertEqual(verify_in_force(lst[::-1], "rate", in_force(lst, "rate")), [])

    def test_each_refusal(self):
        r1 = Ruling("rate", ZERO, "1/4")
        with self.assertRaises(fastwsp.OutsideDomain):
            in_force([r1], "")
        with self.assertRaises(fastwsp.OutsideDomain):
            in_force([r1] * 65537, "rate")
        self.assertEqual(in_force([r1] * 65536, "rate").ids, (A,))
        for args in (("", "absent", None, []), ("k", "chain", None, []), ("k", "chain", None, [A, A]),
                     ("k", "chain", ZERO, [A]), ("k", "fork", A, [B]), ("k", "fork", A, [B, A]),
                     ("k", "fork", None, [A, B]), ("k", "missing", ZERO, [B]), ("k", "missing", A, [B, C]),
                     ("k", "absent", A, []), ("k", "chain", None, ["x"]), ("k", "Chain", None, [A])):
            with self.assertRaises(fastwsp.OutsideDomain):
                Succession(*args)


class Exposures(unittest.TestCase):
    def test_the_worked_examples_e1_to_e9(self):
        def check(calls, differ):
            e = exposure(calls, differ)
            self.assertEqual(verify_exposure(calls, differ, e), [])
            return e
        e1 = check([b"a", b"b", b"a", b"c"], [b"a", b"z"])
        self.assertEqual((e1.counts, e1.exposed, e1.met, e1.sight, e1.share, e1.calls),
                         ((2, 0), 2, 1, "exposed", F(1, 2), 4))
        self.assertEqual((e1.calls_digest, e1.differ_digest),
                         ("62d1fccf10c694fbbd3b72efb137ab309bf1c7e9c55937a0320c590acc3a2034",
                          "92fcd18aa3f6d8ae6b87b3b99ea4ca7e2ae3e8e2cdd2a2d511861a88120ad6f8"))
        self.assertEqual((len(e1.bytes()), e1.digest(), e1.kind),
                         (378, "69b13d2705eb7ee42ebe10affa95738d14f22edc12225f07cbcdd2876f6afd30", "exposure"))
        e2 = check([b"b", b"c"], [b"a"])
        self.assertEqual((e2.share, e2.sight, e2.digest()),
                         (0, "blind", "085257dd59b6c2ff03a4d6e4c6c9ad128490f75626cdebc2f6b60ad9b13b58ef"))
        e3 = check([], [b"a"])
        self.assertEqual((e3.share, e3.sight, e3.digest()),
                         (None, "blind", "f113157da3d7e5b510c7f4261d3566eb189f5d441b1a8684742b7ea7318bf02e"))
        e4 = check([b"a"], [])
        self.assertEqual((e4.counts, e4.sight, e4.digest()),
                         ((), "nothing", "bd6e1e544f4874167b21431f4934dee8d3f8a595e76bdfb408821b21f9bdc1cd"))
        e5 = check([], [])
        self.assertEqual((e5.calls_digest, len(e5.bytes()), e5.digest()),
                         (EMPTY, 374, "28c72421da885bbb8612b518e96499a842a211030c4f78cde7e882bf096975c8"))
        self.assertEqual(check([b""], [b""]).digest(), "26ad0792851d1f8d41511498949bcce77b1eaaa1dfac613d63c02d36f1973c6a")
        e8 = check([b"a", b"b", b"c", b"a", b"b", b"a"], [b"c", b"a", b"b"])
        self.assertEqual((e8.counts, e8.share, e8.digest()),
                         ((1, 3, 2), 1, "3462c8673cdc226afa176d926baeecc784d9de1e17dcd2c60de7c13e5f632390"))
        e9 = check([b"\xff\x00", b"a\n"], [b"a\n", b"\xff\x00", b"a"])
        self.assertEqual((e9.counts, e9.digest()),
                         ((1, 1, 0), "fbf38914ba23ff60568a4d495574495d48e62ddaa1f3b110894ab50830eed278"))
        self.assertEqual(e8, Exposure(6, e8.calls_digest, e8.differ_digest, [1, 3, 2]))

    def test_the_counts_against_the_plain_count_and_cut_anywhere(self):
        args = [b"x", b"y", b"z"]
        for n in range(5):
            for calls in itertools.product(args, repeat=n):
                calls = list(calls)
                for d in range(4):
                    for differ in itertools.permutations([b"x", b"y", b"z", b"w"], d):
                        e = exposure(calls, list(differ))
                        self.assertEqual(e.counts, tuple(calls.count(a) for a in differ))
                        self.assertLessEqual(e.exposed, e.calls)
                        for cut in range(len(calls) + 1):
                            a, b = exposure(calls[:cut], list(differ)), exposure(calls[cut:], list(differ))
                            self.assertEqual(tuple(x + y for x, y in zip(a.counts, b.counts)), e.counts)

    def test_forged_exposures_are_found(self):
        calls, differ = [b"a", b"b", b"c", b"a", b"b", b"a"], [b"c", b"a", b"b"]
        e = exposure(calls, differ)
        flip = lambda d: d[:-1] + ("1" if d[-1] == "0" else "0")  # noqa: E731
        for forged in (Exposure(7, e.calls_digest, e.differ_digest, [1, 3, 2]),
                       Exposure(5, e.calls_digest, e.differ_digest, [1, 2, 2]),
                       Exposure(6, flip(e.calls_digest), e.differ_digest, [1, 3, 2]),
                       Exposure(6, e.calls_digest, flip(e.differ_digest), [1, 3, 2]),
                       Exposure(6, e.calls_digest, e.differ_digest, [1, 3, 1]),
                       Exposure(6, e.calls_digest, e.differ_digest, [1, 2, 3])):
            self.assertNotEqual(verify_exposure(calls, differ, forged), [], forged)

    def test_each_refusal_and_the_readers_of_a_count(self):
        with self.assertRaises(fastwsp.OutsideDomain):
            exposure([], [str(i).encode() for i in range(32769)])
        with self.assertRaises(fastwsp.OutsideDomain):
            exposure([b"a"] * 32769, [str(i).encode() for i in range(32768)])
        with self.assertRaises(fastwsp.OutsideDomain):
            exposure([b"a"], [b"a", b"a"])
        blind = exposure([], [str(i).encode() for i in range(32768)])
        self.assertEqual((blind.sight, len(blind.counts)), ("blind", 32768))
        with self.assertRaises(fastwsp.OutsideDomain):
            Exposure(0, "", EMPTY, [])
        with self.assertRaises(fastwsp.OutsideDomain):
            Exposure(0, EMPTY, EMPTY, [0] * 32769)
        with self.assertRaises(fastwsp.Overflow):
            Exposure(2**64 - 1, EMPTY, EMPTY, [2**64 - 1, 1])
        with self.assertRaises(fastwsp.OutsideDomain):
            Exposure(1, EMPTY, EMPTY, [2])
        self.assertEqual(Exposure(2**64 - 1, EMPTY, EMPTY, [1]).share, F(1, 2**64 - 1))
        for bad in (1.0, True, -1, -2**127):
            with self.assertRaises(fastwsp.OutsideDomain):
                Exposure(bad, EMPTY, EMPTY, [])
            with self.assertRaises(fastwsp.OutsideDomain):
                Exposure(4, EMPTY, EMPTY, [bad])
        for big in (2**64, 2**127 - 1):
            with self.assertRaises(fastwsp.Overflow):
                Exposure(big, EMPTY, EMPTY, [])

    def test_the_most_calls_times_differing_arguments_on_the_release_build(self):
        differ = [i.to_bytes(2, "big") for i in range(32768)]
        calls = differ[::-1]
        e = exposure(calls, differ)
        self.assertEqual((e.exposed, e.met, e.share), (32768, 32768, 1))
        self.assertEqual(verify_exposure(calls, differ, e), [])


class Surfaces(unittest.TestCase):
    def test_reasons_ids_and_counts_come_out_as_tuples(self):
        c = Claim(b"", b"", "c", "refused", ["one", "two"])
        self.assertEqual((type(c.reasons), c.reasons), (tuple, ("one", "two")))
        self.assertEqual(Claim(b"", b"", "c", "holds").reasons, ())
        s = in_force(rulings()[:2], "rate")
        self.assertEqual((type(s.ids), s.ids), (tuple, (A, B)))
        self.assertEqual(Succession("k", "absent", None, []).ids, ())
        e = exposure([b"a"], [b"a", b"b"])
        self.assertEqual((type(e.counts), e.counts), (tuple, (1, 0)))
        self.assertEqual(exposure([], []).counts, ())

    def test_a_reason_or_a_refusal_of_one_is_in_the_singular(self):
        r1 = rulings()[0]
        self.assertEqual(verify_in_force([r1], "rate", Succession("rate", "absent", None, [])),
                         ["the key is carried by 1 ruling"])
        self.assertEqual(verify_exposure([b"a"], [b"a"], exposure([b"a", b"a"], [b"a"])),
                         ["the calls' number or digest is not theirs", "argument 0 is met 1 time, not 2"])
        with self.assertRaises(fastwsp.OutsideDomain) as caught:
            Exposure(1, EMPTY, EMPTY, [2])
        self.assertEqual(caught.exception.reason, "the counts sum to 2, above 1 call")


if __name__ == "__main__":
    unittest.main()
