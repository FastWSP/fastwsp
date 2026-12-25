"""The two Punkt folds, a collection and weighted rows written as ledger fields: the bytes and digests the design
gives, read back to the same value, handed over at any cut and gone on with, and refused when they are not a
value's. The digests are checked against hashlib, not against the library."""

import hashlib
import importlib.util
import itertools
import random
import unittest
from fractions import Fraction
from pathlib import Path

from fastwsp import OutsideDomain, Overflow
from fastwsp.ground.graph import Rows, rows_digest, rows_read, rows_record
from fastwsp.ground.lex import (PunktContextFold, PunktFold, Splitter, punkt_context_fold_bytes,
                                punkt_context_fold_digest, punkt_context_fold_read, punkt_fold_bytes,
                                punkt_fold_digest, punkt_fold_read)
from fastwsp.measure.rank import Collection, collection_bytes, collection_digest, collection_read

SPLITTER = ("splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations\ninitials no\n"
            "list-markers\napostrophes '\njoiners . ,")
MOST = 2**64 - 1

E1 = (b"record 10\npunkt-fold\nstop 1\n.\nalternative 6\n99/100\nthreshold 4\n3/10\ntokens 1\n0\nperiods 1\n0\n")
E2 = (b"record 10\npunkt-fold\nstop 1\n.\nalternative 6\n99/100\nthreshold 4\n3/10\ntokens 1\n7\nperiods 1\n4\n"
      b"type 6\n2 0 dr\ntype 6\n0 1 it\ntype 7\n1 0 kay\ntype 7\n0 1 lee\ntype 7\n0 1 met\ntype 10\n1 0 rained\n")
E4 = (b"record 10\ncollection\ndocuments 1\n3\nlength 1\n8\nterm 3\n0 1\nterm 3\n1 2\nterm 3\n2 2\nterm 3\n3 1\n")
E5 = b"record 10\ncollection\ndocuments 1\n0\nlength 1\n0\n"
E6 = (b"record 10\ncollection\ndocuments 20\n18446744073709551615\nlength 20\n18446744073709551615\n"
      b"term 41\n18446744073709551615 18446744073709551615\n")
E7 = b"record 4\nrows\nnodes 1\n3\nrow 7\n1 2 2 1\nrow 3\n0 5\nrow 0\n\n"
E8 = b"record 4\nrows\nnodes 1\n0\n"
E9 = b"record 4\nrows\nnodes 1\n1\nrow 22\n0 18446744073709551615\n"
E10 = (b"record 18\npunkt-context-fold\nstop 1\n.\nterminators 5\n! . ?\nabbreviations 3\ninc\ncollocation 6\n197/25\n"
       b"starter 2\n30\nordinals 3\nyes\ntokens 1\n0\nsure 1\n0\nnumber 5\n0 0 0\n")
E11 = (b"record 18\npunkt-context-fold\nstop 1\n.\nterminators 5\n! . ?\nabbreviations 0\n\ncollocation 6\n197/25\n"
       b"starter 2\n30\nordinals 2\nno\ntokens 1\n5\nsure 1\n1\nnumber 5\n1 0 0\ntype 7\n1 0 2 a\ntype 9\n2 1 3 the\n"
       b"pair 16\n1 ##number## the\n")

DIGESTS = {
    E1: "c86650f7735dd3719c1e7f5db426ca48e60f3386aecaa60cd3ef7f2a4a11694d",
    E2: "9e522283971f8053bd2bd8c7932fb5cdff26c42db150bc35c60fb0fa9600e319",
    E4: "1dbc11a4c58b7ca3e538f582390d6be451bd0b1d1449d6679a393c68a6b73553",
    E5: "c77fa2969c5441642f5ad9f13d2843b3612f36dc6cdd5dba2e6feafcaaf66432",
    E6: "581262e59bda3cea80c692e7ca9f79539de6d814b38ee56b3db738b5b75add42",
    E7: "2fca9e7ae237a96cc2f226e58b08f9c13bfa27c16fde51fe72b9529a6e60e7ae",
    E8: "61c893edf4b0a09e1771fca480e3f523c38ab9aa6c19689f9f6ada743f12bc59",
    E9: "3d6a7e0f74333ac802b4df245b56e2eaf4c72efeda2a9f324801dd888f2ed742",
    E10: "63204f22ac165494badc6204bf42cc1d7cf14f264152f7b3ef53054b15e0aab7",
    E11: "8a356ebb7e4730fed264b5e92b6b12248842868c9484fffa45db8115031f7b65",
}
LENGTHS = {E1: 91, E2: 183, E4: 90, E5: 46, E6: 136, E7: 55, E8: 24, E9: 54, E10: 162, E11: 215}

WORDS = ["Dr.", "Lee", "met", "a", "B.", "3.", "12", "x..", "...", "?", "\u0130.", "\u03a3\u03b1\u03c2", "\u00df",
         "\u2167.", "\u0663.", "the", "The", "\u00e9.", "-", "No!", "(dr.)", "U.S.A.", "end.", "\u548c", "\u01c5",
         "It", "rained.", "I.", "7", "inc."]


def sha(data):
    return hashlib.sha256(data).hexdigest()


def written(pairs):
    """A record written here, apart from the library's writer."""
    return b"".join(f"{n} {len(v.encode())}\n".encode() + v.encode() + b"\n" for n, v in pairs)


def fields(data):
    out, at = [], 0
    while at < len(data):
        space = data.index(b" ", at)
        lf = data.index(b"\n", space)
        n = int(data[space + 1:lf])
        out.append((data[at:space].decode(), data[lf + 1:lf + 1 + n].decode()))
        at = lf + 2 + n
    return out


def texts_of(rng, texts=5, tokens=14):
    return [" ".join(rng.choice(WORDS) for _ in range(rng.randrange(tokens + 1))) for _ in range(texts)]


