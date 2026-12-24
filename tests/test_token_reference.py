"""The token module against a plain reference written apart (`tests/reference/token.py`, standard library only).

Three kinds of test, each on the built package as a black box. Every small input, with the reference's answer and
its bytes beside the package's. Forged answers: every tiling of a small text under every label is shown to each
checker, which must accept the true one and no other, and bytes built by the reference are read back by the
package, which must accept exactly what is the form of a value. And values read from forged bytes, asked every
question they answer: none may fail in any way but a typed refusal.
"""
import importlib.util
import itertools
import struct
import unittest
from pathlib import Path

from fastwsp import OutsideDomain, Refused
from fastwsp.ground.lex import Splitter
from fastwsp.ground.span import UnitIndex
from fastwsp.ground.token import (
    NameRules,
    Tokens,
    check_name,
    check_sentences,
    check_words,
    name,
    name_words,
    sentences,
    words,
)

_spec = importlib.util.spec_from_file_location("token_reference", Path(__file__).parent / "reference" / "token.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

S_TEXT = ("splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations dr\ninitials yes\n"
          "list-markers -\napostrophes ' ’\njoiners . ,")
N_TEXT = "names\nseparators _ - .\ncuts l|U U|Ul a|9 9|a"
BARE_TEXT = "names\nseparators\ncuts"
TWICE_TEXT = "names\nseparators _\ncuts l|U a|U x|9"  # two rules hold between a small letter and a capital
S = Splitter.read(S_TEXT)
N = NameRules.read(N_TEXT)
U64 = 2**64 - 1


def texts(alphabet, longest):
    for n in range(longest + 1):
        for letters in itertools.product(alphabet, repeat=n):
            yield "".join(letters)


def size(text):
    return len(text.encode("utf-8"))


def form(text, pieces, unit="byte"):
    return ref.tokens_bytes(unit, size(text), pieces)


def triples(tokens):
    return [(p.start, p.end, p.label) for p in tokens.pieces()]


class EverySmallInput(unittest.TestCase):
    def test_the_reference_gives_the_worked_digests(self):
        """The reference is held to the worked values first, so that agreement with it means something."""
        worked = [
            (ref.words(S_TEXT, "It's 2.5 m."), "It's 2.5 m.",
             "3005040053a748a721dd88cd517e1bdb20eccd274501aeec2ea3ae4b2f22d659"),
            (ref.words(S_TEXT, ""), "", "dc955754c488912be4d3cb5a6ff0994022fb62facfc3b8d561279a06b270d42a"),
            (ref.words(S_TEXT, "'a''b 1..2"), "'a''b 1..2",
             "b5ca64cd71ebcfa25e7eafeb207b0f1433db8fbe01d47926e38760d54db0151a"),
            (ref.words(S_TEXT, "café n’est 1,000.5x"), "café n’est 1,000.5x",
             "02119816329ce17d5237275594fb14a3176d0155eee268de52b9ec9d0ed4ad76"),
            (ref.name(N_TEXT, "HTTPServer2Go"), "HTTPServer2Go",
             "2ed1720ad2acf0b29b30da4aa9d362d25c1bca3b20ea71056f76d78733e3a9d4"),
            (ref.name(N_TEXT, "x86_64"), "x86_64", "26830cbddc4813062812b38468a3fcf73851d971fa23dd66aa5b405ab22431d4"),
            (ref.name(N_TEXT, "étéChaud"), "étéChaud",
             "52fe8d227ce52225230507b85ef561e454ff89c1f9bccf547cab431a7d80f52c"),
        ]
        for pieces, text, digest in worked:
            self.assertEqual(ref.digest(form(text, pieces)), digest, text)
        text = "Dr. Lee came. It rained!\nDid it?\n\n- one item. Two.\n"
        pieces = ref.sentences(S.split(text).paragraphs(), text)
        self.assertEqual(ref.digest(form(text, pieces)),
                         "1e25578b323bbf8c8a4e8a1d644aea41debfbb3a33c4b29f478ac6880000c4f0")
        self.assertEqual(len(N_TEXT.encode("utf-8")), 44)
        self.assertEqual(ref.digest(N_TEXT.encode("utf-8")), N.digest())

    def test_every_short_text_has_the_reference_words_and_sentences(self):
        seen = 0
        for alphabet, longest in (("aA.-1 \n", 5), ("a.D \t\r\n", 5), ("a1'.A \n", 5), ("a1,.’ ", 4)):
            for text in texts(alphabet, longest):
                seen += 1
                w = words(S, text)
                want = ref.words(S_TEXT, text)
                self.assertEqual(w.bytes(), form(text, want), repr(text))
                self.assertEqual([ref.word_text(S_TEXT, text, p) for p in want if p[2]], S.words(text), repr(text))
                self.assertTrue(check_words(S, text, w), repr(text))
                paragraphs = S.split(text).paragraphs()
                s = sentences(S, text)
                wanted = ref.sentences(paragraphs, text)
                self.assertEqual(s.bytes(), form(text, wanted), repr(text))
                self.assertTrue(check_sentences(S, text, s), repr(text))
                data = text.encode("utf-8")
                flat = [(sentence, k + 1) for k, paragraph in enumerate(paragraphs) for sentence in paragraph]
                self.assertEqual([(ref.squeeze(data[a:b].decode("utf-8")), label) for a, b, label in wanted if label],
                                 flat, repr(text))
                for a, b, label in wanted:  # a gap is white space alone, a sentence starts and ends on none
                    piece = data[a:b].decode("utf-8")
                    if label:
                        self.assertFalse(ref.is_white(piece[0]) or ref.is_white(piece[-1]), repr(text))
                    else:
                        self.assertTrue(all(ref.is_white(c) for c in piece), repr(text))
                for a, b, label in want:  # a word lies in one sentence, found by its offsets
                    if label:
                        self.assertEqual(s.at(a), s.at(b - 1), repr(text))
                        self.assertNotEqual(wanted[s.at(a)][2], ref.GAP, repr(text))
        self.assertEqual(seen, 3 * 19608 + 1555)

    def test_the_piece_at_an_offset_is_the_reference_s(self):
        for text in texts("a1. é", 4):
            for value, pieces in ((words(S, text), ref.words(S_TEXT, text)),
                                  (name(N, text), ref.name(N_TEXT, text))):
                self.assertEqual(triples(value), pieces, repr(text))
                self.assertEqual(value.tokens(), [p for p in value.pieces() if p.label != ref.GAP])
                for offset in range(size(text) + 2):
                    self.assertEqual(value.at(offset), ref.at(pieces, offset), (text, offset))
                self.assertIsNone(value.piece(len(pieces)))
                self.assertEqual((value.count, value.length, value.unit), (len(pieces), size(text), "byte"))

    def test_every_short_name_is_cut_as_the_reference_cuts_it(self):
        seen = 0
        for table_text in (N_TEXT, BARE_TEXT, TWICE_TEXT):
            table = NameRules.read(table_text)
            self.assertEqual(table.text(), table_text)
            self.assertEqual((table.separators(), [table.cut(k) for k in range(table.cuts)]),
                             ref.read_rules(table_text))
            for text in texts("aA1_-", 6):
                seen += 1
                value = name(table, text)
                want = ref.name(table_text, text)
                self.assertEqual(value.bytes(), form(text, want), (table_text, text))
                self.assertEqual(name_words(text, value), ref.name_words(text, want), (table_text, text))
                self.assertTrue(check_name(table, text, value), (table_text, text))
                if table_text == BARE_TEXT and text:
                    self.assertEqual(want, [(0, len(text), ref.NAME_START)])
        self.assertEqual(seen, 3 * 19531)

    def test_the_pieces_in_another_unit_are_the_reference_s(self):
        for text in texts("aé€😀 1", 4):
            index = UnitIndex(text, 2)
            pieces = ref.words(S_TEXT, text)
            value = words(S, text)
            for unit in ref.UNITS:
                length, moved = ref.convert(text, pieces, unit)
                there = value.convert(text, index, unit)
                self.assertEqual(there.bytes(), ref.tokens_bytes(unit, length, moved), (text, unit))
                self.assertEqual(there.convert(text, index, "byte"), value, (text, unit))


class ForgedAnswers(unittest.TestCase):
    def only_the_true_one(self, check, text, true, labels):
        refused = 0
        for pieces in ref.tilings(size(text), labels):
            answer = Tokens.read(form(text, pieces))
            if pieces == true:
                self.assertTrue(check(answer), (text, pieces))  # the control: the true answer passes
            else:
                refused += 1
                self.assertFalse(check(answer), (text, pieces, true))
        for unit in ("scalar", "utf16"):  # the same numbers called another unit
            if text:
                refused += 1
                self.assertFalse(check(Tokens.read(form(text, true, unit))), (text, unit))
        longer = true[:-1] + [(true[-1][0], true[-1][1] + 1, true[-1][2])] if true else [(0, 1, 1)]
        refused += 1  # the true pieces over a length one more
        self.assertFalse(check(Tokens.read(ref.tokens_bytes("byte", size(text) + 1, longer))), (text, longer))
        return refused

    def test_a_checker_of_words_accepts_the_true_tiling_and_no_other(self):
        refused = 0
        for alphabet, longest in (("a1'. ", 4), ("é1 ", 2)):
            for text in texts(alphabet, longest):
                true = ref.words(S_TEXT, text)
                refused += self.only_the_true_one(lambda v, t=text: check_words(S, t, v), text, true, (0, 1, 2, 3))
        self.assertEqual(refused, 286_859)

    def test_a_checker_of_sentences_accepts_the_true_tiling_and_no_other(self):
        refused = 0
        for alphabet, longest in (("a. \n", 4), ("é. ", 2)):
            for text in texts(alphabet, longest):
                true = ref.sentences(S.split(text).paragraphs(), text)
                refused += self.only_the_true_one(lambda v, t=text: check_sentences(S, t, v), text, true,
                                                  (0, 1, 2, 3))
        self.assertEqual(refused, 119_369)

    def test_a_checker_of_names_accepts_the_true_tiling_and_no_other(self):
        refused = 0
        for table_text, alphabet, longest in ((N_TEXT, "aA1_", 3), (TWICE_TEXT, "aA1_", 3), (BARE_TEXT, "aA_", 3),
                                              (N_TEXT, "éÉ_", 2)):
            table = NameRules.read(table_text)
            for text in texts(alphabet, longest):
                true = ref.name(table_text, text)
                refused += self.only_the_true_one(lambda v, t=text, r=table: check_name(r, t, v), text, true,
                                                  range(0, 7))
        self.assertEqual(refused, 85_429)

    def test_a_cut_named_by_a_later_rule_that_also_holds_is_refused(self):
        table = NameRules.read(TWICE_TEXT)
        self.assertEqual(triples(name(table, "fooBar")), [(0, 3, 1), (3, 6, 2)])
        self.assertTrue(check_name(table, "fooBar", Tokens.read(form("fooBar", [(0, 3, 1), (3, 6, 2)]))))
        for label in (1, 3, 4, 5, 2**32 - 1):  # no cut, the later rule that holds, one that does not, none at all
            self.assertFalse(check_name(table, "fooBar", Tokens.read(form("fooBar", [(0, 3, 1), (3, 6, label)]))))


class ForgedBytes(unittest.TestCase):
    TEXT = "It's 2.5 m."

    def ask_everything(self, value):
        """Every question a value answers; each may refuse, by a typed refusal only."""
        pieces = triples(value)
        self.assertEqual(len(pieces), value.count)
        self.assertEqual(value.digest(), ref.digest(value.bytes()))
        for offset in (0, 1, value.length - 1, value.length, U64):
            if 0 <= offset:
                self.assertEqual(value.at(offset), ref.at(pieces, offset))
        for check in (check_words, check_sentences):
            self.assertIn(check(S, self.TEXT, value), (True, False))
        self.assertIn(check_name(N, self.TEXT, value), (True, False))
        for ask in (lambda: name_words(self.TEXT, value),
                    lambda: value.convert(self.TEXT, UnitIndex(self.TEXT, 1), "utf16")):
            try:
                ask()
            except Refused:
                pass

    def test_a_reader_accepts_the_form_of_a_value_and_nothing_else(self):
        true = form(self.TEXT, ref.words(S_TEXT, self.TEXT))
        self.assertEqual(len(true), 103)
        self.assertEqual(Tokens.read(true), words(S, self.TEXT))
        accepted = refused = 0
        forged = [true[:n] for n in range(len(true))] + [true + b"\x00", true + true[31:]]
        for at in range(len(true)):
            for byte in {0, 1, 2, 3, 0x7F, 0xFF, (true[at] + 1) % 256, (true[at] - 1) % 256} - {true[at]}:
                forged.append(true[:at] + bytes([byte]) + true[at + 1:])
        for data in forged:
            if ref.valid_bytes(data):
                accepted += 1
                value = Tokens.read(data)
                self.assertEqual(value.bytes(), data)
                self.ask_everything(value)
            else:
                refused += 1
                with self.assertRaises(OutsideDomain, msg=data.hex()):
                    Tokens.read(data)
        self.assertGreater(accepted, 50)
        self.assertGreater(refused, 500)

    def test_counts_and_ends_at_the_largest_whole_numbers(self):
        body = struct.pack("<QI", 11, 1)
        for count in (2**62 + 1, 2**63, U64, ref.MAX_PIECES + 1, 2):  # a count the bytes do not hold
            data = ref.HEADER + b"\x00" + struct.pack("<QQ", 11, count) + body
            self.assertFalse(ref.valid_bytes(data))
            with self.assertRaises(OutsideDomain):
                Tokens.read(data)
        for pieces in ([(0, U64, 1)], [(0, 2**63, 0), (2**63, U64, 2**32 - 1)], [(0, U64 - 1, 1), (U64 - 1, U64, 0)]):
            data = ref.tokens_bytes("byte", U64, pieces)
            self.assertTrue(ref.valid_bytes(data))
            value = Tokens.read(data)
            self.assertEqual((value.bytes(), value.length, triples(value)), (data, U64, pieces))
            self.assertEqual(value.at(U64 - 1), len(pieces) - 1)
            self.assertIsNone(value.at(U64))
            self.ask_everything(value)
            with self.assertRaises(OutsideDomain):
                name_words(self.TEXT, value)
            with self.assertRaises(Refused):
                value.convert(self.TEXT, UnitIndex(self.TEXT, 1), "scalar")
        for data in (ref.tokens_bytes("byte", U64, [(0, U64, 0), (U64, U64, 0)]),  # an empty piece at the top
                     ref.tokens_bytes("byte", 0, [(0, U64, 1), (U64, 0, 1)])):     # an end that comes back to 0
            self.assertFalse(ref.valid_bytes(data))
            with self.assertRaises(OutsideDomain):
                Tokens.read(data)


if __name__ == "__main__":
    unittest.main()
