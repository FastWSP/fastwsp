"""The token module from Python (TOKEN-SPAN, TOKEN-NAMES): words and sentences as offsets that tile the text, and an
identifier cut into words by a delivered rule table.

The worked values are those of the crate's own tests and of the npm package's, digest for digest, so the three
languages are held to the same bytes. The laws are checked against what the splitter itself gives as text and against
Python's own slicing, on every short text over a small alphabet. The labels are the crate's constants: a gap is 0, a
word 1 and a number 2; the first word of a name is 1 and a word begun by cut rule k is 2 + k.
"""
import hashlib
import itertools
import unittest

from fastwsp import GrammarError, OutsideDomain, Overflow, Refused
from fastwsp.ground.lex import Splitter
from fastwsp.ground.span import Span, UnitIndex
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

S_TEXT = ("splitter\nterminators . ! ?\nclosers \" ' )\nopeners \" ' (\nabbreviations dr\ninitials yes\n"
          "list-markers -\napostrophes ' ’\njoiners . ,")
N_TEXT = "names\nseparators _ - .\ncuts l|U U|Ul a|9 9|a"
S = Splitter.read(S_TEXT)
N = NameRules.read(N_TEXT)
GAP, WORD, NUMBER, NAME_START, NAME_CUT = 0, 1, 2, 1, 2
I128_MAX, I128_MIN = 2**127 - 1, -(2**127)
EMPTY = "dc955754c488912be4d3cb5a6ff0994022fb62facfc3b8d561279a06b270d42a"
WHITE = " \t\r\n"


def shown(tokens):
    return " ".join(f"{p.start}..{p.end}:{p.label}" for p in tokens.pieces())


def made(unit, length, *triples):
    return Tokens(unit, length, [Span(*t) for t in triples])


def cut(text, spans):
    """The text of each span, the offsets being bytes of UTF-8."""
    data = text.encode("utf-8")
    return [data[p.start:p.end].decode("utf-8") for p in spans]


def squeezed(text):
    """A text with every run of white space that holds a line break as one space, written here from the rule."""
    out, i = [], 0
    while i < len(text):
        j = i
        while j < len(text) and text[j] in WHITE:
            j += 1
        if j == i:
            out.append(text[i])
            i += 1
        else:
            out.append(" " if set(text[i:j]) & {"\n", "\r"} else text[i:j])
            i = j
    return "".join(out)


def tiles(case, tokens, text):
    """The tiling laws: no piece empty, each starting where the one before ends, from 0 to the length; no two gaps
    side by side; and each piece found again by `piece` and by `at`."""
    size = len(text.encode("utf-8"))
    pieces = tokens.pieces()
    case.assertEqual((tokens.unit, tokens.length, tokens.count), ("byte", size, len(pieces)))
    at = 0
    for i, p in enumerate(pieces):
        case.assertEqual(p.start, at)
        case.assertGreater(p.end, p.start)
        case.assertFalse(i and p.label == GAP and pieces[i - 1].label == GAP)
        case.assertEqual((tokens.piece(i), tokens.at(p.start), tokens.at(p.end - 1)), (p, i, i))
        at = p.end
    case.assertEqual(at, size)
    case.assertEqual("".join(cut(text, pieces)), text)
    case.assertEqual((tokens.piece(len(pieces)), tokens.at(size)), (None, None))
    case.assertEqual(tokens.tokens(), [p for p in pieces if p.label != GAP])


