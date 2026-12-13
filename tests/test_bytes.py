"""Tables, splits, runs and replies written as ledger fields read back to the same bytes, and a chain gives the
bytes a ledger keeps while holding only its head."""

import hashlib
import unittest
from fractions import Fraction

import fastwsp
from fastwsp.make.data import (Observed, Split, SplitGiven, Table, feature_twin, from_points, from_rule,
                               relabel_twin, split, split_given)
from fastwsp.make.fault import plant
from fastwsp.measure.ledger import Chain, Ledger
from fastwsp.measure.oracle import Budget, Host, Run
from fastwsp.measure.stat import Reply
from fastwsp.search.arm import majority, no_edit

SEED = 20261204


def sha(data):
    return hashlib.sha256(data).hexdigest()


def fields(data):
    """The (name, value) pairs of bytes written field by field."""
    out, at = [], 0
    while at < len(data):
        space = data.index(b" ", at)
        lf = data.index(b"\n", space)
        n = int(data[space + 1:lf])
        out.append((data[at:space].decode(), data[lf + 1:lf + 1 + n].decode()))
        at = lf + 2 + n
    return out


def written(pairs):
    return b"".join(f"{n} {len(v.encode())}\n".encode() + v.encode() + b"\n" for n, v in pairs)


class Tables(unittest.TestCase):
    def test_every_table_reads_back_from_its_bytes(self):
        d5 = from_rule("D5")
        seen = from_points([[0, 1, 2], [0, 1]], ["no", "yes"], [([0, 1], 1), ([0, 1], 0), ([2, 0], 1)])
        tables = [from_rule(f"D{i}", SEED) for i in range(1, 9)]
        tables += [relabel_twin(d5), feature_twin(d5, 0, 2), seen.table]
        for t in tables:
            data = t.bytes()
            back = Table.read(data)
            self.assertEqual(back.bytes(), data, t.name)
            self.assertEqual((back.name, back.features, back.classes, back.domain, back.rules, back.default,
                              back.points, back.reference), (t.name, t.features, t.classes, t.domain, t.rules,
                                                             t.default, t.points, t.reference), t.name)
            self.assertEqual(t.digest(), sha(data))
        self.assertEqual([n for n, _ in fields(d5.bytes())[:10]],
                         ["record", "name", "input", "values", "input", "values", "input", "values", "class", "class"])
        self.assertEqual(dict(fields(d5.bytes()))["values"], "0 1 2 3 4 5 6 7")

    def test_bytes_that_are_not_a_tables_are_refused_naming_what_fails(self):
        data = from_rule("D3").bytes()
        pairs = fields(data)
        for edit, words in [
            (lambda p: p.pop(1), "field 1 is `input` where `name` belongs"),
            (lambda p: p.__setitem__(-2, ("point", "1 1 2")), "point 3 has class 2, and the classes run from 0 to 1"),
            (lambda p: p.append(("note", "x")), "field 15 is `note` where the end belongs"),
        ]:
            changed = list(pairs)
            edit(changed)
            with self.assertRaises(fastwsp.OutsideDomain) as caught:
                Table.read(written(changed))
            self.assertIn(words, str(caught.exception))
        with self.assertRaises(fastwsp.OutsideDomain):
            Table.read(b"not fields")

    def test_an_observed_table_reads_back_with_the_names_written_beside_it(self):
        points = [([0, 1], 1), ([0, 1], 0), ([2, 0], 1), ([0, 1], 1), ([1, 1], 0)]
        o = from_points([[0, 1, 2], [0, 1]], ["no", "yes"], points)
        self.assertEqual(o.table.features, ["x0", "x1"])
        data = o.bytes()
        back = Observed.read(data)
        self.assertEqual((back.bytes(), back.ceiling, back.conflicts), (data, Fraction(4, 5), [[0, 1]]))
        self.assertEqual(o.digest(), sha(data))
        named = o.bytes(features=["fuel", "load"])
        back = Observed.read(named)
        self.assertEqual(back.table.features, ["fuel", "load"])
        self.assertEqual((back.bytes(), back.table.points, back.table.reference),
                         (named, o.table.points, o.table.reference))
        with self.assertRaises(fastwsp.OutsideDomain):
            o.bytes(features=["fuel"])
        pairs = fields(data)
        pairs[[n for n, _ in pairs].index("ceiling")] = ("ceiling", "1")
        with self.assertRaises(fastwsp.OutsideDomain) as caught:
            Observed.read(written(pairs))
        self.assertIn("it does not write back to the same bytes", str(caught.exception))

    def test_a_split_and_a_given_report_part_read_back_from_their_bytes(self):
        d5 = from_rule("D5")
        for parts in [split(d5, SEED, 16), split(from_rule("D3"), SEED, 16), split(from_rule("D8", SEED), SEED, 16)]:
            data = parts.bytes()
            back = Split.read(data)
            self.assertEqual((back.split, back.aim, back.select, back.report, back.bytes()),
                             (parts.split, parts.aim, parts.select, parts.report, data))
            self.assertEqual(parts.digest(), sha(data))
        given = split_given(d5, d5.points[:20], SEED, 16)
        data = given.bytes()
        back = SplitGiven.read(data)
        self.assertEqual((back.shared, back.split.aim, back.split.report, back.bytes()),
                         (given.shared, given.split.aim, given.split.report, data))
        with self.assertRaises(fastwsp.OutsideDomain):
            SplitGiven.read(split(d5, SEED, 16).bytes())