class Examples(unittest.TestCase):
    def setUp(self):
        self.splitter = Splitter.read(SPLITTER)

    def test_the_examples_are_these_bytes_and_these_digests(self):
        for data, digest in DIGESTS.items():
            self.assertEqual(len(data), LENGTHS[data])
            self.assertEqual(sha(data), digest)
        fold = PunktFold(self.splitter)
        self.assertEqual((punkt_fold_bytes(fold), punkt_fold_digest(fold)), (E1, DIGESTS[E1]))
        fold.add("Dr. Lee met Dr. Kay. It rained.")
        self.assertEqual((punkt_fold_bytes(fold), punkt_fold_digest(fold)), (E2, DIGESTS[E2]))
        self.assertIsInstance(punkt_fold_bytes(fold), bytes)
        self.assertIsInstance(punkt_fold_read(E2), PunktFold)
        context = PunktContextFold(self.splitter, ["inc"])
        self.assertEqual((punkt_context_fold_bytes(context), punkt_context_fold_digest(context)), (E10, DIGESTS[E10]))
        read = punkt_context_fold_read(E11)
        self.assertIsInstance(read, PunktContextFold)
        self.assertEqual((punkt_context_fold_bytes(read), punkt_context_fold_digest(read)), (E11, DIGESTS[E11]))
        self.assertEqual((read.tokens, read.sure, read.distinct, read.pairs), (5, 1, 2, 1))
        self.assertEqual((read.counts("the"), read.counts("7")), ((2, 1), (1, 0)))
        read.result()
        c = Collection()
        self.assertEqual((collection_bytes(c), collection_digest(c)), (E5, DIGESTS[E5]))
        for d in ([0, 1, 1], [1, 2], [2, 2, 3]):
            c.add(d)
        self.assertEqual((collection_bytes(c), collection_digest(c)), (E4, DIGESTS[E4]))
        self.assertIsInstance(collection_read(E4), Collection)
        rows = Rows(3, [(0, 1, 2), (0, 2, 1), (1, 0, 5)])
        self.assertEqual((rows_record(rows), rows_digest(rows)), (E7, DIGESTS[E7]))
        self.assertIsInstance(rows_read(E7), Rows)
        self.assertEqual((rows_record(Rows(0, [])), rows_digest(Rows(0, []))), (E8, DIGESTS[E8]))
        most = Rows(1, [(0, 0, MOST)])
        self.assertEqual((rows_record(most), rows_digest(most)), (E9, DIGESTS[E9]))
        self.assertEqual(rows_read(E9).total(0), MOST)
        weighted = Rows.from_weights(3, [(0, 1, 1), (0, 2, Fraction(1, 2)), (1, 0, 1)])
        self.assertEqual(rows_record(weighted), written([("record", "rows"), ("nodes", "3"), ("row", "1 2 2 1"),
                                                         ("row", "0 1"), ("row", "")]))
        self.assertEqual(rows_digest(weighted), "b5f8d9f39fe6f5577c9d4e8e34f91c37fbc2e95a7b41c23715704d33e8fc92af")
        # The bytes the rows hold are still a number.
        self.assertIsInstance(rows.bytes, int)
        self.assertEqual(rows_read(E7).bytes, rows.bytes)

    def test_the_ends_of_the_whole_numbers(self):
        most = 2**127 - 1
        fold = PunktFold(self.splitter, Fraction(1, most), most)
        fold.add_counts("a", MOST, 0)
        data = punkt_fold_bytes(fold)
        self.assertEqual(data, written([
            ("record", "punkt-fold"), ("stop", "."), ("alternative", f"1/{most}"), ("threshold", str(most)),
            ("tokens", str(MOST)), ("periods", str(MOST)), ("type", f"{MOST} 0 a")]))
        self.assertEqual((len(data), punkt_fold_digest(fold)),
                         (236, "fa1fed082be81ac86c27ac632d9e3328f9bbdd5dd340490b78ee7ecef4e3874f"))
        read = punkt_fold_read(data)
        self.assertEqual((read.tokens, punkt_fold_bytes(read)), (MOST, data))
        for more in (lambda: read.add("a."), lambda: read.add_counts("b", 1, 0), lambda: read.add_tokens(1),
                     lambda: read.merge(fold)):
            with self.assertRaises(Overflow):
                more()
        self.assertEqual(punkt_fold_bytes(read), data)
        try:
            read.result()
        except Overflow:
            pass
        least = PunktFold(self.splitter, Fraction(1, 2), -most)
        self.assertEqual(punkt_fold_bytes(punkt_fold_read(punkt_fold_bytes(least))), punkt_fold_bytes(least))
        self.assertIn(f"threshold 40\n-{most}\n".encode(), punkt_fold_bytes(least))
        # The largest collection: read, and it takes no document more.
        c = collection_read(E6)
        self.assertEqual((c.documents, c.length, c.containing(MOST), c.terms), (MOST, MOST, MOST, 1))
        self.assertEqual((collection_bytes(c), collection_digest(c)), (E6, DIGESTS[E6]))
        one = Collection()
        one.add([MOST])
        for more in (lambda: c.merge(one), lambda: c.add([MOST]), lambda: c.add([])):
            with self.assertRaises(Overflow):
                more()
        self.assertEqual(collection_bytes(c), E6)
        for scored in (lambda: c.bm25([MOST], [MOST], Fraction(6, 5), Fraction(3, 4), 16),
                       lambda: c.bm25([MOST, 0], [MOST, MOST, 0], Fraction(6, 5), Fraction(3, 4), 62),
                       lambda: c.rank([MOST], [[MOST]], Fraction(6, 5), Fraction(3, 4), 16, 1)):
            try:
                scored()
            except (Overflow, OutsideDomain):
                pass
        self.assertEqual(rows_read(E9).share(0, 0), 1)
        # The token stage at the end of u64.
        pairs = fields(E11)
        half = str(2**63 - 1)
        pairs[7:13] = [("tokens", str(MOST)), ("sure", str(MOST)), ("number", f"{half} {half} 0"),
                       ("type", "1 0 2 a"), ("type", f"{half} {half} 15 the"), ("pair", f"{half} ##number## the")]
        data = written(pairs)
        read = punkt_context_fold_read(data)
        self.assertEqual((read.tokens, read.sure, punkt_context_fold_bytes(read)), (MOST, MOST, data))
        for more in (lambda: read.add("a the. The"), lambda: read.merge(punkt_context_fold_read(data))):
            with self.assertRaises(Overflow):
                more()
        self.assertEqual(punkt_context_fold_bytes(read), data)
        self.assertEqual(read.result().tokens, MOST)
        # Where a ratio leaves i128, past the 2^63 tokens below which result says it never does:
        # the number token twice, once after each of two sure boundaries, among all the tokens
        # there can be. One token fewer, and every count the same, the ratio is decided.
        def result(tokens):
            return punkt_context_fold_read(written([
                ("record", "punkt-context-fold"), ("stop", "."), ("terminators", "."), ("abbreviations", ""),
                ("collocation", "197/25"), ("starter", "30"), ("ordinals", "yes"), ("tokens", str(tokens)),
                ("sure", "2"), ("number", "2 1 2")])).result()
        with self.assertRaises(Overflow) as refused:
            result(MOST)
        self.assertEqual((str(refused.exception), refused.exception.operation),
                         ("Punkt's token stage would overflow", "Punkt's token stage"))
        for tokens in (2**63 - 1, 2**63, MOST - 1):
            self.assertEqual(result(tokens).tokens, tokens)