class Words(unittest.TestCase):
    def test_the_worked_words_are_the_ones_the_splitter_gives(self):
        text = "It's 2.5 m."
        w = words(S, text)
        self.assertEqual(shown(w), "0..4:1 4..5:0 5..8:2 8..9:0 9..10:1 10..11:0")
        self.assertEqual(w.bytes().hex(), "746f6b656e2d7370616e7320310a" "00" "0b00000000000000" "0600000000000000"
                         "040000000000000001000000" "050000000000000000000000" "080000000000000002000000"
                         "090000000000000000000000" "0a0000000000000001000000" "0b0000000000000000000000")
        self.assertEqual(w.digest(), "3005040053a748a721dd88cd517e1bdb20eccd274501aeec2ea3ae4b2f22d659")
        self.assertEqual(w.digest(), hashlib.sha256(w.bytes()).hexdigest())
        self.assertEqual(cut(text, w.tokens()), ["It's", "2.5", "m"])
        self.assertEqual(S.words(text), ["it's", "2.5", "m"])
        self.assertEqual(Tokens.read(w.bytes()), w)
        self.assertEqual(repr(w), 'Tokens(unit="byte", length=11, count=6)')
        self.assertTrue(check_words(S, text, w))
        tiles(self, w, text)

    def test_gaps_alone_one_token_alone_joins_that_do_not_join_and_wider_characters(self):
        rows = [
            ("  ", "0..2:0", "c2f5b75ac0cbd5b82d125c16bab8c6ccecf328ccb5cbc900eb345fe836585e5a"),
            ("a", "0..1:1", "ce2418af33b1ceb9373afc35d85089ceecde28ac70f8b195c259bbf5edb99532"),
            ("3.", "0..1:2 1..2:0", "507eba07ab36feddbc5bce3ac01299555e3694d170589dfa93c20cd2eb71ca5f"),
            ("'a''b 1..2", "0..1:0 1..2:1 2..4:0 4..5:1 5..6:0 6..7:2 7..9:0 9..10:2",
             "b5ca64cd71ebcfa25e7eafeb207b0f1433db8fbe01d47926e38760d54db0151a"),
            ("café n’est 1,000.5x", "0..5:1 5..6:0 6..13:1 13..14:0 14..21:2 21..22:1",
             "02119816329ce17d5237275594fb14a3176d0155eee268de52b9ec9d0ed4ad76"),
        ]
        for text, pieces, digest in rows:
            with self.subTest(text=text):
                w = words(S, text)
                self.assertEqual((shown(w), w.digest()), (pieces, digest))
                self.assertEqual(len(w.bytes()), 31 + 12 * w.count)
                self.assertTrue(check_words(S, text, w))
                tiles(self, w, text)
        self.assertEqual(S.words("café n’est 1,000.5x"), ["café", "n'est", "1,000.5", "x"])

    def test_the_empty_text_has_no_piece(self):
        for tokens in (words(S, ""), sentences(S, ""), name(N, "")):
            self.assertEqual((tokens.count, tokens.length, tokens.pieces(), tokens.tokens()), (0, 0, [], []))
            self.assertEqual((tokens.piece(0), tokens.at(0)), (None, None))
            self.assertEqual(tokens.bytes(), b"token-spans 1\n" + bytes(17))
            self.assertEqual(tokens.digest(), EMPTY)
        self.assertTrue(check_words(S, "", words(S, "")))
        self.assertTrue(check_sentences(S, "", sentences(S, "")))
        self.assertTrue(check_name(N, "", name(N, "")))
        self.assertEqual(name_words("", name(N, "")), [])

    def test_every_short_text_keeps_the_laws(self):
        # The laws of words and sentences, and the join of the two, on every text of up to 4 characters over these
        # eight: 4,681 texts.
        seen = 0
        for size in range(5):
            for letters in itertools.product("aA.1 \n'-", repeat=size):
                text = "".join(letters)
                seen += 1
                w = words(S, text)
                tiles(self, w, text)
                self.assertEqual([t.lower() for t in cut(text, w.tokens())], S.words(text), text)
                for p, part in zip(w.pieces(), cut(text, w.pieces())):
                    if p.label == GAP:
                        self.assertEqual(S.words(part), [], text)
                    else:
                        self.assertEqual(p.label, NUMBER if part[0].isdigit() else WORD, text)
                        self.assertTrue(part[0].isalnum(), text)
                self.assertTrue(check_words(S, text, w), text)
                s = sentences(S, text)
                tiles(self, s, text)
                want = [(sentence, k + 1) for k, paragraph in enumerate(S.split(text).paragraphs())
                        for sentence in paragraph]
                got = [(squeezed(part), p.label) for p, part in zip(s.tokens(), cut(text, s.tokens()))]
                self.assertEqual(got, want, text)
                for p, part in zip(s.pieces(), cut(text, s.pieces())):
                    if p.label == GAP:
                        self.assertEqual(part.strip(WHITE), "", text)
                    else:
                        self.assertEqual(part.strip(WHITE), part, text)
                self.assertTrue(check_sentences(S, text, s), text)
                for word in w.tokens():
                    holder = s.at(word.start)
                    self.assertEqual(s.at(word.end - 1), holder, text)
                    self.assertNotEqual(s.piece(holder).label, GAP, text)
        self.assertEqual(seen, 1 + 8 + 64 + 512 + 4096)

    def test_a_forged_answer_of_words_is_refused(self):
        text = "It's 2.5 m."
        honest = [(0, 4, 1), (4, 5, 0), (5, 8, 2), (8, 9, 0), (9, 10, 1), (10, 11, 0)]
        self.assertTrue(check_words(S, text, made("byte", 11, *honest)))
        forged = [
            [(0, 5, 1), (5, 8, 2), (8, 9, 0), (9, 10, 1), (10, 11, 0)],  # an end moved onto the next boundary
            [(0, 3, 1), (3, 5, 0), (5, 8, 2), (8, 9, 0), (9, 10, 1), (10, 11, 0)],  # and back by one
            [(0, 4, 1), (4, 8, 2), (8, 9, 0), (9, 10, 1), (10, 11, 0)],  # a token merged with the gap beside it
            [(0, 2, 1), (2, 4, 1), (4, 5, 0), (5, 8, 2), (8, 9, 0), (9, 10, 1), (10, 11, 0)],  # a token split
            [(0, 4, 2), (4, 5, 0), (5, 8, 1), (8, 9, 0), (9, 10, 1), (10, 11, 0)],  # word and number exchanged
            [(0, 4, 1), (4, 5, 0), (5, 8, 2), (8, 11, 0)],  # a word given as a gap
        ]
        for pieces in forged:
            self.assertFalse(check_words(S, text, made("byte", 11, *pieces)), pieces)
        self.assertFalse(check_words(S, text, made("scalar", 11, *honest)))  # the unit changed, the numbers kept
        self.assertFalse(check_words(S, text, made("byte", 12, *honest[:5], (10, 12, 0))))  # the length changed
        self.assertFalse(check_words(S, text + "!", made("byte", 11, *honest)))
        # An end inside a character, in a text whose é is two bytes.
        self.assertTrue(check_words(S, "café ab", made("byte", 8, (0, 5, 1), (5, 6, 0), (6, 8, 1))))
        self.assertFalse(check_words(S, "café ab", made("byte", 8, (0, 4, 1), (4, 6, 0), (6, 8, 1))))


