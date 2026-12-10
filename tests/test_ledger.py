"""The ledger's hash is SHA-256, and a session's ledger replays from Python.

corewsp implements SHA-256 in the crate, so every platform chains the same bytes. This test holds it to a second
implementation, the standard library's, at every length from 0 to 200 bytes: both padding edges, 55/56 and 119/120,
fall inside. It also records a short oracle session through the carrier and replays it, whole and tampered.
"""
import hashlib
import unittest

import corewsp
from corewsp.ground.edit import apply
from corewsp.ground.text import render
from corewsp.make.data import from_rule
from corewsp.measure.ledger import Ledger, Session, first_break, replay, sha256
from corewsp.measure.oracle import Batch, Budget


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
        with self.assertRaises(corewsp.OutsideDomain):
            ledger.end()

    def test_a_session_replays_and_a_change_is_found(self):
        d5 = from_rule("D5").reference
        session = Session("D5", 20261204, Budget(2), batch=Batch(8))
        self.assertEqual(session.evaluate(render(d5)), (1, []))
        self.assertEqual(session.evaluate(render(apply(d5, "L1.W[0, 0] = 10000000")))[1], ["bound"])
        self.assertEqual(session.evaluate("not a network"), (None, ["shape"]))
        session.evaluate(render(d5))
        with self.assertRaises(corewsp.BudgetSpent):
            session.evaluate(render(d5))
        self.assertEqual(session.report(render(d5)), 1)
        records = session.finish().records
        self.assertEqual((len(records), first_break(records), replay(records)), (8, None, None))
        self.assertEqual(replay(records[:-1]), ("end", None))
        changed = list(records)
        changed[1] = changed[1].replace(b"out.score 1\n1\n", b"out.score 1\n0\n")
        self.assertEqual((first_break(changed), replay(changed)), (2, (1, "out.score")))
        with self.assertRaises(corewsp.OutsideDomain):
            session.finish()


if __name__ == "__main__":
    unittest.main()