class HandOver(unittest.TestCase):
    def setUp(self):
        self.splitter = Splitter.read(SPLITTER)

    def test_a_type_whose_lower_case_ends_in_the_full_stop_is_read_back(self):
        # The lower case of a dotted capital I is an i and a combining dot. Where that dot is the full stop, a fold
        # holds a type that ends in the full stop, and its own bytes are read back.
        dotted = Splitter.read(SPLITTER.replace("terminators . ! ?", "terminators \u0307 . ! ?"))
        texts = ["\u0130 met \u0130\u0307 here.", "It rained on \u0130\u0307"]
        whole, begun = PunktFold(dotted), PunktFold(dotted)
        for text in texts:
            whole.add(text)
        begun.add(texts[0])
        self.assertIn("type 7\n2 1 i\u0307\n".encode(), punkt_fold_bytes(whole))
        with self.assertRaises(OutsideDomain):
            whole.add_counts("i\u0307", 1, 0)
        carried = punkt_fold_read(punkt_fold_bytes(begun))
        carried.add(texts[1])
        self.assertEqual(punkt_fold_bytes(carried), punkt_fold_bytes(whole))
        context = PunktContextFold(dotted, [])
        for text in texts:
            context.add(text)
        data = punkt_context_fold_bytes(context)
        self.assertEqual(punkt_context_fold_bytes(punkt_context_fold_read(data)), data)

    def test_texts_made_to_break_what_read_keeps_are_read_back_gone_on_with_and_merged(self):
        # Every fold here is made by the public calls alone, from texts that try each relation `read` keeps: the
        # numeral's placeholder written out, numerals that are letters, a capital whose lower case ends in a mark,
        # every kind of white space, ellipses and terminators standing alone, single letters, letters outside the
        # first plane and characters that are not seen, under five sets of terminators and with abbreviations.
        texts = [
            "##number## 5 ##number## 7. ##NUMBER## x ##number##. 9 ##number##",
            "\u2167. \u2177 \u3007 \u0663. \u0969 3rd 4. 5. 6 \u2177. x \u2167 y \u3007. z",
            ("\u0130. \u0130 \u0130. Kaya \u0130\u0307 \u0130\u0307. i\u0307 \u0130.\u0307 \u0130\u0307\u0307 "
             "x"),
            "a\xa0b\u2003c.\td\u3000e\x0bf\x0cg\x1ch\x85i. j\u2028k\u2029l\u1680m. n\u180eo",
            "... . ? ! a.. b... c.? d?. e! f.! g?? .a .b. ..c !d ?e. \u2026",
            "A. B. C. D A a. a A A. 5 A. b B. 7. C c. 9 9. A",
            ("\u0391\u03a3 \u0391\u03a3. \u03a3\u0391\u03a3 \u03a3. \u03c3 \u03c2 \u039f\u0394\u039f\u03a3. "
             "\u039f\u03b4\u03cc\u03c2 \xdf \u1e9e. \u1e9e SS ss."),
            "e\u0301. \xc9. \xc9 e\u0301 E\u0301. \u0301a a\u0301\u0301. \u01c5 \u01c6 \u01c4. \u01c5.",
            ("\U0001d518\U0001d52b\U0001d526. \U0001d7d8\U0001d7d9 \U0001d7db. \U0001f600 \U0001f600. "
             "\U0001d400. \U0001d400 \U0001d41a. \U0001d7db"),
            "a\u200db. a\xadb a\u200db a\xadb. A\u200dB. \ufeffx. x\ufeff",
            "3a 3. a3 3a. 3.5 3,5. 1.000.000 1.000.000. \xbd \xbd. \xb2 x\xb2. \u2460. \u2460 \u32bf",
            "",
            "   \n\t  ",
            ". . . .",
            "Dr. Lee met Dr. Kay. It rained. We wrote to Acme Inc. about it. Then A. Lee left ...",
        ]
        for terminators in (". ! ?", "\u0307 . ! ?", "! ? .", "\u3002 . !", "? !"):
            splitter = Splitter.read(SPLITTER.replace("terminators . ! ?", "terminators " + terminators))
            for abbreviations in ([], ["dr", "inc", "a", "3a", "i\u0307x"]):
                for new, write, read, digest in (
                        (lambda: PunktFold(splitter, Fraction(1, 2), Fraction(-7, 3)),
                         punkt_fold_bytes, punkt_fold_read, punkt_fold_digest),
                        (lambda: PunktContextFold(splitter, abbreviations, Fraction(5, 2), 30, False),
                         punkt_context_fold_bytes, punkt_context_fold_read, punkt_context_fold_digest)):
                    whole = new()
                    for text in texts:
                        whole.add(text)
                    for cut in range(len(texts) + 1):
                        at = (terminators, abbreviations, cut)
                        first, rest = new(), new()
                        for text in texts[:cut]:
                            first.add(text)
                        for text in texts[cut:]:
                            rest.add(text)
                        data = write(first)
                        carried, merged = read(data), read(data)
                        self.assertEqual(write(carried), data, at)
                        self.assertEqual(digest(carried), sha(data), at)
                        for text in texts[cut:]:
                            carried.add(text)
                        merged.merge(read(write(rest)))
                        self.assertEqual(digest(carried), digest(whole), at)
                        self.assertEqual(digest(merged), digest(whole), at)

    def test_a_punkt_fold_cut_between_two_texts_goes_on_to_the_same_digest(self):
        begun = PunktFold(self.splitter)
        begun.add("Dr. Lee met Dr. Kay.")
        carried = punkt_fold_read(punkt_fold_bytes(begun))
        carried.add("It rained.")
        self.assertEqual(punkt_fold_digest(carried), DIGESTS[E2])
        rng = random.Random(20261224)
        list_ = ["dr", "inc", "u.s.a"]
        for _ in range(25):
            texts = texts_of(rng)
            whole, whole_context = PunktFold(self.splitter), PunktContextFold(self.splitter, list_)
            for text in texts:
                whole.add(text)
                whole_context.add(text)
            data, context_data = punkt_fold_bytes(whole), punkt_context_fold_bytes(whole_context)
            self.assertEqual(punkt_fold_digest(whole), sha(data))
            self.assertEqual(punkt_context_fold_digest(whole_context), sha(context_data))
            self.assertEqual(punkt_fold_bytes(punkt_fold_read(data)), data)
            self.assertEqual(punkt_context_fold_bytes(punkt_context_fold_read(context_data)), context_data)
            for cut in range(len(texts) + 1):
                first, first_context = PunktFold(self.splitter), PunktContextFold(self.splitter, list_)
                rest, rest_context = PunktFold(self.splitter), PunktContextFold(self.splitter, list_)
                for text in texts[:cut]:
                    first.add(text)
                    first_context.add(text)
                carried = punkt_fold_read(punkt_fold_bytes(first))
                carried_context = punkt_context_fold_read(punkt_context_fold_bytes(first_context))
                for text in texts[cut:]:
                    for fold in (carried, carried_context, rest, rest_context):
                        fold.add(text)
                self.assertEqual(punkt_fold_bytes(carried), data, (texts, cut))
                self.assertEqual(punkt_context_fold_bytes(carried_context), context_data, (texts, cut))
                # Merge after hand-over: both parts read back, then merged.
                merged = punkt_fold_read(punkt_fold_bytes(first))
                merged.merge(punkt_fold_read(punkt_fold_bytes(rest)))
                self.assertEqual(punkt_fold_digest(merged), sha(data), (texts, cut))
                merged = punkt_context_fold_read(punkt_context_fold_bytes(first_context))
                merged.merge(punkt_context_fold_read(punkt_context_fold_bytes(rest_context)))
                self.assertEqual(punkt_context_fold_digest(merged), sha(context_data), (texts, cut))
                self.assertEqual(carried.result().abbreviations(), whole.result().abbreviations())

    def test_a_collection_cut_between_two_documents_goes_on_to_the_same_digest(self):
        rng = random.Random(20261224)
        for _ in range(40):
            docs = [[rng.choice([0, 1, 2, 7, 40, MOST]) for _ in range(rng.randrange(8))] for _ in range(6)]
            whole = Collection()
            for d in docs:
                whole.add(d)
            data = collection_bytes(whole)
            self.assertEqual(collection_digest(whole), sha(data))
            # The bytes are the counts, written from the documents here.
            terms = sorted({t for d in docs for t in d})
            self.assertEqual(data, written([("record", "collection"), ("documents", "6"),
                                            ("length", str(sum(len(d) for d in docs)))]
                                           + [("term", f"{t} {sum(t in d for d in docs)}") for t in terms]))
            for cut in range(len(docs) + 1):
                first, rest = Collection(), Collection()
                for d in docs[:cut]:
                    first.add(d)
                carried = collection_read(collection_bytes(first))
                self.assertEqual(collection_bytes(carried), collection_bytes(first))
                for d in docs[cut:]:
                    carried.add(d)
                    rest.add(d)
                self.assertEqual(collection_digest(carried), sha(data), (docs, cut))
                merged = collection_read(collection_bytes(first))
                merged.merge(collection_read(collection_bytes(rest)))
                self.assertEqual(collection_bytes(merged), data, (docs, cut))
                query = [0, 7, 40]
                self.assertEqual(carried.bm25(query, docs[0], Fraction(6, 5), Fraction(3, 4), 16),
                                 whole.bm25(query, docs[0], Fraction(6, 5), Fraction(3, 4), 16))

    def test_rows_read_back_are_the_rows(self):
        rng = random.Random(20261224)
        seen = {}
        for _ in range(200):
            n = rng.randrange(7)
            edges = [(rng.randrange(n), rng.randrange(n), rng.choice([0, 1, 2, 999, MOST // 64]))
                     for _ in range(rng.randrange(30) if n else 0)]
            rows = Rows(n, edges)
            data = rows_record(rows)
            self.assertEqual(rows_digest(rows), sha(data))
            read = rows_read(data)
            self.assertEqual(rows_record(read), data)
            self.assertEqual((read.nodes, read.edges), (rows.nodes, rows.edges))
            for u in range(n):
                self.assertEqual((read.row(u), read.total(u)), (rows.row(u), rows.total(u)))
                for v in range(n):
                    self.assertEqual(read.share(u, v), rows.share(u, v))
            # The record is the weights, written from the edges here.
            weights = {}
            for a, b, w in edges:
                if w:
                    weights[(a, b)] = weights.get((a, b), 0) + w
            self.assertEqual(data, written([("record", "rows"), ("nodes", str(n))] + [
                ("row", " ".join(f"{b} {w}" for (a, b), w in sorted(weights.items()) if a == u)) for u in range(n)]))
            # Equal rows, equal digests; other rows, other digests.
            self.assertEqual(seen.setdefault(rows_digest(rows), data), data)


class Refusals(unittest.TestCase):
    READS = [
        (punkt_fold_read, punkt_fold_bytes, "a Punkt fold read from bytes", "punkt-fold"),
        (punkt_context_fold_read, punkt_context_fold_bytes, "a Punkt context fold read from bytes", "punkt-context-fold"),
        (collection_read, collection_bytes, "a collection read from bytes", "collection"),
        (rows_read, rows_record, "rows read from bytes", "rows"),
    ]

    def refused(self, read, data, words):
        with self.assertRaises(OutsideDomain) as caught:
            read(data)
        self.assertIn(words, str(caught.exception))
        return caught.exception

    def test_bytes_that_are_not_ledger_fields_or_are_another_kind(self):
        for read, _, operation, kind in self.READS:
            for data in (b"record", b"record 4\nrows", b"record 1\n\xff\n", b"\n"):
                e = self.refused(read, data, "its bytes are not ledger fields")
                self.assertEqual(e.operation, operation)
            for other in (E1, E4, E7, E10):
                if dict(fields(other))["record"] != kind:
                    self.refused(read, other, f"its first field is not `record {kind}`")
            self.refused(read, b"", "it ends where `record` belongs")

    def test_what_each_read_refuses(self):
        def changed(data, at, pair):
            pairs = fields(data)
            pairs[at] = pair
            return written(pairs)

        def more(data, *pairs):
            return written(fields(data) + list(pairs))

        cases = [
            # A field missing, out of place or past the end.
            (collection_read, written(fields(E4)[:2] + fields(E4)[3:]), "`length` belongs"),
            (collection_read, E4 + b"x 1\ny\n", "where the end belongs"),
            (punkt_fold_read, written(fields(E1)[:4] + [fields(E1)[5], fields(E1)[4]]), "`tokens` belongs"),
            (rows_read, E7 + b"x 1\ny\n", "where the end belongs"),
            # A number that does not read, and one that is not the one spelling.
            (collection_read, changed(E5, 1, ("documents", "18446744073709551616")), "`documents` is not a whole number"),
            (punkt_fold_read, changed(E1, 4, ("tokens", "-1")), "`tokens` is not a whole number"),
            (collection_read, changed(E5, 1, ("documents", "00")), "it does not write back to the same bytes"),
            (punkt_fold_read, changed(E1, 3, ("threshold", "6/20")), "it does not write back to the same bytes"),
            (punkt_fold_read, more(changed(changed(E1, 4, ("tokens", "1")), 5, ("periods", "1")), ("type", "1  0 dr")),
             "`type` is not two whole numbers and a word"),
            # Out of order, or twice.
            (collection_read, written(fields(E4)[:3] + [("term", "1 2"), ("term", "0 1")]), "the term 0 is out of order or twice"),
            (punkt_fold_read, more(E2, ("type", "2 0 dr")), "the type `dr` is out of order or twice"),
            # A type of full stops alone, which no call makes.
            (punkt_fold_read, more(changed(changed(E1, 4, ("tokens", "1")), 5, ("periods", "1")), ("type", "1 0 .")),
             "the type `.` is not written as a fold holds a type"),
            (punkt_fold_read, more(changed(changed(E1, 4, ("tokens", "4")), 5, ("periods", "1")), ("type", "1 3 ...")),
             "the type `...` is not written as a fold holds a type"),
            # What a value's own counting keeps.
            (collection_read, written(fields(E4)[:3] + [("term", "0 4")]), "the term 0 is in 4 of 3 documents"),
            (collection_read, changed(E5, 2, ("length", "5")), "`length` is 5 where there is no document"),
            (collection_read, written([("record", "collection"), ("documents", "3"), ("length", "1"), ("term", "0 1"),
                                       ("term", "1 1")]), "`length` is 1; the terms' documents hold at least 2 terms"),
            (punkt_fold_read, more(changed(changed(E1, 4, ("tokens", "1")), 5, ("periods", "1")), ("type", "1 1 a")),
             "`tokens` is 1; the types hold 2 tokens"),
            (punkt_fold_read, more(changed(E1, 4, ("tokens", "1")), ("type", "1 0 a")),
             "`periods` is 0; the types hold 1 tokens with a full stop"),
            (punkt_context_fold_read, changed(E11, 12, ("pair", "2 ##number## the")),
             "the pairs that begin with `##number##` are counted 2 times"),
            (punkt_context_fold_read, changed(E11, 10, ("type", "1 0 16 a")), "`type` is not counts a fold could hold"),
            (punkt_context_fold_read, changed(E11, 10, ("type", "1 0 8 a")), "`type` is not counts a fold could hold"),
            (punkt_context_fold_read, changed(E11, 7, ("tokens", "3")), "`tokens` is 3; the types hold 4 tokens"),
            (punkt_context_fold_read, changed(E11, 8, ("sure", "0")), "`sure` is 0"),
            (punkt_context_fold_read, changed(E11, 12, ("pair", "1 ##number## an")), "names a type the fold does not hold"),
            (punkt_context_fold_read, changed(E11, 2, ("terminators", ". ! ?")), "not in code-point order"),
            (punkt_context_fold_read, changed(E11, 2, ("terminators", "! . a")), "`terminators` is not what a splitter takes"),
            (punkt_context_fold_read, changed(E11, 1, ("stop", ",")), "not among the terminators"),
            (punkt_context_fold_read, changed(E11, 3, ("abbreviations", "Inc")), "is not lower-cased"),
            # A word the fold could not hold.
            (punkt_fold_read, more(changed(changed(E1, 4, ("tokens", "1")), 5, ("periods", "1")), ("type", "1 0 Dr")),
             "the type `Dr` is not written as a fold holds a type"),
            (punkt_fold_read, more(changed(changed(E1, 4, ("tokens", "1")), 5, ("periods", "1")), ("type", "1 0 a b")),
             "is not written as a fold holds a type"),
            (punkt_fold_read, changed(E1, 2, ("alternative", "1")), "not between 0 and 1"),
            (punkt_fold_read, changed(E1, 1, ("stop", "a")), "`stop` is not what a splitter takes"),
            (punkt_context_fold_read, changed(E11, 10, ("type", "1 0 2 12")), "is not written as a fold holds a type"),
            # Rows that do not agree with their count, and a record that does not pay for what it names.
            (rows_read, b"record 4\nrows\nnodes 10\n4294967295\n", "`nodes` is 4294967295; the record holds 0 `row` fields"),
            (rows_read, changed(E8, 1, ("nodes", "4294967296")), "past u32::MAX"),
            (rows_read, written([("record", "rows"), ("nodes", "2"), ("row", "")]), "the record holds 1 `row` fields"),
            (rows_read, written([("record", "rows"), ("nodes", "1"), ("row", "1 1")]), "not below the 1 nodes"),
            (rows_read, written([("record", "rows"), ("nodes", "1"), ("row", "0 0")]), "a weight of 0"),
            (rows_read, written([("record", "rows"), ("nodes", "2"), ("row", "1 1 0 1"), ("row", "")]), "out of order or twice"),
            (rows_read, written([("record", "rows"), ("nodes", "1"), ("row", "0 1 1")]), "is not targets and weights"),
        ]
        for read, data, words in cases:
            with self.subTest(words=words, data=data):
                self.refused(read, data, words)

    def test_a_record_with_two_faults_is_refused_for_the_first_field_at_fault(self):
        # The fields are taken in their order: a field's own fault is named before a later field out of place or a
        # later number that does not read.
        fold = [("record", "punkt-fold"), ("stop", "."), ("alternative", "99/100"), ("threshold", "3/10")]
        cases = [
            (punkt_fold_read, fold + [("tokens", "1"), ("periods", "0"), ("type", "0 1 Dr"), ("x", "y")],
             "the type `Dr` is not written as a fold holds a type"),
            (punkt_fold_read, [fold[0], ("stop", "a")] + fold[2:] + [("tokens", "x"), ("periods", "0")],
             "`stop` is not what a splitter takes"),
            (collection_read, [("record", "collection"), ("documents", "3"), ("length", "8"), ("term", "1 2"),
                               ("term", "0 1"), ("term", "x")], "the term 0 is out of order or twice"),
            (rows_read, [("record", "rows"), ("nodes", "2"), ("row", "5 1"), ("row", "x")],
             "row 0 names the node 5, not below the 2 nodes"),
            (punkt_context_fold_read, [("record", "punkt-context-fold"), ("stop", "."), ("terminators", "! . ?"),
                                       ("abbreviations", "Inc"), ("collocation", "x")],
             "the abbreviation `Inc` is not lower-cased"),
            # What holds across the record is asked last: a later field out of place is named before a sum.
            (collection_read, [("record", "collection"), ("documents", "1"), ("length", "0"), ("term", "0 1"),
                               ("x", "y")], "field 4 is `x` where the end belongs"),
            # A full stop that is a long list is refused as no one character, before a splitter is asked.
            (punkt_fold_read, [fold[0], ("stop", ". " * 50 + ".")] + fold[2:] + [("tokens", "0"), ("periods", "0")],
             "`stop` is not one character"),
            # A pair or a number of more parts than three is refused, however many.
            (punkt_context_fold_read, fields(E11)[:12] + [("pair", " " * 1000)],
             "`pair` is not a count of at least 1 and two types"),
            (punkt_context_fold_read, fields(E11)[:9] + [("number", "1 0 0 0 0")],
             "`number` is not counts a fold could hold"),
        ]
        for read, pairs, reason in cases:
            with self.assertRaises(OutsideDomain) as refused:
                read(written(pairs))
            self.assertIn(reason, str(refused.exception))

    def test_a_record_that_keeps_every_relation_is_read_though_no_text_makes_it(self):
        # What `read` does not prove. Here `a` is counted once, after a sure end, in lower case, and the fact "lower
        # case after a sure end" (8) is not set: no text gives that, and every relation the design lists is kept.
        unmade = E11.replace(b"type 7\n1 0 2 a\ntype 9\n2 1 3 the\n", b"type 7\n1 1 2 a\ntype 9\n2 0 3 the\n")
        self.assertNotEqual(unmade, E11)
        self.assertEqual(punkt_context_fold_bytes(punkt_context_fold_read(unmade)), unmade)
        self.assertEqual(punkt_context_fold_digest(punkt_context_fold_read(unmade)), sha(unmade))

    def test_every_one_byte_change_is_refused_or_reads_to_exactly_the_changed_bytes(self):
        examples = {"punkt-fold": [E1, E2], "punkt-context-fold": [E10, E11], "collection": [E4, E5, E6],
                    "rows": [E7, E8, E9]}
        for read, write, operation, kind in self.READS:
            for example in examples[kind]:
                self.assertEqual(write(read(example)), example)
                for at in range(len(example)):
                    for data in [example[:at]] + [example[:at] + bytes([v]) + example[at + 1:]
                                                  for v in range(256) if v != example[at]]:
                        try:
                            value = read(data)
                        except OutsideDomain as e:
                            self.assertEqual(e.operation, operation)
                        else:
                            self.assertEqual(write(value), data)


def reference():
    """The plain reading of tests/reference/bytes.py, loaded as a file: it is no package and imports no library."""
    spec = importlib.util.spec_from_file_location("reference_bytes", Path(__file__).parent / "reference" / "bytes.py")
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


REF = reference()
KINDS = {
    "punkt-fold": (punkt_fold_read, punkt_fold_bytes, REF.judge_punkt_fold),
    "punkt-context-fold": (punkt_context_fold_read, punkt_context_fold_bytes, REF.judge_punkt_context_fold),
    "collection": (collection_read, collection_bytes, REF.judge_collection),
    "rows": (rows_read, rows_record, REF.judge_rows),
}
ONE_TOKEN = ["a", "a.", "B", "b.", "1.", "x.."]


def runs(items, most):
    """Every sequence of at most `most` of the items."""
    return [list(run) for k in range(most + 1) for run in itertools.product(items, repeat=k)]


class AgainstTheReference(unittest.TestCase):
    """The built package held to a plain reading written apart from it: every small value written as the reading
    writes it, and every record, true or forged, read exactly where the reading says it is a value's."""

    def setUp(self):
        self.splitter = Splitter.read(SPLITTER)

    def judged(self, kind, data):
        """Whether the package reads the bytes; a value read must write back exactly the bytes it was read from."""
        read, write, _ = KINDS[kind]
        try:
            value = read(data)
        except OutsideDomain:
            return False
        self.assertEqual(write(value), data)
        return True

    def test_the_reference_writes_the_examples_and_judges_each_a_value(self):
        third = Fraction(3, 10)
        self.assertEqual(REF.punkt_fold(".", Fraction(99, 100), third, 0, 0, {}), E1)
        types = {"dr": (2, 0), "it": (0, 1), "kay": (1, 0), "lee": (0, 1), "met": (0, 1), "rained": (1, 0)}
        self.assertEqual(REF.punkt_fold(".", Fraction(99, 100), third, 7, 4, types), E2)
        self.assertEqual(REF.collection([[0, 1, 1], [1, 2], [2, 2, 3]]), E4)
        self.assertEqual(REF.collection([]), E5)
        self.assertEqual(REF.collection_record(MOST, MOST, {MOST: MOST}), E6)
        self.assertEqual(REF.rows(3, {(0, 1): 2, (0, 2): 1, (1, 0): 5}), E7)
        self.assertEqual(REF.rows(0, {}), E8)
        self.assertEqual(REF.rows(1, {(0, 0): MOST}), E9)
        self.assertEqual(REF.punkt_context_fold(".", ".!?", ["inc"], Fraction(197, 25), 30, True, 0, 0, (0, 0, 0),
                                                {}, {}), E10)
        self.assertEqual(REF.punkt_context_fold(".", ".!?", [], Fraction(197, 25), 30, False, 5, 1, (1, 0, 0),
                                                {"a": (1, 0, 2), "the": (2, 1, 3)}, {("##number##", "the"): 1}), E11)
        for data, digest in DIGESTS.items():
            self.assertEqual(REF.digest(data), digest)
            kind = REF.fields(data)[0][1]
            # The control: a true record is a value's, by the reading and by the package.
            self.assertIs(KINDS[kind][2](data), True)
            self.assertIs(self.judged(kind, data), True)
            for other in KINDS:
                if other != kind:
                    self.assertIs(KINDS[other][2](data), False)
                    self.assertIs(self.judged(other, data), False)

    def test_every_small_collection_is_written_as_the_reference_writes_it(self):
        documents = runs([0, 1, 2], 3)
        self.assertEqual(len(documents), 40)
        sequences = runs(range(40), 3)
        self.assertEqual(len(sequences), 65641)
        seen = {}
        for sequence in sequences:
            whole = Collection()
            for d in sequence:
                whole.add(documents[d])
            data = collection_bytes(whole)
            self.assertEqual(data, REF.collection([documents[d] for d in sequence]))
            self.assertIs(REF.judge_collection(data), True)
            read = collection_read(data)
            self.assertEqual(read, whole)
            self.assertEqual(collection_bytes(read), data)
            self.assertEqual(collection_digest(whole), REF.digest(data))
            # One form: equal values and equal bytes go together.
            seen.setdefault(data, whole)
            self.assertEqual(seen[data], whole)
            for cut in range(len(sequence) + 1):
                first = Collection()
                for d in sequence[:cut]:
                    first.add(documents[d])
                carried = collection_read(collection_bytes(first))
                for d in sequence[cut:]:
                    carried.add(documents[d])
                self.assertEqual(collection_bytes(carried), data)

    def test_every_small_graph_is_written_as_the_reference_writes_it(self):
        digests, values = set(), 0
        for n in range(4):
            places = [(u, v) for u in range(n) for v in range(n)]
            for weights in itertools.product(range(3), repeat=len(places)):
                held = {place: w for place, w in zip(places, weights) if w}
                rows = Rows(n, [(u, v, w) for (u, v), w in held.items()])
                data = rows_record(rows)
                self.assertEqual(data, REF.rows(n, held))
                read = rows_read(data)
                self.assertEqual(read, rows)
                self.assertEqual(rows_record(read), data)
                self.assertEqual(rows_digest(rows), REF.digest(data))
                digests.add(rows_digest(rows))
                values += 1
        self.assertEqual(values, 19768)
        self.assertEqual(len(digests), 19768)

    def test_every_small_run_of_texts_is_written_read_and_gone_on_with(self):
        sequences = runs(ONE_TOKEN, 4)
        self.assertEqual(len(sequences), 1555)
        for sequence in sequences:
            for make, write, read, judge in (
                (lambda: PunktFold(self.splitter), punkt_fold_bytes, punkt_fold_read, REF.judge_punkt_fold),
                (lambda: PunktContextFold(self.splitter, ["b"]), punkt_context_fold_bytes, punkt_context_fold_read,
                 REF.judge_punkt_context_fold),
            ):
                whole = make()
                for text in sequence:
                    whole.add(text)
                data = write(whole)
                self.assertIs(judge(data), True, data)
                self.assertEqual(write(read(data)), data)
                for cut in range(len(sequence) + 1):
                    first = make()
                    for text in sequence[:cut]:
                        first.add(text)
                    carried = read(write(first))
                    for text in sequence[cut:]:
                        carried.add(text)
                    self.assertEqual(write(carried), data)
                # The same tokens as one text: written, judged and read back.
                one = make()
                one.add(" ".join(sequence))
                joined = write(one)
                self.assertIs(judge(joined), True, joined)
                self.assertEqual(write(read(joined)), joined)
            # The type fold's record says what the fold itself reports.
            fold = PunktFold(self.splitter)
            fold.add(" ".join(sequence))
            result = fold.result()
            record = REF.fields(punkt_fold_bytes(fold))
            named = dict(record[:6])
            self.assertEqual((int(named["tokens"]), int(named["periods"])), (result.tokens, result.periods))
            self.assertEqual((Fraction(named["alternative"]), Fraction(named["threshold"])),
                             (result.alternative, result.threshold))
            held = {v.split(" ", 2)[2]: tuple(map(int, v.split(" ", 2)[:2])) for n, v in record if n == "type"}
            self.assertEqual(len(held), fold.distinct)
            for t in result.types:
                self.assertEqual(held[t.word], (t.with_period, t.without_period))
            # The context fold's record says what the fold itself reports.
            context = PunktContextFold(self.splitter, ["b"])
            context.add(" ".join(sequence))
            record = REF.fields(punkt_context_fold_bytes(context))
            named = dict(record[:10])
            self.assertEqual((int(named["tokens"]), int(named["sure"])), (context.tokens, context.sure))
            held = [v.split(" ", 3) for n, v in record if n == "type"]
            self.assertEqual(len(held), context.distinct)
            self.assertEqual(sum(1 for n, _ in record if n == "pair"), context.pairs)
            for count, after, _, word in held:
                self.assertEqual(context.counts(word), (int(count), int(after)))

    def test_every_small_run_of_counts_is_written_as_the_reference_writes_it(self):
        # A type fold made of counts alone is plain counting: counts added to a type, to the full stops and to the
        # tokens, and tokens added that are no type. Every run of at most three such steps.
        steps = [("counts", w, i, j) for w in "ab" for i in range(3) for j in range(3)] + [("tokens", k) for k in (0, 1, 3)]
        sequences = runs(steps, 3)
        self.assertEqual(len(sequences), 9724)
        third = Fraction(1, 3)
        for sequence in sequences:
            fold = PunktFold(self.splitter, third, Fraction(-7, 2))
            tokens, periods, types = 0, 0, {}
            for step in sequence:
                if step[0] == "counts":
                    _, word, i, j = step
                    fold.add_counts(word, i, j)
                    before = types.get(word, (0, 0))
                    types[word] = (before[0] + i, before[1] + j)
                    tokens, periods = tokens + i + j, periods + i
                else:
                    fold.add_tokens(step[1])
                    tokens += step[1]
            data = punkt_fold_bytes(fold)
            self.assertEqual(data, REF.punkt_fold(".", third, Fraction(-7, 2), tokens, periods, types))
            self.assertIs(REF.judge_punkt_fold(data), True)
            self.assertEqual(punkt_fold_bytes(punkt_fold_read(data)), data)
            self.assertEqual(punkt_fold_digest(fold), REF.digest(data))

    def test_every_one_byte_change_is_judged_as_the_reference_judges_it(self):
        undecided = 0
        for data in (E1, E2, E4, E5, E6, E7, E8, E9, E10, E11):
            kind = REF.fields(data)[0][1]
            judge = KINDS[kind][2]
            self.assertIs(judge(data), True)
            self.assertIs(self.judged(kind, data), True)
            for at in range(len(data)):
                for byte in range(256):
                    if byte == data[at]:
                        continue
                    forged = data[:at] + bytes([byte]) + data[at + 1:]
                    expected = judge(forged)
                    if expected is None:
                        undecided += 1
                        continue
                    self.assertIs(self.judged(kind, forged), expected, (forged, expected))
            # Cut short at every length: a value's only where the cut leaves a whole record that keeps every
            # relation (a collection less its last terms is one).
            for length in range(len(data)):
                self.assertIs(self.judged(kind, data[:length]), judge(data[:length]), data[:length])
        # The reading leaves undecided only a full stop or a terminator that is no plain mark.
        self.assertLess(undecided, 2000)

    def forgeries(self, rng, record):
        """Records one step from a true one: a field dropped, written twice or moved, a number moved by one or to
        an end, a word changed. Each is written with its true lengths, so only its meaning is forged."""
        f = list(record)
        at = rng.randrange(len(f))
        step = rng.randrange(6)
        if step == 0:
            del f[at]
        elif step == 1:
            f.insert(at, f[at])
        elif step == 2 and at + 1 < len(f):
            f[at], f[at + 1] = f[at + 1], f[at]
        else:
            name, value = f[at]
            parts = value.split(" ")
            part = rng.randrange(len(parts))
            if parts[part].isdigit():
                v = int(parts[part])
                parts[part] = rng.choice([str(v + 1), str(max(v - 1, 0)), "0", "1", str(MOST), str(MOST + 1),
                                          "0" + parts[part], "", str(v + 2), "15", "16", "8", "4", "2"])
            else:
                parts[part] = rng.choice([parts[part].upper(), parts[part] + " ", "", "##number##", "7", "the",
                                          parts[part] + ".", "a", "zz", "\u0130", " " + parts[part], "no", "-1/2"])
            f[at] = (name, " ".join(parts))
        return REF.written(f)

    def test_forged_records_are_judged_as_the_reference_judges_them(self):
        rng = random.Random(20261224)
        true = [E1, E2, E4, E6, E7, E9, E10, E11]
        for _ in range(12):
            fold, context, c = PunktFold(self.splitter), PunktContextFold(self.splitter, ["dr", "inc"]), Collection()
            for text in texts_of(rng):
                fold.add(text)
                context.add(text)
                c.add([rng.randrange(6) for _ in range(rng.randrange(7))])
            n = rng.randrange(1, 5)
            rows = Rows(n, [(u, v, rng.randrange(1, 4)) for u in range(n) for v in range(n) if rng.randrange(2)])
            true += [punkt_fold_bytes(fold), punkt_context_fold_bytes(context), collection_bytes(c), rows_record(rows)]
        refused = read = 0
        for data in true:
            record = REF.fields(data)
            kind = record[0][1]
            judge = KINDS[kind][2]
            # The control: the true record is a value's.
            self.assertIs(judge(data), True, data)
            self.assertIs(self.judged(kind, data), True)
            for _ in range(600):
                forged = self.forgeries(rng, record)
                expected = judge(forged)
                if expected is None:
                    continue
                self.assertIs(self.judged(kind, forged), expected, (forged, expected))
                refused += expected is False
                read += expected is True
        # Both answers are met many times: the comparison is not of refusals alone.
        self.assertGreater(refused, 5000)
        self.assertGreater(read, 500)


if __name__ == "__main__":
    unittest.main()
