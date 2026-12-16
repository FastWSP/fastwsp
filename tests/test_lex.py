"""The lex module from Python (LEX-SPLIT, LEX-PORTER, LEX-HASHING): a splitter, suffix rules, a term map and a
vocabulary handed in as values, read strictly and named by their digests, and the hashing trick.

The splitter and Porter's rules of 1980 are the files beside this one, tests/lex-splitter.txt and
tests/lex-porter-1980.txt, the same texts the crate's own tests hold and the npm package's tests read, so the three
languages are held to the same answers. The stems checked are those of the crate's tests: Porter's algorithm as
published, from NLTK's original-algorithm mode and Porter's own examples. The hashing trick is checked against
FNV-1a written again here, from its definition.
"""
import re
import unittest
from pathlib import Path

from fastwsp import GrammarError, OutsideDomain
from fastwsp.ground.lex import Pieces, Splitter, SuffixRules, TermMap, Vocabulary, fnv1a64, hashed_counts

HERE = Path(__file__).resolve().parent
LEX_RS = HERE.parent / "lib" / "rust" / "src" / "ground" / "lex.rs"
SPLITTER = (HERE / "lex-splitter.txt").read_text(encoding="utf-8")
PORTER = (HERE / "lex-porter-1980.txt").read_text(encoding="utf-8")

SPLITTER_DIGEST = "85b597c3c1b7c8fc6e36a305886a17caf00af872058511496f09fc4cbc6e536b"
PORTER_DIGEST = "d607523d3b454ea53a0fcf26a3035ab6da33d5c82296947276f2291cb18d2244"
PIECES_DIGEST = "7549d3930c1c0c034c5d2dab31c40ea330c1995d7f933679456a10354470af79"
TEXT = "We use e.g. tea here. Dr. J. Smith agreed.\n\nWhich one?\na) the first\n1. The second"


def fnv1a(data):
    """FNV-1a in 64 bits, from its definition: XOR each byte in, then multiply by the FNV prime."""
    h = 0xCBF29CE484222325
    for b in data:
        h = ((h ^ b) * 0x100000001B3) % (1 << 64)
    return h


def stems():
    """The (word, stem) pairs the crate's own tests check."""
    source = LEX_RS.read_text(encoding="utf-8")
    block = source[source.index("STEMS: &[(&str, &str)]"):]
    block = block[: block.index("];")]
    return re.findall(r'\("([a-z]+)", "([a-z]+)"\)', block)


class Split(unittest.TestCase):
    def setUp(self):
        self.splitter = Splitter.read(SPLITTER)

    def test_the_files_are_the_crates_own_test_values(self):
        source = LEX_RS.read_text(encoding="utf-8")
        self.assertIn('PORTER_1980: &str = "' + PORTER + '";', source)
        self.assertIn('SPLITTER: &str = "' + SPLITTER.replace('"', '\\"') + '";', source)

    def test_a_splitter_reads_back_and_is_named_by_its_digest(self):
        s = self.splitter
        self.assertEqual(s.text(), SPLITTER)
        self.assertEqual(s.digest(), SPLITTER_DIGEST)
        self.assertEqual(Splitter.read(s.text()), s)
        self.assertEqual(hash(Splitter.read(SPLITTER.replace("joiners . ,", "joiners  .  ,"))), hash(s))
        with self.assertRaises(GrammarError) as e:
            Splitter.read(SPLITTER.replace("initials yes", "initials maybe").replace("closers \" '", "closers \" \""))
        self.assertEqual([n for n, _ in e.exception.errors], [3, 6])

    def test_sentences_paragraphs_and_list_items(self):
        p = self.splitter.split(TEXT)
        self.assertEqual(p.paragraphs(), [["We use e.g. tea here.", "Dr. J. Smith agreed."],
                                          ["Which one?", "a) the first", "1. The second"]])
        self.assertEqual(p.digest(), PIECES_DIGEST)
        self.assertEqual(Pieces.read(p.text()), p)
        self.assertEqual(Pieces(p.paragraphs()), p)
        self.assertEqual(self.splitter.split("Is it? Yes. It is... \"Fine,\" she said. 3 left.").sentences(),
                         ["Is it?", "Yes.", "It is...", "\"Fine,\" she said.", "3 left."])

    def test_the_lists_are_the_callers_choice(self):
        self.assertEqual(len(self.splitter.split("We said no. Then we left.").sentences()), 2)
        with_no = Splitter.read(SPLITTER.replace("abbreviations mr", "abbreviations no mr"))
        self.assertEqual(len(with_no.split("We said no. Then we left.").sentences()), 1)
        no_initials = Splitter.read(SPLITTER.replace("initials yes", "initials no"))
        self.assertEqual(len(self.splitter.split("Better than I. The rest.").sentences()), 1)
        self.assertEqual(len(no_initials.split("Better than I. The rest.").sentences()), 2)

    def test_words(self):
        self.assertEqual(self.splitter.words("The cat’s 2.5 kg, 1,000 mice; o'clock! 'Tis"),
                         ["the", "cat's", "2.5", "kg", "1,000", "mice", "o'clock", "tis"])

    def test_pieces_refuse_what_is_not_a_split(self):
        with self.assertRaises(OutsideDomain):
            Pieces([[]])
        with self.assertRaises(OutsideDomain):
            Pieces([["two\nlines"]])
        with self.assertRaises(GrammarError):
            Pieces.read("pieces\n\nOne.\n")