class Sentences(unittest.TestCase):
    def test_the_worked_sentences_are_the_ones_the_splitter_gives(self):
        text = "Dr. Lee came. It rained!\nDid it?\n\n- one item. Two.\n"
        s = sentences(S, text)
        self.assertEqual(S.split(text).paragraphs(),
                         [["Dr. Lee came.", "It rained!", "Did it?"], ["- one item.", "Two."]])
        self.assertEqual(shown(s), "0..13:1 13..14:0 14..24:1 24..25:0 25..32:1 32..34:0 34..45:2 45..46:0 "
                         "46..50:2 50..51:0")
        self.assertEqual((len(s.bytes()), s.digest()),
                         (151, "1e25578b323bbf8c8a4e8a1d644aea41debfbb3a33c4b29f478ac6880000c4f0"))
        self.assertEqual(cut(text, s.tokens()), ["Dr. Lee came.", "It rained!", "Did it?", "- one item.", "Two."])
        self.assertTrue(check_sentences(S, text, s))
        tiles(self, s, text)
        blank = sentences(S, " \n ")
        self.assertEqual((shown(blank), blank.digest()),
                         ("0..3:0", "c339d99ee5f2d08623a6fd29bc0c55cd0aa28d3221bc34407d0b3a530c668214"))
        # A run of white space with a line break is one space of the splitter's sentence; the two spaces stay.
        text = "a  b \t\r\n  c. D"
        one = sentences(S, text)
        self.assertEqual(S.split(text).paragraphs(), [["a  b c. D"]])
        self.assertEqual((shown(one), one.digest()),
                         ("0..14:1", "8728d80b1fae8276da355ecdfd64f461bd63399422c4557bfc72e29559c753a3"))
        self.assertTrue(check_sentences(S, text, one))

    def test_a_word_is_found_in_its_sentence_by_its_offset(self):
        text = "Dr. Lee came. It rained!\nDid it?\n\n- one item. Two.\n"
        w, s = words(S, text), sentences(S, text)
        inside = [(part, s.piece(s.at(p.start)).label, s.at(p.start))
                  for p, part in zip(w.tokens(), cut(text, w.tokens()))]
        self.assertEqual(inside[:4], [("Dr", 1, 0), ("Lee", 1, 0), ("came", 1, 0), ("It", 1, 2)])
        self.assertEqual(inside[-4:], [("it", 1, 4), ("one", 2, 6), ("item", 2, 6), ("Two", 2, 8)])

    def test_a_forged_answer_of_sentences_is_refused(self):
        text = "It came. It went.\n\nIt stayed."
        honest = [(0, 8, 1), (8, 9, 0), (9, 17, 1), (17, 19, 0), (19, 29, 2)]
        self.assertEqual(shown(sentences(S, text)), " ".join(f"{a}..{b}:{c}" for a, b, c in honest))
        self.assertTrue(check_sentences(S, text, made("byte", 29, *honest)))
        forged = [
            [(0, 8, 1), (8, 9, 0), (9, 17, 2), (17, 19, 0), (19, 29, 2)],  # a label raised by one
            [(0, 8, 1), (8, 9, 0), (9, 17, 1), (17, 19, 0), (19, 29, 1)],  # the paragraph before
            [(0, 17, 1), (17, 19, 0), (19, 29, 2)],  # two sentences merged
            [(0, 8, 1), (8, 9, 0), (9, 29, 1)],  # and across two paragraphs
            [(0, 9, 1), (9, 17, 1), (17, 19, 0), (19, 29, 2)],  # an end moved onto the next boundary
            [(0, 7, 1), (7, 9, 0), (9, 17, 1), (17, 19, 0), (19, 29, 2)],  # and back by one
            [(0, 2, 1), (2, 8, 1), (8, 9, 0), (9, 17, 1), (17, 19, 0), (19, 29, 2)],  # a sentence split
        ]
        for pieces in forged:
            self.assertFalse(check_sentences(S, text, made("byte", 29, *pieces)), pieces)
        self.assertFalse(check_sentences(S, text, made("utf16", 29, *honest)))
        self.assertFalse(check_sentences(S, text + " ", made("byte", 29, *honest)))
        self.assertFalse(check_sentences(S, text, words(S, text)))