class Runs(unittest.TestCase):
    def test_an_arms_run_reads_back_from_its_bytes_in_either_mode(self):
        d5 = from_rule("D5")
        parts = split(d5, SEED, 16)
        hot = plant(d5.reference, "hot_unit", unit=3)
        for mode in ["exact", "float"]:
            for arm in (no_edit, majority):
                run = arm(Host(d5, parts, Budget(2), mode=mode), hot)
                data = run.bytes()
                back = Run.read(data)
                self.assertIsInstance(back, Run)
                self.assertEqual((back.bytes(), back.calls, back.seen, back.aim, back.held_out, back.reported,
                                  back.ceiling, back.final), (data, run.calls, run.seen, run.aim, run.held_out,
                                                              run.reported, run.ceiling, run.final))
                self.assertEqual(run.digest(), sha(data))
        self.assertEqual([n for n, _ in fields(data)], ["record", "calls", "seen", "aim", "held-out", "reported",
                                                        "ceiling", "start", "best", "final"])

    def test_replies_read_back_from_their_bytes(self):
        replies = [Reply("answer", 2), Reply("ask", 1, tie=True), Reply("ask"), Reply("nothing"), Reply("ask", 0)]
        data = b"".join(r.bytes() for r in replies)
        self.assertEqual(Reply.read_all(data), replies)
        self.assertEqual(Reply.read_all(b""), [])
        self.assertEqual(Reply("ask").bytes(), b"form 3\nask\nclass 1\n-\ntie 2\nno\n")
        with self.assertRaises(fastwsp.OutsideDomain):
            Reply.read_all(b"form 6\nanswer\nclass 1\n-\n")

    def test_the_size_gate_reports_its_limit(self):
        d5 = from_rule("D5")
        parts = split(d5, SEED, 16)
        self.assertEqual(Host(d5, parts, Budget(0)).max_params, 57)
        self.assertEqual(Host(d5, parts, Budget(0), max_params=12).max_params, 12)
        seen = from_points(d5.domain, d5.classes, d5.points)
        lookup = Host(seen.table, split(seen.table, SEED, 16), Budget(0))
        self.assertGreater(lookup.max_params, 57)


class Chains(unittest.TestCase):
    def test_a_chain_gives_the_bytes_a_ledger_keeps_and_goes_on_from_its_head(self):
        records = [("evaluate", [("in.candidate", "x"), ("out.score", "5/8")], "oracle.batch@0..8"),
                   ("report", [("out.score", "1")], "-")]
        ledger, chain, out = Ledger(), Chain(), b""
        self.assertEqual((chain.head, chain.count, chain.ended), ("0" * 64, 0, False))
        for kind, pairs, streams in records:
            ledger.append(kind, pairs, streams)
            out += chain.append(kind, pairs, streams)
            self.assertEqual(chain.head, ledger.head)
        resumed = Chain.resume(chain.head, chain.count)
        ledger.end()
        out += resumed.end()
        self.assertEqual(out, ledger.bytes())
        self.assertEqual((resumed.head, resumed.count, resumed.ended), (ledger.head, 3, True))
        with self.assertRaises(fastwsp.OutsideDomain):
            resumed.append("evaluate", [])
        with self.assertRaises(fastwsp.OutsideDomain):
            Chain.resume("0" * 64, 1)
        with self.assertRaises(fastwsp.OutsideDomain):
            Chain().append("end", [])


if __name__ == "__main__":
    unittest.main()