class Porter(unittest.TestCase):
    def setUp(self):
        self.rules = SuffixRules.read(PORTER)

    def test_porter_1980_as_rules_gives_porters_stems(self):
        checked = stems()
        self.assertGreaterEqual(len(checked), 60)
        self.assertEqual([(w, self.rules.stem(w)) for w, _ in checked], checked)
        self.assertEqual(self.rules.digest(), PORTER_DIGEST)
        self.assertEqual(SuffixRules.read(self.rules.text()), self.rules)
        self.assertEqual([self.rules.measure(w) for w in ("tree", "trouble", "oaten")], [0, 1, 2])
        self.assertEqual([self.rules.stem(w) for w in ("as", "IS", "naïve")], ["as", "is", "naïve"])

    def test_a_wrong_rule_refuses_the_whole_table_naming_its_line(self):
        with self.assertRaises(GrammarError) as e:
            SuffixRules.read(PORTER.replace("(m>0) EED -> EE", "(m>) EED -> EE"))
        self.assertEqual([n for n, _ in e.exception.errors], [13])

    def test_a_term_map_counts_what_it_does_not_have(self):
        m = TermMap.read("term-map\nmice\tmouse\nran\trun\n")
        self.assertEqual(m.get("mice"), "mouse")
        self.assertIsNone(m.get("cat"))
        self.assertEqual(m.map(["the", "mice", "ran"]), (["the", "mouse", "run"], 1))
        self.assertEqual(m.pairs(), [("mice", "mouse"), ("ran", "run")])
        self.assertEqual(len(m), 2)
        self.assertEqual(TermMap.read(m.text()), m)
        self.assertEqual(len(m.bytes()), len(m.text().encode()))
        with self.assertRaises(GrammarError):
            TermMap.read("term-map\nmice mouse\n")


class Hashing(unittest.TestCase):
    TOKENS = ["the", "cat", "the", "mat", "sat"]

    def test_fnv1a_is_the_definition(self):
        for data in (b"", b"a", b"foobar", "the".encode(), "école".encode()):
            self.assertEqual(fnv1a64(data), fnv1a(data))
        self.assertEqual(fnv1a64(b""), 0xCBF29CE484222325)

    def test_the_slot_and_the_sign_come_from_one_hash(self):
        for slots in (1, 7, 16, 1 << 20):
            for signed in (True, False):
                want = {}
                for t in self.TOKENS:
                    h = fnv1a(t.encode())
                    want[h % slots] = want.get(h % slots, 0) + (-1 if signed and h >> 63 else 1)
                self.assertEqual(hashed_counts(self.TOKENS, slots, signed),
                                 sorted((k, v) for k, v in want.items() if v), (slots, signed))
        self.assertEqual(hashed_counts(self.TOKENS, 16), [(7, -2), (12, 2), (13, 1)])
        with self.assertRaises(OutsideDomain):
            hashed_counts(self.TOKENS, 0)

    def test_a_vocabulary_counts_its_terms_and_the_rest(self):
        v = Vocabulary(["cat", "mat", "the"])
        self.assertEqual(v, Vocabulary.read("vocabulary\ncat\nmat\nthe"))
        self.assertEqual(v.counts(self.TOKENS), ([1, 1, 2], 1))
        self.assertEqual((len(v), v.index("mat"), v.index("dog")), (3, 1, None))
        self.assertEqual(v.terms(), ["cat", "mat", "the"])
        self.assertEqual(v.bytes(), b"vocabulary\ncat\nmat\nthe\n")
        self.assertEqual(len(v.digest()), 64)
        with self.assertRaises(OutsideDomain):
            Vocabulary(["cat", "cat"])
        with self.assertRaises(GrammarError):
            Vocabulary.read("vocabulary\n")


if __name__ == "__main__":
    unittest.main()