class Units(unittest.TestCase):
    def test_the_pieces_convert_to_the_units_a_str_and_a_javascript_string_count_in(self):
        text = "café n’est 1,000.5x"
        w, index = words(S, text), UnitIndex(text, 4)
        for unit in ("scalar", "utf16"):
            there = w.convert(text, index, unit)
            self.assertEqual((there.unit, there.length), (unit, 19))
            self.assertEqual(shown(there), "0..4:1 4..5:0 5..10:1 10..11:0 11..18:2 18..19:1")
            self.assertEqual(there.convert(text, index, "byte"), w)
            self.assertEqual(Tokens.read(there.bytes()), there)
        # In scalar values a piece is a slice of the str.
        scalars = w.convert(text, index, "scalar")
        self.assertEqual([text[p.start:p.end] for p in scalars.tokens()], ["café", "n’est", "1,000.5", "x"])
        text = "a😀b 1"
        w, index = words(S, text), UnitIndex(text, 1)
        self.assertEqual((w.length, shown(w)), (8, "0..1:1 1..5:0 5..6:1 6..7:0 7..8:2"))
        scalars, units = w.convert(text, index, "scalar"), w.convert(text, index, "utf16")
        self.assertEqual((scalars.length, shown(scalars)), (5, "0..1:1 1..2:0 2..3:1 3..4:0 4..5:2"))
        self.assertEqual((units.length, shown(units)), (6, "0..1:1 1..3:0 3..4:1 4..5:0 5..6:2"))
        self.assertEqual(w.convert(text, index, "byte"), w)
        self.assertNotEqual(scalars.digest(), made("byte", 5, *[(p.start, p.end, p.label)
                                                               for p in scalars.pieces()]).digest())
        for unit, there in (("scalar", scalars), ("utf16", units)):
            for a, b in zip(w.pieces(), there.pieces()):
                self.assertEqual((index.convert(text, a.end, "byte", unit), a.label), (b.end, b.label))

    def test_a_conversion_passes_on_what_the_index_refuses(self):
        text = "a😀b 1"
        w, index = words(S, text), UnitIndex(text, 2)
        with self.assertRaises(OutsideDomain) as other:
            w.convert(text, UnitIndex("another text", 2), "scalar")
        self.assertEqual(other.exception.operation, "a unit index")
        inside = made("byte", 8, (0, 3, 1), (3, 8, 0))
        for unit in ("scalar", "utf16", "byte"):
            with self.assertRaises(OutsideDomain) as refused:
                inside.convert(text, index, unit)
            self.assertIn("byte offset 3 is inside a character", refused.exception.reason)
        with self.assertRaises(OutsideDomain):
            w.convert(text, index, "chars")


