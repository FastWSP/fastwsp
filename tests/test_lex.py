"""The lex module from Python (LEX-SPLIT, LEX-PORTER, LEX-HASHING, LEX-TEXTTILING, LEX-TEXTTILING-DEPTH): a splitter,
suffix rules, a term map and a vocabulary handed in as values, read strictly and named by their digests, the hashing
trick, and Hearst's TextTiling.

The splitter and Porter's rules of 1980 are the files beside this one, tests/lex-splitter.txt and
tests/lex-porter-1980.txt, the same texts the crate's own tests hold and the npm package's tests read, so the three
languages are held to the same answers. The stems checked are those of the crate's tests: Porter's algorithm as
published, from NLTK's original-algorithm mode and Porter's own examples. The hashing trick is checked against
FNV-1a written again here, from its definition. TextTiling's block scores are checked against the floor of the
cosine's definition, by squares of integers, and its depth stage against Hearst's procedure written again here, its
standard deviation taken to fifty digits; a text of two subjects is cut where its subject changes.
"""
import random
import re
import unittest
from decimal import Decimal, localcontext
from fractions import Fraction as F
from pathlib import Path

from fastwsp import GrammarError, InexactRefused, OutsideDomain, Overflow
from fastwsp.ground.lex import (
    Pieces,
    Splitter,
    SuffixRules,
    TermMap,
    Tiling,
    Vocabulary,
    block_scores,
    fnv1a64,
    hashed_counts,
    tile,
)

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

    def test_a_long_list_of_terminators_splits_as_it_did_when_searched_as_written(self):
        """The terminators are looked for in a sorted copy (0.8.7); the full stop is still the first one written, and
        the digest is the one 0.8.6 gave, when the list was searched as written."""
        s = Splitter.read(SPLITTER.replace("terminators . ! ?", "terminators . ! ? 。 ！ ‽ ？ ։ ⁉ ｡ ؟ ۔ ।"))
        self.assertEqual(Splitter.read(s.text()), s)
        p = s.split("Tea was hot。 We left！ Was it‽ Yes. Dr. Smith agreed？ Then we ran։ A dog⁉ It barked｡ “Why?!” She "
                    "asked。 Done؟ Next۔ Last। End.\n\nA second paragraph‽‽ (It ends.) Here.")
        self.assertEqual(p.sentences(), ["Tea was hot。", "We left！", "Was it‽", "Yes.", "Dr. Smith agreed？", "Then we ran։",
                                         "A dog⁉", "It barked｡", "“Why?!”", "She asked。", "Done؟", "Next۔", "Last।", "End.",
                                         "A second paragraph‽‽", "(It ends.)", "Here."])
        self.assertEqual(p.digest(), "f1706bdf80f3c73ac5aef70b1820e3bfa157ed7aa4ec39dcd292c8aa03e7a4a7")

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


def counts_of(sequences):
    """Each term's count over some token-sequences, the tokens left out not counted."""
    c = {}
    for seq in sequences:
        for t in seq:
            if t is not None:
                c[t] = c.get(t, 0) + 1
    return c