class Values(unittest.TestCase):
    def test_tokens_that_do_not_tile_are_refused(self):
        for length, pieces, said in [
            (5, [(0, 2, 1), (3, 5, 1)], "piece 1 starts at 3"),  # a hole
            (4, [(0, 5, 1)], "the pieces end at 5 and the length is 4"),
            (5, [(0, 2, 1), (2, 2, 1), (2, 5, 1)], "piece 1 is empty"),
            (5, [(0, 2, 0), (2, 5, 0)], "both gaps"),
            (5, [(1, 5, 1)], "piece 0 starts at 1"),
            (1, [], "the pieces end at 0 and the length is 1"),
        ]:
            with self.assertRaises(OutsideDomain) as refused:
                made("byte", length, *pieces)
            self.assertEqual(refused.exception.operation, "tokens")
            self.assertIn(said, refused.exception.reason)
        with self.assertRaises(OutsideDomain):
            Tokens("chars", 0, [])
        abut = made("scalar", 5, (0, 2, 2), (2, 3, 1), (3, 4, 0), (4, 5, 2**32 - 1))
        self.assertEqual((abut.unit, abut.count, len(abut.tokens())), ("scalar", 4, 3))
        self.assertEqual(abut, made("scalar", 5, (0, 2, 2), (2, 3, 1), (3, 4, 0), (4, 5, 2**32 - 1)))
        self.assertNotEqual(abut, made("utf16", 5, (0, 2, 2), (2, 3, 1), (3, 4, 0), (4, 5, 2**32 - 1)))

    def test_whole_numbers_at_their_extremes(self):
        # The largest length a 64-bit platform counts: one piece to the end of it.
        top = 2**64 - 1
        all_of_it = made("byte", top, (0, top, 1))
        self.assertEqual((all_of_it.length, all_of_it.at(top - 1), all_of_it.at(top)), (top, 0, None))
        self.assertEqual(Tokens.read(all_of_it.bytes()), all_of_it)
        self.assertEqual((all_of_it.piece(0), all_of_it.piece(top)), (Span(0, top, 1), None))
        w = words(S, "It's 2.5 m.")
        self.assertEqual((w.at(0), w.piece(0), N.cut(0)), (0, Span(0, 4, 1), "l|U"))
        # A number that is not a count is refused by the reader of whole numbers, never by a builtin error.
        for call in (w.at, w.piece, N.cut, lambda v: Tokens("byte", v, [])):
            for value, error in ((-1, OutsideDomain), (2**64, Overflow), (I128_MAX, Overflow),
                                 (I128_MIN, OutsideDomain), (True, OutsideDomain), (1.0, OutsideDomain),
                                 ("1", OutsideDomain)):
                with self.assertRaises(error) as refused:
                    call(value)
                self.assertIsInstance(refused.exception, Refused)
                self.assertEqual(refused.exception.operation, "a count")

    def test_a_text_of_too_many_pieces_is_refused(self):
        most = 2**22
        w = words(S, "a " * (most // 2))
        self.assertEqual((w.count, w.at(most - 1)), (most, most - 1))
        for call, text, operation in ((lambda t: words(S, t), "a ", "word offsets"),
                                      (lambda t: name(N, t), "a_", "an identifier's words"),
                                      (lambda t: sentences(S, t), "a\n\n", "sentence offsets")):
            with self.assertRaises(OutsideDomain) as refused:
                call(text * (most // 2 + 1))
            self.assertEqual(refused.exception.operation, operation)
            self.assertIn("more than 4194304 pieces", refused.exception.reason)

    def test_bytes_that_are_not_the_form_are_refused(self):
        good = words(S, "It's 2.5 m.").bytes()
        self.assertEqual(Tokens.read(good).bytes(), good)

        def with_byte(at, byte):
            return good[:at] + bytes([byte]) + good[at + 1:]

        for data, said in [
            (good[:-1], "102 bytes, where 6 pieces take 103"),
            (good + b"\0", "104 bytes"),
            (good[:20], "the bytes end inside"),
            (b"token-spans 2\n" + good[14:], "header"),
            (with_byte(14, 3), "the unit is 3"),
            (with_byte(15, 12), "the length is 12"),
            (with_byte(31 + 12, 4), "the end of piece 1 is 4"),
            (with_byte(31, 0), "the end of piece 0 is 0"),
            (with_byte(31 + 8, 0), "both gaps"),
            (good[:23] + (2**22 + 1).to_bytes(8, "little") + good[31:], "at most 4194304"),
            (b"", "header"),
        ]:
            with self.assertRaises(OutsideDomain) as refused:
                Tokens.read(data)
            self.assertEqual(refused.exception.operation, "tokens read from bytes")
            self.assertIn(said, refused.exception.reason)
        self.assertEqual([Tokens.read(with_byte(14, code)).unit for code in range(3)], ["byte", "scalar", "utf16"])


class Names(unittest.TestCase):
    def test_the_worked_names_are_cut_by_the_table(self):
        rows = [
            ("fooBar", "0..3:1 3..6:2", ["foo", "bar"],
             "b8090417ac326f21828889f537956764562164322a43aa976c75f04a0e4a922b"),
            ("HTTPServer2Go", "0..4:1 4..10:3 10..11:4 11..13:5", ["http", "server", "2", "go"],
             "2ed1720ad2acf0b29b30da4aa9d362d25c1bca3b20ea71056f76d78733e3a9d4"),
            ("foo_bar", "0..3:1 3..4:0 4..7:1", ["foo", "bar"],
             "a3aafcb4ed2de26c3136db000b1513711a2203ecdf8e1a0bb5ffaefb868baf4a"),
            ("FOO__BAR", "0..3:1 3..5:0 5..8:1", ["foo", "bar"],
             "b97f93fee52420ecd005600dccb7caa62b51cad0c65a491d2005799722f7bef6"),
            ("_", "0..1:0", [], "25158561510689f434f55c581b4c660f6a86a175ab13ee94fde6f87f1a4452f7"),
            ("x86_64", "0..1:1 1..3:4 3..4:0 4..6:1", ["x", "86", "64"],
             "26830cbddc4813062812b38468a3fcf73851d971fa23dd66aa5b405ab22431d4"),
            ("report.final.PDF", "0..6:1 6..7:0 7..12:1 12..13:0 13..16:1", ["report", "final", "pdf"],
             "e44492c9a8535f7b272223f14240d56c8e3b97fc3cf1056f5fb26c3232f25abd"),
            ("étéChaud", "0..5:1 5..10:2", ["été", "chaud"],
             "52fe8d227ce52225230507b85ef561e454ff89c1f9bccf547cab431a7d80f52c"),
        ]
        for text, pieces, in_words, digest in rows:
            with self.subTest(name=text):
                found = name(N, text)
                self.assertEqual((shown(found), found.digest()), (pieces, digest))
                self.assertEqual(name_words(text, found), in_words)
                self.assertTrue(check_name(N, text, found))
                tiles(self, found, text)
        for text in ("fooBar", "FooBar", "foo_bar", "FOO__BAR", "foo-bar", "foo.bar"):
            self.assertEqual(name_words(text, name(N, text)), ["foo", "bar"])

    def test_every_short_name_is_cut_where_a_rule_holds_and_nowhere_else(self):
        # Every name of up to 5 characters over these five, against the rules read here position by position.
        def kind(c):
            return {"a": "al", "A": "aU", "1": "9"}.get(c, "")

        def holds(rule, run, at):
            left, right = rule.split("|")
            if at < len(left) or len(run) - at < len(right):
                return False
            sides = zip(left + right, run[at - len(left):at + len(right)])
            return all(cls == "x" or cls in kind(c) for cls, c in sides)

        rules = [N.cut(k) for k in range(N.cuts)]
        self.assertEqual(rules, ["l|U", "U|Ul", "a|9", "9|a"])
        bare = NameRules.read("names\nseparators\ncuts")
        for size in range(6):
            for letters in itertools.product("aA1_-", repeat=size):
                text = "".join(letters)
                want, at = [], 0
                while at < len(text):
                    end = at
                    gap = text[at] in "_-."
                    while end < len(text) and (text[end] in "_-.") == gap:
                        end += 1
                    if gap:
                        want.append((at, end, GAP))
                    else:
                        run, start, label = text[at:end], 0, NAME_START
                        for b in range(1, len(run)):
                            first = next((k for k, rule in enumerate(rules) if holds(rule, run, b)), None)
                            if first is not None:
                                want.append((at + start, at + b, label))
                                start, label = b, NAME_CUT + first
                        want.append((at + start, end, label))
                    at = end
                found = name(N, text)
                self.assertEqual([(p.start, p.end, p.label) for p in found.pieces()], want, text)
                self.assertTrue(check_name(N, text, found), text)
                # A table with no separator and no cut: one piece for a name that is not empty.
                self.assertEqual(shown(name(bare, text)), f"0..{len(text)}:1" if text else "", text)

    def test_a_name_table_is_a_value_with_one_text(self):
        self.assertEqual((N.text(), N.bytes(), len(N.bytes())), (N_TEXT, N_TEXT.encode(), 44))
        self.assertEqual(N.digest(), "0c33e69c7343bc314b4ebafcf7924870f88605e459ae3810338079a6d0cea10c")
        self.assertEqual(N.digest(), hashlib.sha256(N.bytes()).hexdigest())
        self.assertEqual((N.separators(), N.cuts), (["_", "-", "."], 4))
        self.assertEqual([N.cut(0), N.cut(3), N.cut(4)], ["l|U", "9|a", None])
        self.assertEqual(NameRules.read(N.text()), N)
        spaced = NameRules.read(" names \nseparators  _ -  .\ncuts   l|U U|Ul  a|9 9|a \n")
        self.assertEqual((spaced, hash(spaced), spaced.digest()), (N, hash(N), N.digest()))
        other = NameRules.read("names\nseparators _ - .\ncuts U|Ul l|U a|9 9|a")
        self.assertNotEqual(other, N)
        self.assertEqual(repr(N), f'NameRules(digest="{N.digest()}")')
        none = NameRules.read("names\nseparators\ncuts")
        self.assertEqual((none.text(), none.separators(), none.cuts, none.cut(0)), ("names\nseparators\ncuts", [], 0, None))

    def test_a_name_table_that_is_not_one_is_refused_with_its_lines(self):
        def lines(text):
            with self.assertRaises(GrammarError) as refused:
                NameRules.read(text)
            return [n for n, _ in refused.exception.errors]

        with self.assertRaises(GrammarError) as refused:
            NameRules.read("names\nseparators _ _\ncuts")
        self.assertEqual(refused.exception.errors, [(2, "separators: `_` is listed twice")])
        for bad in ("l|", "|U", "lU", "q|U", "lllll|U", "l|UUUUU", "l|U|x"):
            self.assertEqual(lines(f"names\nseparators\ncuts {bad}"), [3], bad)
        self.assertEqual(lines("names\nseparators\ncuts l|U l|U"), [3])
        self.assertEqual(lines("names\nseparators ab\ncuts"), [2])
        self.assertEqual(lines("names\nseparators __\ncuts l"), [2, 3])
        self.assertEqual(lines("names\nseparators _"), [2])
        self.assertEqual(lines("names\nseparators _\ncuts\ncuts"), [4])
        self.assertEqual(lines(""), [1])
        self.assertEqual(lines("name\nseparators\ncuts"), [1])
        self.assertEqual(lines("names\r\nseparators\r\ncuts"), [1])
        cuts = [f"{a}{b}{c}|x" for a in "Ula9" for b in "Ula9" for c in "Ula9"]
        self.assertEqual(NameRules.read("names\nseparators\ncuts " + " ".join(cuts)).cuts, 64)
        self.assertEqual(lines("names\nseparators\ncuts " + " ".join(cuts + ["x|x"])), [3])
        separators = [chr(0x100 + k) for k in range(65)]
        self.assertEqual(len(NameRules.read("names\nseparators " + " ".join(separators[:64]) + "\ncuts").separators()), 64)
        self.assertEqual(lines("names\nseparators " + " ".join(separators) + "\ncuts"), [2])

    def test_the_words_of_a_name_are_refused_where_the_tokens_do_not_fit(self):
        found = name(N, "étéChaud")
        index = UnitIndex("étéChaud", 8)
        for text, tokens, said in [
            ("étéChaud", found.convert("étéChaud", index, "scalar"), "counted in scalar, not in bytes"),
            ("étéChau", found, "the tokens cover 10 bytes and the text has 9"),
            ("étéChaud", made("byte", 10, (0, 1, 1), (1, 10, 1)), "byte 1 is inside a character"),
        ]:
            with self.assertRaises(OutsideDomain) as refused:
                name_words(text, tokens)
            self.assertEqual(refused.exception.operation, "an identifier's words")
            self.assertIn(said, refused.exception.reason)
        # Lower case is taken character by character, and may be longer than the original.
        self.assertEqual(name_words("İx", name(N, "İx")), ["i\u0307x"])

    def test_a_forged_answer_of_a_name_is_refused(self):
        text = "HTTPServer2Go"
        honest = [(0, 4, 1), (4, 10, 3), (10, 11, 4), (11, 13, 5)]
        self.assertTrue(check_name(N, text, made("byte", 13, *honest)))
        forged = [
            [(0, 4, 1), (4, 10, 2), (10, 11, 4), (11, 13, 5)],  # a rule that does not hold there
            [(0, 4, 1), (4, 10, 1), (10, 11, 4), (11, 13, 5)],  # a cut labelled as a start
            [(0, 4, 1), (4, 10, 6), (10, 11, 4), (11, 13, 5)],  # a rule the table does not have
            [(0, 10, 1), (10, 11, 4), (11, 13, 5)],  # a cut removed
            [(0, 2, 1), (2, 4, 2), (4, 10, 3), (10, 11, 4), (11, 13, 5)],  # a cut added where no rule holds
            [(0, 4, 3), (4, 10, 3), (10, 11, 4), (11, 13, 5)],  # the first word labelled as a cut
        ]
        for pieces in forged:
            self.assertFalse(check_name(N, text, made("byte", 13, *pieces)), pieces)
        self.assertFalse(check_name(N, text, made("scalar", 13, *honest)))
        # A later rule that also holds: under `l|U a|U` both hold between `o` and `B`, and the first is the answer.
        both = NameRules.read("names\nseparators _\ncuts l|U a|U")
        self.assertTrue(check_name(both, "fooBar", made("byte", 6, (0, 3, 1), (3, 6, 2))))
        self.assertFalse(check_name(both, "fooBar", made("byte", 6, (0, 3, 1), (3, 6, 3))))
        # A separator given to a word, and a word given as a gap.
        self.assertFalse(check_name(N, "foo__bar", made("byte", 8, (0, 4, 1), (4, 5, 0), (5, 8, 1))))
        self.assertFalse(check_name(N, "foo__bar", made("byte", 8, (0, 3, 0), (3, 5, 1), (5, 8, 0))))
        self.assertFalse(check_name(N, "étéChaud", made("byte", 10, (0, 1, 1), (1, 5, 1), (5, 10, 2))))


if __name__ == "__main__":
    unittest.main()