def hearst(scores, width, rounds, cutoff, min_apart):
    """TextTiling's depth stage as Hearst (1997, §5.3-5.5) describes it, written again: smoothing, the climbs, the
    valleys, the cutoff against the mean less the standard deviation (or half of it) of the depths, taken to
    fifty digits, or a fixed depth, and the spacing, deepest first. Gives the depths, the boundaries, and the gaps
    whose depth is within 1e-40 of the cutoff, where fifty digits do not decide."""
    s = [F(x) for x in scores]
    n = len(s)
    for _ in range(rounds if width else 0):
        before = s[:]
        s = []
        for g in range(n):
            window = before[max(0, g - width // 2): g + width // 2 + 1]
            s.append(sum(window, F(0)) / len(window))
    depths, valley = [], []
    for i in range(n):
        left = i
        while left > 0 and s[left - 1] >= s[left]:
            left -= 1
        right = i
        while right + 1 < n and s[right + 1] >= s[right]:
            right += 1
        depths.append((s[left] - s[i]) + (s[right] - s[i]))
        valley.append((i == 0 or s[left] > s[i]) and (i + 1 == n or s[right] > s[i]))
    if not n:
        return s, depths, [], []
    with localcontext() as ctx:
        ctx.prec = 50
        mean = sum(depths, F(0)) / n
        variance = sum(((d - mean) ** 2 for d in depths), F(0)) / n
        sigma = (Decimal(variance.numerator) / Decimal(variance.denominator)).sqrt()
        if isinstance(cutoff, str):
            cut = Decimal(mean.numerator) / Decimal(mean.denominator) - (sigma / 2 if cutoff == "conservative" else sigma)
            near = [i for i, d in enumerate(depths)
                    if abs(Decimal(d.numerator) / Decimal(d.denominator) - cut) < Decimal("1e-40")]
            passing = [i for i, d in enumerate(depths) if Decimal(d.numerator) / Decimal(d.denominator) > cut]
        else:
            near, passing = [], [i for i, d in enumerate(depths) if d > F(cutoff)]
    # A valley (§5.3, "if one occurs"): the scores climb on both sides, or on the one side of the first or last gap.
    passing = [i for i in passing if depths[i] > 0 and valley[i]]
    passing.sort(key=lambda i: (-depths[i], i))
    taken = []
    for g in passing:
        if all(abs(g - b) >= min_apart for b in taken):
            taken.append(g)
    return s, depths, sorted(taken), near


class TextTiling(unittest.TestCase):
    """Hearst, "TextTiling: Segmenting Text into Multi-paragraph Subtopic Passages", 1997: the gap scores of block
    comparison (§5.2.1) and the depth stage (§5.3-5.5), on any exact gap scores."""

    TEXT = (
        "The river runs to the sea. The river carries water and stones. Water in the river is cold. "
        "Stones in the water shine. The sea takes the river water. "
        "The engine burns fuel. The engine turns the wheel and the wheel turns the axle. Fuel feeds the engine. "
        "The axle and the wheel carry the load. An engine needs fuel."
    )
    STOP = {"the", "to", "and", "in", "is", "an"}

    def test_block_scores_are_the_floor_of_the_cosine_of_the_blocks_counts(self):
        rng = random.Random(20261217)
        for _ in range(400):
            terms = rng.randint(1, 9)
            tokens = [x if x < terms else None for x in (rng.randint(0, terms + 2) for _ in range(rng.randint(0, 90)))]
            w, k, f = rng.randint(1, 8), rng.randint(1, 5), rng.choice([0, 1, 16, 32, 62])
            got = block_scores(tokens, w, k, f)
            seqs = [tokens[j * w:(j + 1) * w] for j in range(-(-len(tokens) // w))]
            self.assertEqual(len(got), max(0, len(seqs) - 1))
            for i, c in enumerate(got):
                a = counts_of(seqs[max(0, i + 1 - k): i + 1])
                b = counts_of(seqs[i + 1: i + k + 1])
                dot = sum(x * b.get(t, 0) for t, x in a.items())
                na, nb = sum(x * x for x in a.values()), sum(x * x for x in b.values())
                if na == 0 or nb == 0:
                    self.assertEqual(c, 0)
                else:
                    # c = floor(dot · 2^f / sqrt(na · nb)), by its definition: c ≤ that < c + 1, squared.
                    self.assertTrue(c * c * na * nb <= dot * dot << 2 * f < (c + 1) ** 2 * na * nb)
        self.assertEqual(block_scores([0, None, 0, 1, 1, 1], 2, 2, 16), [20724, 29308])
        self.assertEqual(block_scores([1, 2, 3], 3, 2, 16), [])
        for w, k, f in [(0, 1, 16), (1, 0, 16), (1, 1, 63)]:
            with self.assertRaises(OutsideDomain):
                block_scores([1, 2], w, k, f)

    def test_the_depth_stage_is_hearsts_procedure_exactly(self):
        rng = random.Random(20261218)
        for _ in range(400):
            scores = [F(rng.randint(-60, 60), rng.randint(1, 5)) for _ in range(rng.randint(0, 24))]
            width, rounds, min_apart = 2 * rng.randint(0, 2), rng.randint(0, 2), rng.randint(1, 4)
            for cutoff in ("liberal", "conservative", F(rng.randint(-10, 120), rng.randint(1, 5))):
                got = tile(scores, width, rounds, cutoff, min_apart)
                self.assertIsInstance(got, Tiling)
                smoothed, depths, boundaries, near = hearst(scores, width, rounds, cutoff, min_apart)
                self.assertEqual((got.smoothed, got.depths), (smoothed, depths))
                if not near:
                    self.assertEqual(got.boundaries, boundaries)
        # A gap on a slope has depth but no valley lies there: 5 3 1 3 5 4 2 4 has depths 0 2 8 2 0 1 5 0 and valleys
        # at gaps 2 and 6. The first and last gaps are half a valley when the scores climb from them; a flat floor lies
        # in the valley at every gap, a step of equal scores on a slope does not.
        slopes = tile([5, 3, 1, 3, 5, 4, 2, 4], 0, 0, "liberal", 1)
        self.assertEqual((slopes.depths, slopes.boundaries), ([0, 2, 8, 2, 0, 1, 5, 0], [2, 6]))
        self.assertEqual(tile([0, 2, 3, 6, 5, 2], 0, 0, "liberal", 1).boundaries, [0, 5])
        self.assertEqual(tile([5, 3, 3, 5], 0, 0, "liberal", 1).boundaries, [1, 2])
        self.assertEqual(tile([8, 4, 4, 0, 8], 0, 0, "liberal", 1).boundaries, [3])
        self.assertEqual(tile([2, 2, 4, 6, 2], 0, 0, "conservative", 1).boundaries, [0, 4])
        # A valley's depth exactly at the cutoff does not exceed it: 1 0 3 4 4 6 has s̄ = 3, σ = 2, and gap 0's depth 1
        # is s̄ − σ; 1 0 6 0 4 has s̄ = 11/5, σ = 12/5, and gap 0's depth 1 is s̄ − σ/2.
        at = tile([5, 6, 3, 2, 2, 0], 0, 0, "liberal", 1)
        self.assertEqual((at.depths, at.boundaries), ([1, 0, 3, 4, 4, 6], [5]))
        self.assertEqual(tile([5, 6, 3, 2, 2, 0], 0, 0, 0, 1).boundaries, [0, 5])
        self.assertEqual(tile([5, 6, 2, 4, 0], 0, 0, "conservative", 1).boundaries, [2, 4])
        self.assertEqual(tile([5, 6, 2, 4, 0], 0, 0, "liberal", 1).boundaries, [0, 2, 4])
        smoothed = tile([5, 3, 1, 3, 5, 4, 2, 4], 2, 1, "conservative", 1)
        self.assertEqual(smoothed.smoothed, [4, 3, F(7, 3), 3, 4, F(11, 3), F(10, 3), 3])
        self.assertEqual(smoothed.boundaries, [2, 7])
        self.assertEqual(tile([5, 3, 1, 3, 5, 4, 2, 4], 0, 0, "liberal", 5).boundaries, [2])
        # A fixed depth: the floors deeper than it, one equal to it not.
        self.assertEqual([tile([5, 3, 1, 3, 5, 4, 2, 4], 0, 0, at, 1).boundaries for at in (3, F(9, 2), 5, 8)],
                         [[2, 6], [2, 6], [2], []])
        for args in [(3, 1, "liberal", 1), (2, 1, "liberal", 0), (2, 1, "loose", 1), (2, 1, "Liberal", 1)]:
            with self.assertRaises(OutsideDomain):
                tile([1, 2, 3], *args)
        with self.assertRaises(InexactRefused):
            tile([1, 2, 3], 2, 1, 0.5, 1)
        with self.assertRaises(Overflow):
            tile([2**126, 0, 2**126], 0, 0, "liberal", 1)

    def test_a_text_of_two_subjects_is_cut_where_its_subject_changes(self):
        words = Splitter.read(SPLITTER).words(self.TEXT)
        terms = sorted({w for w in words if w not in self.STOP})
        vocabulary = Vocabulary.read("vocabulary\n" + "\n".join(terms) + "\n")
        tokens = [None if w in self.STOP else vocabulary.index(w) for w in words]
        self.assertEqual((len(words), words.index("engine")), (60, 30))
        scores = block_scores(tokens, 6, 2, 16)
        self.assertEqual(scores, [22816, 38617, 46106, 20958, 0, 26346, 29192, 41283, 21845])
        tiling = tile(scores, 2, 1, "conservative", 3)
        self.assertEqual(tiling.depths[4], 36584)
        # Gap 4 lies after the first (4 + 1) · 6 = 30 tokens, the last of them `The`, the second subject's first
        # word. Gap 0 is an edge, where the first block holds one token-sequence.
        self.assertEqual(tiling.boundaries, [0, 4])


if __name__ == "__main__":
    unittest.main()
