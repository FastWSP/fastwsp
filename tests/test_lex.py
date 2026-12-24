"""The lex module from Python (LEX-SPLIT, LEX-PORTER, LEX-HASHING, LEX-TEXTTILING, LEX-TEXTTILING-DEPTH, LEX-PUNKT,
LEX-DUNNING): a splitter, suffix rules, a term map and a vocabulary handed in as values, read strictly and named by
their digests, the hashing trick, Hearst's TextTiling, the type stage of Kiss & Strunk's Punkt, and Dunning's
log-likelihood ratio.

The splitter and Porter's rules of 1980 are the files beside this one, tests/lex-splitter.txt and
tests/lex-porter-1980.txt, the same texts the crate's own tests hold and the npm package's tests read, so the three
languages are held to the same answers. The stems checked are those of the crate's tests: Porter's algorithm as
published, from NLTK's original-algorithm mode and Porter's own examples. The hashing trick is checked against
FNV-1a written again here, from its definition. TextTiling's block scores are checked against the floor of the
cosine's definition, by squares of integers, and its depth stage against Hearst's procedure written again here, its
standard deviation taken to fifty digits; a text of two subjects is cut where its subject changes. Punkt's scores are
checked against its equations computed here to sixty digits, each inside the interval the binding gives, and its
counts against the token rule written again here. Dunning's ratio is checked the same way, against his definition
to sixty digits, over his own table, Kiss & Strunk's and seeded counts.
"""
import hashlib
import math
import random
import re
import unicodedata
import unittest
from decimal import Decimal, localcontext
from fractions import Fraction as F
from pathlib import Path
from types import SimpleNamespace

from fastwsp import GrammarError, InexactRefused, OutsideDomain, Overflow
from fastwsp.ground.lex import (
    LogLikelihood,
    Pieces,
    PunktContext,
    PunktContextFold,
    PunktFold,
    PunktMark,
    PunktType,
    PunktTypes,
    Splitter,
    SuffixRules,
    TermMap,
    Tiling,
    Vocabulary,
    block_scores,
    fnv1a64,
    hashed_counts,
    log_likelihood,
    pair_likelihood,
    punkt_marks,
    punkt_types,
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


class Punkt(unittest.TestCase):
    """Punkt's type stage (Kiss & Strunk 2006, eq. 3 to 5 and 8 to 12): each ratio and each scaled ratio against the
    equations computed here to sixty digits, inside the interval the binding gives; the counts against the token rule
    written again here; and the learnt list in a splitter."""

    # Their Table 2: the type, its tokens with and without a final full stop, the revised log λ and the scaled one.
    TABLE_2 = (("n.h", 5, 0, "28.08", "7.60"), ("u.s.a", 5, 0, "28.08", "4.19"), ("alex", 8, 2, "26.75", "0.03"),
               ("ounces", 4, 0, "22.46", "0.06"), ("a.g", 4, 0, "22.46", "6.08"), ("ga", 4, 0, "22.46", "3.04"),
               ("vt", 4, 0, "22.46", "3.04"), ("ore", 5, 1, "18.99", "0.32"), ("1990s", 5, 1, "18.99", "0.26"),
               ("mo", 8, 3, "17.67", "0.30"), ("m.j", 3, 0, "16.85", "4.56"), ("depositor", 3, 0, "16.85", "0.00"),
               ("reps", 3, 0, "16.85", "0.31"), ("u.n", 3, 0, "16.85", "4.56"))
    # The sample's tokens (their §3), and a count of those with a full stop that fits the table: 20,993 to 20,996 do.
    TOKENS, PERIODS = 351_529, 20_994
    TEXT = ("Mr. Lee met Dr. Kay at 5 p.m. (see fig. 2, p. 14). \"Wait...\" she said. The U.S.A. sent Dr. Kay, "
            "Prof. Lee etc. to St. Ives; Dr. Kay was late. Was it 6 p.m.? It was... The end. No fig. was left, "
            "no p. unread, and Mr. Lee said: \"Dr. Kay, at 7 p.m. we go.\" They went — at 7 p.m. sharp.")

    def setUp(self):
        self.splitter = Splitter.read(SPLITTER)

    @staticmethod
    def definition(word, k, c, periods, tokens, alternative=F(99, 100)):
        """The revised log λ and the scaled one, to sixty digits, from the equations as printed."""
        with localcontext() as context:
            context.prec = 60
            ln = lambda q: (Decimal(q.numerator) / Decimal(q.denominator)).ln()
            p0 = F(periods, tokens)
            ratio = -2 * k * ln(p0 / alternative)
            if c:
                ratio -= 2 * c * ln((1 - p0) / (1 - alternative))
            internal = word.count(".")
            length = len(word) - internal
            return ratio, ratio * Decimal(-length).exp() * (internal + 1) / Decimal(length) ** c

    @staticmethod
    def cores(text):
        """The token rule again: a core from the first letter or digit to the last, and the full stops after it."""
        for token in text.split():
            at = [i for i, ch in enumerate(token) if ch.isalnum()]
            if at:
                rest = token[at[-1] + 1:]
                yield token[at[0]:at[-1] + 1].lower(), len(rest) - len(rest.lstrip("."))

    def holds(self, interval, value):
        self.assertLessEqual(Decimal(interval.lo), value, (interval, value))
        self.assertLessEqual(value, Decimal(interval.hi), (interval, value))

    def table(self, *values):
        fold = PunktFold(self.splitter, *values)
        for word, k, c, _, _ in self.TABLE_2:
            fold.add_counts(word, k, c)
        counted = sum(k for _, k, _, _, _ in self.TABLE_2)
        fold.add_counts("a" * 40, self.PERIODS - counted, 0)
        fold.add_tokens(self.TOKENS - fold.tokens)
        return fold

    def test_the_papers_table_by_its_equations(self):
        found = self.table().result()
        self.assertIsInstance(found, PunktTypes)
        self.assertEqual((found.tokens, found.periods, found.alternative, found.threshold, found.undecided),
                         (self.TOKENS, self.PERIODS, F(99, 100), F(3, 10), 0))
        by_word = {t.word: t for t in found.types}
        self.assertEqual(list(by_word), sorted(by_word))
        for word, k, c, ratio, scaled in self.TABLE_2:
            t = by_word[word]
            self.assertIsInstance(t, PunktType)
            self.assertEqual((t.with_period, t.without_period, t.length + t.internal, t.internal),
                             (k, c, len(word), word.count(".")))
            want_ratio, want_scaled = self.definition(word, k, c, self.PERIODS, self.TOKENS)
            self.holds(t.log_lambda, want_ratio)
            self.holds(t.score, want_scaled)
            self.assertEqual(t.verdict, "abbreviation" if want_scaled >= Decimal("0.3") else "ordinary")
            # The equations give the table's printed values, to its two places, but for one: `1990s`, printed 0.26,
            # is 0.0256 by its printed counts.
            self.assertLess(abs(want_ratio - Decimal(ratio)), Decimal("0.005"), word)
            self.assertLess(abs(want_scaled - Decimal("0.0256" if word == "1990s" else scaled)), Decimal("0.005"), word)
        # `mo`, printed 0.30 and drawn above the table's line, is 0.2989 by eq. 12 as printed: below 3/10.
        self.assertEqual(found.abbreviations(), ["a.g", "ga", "m.j", "n.h", "ore", "reps", "u.n", "u.s.a", "vt"])
        self.assertEqual(by_word["mo"].verdict, "ordinary")
        self.assertIn("verdict=\"ordinary\"", repr(by_word["mo"]))
        self.assertEqual(found, self.table().result())
        self.assertNotEqual(found, self.table(F(1, 2)).result())

    def test_random_counts_lie_inside_their_intervals(self):
        rng = random.Random(20261222)
        verdicts = {"abbreviation": 0, "ordinary": 0}
        for _ in range(300):
            word = ".".join("x" * rng.randrange(1, 4) for _ in range(rng.randrange(1, 4)))
            k = rng.choice([1, rng.randrange(1, 50), rng.randrange(1, 10**6), 2**40 + rng.randrange(2**40)])
            c = rng.choice([0, 0, rng.randrange(4), rng.randrange(40)])
            alternative = rng.choice([F(99, 100), F(rng.randrange(1, 1000), 1000)])
            threshold = rng.choice([F(3, 10), F(rng.randrange(-50, 500), 100)])
            fold = PunktFold(self.splitter, alternative, threshold)
            fold.add_counts(word, k, c)
            fold.add_counts("y" * 30, rng.randrange(1, 10**6), 0)
            fold.add_tokens(rng.randrange(10**7))
            found = fold.result()
            self.assertEqual((found.alternative, found.threshold), (alternative, threshold))
            t = next(t for t in found.types if t.word == word)
            ratio, scaled = self.definition(word, k, c, found.periods, found.tokens, alternative)
            self.holds(t.log_lambda, ratio)
            self.holds(t.score, scaled)
            # Each logarithm is within 2^-47 of the real one, in bits: the ratio's interval is that narrow a token.
            self.assertLessEqual(t.log_lambda.hi - t.log_lambda.lo, 1e-13 * (k + c))
            want = "abbreviation" if scaled >= Decimal(threshold.numerator) / Decimal(threshold.denominator) else "ordinary"
            self.assertEqual(t.verdict, want, (word, k, c, alternative, threshold))
            verdicts[want] += 1
        self.assertTrue(min(verdicts.values()) > 50, verdicts)

    def test_the_three_verdicts(self):
        ore = next(t for t in self.table().result().types if t.word == "ore")
        lo, hi = ore.score.lo, ore.score.hi
        self.assertLess(lo, hi)
        verdict = lambda at: next(t for t in self.table(F(99, 100), F(at)).result().types if t.word == "ore").verdict
        # At the low end the score is proved to reach the threshold, above the high end it is proved below, and
        # between them neither is proved.
        self.assertEqual([verdict(at) for at in (lo, math.nextafter(lo, math.inf), hi, math.nextafter(hi, math.inf))],
                         ["abbreviation", "undecided", "undecided", "ordinary"])
        self.assertEqual(self.table(F(99, 100), F(hi)).result().undecided, 1)
        self.assertEqual(len(self.table(F(99, 100), -10**6).result().abbreviations()), 15)

    def test_a_text_is_counted_by_the_rule(self):
        counts, tokens, periods = {}, 0, 0
        for word, stops in self.cores(self.TEXT):
            tokens += 1
            if stops < 2:
                with_period, without = counts.get(word, (0, 0))
                counts[word] = (with_period + (stops == 1), without + (stops == 0))
                periods += stops
        found = punkt_types(self.splitter, self.TEXT)
        self.assertEqual((found.tokens, found.periods), (tokens, periods))
        self.assertEqual((tokens, periods), (63, 23))
        self.assertEqual({t.word: (t.with_period, t.without_period) for t in found.types},
                         {w: n for w, n in counts.items() if n[0]})
        for t in found.types:
            ratio, scaled = self.definition(t.word, t.with_period, t.without_period, periods, tokens)
            self.holds(t.log_lambda, ratio)
            self.holds(t.score, scaled)
        # What so short a text teaches: the types that take their full stop more than once and are short. More than
        # a third of its tokens end in a full stop, so one occurrence proves little: `st` and `u.s.a` stay under 3/10.
        self.assertEqual(found.abbreviations(), ["dr", "mr", "p", "p.m"])
        self.assertEqual({t.word for t in found.types if t.verdict == "ordinary"},
                         {"end", "etc", "fig", "go", "late", "prof", "said", "sharp", "st", "u.s.a"})
        # The fold of two texts is the fold of both, added in turn or merged.
        half = self.TEXT.index("The U.S.A.")
        fold, left, right = (PunktFold(self.splitter) for _ in range(3))
        fold.add(self.TEXT[:half])
        fold.add(self.TEXT[half:])
        left.add(self.TEXT[:half])
        right.add(self.TEXT[half:])
        left.merge(right)
        self.assertEqual((fold.result(), left.result()), (found, found))
        self.assertEqual((fold.tokens, fold.distinct), (tokens, len(counts)))
        self.assertEqual(repr(fold), f"PunktFold(tokens={tokens}, distinct={len(counts)})")
        self.assertEqual(punkt_types(self.splitter, " \n — ... ").types, [])

    def test_a_learnt_list_goes_into_a_splitter(self):
        learnt = punkt_types(self.splitter, self.TEXT).abbreviations()
        more = self.splitter.with_abbreviations(learnt)
        # The delivered list, then the learnt ones it lacks, in their order: it held `dr` and `mr` already.
        delivered = self.splitter.text().splitlines()[4].split()[1:]
        self.assertEqual(learnt, ["dr", "mr", "p", "p.m"])
        self.assertEqual(more.text().splitlines()[4].split()[1:], delivered + ["p", "p.m"])
        self.assertNotEqual(more.digest(), self.splitter.digest())
        self.assertEqual(Splitter.read(more.text()), more)
        self.assertEqual(more.with_abbreviations(learnt + ["etc"]), more)
        self.assertEqual(self.splitter.with_abbreviations([]), self.splitter)
        cut = "We met at 6 p.m. Monday came. Fine."
        self.assertEqual(len(self.splitter.split(cut).sentences()), 3)
        self.assertEqual(more.split(cut).sentences(), ["We met at 6 p.m. Monday came.", "Fine."])
        for bad in ("Dr", "dr."):
            with self.assertRaises(GrammarError):
                self.splitter.with_abbreviations([bad])
        for bad in ("", "a b", "a\nb"):
            with self.assertRaises(OutsideDomain):
                self.splitter.with_abbreviations([bad])

    def test_what_a_fold_refuses_and_the_ends_of_u64(self):
        for alternative in (0, 1, -1, 2, F(3, 2)):
            with self.assertRaises(OutsideDomain):
                PunktFold(self.splitter, alternative)
        with self.assertRaises(InexactRefused):
            PunktFold(self.splitter, 0.99)
        # Every exact threshold is taken, of either sign and however small, and is the one the result gives back.
        for held in (F(1, 3), -7, F(1, 1 << 100), F(1, 3 << 100), 0):
            taken = PunktFold(self.splitter, F(1, 2), held)
            taken.add_counts("x", 1, 0)
            taken.add_tokens(1)
            self.assertEqual(taken.result().threshold, held)
        fold = PunktFold(self.splitter)
        for word in ("", "a b", "Dr", "dr.", "."):
            with self.assertRaises(OutsideDomain):
                fold.add_counts(word, 1, 0)
        with self.assertRaises(OutsideDomain):
            fold.add_counts("x", -1, 0)
        for count in (2**64, 2**200):
            with self.assertRaises(Overflow):
                fold.add_tokens(count)
        with self.assertRaises(OutsideDomain):
            fold.merge(PunktFold(self.splitter, F(1, 2)))
        self.assertEqual((fold.tokens, fold.distinct), (0, 0))
        top = 2**64 - 1
        with self.assertRaises(Overflow):
            fold.add_counts("x", top, 1)
        fold.add_counts("x", top, 0)
        for more in (lambda: fold.add_counts("y", 1, 0), lambda: fold.add_tokens(1), lambda: fold.add("one more."),
                     lambda: fold.merge(fold)):
            with self.assertRaises(Overflow):
                more()
        fold.add(" — ")
        self.assertEqual((fold.tokens, fold.distinct), (top, 1))
        # Every token ends in a full stop: p0 is 1, the ratio is below 0, and the type is ordinary.
        x, = fold.result().types
        self.assertEqual((x.with_period, x.verdict), (top, "ordinary"))
        ratio, scaled = self.definition("x", top, 0, top, top)
        self.holds(x.log_lambda, ratio)
        self.holds(x.score, scaled)
        # One full stop among 2^64 − 2 tokens without: the penalty takes the score to nothing.
        fold = PunktFold(self.splitter)
        fold.add_counts("ab", 1, top - 1)
        ab, = fold.result().types
        self.assertEqual((ab.verdict, ab.score.hi), ("ordinary", 0.0))
        self.assertLess(ab.log_lambda.hi, -1e20)
        # A long type: e^(−length) leaves the doubles, and the score is enclosed still.
        fold = PunktFold(self.splitter)
        fold.add_counts("a" * 5000, 2**30, 0)
        fold.add_tokens(2**40)
        long, = fold.result().types
        self.assertEqual((long.length, long.verdict, long.score.lo), (5000, "ordinary", 0.0))
        self.assertGreater(long.score.hi, 0.0)


class Dunning(unittest.TestCase):
    """Dunning's log-likelihood ratio of two binomials (Dunning 1993, §5.3): each ratio against his definition
    computed here to sixty digits, inside the interval the binding gives; his Table 2 and Kiss & Strunk's Table 1 as
    printed; which proportion is the larger, exactly; and a threshold read only where the interval clears it."""

    # His Table 2, all 56 rows printed: −2 log λ, then k(AB), k(A¬B), k(¬AB) and k(¬A¬B), 31,777 bigrams in each.
    TABLE_2 = (("270.72", 110, 2442, 111, 29114), ("263.90", 29, 13, 123, 31612), ("256.84", 31, 23, 139, 31584),
               ("167.23", 10, 0, 3, 31764), ("157.21", 76, 104, 2476, 29121), ("157.03", 16, 16, 51, 31694),
               ("146.80", 9, 0, 5, 31763), ("115.02", 16, 0, 865, 30896), ("104.53", 10, 9, 41, 31717),
               ("100.96", 8, 2, 27, 31740), ("98.72", 12, 111, 14, 31640), ("95.29", 8, 5, 24, 31740),
               ("94.50", 10, 93, 6, 31668), ("91.40", 12, 111, 21, 31633), ("81.55", 10, 45, 35, 31687),
               ("76.30", 5, 13, 0, 31759), ("73.35", 16, 2536, 1, 29224), ("68.96", 6, 2, 45, 31724),
               ("68.61", 24, 43, 1316, 30394), ("61.61", 3, 0, 0, 31774), ("60.77", 6, 92, 2, 31677),
               ("57.44", 4, 11, 1, 31761), ("57.44", 4, 11, 1, 31761), ("57.14", 13, 7, 1327, 30430),
               ("53.98", 4, 1, 18, 31754), ("53.65", 4, 13, 2, 31758), ("52.33", 7, 61, 27, 31682),
               ("52.30", 5, 9, 25, 31738), ("49.79", 4, 61, 0, 31712), ("48.94", 9, 12, 429, 31327),
               ("48.85", 13, 1327, 12, 30425), ("48.80", 9, 4, 872, 30892), ("47.84", 4, 41, 1, 31731),
               ("47.20", 8, 27, 157, 31585), ("46.38", 10, 472, 20, 31275), ("45.53", 4, 18, 6, 31749),
               ("44.36", 7, 0, 1333, 30437), ("43.93", 5, 18, 33, 31721), ("43.61", 19, 50, 1321, 30387),
               ("43.35", 20, 2532, 25, 29200), ("43.07", 6, 875, 0, 30896), ("43.06", 3, 1, 10, 31763),
               ("41.69", 3, 29, 0, 31745), ("41.67", 3, 1, 13, 31760), ("40.68", 4, 5, 40, 31728),
               ("39.23", 9, 5, 1331, 30432), ("39.20", 5, 40, 25, 31707), ("38.87", 2, 0, 1, 31774),
               ("38.79", 3, 0, 48, 31726), ("38.51", 3, 23, 1, 31750), ("38.46", 4, 2, 98, 31673),
               ("38.28", 3, 12, 3, 31759), ("38.14", 6, 4, 432, 31335), ("37.20", 6, 41, 70, 31660),
               ("37.15", 2, 0, 2, 31773), ("36.98", 3, 10, 5, 31759))
    # Kiss & Strunk 2006, Table 1: the word after a sentence boundary, C(w2), C(w1, w2), and whether p1 > p2.
    TABLE_1 = (("ist", 9_758, 182, False), ("zu", 7_643, 71, False), ("dennoch", 231, 80, True),
               ("erstens", 38, 21, True))
    BOUNDARIES = 35_775

    @staticmethod
    def definition(k1, n1, k2, n2):
        """−2 log λ to sixty digits, from the formula as printed: 2·[log L(p1, k1, n1) + log L(p2, k2, n2) −
        log L(p, k1, n1) − log L(p, k2, n2)], L(p, k, n) = p^k (1 − p)^(n − k), a factor to the power 0 being 1."""
        with localcontext() as context:
            context.prec = 60
            ln = lambda q: (Decimal(q.numerator) / Decimal(q.denominator)).ln()
            log_l = lambda q, k, n: (k * ln(q) if k else 0) + ((n - k) * ln(1 - q) if n - k else 0)
            p1, p2, p = F(k1, n1), F(k2, n2), F(k1 + k2, n1 + n2)
            return 2 * (log_l(p1, k1, n1) + log_l(p2, k2, n2) - log_l(p, k1, n1) - log_l(p, k2, n2))

    def holds(self, interval, value):
        self.assertLessEqual(Decimal(interval.lo), value, (interval, value))
        self.assertLessEqual(value, Decimal(interval.hi), (interval, value))

    def test_dunnings_table_2_is_as_printed_by_rows_and_by_columns(self):
        for printed, ab, a_not_b, not_a_b, neither in self.TABLE_2:
            # B after A against B after anything else; and A before B against A before anything else.
            by_rows = (ab, ab + a_not_b, not_a_b, not_a_b + neither)
            by_columns = (ab, ab + not_a_b, a_not_b, a_not_b + neither)
            self.assertEqual(ab + a_not_b + not_a_b + neither, 31_777)
            exact = self.definition(*by_rows)
            self.assertEqual(exact.quantize(Decimal("0.01")), Decimal(printed))
            for counts in (by_rows, by_columns):
                found = log_likelihood(*counts)
                self.assertIsInstance(found, LogLikelihood)
                self.assertEqual((found.counts, found.ordering), (counts, 1))
                self.holds(found.ratio, exact)
                self.assertLess(found.ratio.hi - found.ratio.lo, 1e-9)
                self.assertIs(found.reaches(F(788, 100)), True)

    def test_kiss_and_strunks_table_1_and_which_way_each_word_leans(self):
        # Their text gives N = 847,206 and their Table 7 gives 847,207 for the same corpus. The printed ratios are
        # 169.8390, 298.8915, 221.4709 and 82.1377: the second count gives the first three, and the first the fourth.
        by_tokens = {847_207: ["169.8390", "298.8915", "221.4709", "82.1378"],
                     847_206: ["169.8395", "298.8921", "221.4707", "82.1377"]}
        for tokens, rounded in by_tokens.items():
            for (word, second, pair, attracted), to_four in zip(self.TABLE_1, rounded):
                found = pair_likelihood(pair, self.BOUNDARIES, second, tokens)
                counts = (pair, self.BOUNDARIES, second - pair, tokens - self.BOUNDARIES)
                self.assertEqual(found.counts, counts, word)
                self.assertEqual(found, log_likelihood(*counts))
                exact = self.definition(*counts)
                self.holds(found.ratio, exact)
                self.assertEqual(str(exact.quantize(Decimal("0.0001"))), to_four, word)
                self.assertLess(found.ratio.hi - found.ratio.lo, 1e-8)
                # Their eq. 7, C(w1, w2)/C(w1) > C(w2)/N, in whole numbers: the ordering, and nothing else, tells
                # a word that follows a boundary often from one that follows it seldom. All four pass 30.
                self.assertEqual(pair * tokens > second * self.BOUNDARIES, attracted, word)
                self.assertEqual(found.ordering, 1 if attracted else -1, word)
                self.assertIs(found.reaches(30), True)

    def test_seeded_counts_hold_the_definition_and_equal_proportions_are_exactly_0(self):
        rng = random.Random(20261223)
        zeros = held = 0
        for _ in range(1500):
            top = rng.choice([10, 1000, 10**6, 2**32, 2**62])
            n1, n2 = rng.randint(1, top), rng.randint(1, top)
            k1, k2 = rng.choice([0, n1, rng.randint(0, n1)]), rng.choice([0, n2, rng.randint(0, n2)])
            found, other = log_likelihood(k1, n1, k2, n2), log_likelihood(k2, n2, k1, n1)
            lo, hi = found.ratio.lo, found.ratio.hi
            self.assertEqual((other.ratio, other.ordering), (found.ratio, -found.ordering))
            self.assertEqual(found.ordering, (F(k1, n1) > F(k2, n2)) - (F(k1, n1) < F(k2, n2)))
            if k1 * n2 == k2 * n1:
                zeros += 1
                self.assertEqual((lo, hi, self.definition(k1, n1, k2, n2)), (0.0, 0.0, 0))
                continue
            held += 1
            self.holds(found.ratio, self.definition(k1, n1, k2, n2))
            self.assertGreaterEqual(lo, 0.0)
            self.assertGreater(hi, 0.0)
            # About (n1 + n2)·10^-14 wide, and a few units in the last place more.
            self.assertLessEqual(F(hi) - F(lo), F(n1 + n2, 10**14) + F(hi) / 10**15, (k1, n1, k2, n2))
        self.assertGreater(zeros, 200)
        self.assertGreater(held, 900)

    def test_a_threshold_is_reached_not_reached_or_left_undecided(self):
        found = log_likelihood(110, 2552, 111, 29_225)
        lo, hi = found.ratio.lo, found.ratio.hi
        self.assertLess(lo, hi)
        self.assertIs(found.reaches(F(lo)), True)
        self.assertIs(found.reaches(F(math.nextafter(lo, math.inf))), None)
        self.assertIs(found.reaches(F(hi)), None)
        self.assertIs(found.reaches(F(math.nextafter(hi, math.inf))), False)
        self.assertIs(found.reaches(-1), True)
        self.assertIs(found.reaches(F(1, 3 << 100)), True)
        self.assertIs(found.reaches(2**127 - 1), False)
        # A threshold is an exact number: a float is refused, never rounded.
        with self.assertRaises(InexactRefused):
            found.reaches(7.88)
        # Equal proportions: 0 reaches 0 and nothing above it.
        equal = log_likelihood(3, 10, 30, 100)
        self.assertEqual((equal.ratio.lo, equal.ratio.hi, equal.ordering), (0.0, 0.0, 0))
        self.assertEqual((equal.reaches(0), equal.reaches(F(1, 2**100))), (True, False))

    def test_the_intervals_are_pinned_to_the_bit(self):
        """The doubles themselves, which the npm package's tests pin too: nothing of a platform's mathematical
        library is in them."""
        top = 2**64 - 1
        for counts, lo, hi in [
            ((30, 100, 10, 100), "0x1.9f16a53639636p+3", "0x1.9f16a53639a57p+3"),
            ((110, 2552, 111, 29225), "0x1.0eb8cced486c3p+8", "0x1.0eb8cced49c49p+8"),
            ((21, 35775, 17, 811432), "0x1.488d116b7f54dp+6", "0x1.488d116c0eb37p+6"),
            ((1, 1, 0, 1), "0x1.62e42fefa39eep+1", "0x1.62e42fefa39f1p+1"),
            ((2**62, 2**63 - 1, 1, 2**63 - 1), "0x1.b9e1319cf4924p+62", "0x1.b9e1319cf49dap+62"),
            ((top, top, 1, top), "0x1.62e42fefa39e2p+65", "0x1.62e42fefa39fcp+65"),
        ]:
            ratio = log_likelihood(*counts).ratio
            self.assertEqual((ratio.lo.hex(), ratio.hi.hex()), (lo, hi), counts)
        # All of 1 against none of 1 is 4·ln 2: both logarithms are of 2, exact, and only ln 2's doubles widen it.
        four = log_likelihood(1, 1, 0, 1).ratio
        self.assertLessEqual(four.lo, 4 * math.log(2))
        self.assertLessEqual(4 * math.log(2), four.hi)
        self.assertLess(four.hi - four.lo, 4e-15)

    def test_what_it_refuses_and_the_ends_of_u64(self):
        top = 2**64 - 1
        for counts in ((0, 0, 1, 2), (1, 2, 0, 0), (3, 2, 1, 2), (1, 2, 3, 2), (-1, 2, 1, 2), (1.5, 2, 1, 2),
                       ("1", 2, 1, 2)):
            with self.assertRaises(OutsideDomain, msg=counts):
                log_likelihood(*counts)
        with self.assertRaises(Overflow):
            log_likelihood(1, 2, 1, top + 1)
        # A pair counted more often than a word, words more often than the tokens, a first word that never occurs,
        # and one that is every token.
        for counts in ((5, 4, 9, 100), (5, 9, 4, 100), (1, 101, 2, 100), (1, 60, 50, 100), (0, 0, 3, 100),
                       (100, 100, 100, 100)):
            with self.assertRaises(OutsideDomain, msg=counts) as e:
                pair_likelihood(*counts)
            self.assertIn("the log-likelihood ratio", str(e.exception))
        # At the ends of u64 it answers, or refuses where a quotient of two proportions leaves i128.
        self.assertEqual(log_likelihood(top, top, 1, top).ordering, 1)
        self.holds(log_likelihood(top, top, 1, top).ratio, self.definition(top, top, 1, top))
        with self.assertRaises(Overflow):
            log_likelihood(top - 2, top, 5, top - 4)
        # Where the totals are that large and the proportions that close, the interval is wide and says so.
        close = log_likelihood(3, top, 5, top - 4)
        self.holds(close.ratio, self.definition(3, top, 5, top - 4))
        self.assertEqual((close.ratio.lo, close.reaches(F(788, 100)), close.reaches(10**6)), (0.0, None, False))


class PunktToken(unittest.TestCase):
    """Punkt's token stage (Kiss & Strunk 2006, §2.2 and §4) against its rules written again here, from the paper:
    the tokens, the counts, Figure 3, the two ties by Dunning's definition to fifty digits, and the changes of
    Figure 1. The rules here are held to the paper by its Table 3; the binding is held to the rules mark for mark,
    over a text in which every change happens, seeded texts, and a model text with a known answer for every full
    stop."""

    NUMBER = "##number##"
    # Their Table 3: a type, and how often it is written upper-case and lower-case in all, after a sure sentence
    # boundary, and clearly inside a sentence.
    TABLE_3 = {"a": (2229, 34483, 720, 0, 654, 34466), "across": (2, 129, 1, 0, 0, 129),
               "actual": (3, 52, 2, 0, 0, 52), "ask": (9, 140, 1, 0, 7, 140), "psychologists": (2, 4, 1, 0, 0, 4),
               "smith": (348, 0, 6, 0, 218, 0)}
    LIST = ["inc", "etc", "dr"]

    def setUp(self):
        self.splitter = Splitter.read(SPLITTER)

    # --- the rules, written again -------------------------------------------------------------------------------

    @staticmethod
    def number(word):
        """A number: numerals only, of any script. A numeral is a character of a number category."""
        return all(unicodedata.category(ch)[0] == "N" for ch in word)

    @staticmethod
    def shown(marks):
        return [f"{m.first}>{m.tag}:{m.reason}" for m in marks]

    @classmethod
    def read(cls, text):
        """A text's tokens as the token stage reads them: (type, full stops, case, another terminator after them,
        where the first full stop stands, where the token ends, whether it is a single letter), in characters. The
        type is None for a run with no letter or numeral: an ellipsis standing alone, with two full stops in a row,
        or a terminator standing alone, with none; a run with neither is left out. A number has no case, and a
        single letter is one as written, a letter and no numeral."""
        out, at = [], 0
        for raw in text.split():
            start = text.index(raw, at)
            at = start + len(raw)
            core = [i for i, ch in enumerate(raw) if ch.isalnum()]
            if not core:
                if ".." in raw:
                    out.append((None, 2, "-", False, start + raw.index(".."), at, False))
                elif any(ch in ".!?" for ch in raw):
                    out.append((None, 0, "-", True, start, at, False))
                continue
            word, rest = raw[core[0]:core[-1] + 1], raw[core[-1] + 1:]
            stops = len(rest) - len(rest.lstrip("."))
            number = cls.number(word)
            case = "-" if number else "U" if word[0].isupper() else "L" if word[0].islower() else "-"
            other = any(ch in ".!?" for ch in rest[stops:])
            single = len(word) == 1 and word.isalpha() and not number
            out.append(("".join(ch.lower() for ch in word), stops, case, other, start + core[-1] + 1, at, single))
        return out

    @staticmethod
    def orthographic(case, upper, lower, upper_inside, lower_after):
        """Their Figure 3, over the four facts it reads."""
        if case == "U":
            return "boundary" if lower and not upper_inside else "undecided"
        if case == "L":
            return "none" if upper or not lower_after else "undecided"
        return "undecided"

    @staticmethod
    def ratio(pair, first, second, tokens):
        """Dunning's −2 log λ of a pair's four counts, from his definition to fifty digits, and whether the second
        follows the first more often than it follows another token (their eq. 7). None where the four make no
        table."""
        if first == 0 or first >= tokens or pair > first or pair > second or second - pair > tokens - first:
            return None
        k1, n1, k2, n2 = pair, first, second - pair, tokens - first
        with localcontext() as context:
            context.prec = 50

            def log_l(k, n, p):
                ln = lambda q: (Decimal(q.numerator) / Decimal(q.denominator)).ln()
                return (k * ln(p) if k else 0) + ((n - k) * ln(1 - p) if n - k else 0)

            p1, p2, p = F(k1, n1), F(k2, n2), F(k1 + k2, n1 + n2)
            return 2 * (log_l(k1, n1, p1) + log_l(k2, n2, p2) - log_l(k1, n1, p) - log_l(k2, n2, p)), p1 > p2

    @classmethod
    def rules(cls, texts, abbreviations, ordinals=True, collocation=F(788, 100), starter=F(30)):
        """Both passes of the token stage over texts: the counts, what they decide, and each text's marks as
        (stop, end, first tag, final tag, reason)."""
        fold = lambda word: cls.NUMBER if cls.number(word) else word

        def kind(word, stops, single):
            if word is None or stops >= 2:
                return "ellipsis"
            if single:
                return "initial"
            if cls.number(word):
                return "number"
            return "abbreviation" if word in abbreviations else "word"

        tokens = sure = 0
        count, after, pairs, facts = {}, {}, {}, {}
        for text in texts:
            before, previous = "doubt", None
            for word, stops, case, other, _, _, single in cls.read(text):
                if word is None:
                    before, previous = "doubt", None
                    continue
                tokens += 1
                sure += before == "sure"
                follows = None
                if stops < 2:
                    folded = fold(word)
                    count[folded] = count.get(folded, 0) + 1
                    after[folded] = after.get(folded, 0) + (before == "sure")
                    seen = facts.setdefault(folded, [False] * 4)
                    if case == "U":
                        seen[0] = True
                        seen[2] |= before == "inside"
                    elif case == "L":
                        seen[1] = True
                        seen[3] |= before == "sure"
                    if previous is not None:
                        pairs[previous, folded] = pairs.get((previous, folded), 0) + 1
                    if single or cls.number(word):
                        follows = folded
                previous = follows
                if other:
                    before = "doubt"
                else:
                    before = ("inside" if stops == 0
                              else "sure" if stops == 1 and kind(word, 1, single) == "word" else "doubt")

        def tied(pair, first, second, threshold):
            found = cls.ratio(pair, first, second, tokens)
            return found is not None and found[1] and found[0] >= Decimal(threshold.numerator) / threshold.denominator

        starters = sorted(w for w in count if after[w] and tied(after[w], sure, count[w], starter))
        collocations = sorted(p for p, n in pairs.items() if tied(n, count[p[0]], count[p[1]], collocation))
        marks = []
        for text in texts:
            mine, waiting = [], None
            for word, stops, case, _, stop, end, single in cls.read(text):
                # The token after a full stop decides it. An ellipsis or a terminator standing alone is that token
                # too, and one with no first letter: it says nothing, and the full stop before it keeps its tag.
                held, waiting = waiting, None
                if word is not None and held is not None:
                    at, what, own = held
                    nxt = fold(word)
                    seen = facts.get(nxt, [False] * 4)
                    says, starts = cls.orthographic(case, *seen), nxt in starters
                    first = mine[at][2]
                    if what in ("ellipsis", "abbreviation"):
                        if says == "boundary":
                            mine[at][3:] = [first + "S", "orthographic"]
                        elif case == "U" and starts:
                            mine[at][3:] = [first + "S", "starter"]
                    elif not starts and (own, nxt) in collocations:
                        mine[at][3:] = ["A", "collocation"]
                    elif says == "none":
                        mine[at][3:] = ["A", "orthographic"]
                    elif what == "initial" and case == "U" and not seen[1]:
                        mine[at][3:] = ["A", "initial"]
                if stops == 0:
                    continue
                what = kind(word, stops, single)
                if what == "number" and not ordinals:
                    what = "abbreviation" if word in abbreviations else "word"
                first = {"ellipsis": "E", "word": "S", "abbreviation": "A"}.get(what) or (
                    "A" if word in abbreviations else "S")
                if what != "word":
                    waiting = (len(mine), what, cls.NUMBER if what == "number" else word)
                mine.append([stop, end, first, first, "type"])
            marks.append([tuple(m) for m in mine])
        return SimpleNamespace(tokens=tokens, sure=sure, count=count, after=after, pairs=pairs, facts=facts,
                               starters=starters, collocations=collocations, marks=marks)

    def both(self, texts, abbreviations, **values):
        """The binding's context over texts, checked against the rules written again: every count it shows, every
        starter and collocation, and every text's marks."""
        fold = PunktContextFold(self.splitter, abbreviations, **values)
        for text in texts:
            fold.add(text)
        context, want = fold.result(), self.rules(texts, set(abbreviations), **values)
        self.assertIsInstance(context, PunktContext)
        self.assertEqual((fold.tokens, fold.sure, context.tokens, context.sure, context.undecided),
                         (want.tokens, want.sure, want.tokens, want.sure, 0))
        self.assertEqual((fold.distinct, fold.pairs), (len(want.count) - (self.NUMBER in want.count), len(want.pairs)))
        self.assertEqual([word for word, _ in context.starters], want.starters)
        self.assertEqual([(first, second) for first, second, _ in context.collocations], want.collocations)
        for word in want.count:
            self.assertEqual(fold.counts(word), (want.count[word], want.after[word]), word)
            self.assertEqual(context.written(word), tuple(want.facts[word]), word)
            self.assertEqual(context.is_starter(word), word in want.starters, word)
        for text, marks in zip(texts, want.marks):
            found = context.marks(text)
            self.assertEqual([(m.stop, m.end, m.first, m.tag, m.reason) for m in found], marks)
            self.assertTrue(all(m.ends_sentence == m.tag.endswith("S") for m in found))
        return fold, context, want

    # --- the paper's own figures --------------------------------------------------------------------------------

    def test_figure_3_decides_table_3_as_the_paper_says(self):
        facts = {word: (row[0] > 0, row[1] > 0, row[4] > 0, row[3] > 0) for word, row in self.TABLE_3.items()}
        said = {("a", "U"): "undecided", ("a", "L"): "none", ("smith", "U"): "undecided",
                ("across", "U"): "boundary", ("actual", "U"): "boundary", ("psychologists", "U"): "boundary",
                ("across", "L"): "none", ("actual", "L"): "none", ("psychologists", "L"): "none"}
        for (word, case), want in said.items():
            self.assertEqual(self.orthographic(case, *facts[word]), want, (word, case))
        # The same in a text: `across` is written lower-case and never upper-case inside a sentence, `smith` is a
        # name, and `a` is written both ways inside a sentence.
        text = ("He went across it. Across it he went. We met Smith there. Plan A is a plan. "
                "They sold pears etc. Across it he went. They sold pears etc. Smith went. They sold pears etc. A "
                "plan is good. They sold pears etc. across it.")
        _, context, _ = self.both([text], ["etc"])
        self.assertEqual((context.written("across"), context.written("smith"), context.written("a")),
                         ((True, True, False, False), (True, False, True, False), (True, True, True, False)))
        after_etc = [(m.tag, m.reason) for m in context.marks(text) if m.first == "A"]
        self.assertEqual(after_etc, [("AS", "orthographic"), ("A", "type"), ("A", "type"), ("A", "type")])

    def test_table_1s_four_words_are_starters_or_not_as_the_paper_says(self):
        # `<S>` 35,775 times; each word's count, and its count after `<S>`. All four ratios pass 30, as printed; only
        # the last two lean the right way.
        for tokens in (847_207, 847_206):
            for word, count, after, printed, starter in (("ist", 9758, 182, "169.8390", False),
                                                         ("zu", 7643, 71, "298.8915", False),
                                                         ("dennoch", 231, 80, "221.4709", True),
                                                         ("erstens", 38, 21, "82.1377", True)):
                value, leans = self.ratio(after, 35_775, count, tokens)
                self.assertLess(abs(value - Decimal(printed)), Decimal("0.001"), word)
                self.assertEqual((value >= 30, leans), (True, starter), word)
        self.assertIsNone(self.ratio(0, 2, 2, 3))

    # --- a text in which every change of Figure 1 happens -------------------------------------------------------

    @staticmethod
    def figure_1():
        rounds = "".join(
            "The cat sat with J. Smith and Lee on the mat. However we left it with Lee. "
            f"It rained on the {1 + i % 28}. Juni and then stopped. " for i in range(40))
        return rounds + (
            "We wrote to Acme Inc. about it. We wrote to Acme Inc. The cat sat. "
            "They sold pears etc. However we left. He waited... and left. He waited... The cat sat. "
            "So it went on ... However we left. We met K. Lee there. See plan B. The cat sat. "
            "Take vitamin C. and rest. It rained in 1990. The cat sat. See page 7. and rest. "
            "We met Dr. Smith and Dr. Novak")

    FIGURE_1 = ["A>A:type", "S>S:type", "A>AS:orthographic", "S>S:type", "A>AS:starter", "S>S:type", "E>E:type",
                "S>S:type", "E>ES:orthographic", "S>S:type", "E>ES:starter", "S>S:type", "S>A:initial", "S>S:type",
                "S>S:type", "S>S:type", "S>A:orthographic", "S>S:type", "S>S:type", "S>S:type", "S>A:orthographic",
                "S>S:type", "A>A:type", "A>A:type"]

    def test_every_change_of_figure_1_happens_and_by_the_heuristic_that_makes_it(self):
        text = self.figure_1()
        fold, context, _ = self.both([text], self.LIST)
        self.assertEqual([word for word, _ in context.starters], ["however", "it", "the"])
        self.assertEqual([c[:2] for c in context.collocations], [(self.NUMBER, "juni"), ("j", "smith")])
        self.assertEqual((context.ordinals, context.thresholds, context.abbreviations()),
                         (True, (F(788, 100), F(30)), ["dr", "etc", "inc"]))
        shown = [f"{m.first}>{m.tag}:{m.reason}" for m in context.marks(text)]
        # Forty rounds: an initial tied to its name, two sentence ends, an ordinal tied to its month, a sentence end.
        self.assertEqual(shown[:200], ["S>A:collocation", "S>S:type", "S>S:type", "S>A:collocation", "S>S:type"] * 40)
        self.assertEqual(shown[200:], self.FIGURE_1)
        # Each tie's ratio is the pair's, by its four counts, and is a LogLikelihood like any other.
        word, ratio = context.starters[0]
        self.assertIsInstance(ratio, LogLikelihood)
        self.assertEqual(ratio, pair_likelihood(fold.counts(word)[1], fold.sure, fold.counts(word)[0], fold.tokens))
        first, second, ratio = context.collocations[1]
        self.assertEqual(ratio, pair_likelihood(40, fold.counts(first)[0], fold.counts(second)[0], fold.tokens))
        # With numbers not treated as ordinals, a number with a full stop is a word like any other.
        _, plain, _ = self.both([text], self.LIST, ordinals=False)
        without = [f"{m.first}>{m.tag}:{m.reason}" for m in plain.marks(text)]
        changed = [i for i, (a, b) in enumerate(zip(shown, without)) if a != b]
        self.assertEqual(changed, [5 * i + 3 for i in range(40)] + [220])
        self.assertTrue(all(without[i] == "S>S:type" for i in changed) and not plain.ordinals)
        self.assertNotEqual(plain, context)
        self.assertIn("PunktContext(tokens=", repr(context))
        self.assertIn("PunktContextFold(tokens=", repr(fold))
        self.assertEqual(repr(context.marks(text)[0]),
                         "PunktMark(stop=18, end=19, first='S', tag='A', reason='collocation')")

    # --- the three languages held to one answer -----------------------------------------------------------------

    WORDS = ["the", "The", "cat", "Cat", "sat", "Smith", "Novak", "j", "J", "b", "7", "12", "1990", "inc", "etc", "dr",
             "Dr", "however", "However", "it", "mat", "and", "u.s", "x"]
    ENDS = ["", "", "", "", ".", ".", "...", "?", ".\"", "!"]
    # The SHA-256 of every mark of the seeded text of 400 tokens, one line each, for seeds 0 to 5: the crate's own
    # tests and the npm package's hold the same six.
    SEEDED = ["f81b343921071d9d6d2eaad6b67dde2e749dc652a0dbe53a5e6dbdcb4c5ba951", "7b9afe63cbe22c0aa1ee2ee4b83aadf36071657ebd5434a57b155dd20d1b1e8f", "f33edd35da188537de274f1605fed321b398c55a5178eb3bca6355192323c16f", "f2421cf5164d07397288cf61560f387966a7ab7f212786adc952b7b172e7c477", "ebadf9abc8b9986704a4302870f624deee8857592ae1ff7a07b07bed42e26a62", "0056e6986539e3c2a75228633c836ea766fae47cf277db6968d96c9e05bc418e"]

    @classmethod
    def seeded_text(cls, seed, tokens):
        """A text by SplitMix64, as the crate's tests and the npm package's build it."""
        mask, state, text = 2**64 - 1, seed, ""
        for _ in range(tokens):
            state = (state + 0x9E3779B97F4A7C15) & mask
            z = state
            z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & mask
            z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & mask
            pick = z ^ (z >> 31)
            if pick % 23 == 0:
                text += "... "
            elif text.endswith(". ") and not text.endswith(".. ") and pick % 2 == 0:
                text += "However " if pick % 4 == 0 else "It "
            else:
                text += cls.WORDS[pick % 24] + cls.ENDS[(pick >> 8) % 10] + " "
        return text

    def test_seeded_texts_give_the_marks_the_other_two_languages_give(self):
        reasons = set()
        for seed in range(40):
            text = self.seeded_text(seed, 400)
            _, context, _ = self.both([text], self.LIST + ["u.s", "b"])
            marks = context.marks(text)
            reasons |= {(m.first, m.tag, m.reason) for m in marks}
            if seed < len(self.SEEDED):
                lines = "".join(f"{m.stop} {m.end} {m.first} {m.tag} {m.reason}\n" for m in marks)
                self.assertEqual(hashlib.sha256(lines.encode()).hexdigest(), self.SEEDED[seed], seed)
        # Every change of Figure 1 is met, and each reason.
        self.assertEqual({r for _, _, r in reasons}, {"type", "orthographic", "starter", "collocation", "initial"})
        self.assertEqual({(a, b) for a, b, _ in reasons},
                         {("A", "A"), ("A", "AS"), ("E", "E"), ("E", "ES"), ("S", "S"), ("S", "A")})

    # --- a model text with a known answer for every full stop ---------------------------------------------------

    NAMES = ("Smith Jones Miller Brown Keller Novak Rossi Tanaka Okafor Larsen Weber Moreau Castro Dubois Fischer "
             "Hansen Ivanov Jensen Kowalski Marino Olsen Petrov Quinn Romero Schmidt London Paris Berlin Vienna "
             "Oslo Madrid Lisbon Prague Dublin Zurich").split()
    COMMON = ("the of and to in is that for it as was with be by on not he this are or his from at which but have an "
              "had they you were their one all we can her has there been if more when will would who so no out up "
              "said what its about than into them only other new some could time these two may then do first any my "
              "now such like our over man me even most made after also did many before must through years where").split()

    @classmethod
    def model(cls, seed, sentences, ordinals):
        """A text built the way the paper describes text, and for every token-final full stop its true tag."""
        rng = random.Random(seed)
        syllables = "ba ko mi ren tu sal vor den pil gra mon tek lir sho fen dau wex zim cal hob".split()
        words = cls.COMMON + [a + b for a in syllables for b in syllables]
        weights = [1 / (rank + 3) for rank in range(len(words))]
        plain = lambda n: rng.choices(words, weights, k=n)
        out, truth = [], []

        def phrase():
            roll, part = rng.random(), []
            if roll < 0.10:
                part += [rng.choice("Dr Mr Mrs Prof St Gen Sen Rep".split()) + ".", rng.choice(cls.NAMES)]
                truth.append("A")
            elif roll < 0.17:
                part += plain(1) + [rng.choice("e.g i.e vs approx cf ca".split()) + "."] + plain(2)
                truth.append("A")
            elif roll < 0.22:
                part += [rng.choice("etc Inc Co Corp Ltd p.m a.m".split()) + "."] + plain(1)
                truth.append("A")
            elif roll < 0.30:
                for _ in range(rng.choice((1, 1, 2))):
                    part.append(rng.choice("ABCDEFGHJKLMNPRSTW") + ".")
                    truth.append("A")
                part.append(rng.choice(cls.NAMES))
            elif roll < 0.33:
                part += [plain(1)[0] + "..."] + plain(1)
                truth.append("E")
            elif roll < 0.38 and ordinals:
                part += ["am", f"{rng.randint(1, 30)}.", rng.choice("Januar Februar Juni Juli August Oktober".split())]
                truth.append("A")
            elif roll < 0.44:
                part.append(rng.choice(cls.NAMES))
            elif roll < 0.47:
                part.append(str(rng.randint(2, 9999)))
            return part + plain(rng.randint(1, 5))

        for _ in range(sentences):
            roll = rng.random()
            body = [rng.choice("The He She It In But However They We This There When".split()) if roll < 0.62
                    else rng.choice(cls.NAMES) if roll < 0.78 else plain(1)[0].capitalize()]
            for _ in range(rng.randint(1, 4)):
                body += phrase()
            roll = rng.random()
            if roll < 0.06:
                body.append(rng.choice("etc Inc Co Corp Ltd p.m a.m".split()) + ".")
                truth.append("AS")
            elif roll < 0.09:
                body[-1] += "..."
                truth.append("ES")
            elif roll < 0.13:
                body.append(f"{rng.randint(2, 9999)}.")
                truth.append("S")
            elif roll < 0.15:
                body += ["plan", rng.choice("BC") + "."]
                truth.append("S")
            elif roll < 0.20:
                body[-1] += "?"
            else:
                body[-1] += "."
                truth.append("S")
            out += body
        return " ".join(out), truth

    def test_a_model_text_is_marked_as_the_rules_say_and_far_better_than_by_the_type_stage_alone(self):
        for seed, ordinals in ((1, False), (2, True)):
            text, truth = self.model(seed, 2500, ordinals)
            learnt = punkt_types(self.splitter, text).abbreviations()
            _, context, want = self.both([text], learnt)
            marks = context.marks(text)
            self.assertEqual(marks, punkt_marks(self.splitter, text))
            self.assertEqual(len(marks), len(truth))
            self.assertGreater(len(context.starters), 8)
            ends = lambda tags: sum(("S" in tag) != ("S" in true) for tag, true in zip(tags, truth))
            alone, whole = ends([m.first for m in marks]), ends([m.tag for m in marks])
            # The type stage alone gets more than one sentence end in twenty-five wrong; the two stages fewer than
            # one in thirty-five.
            self.assertGreater(alone * 25, len(truth), (alone, len(truth)))
            self.assertLess(whole * 35, len(truth), (whole, len(truth)))
            # What is still wrong is what the paper says it leaves: a single letter or a number that ends a
            # sentence (never made a boundary, their §4.3), and an abbreviation or an ellipsis that ends one
            # before a name, which is never lower-case and no frequent starter.
            tokens = [t for t in self.read(text) if t[0] is not None]
            at = {t[5]: i for i, t in enumerate(tokens)}
            for mark, true in zip(marks, truth):
                if ("S" in mark.tag) == ("S" in true):
                    continue
                word, nxt = tokens[at[mark.end]][0], tokens[at[mark.end] + 1]
                if true == "S":
                    self.assertTrue(len(word) == 1 or word.isnumeric(), (word, mark))
                else:
                    self.assertIn(true, ("AS", "ES"))
                    self.assertEqual((nxt[2], context.written(nxt[0])[1], context.is_starter(nxt[0])),
                                     ("U", False, False), (word, nxt, mark))

    # --- offsets, counts, merging and what is refused -----------------------------------------------------------

    def test_an_ellipsis_standing_alone_is_what_follows_the_full_stop_before_it_and_says_nothing(self):
        # The token after `Inc.`, after `waited...` and after `J.` is an ellipsis standing alone. It has no first
        # letter, so the full stop before it keeps the type stage's tag, and the word after decides the ellipsis alone.
        text = ("We saw the cat. We wrote to Acme Inc. ... The cat sat. He waited... ... The cat left. "
                "We met J. ... Smith there.")
        _, context, _ = self.both([text], ["inc"])
        shown = lambda t: [f"{m.first}>{m.tag}:{m.reason}" for m in context.marks(t)]
        self.assertEqual(shown(text), ["S>S:type", "A>A:type", "E>ES:orthographic", "S>S:type", "E>E:type",
                                       "E>ES:orthographic", "S>S:type", "S>S:type", "E>E:type", "S>S:type"])
        # Without the ellipsis between them, the word decides the full stop before it.
        self.assertEqual(shown(text.replace(". ... ", ". ")),
                         ["S>S:type", "A>AS:orthographic", "S>S:type", "E>ES:orthographic", "S>S:type", "S>A:initial",
                          "S>S:type"])
        # The fold counts it the same way: no pair is counted across such an ellipsis.
        fold = PunktContextFold(self.splitter, ["inc"])
        fold.add("On 5. ... Mai we met J. ... Smith there.")
        self.assertEqual(fold.pairs, 0)
        fold.add("On 5. Mai we met J. Smith there.")
        self.assertEqual(fold.pairs, 2)

    def test_every_type_the_type_stage_learns_is_taken_whatever_its_lower_case_ends_with(self):
        # The lower case of `İ` is `i` and a combining dot, which is no letter: a type may end with it, the type
        # stage learns it, and the token stage takes the learnt list. Until the second scoring found it, the token
        # stage asked a type to end with a letter or numeral and refused this text.
        text = "İ. İ. İ. a b c d e f g h i j k"
        learnt = punkt_types(self.splitter, text).abbreviations()
        self.assertEqual(learnt, ["i\u0307"])
        marks = punkt_marks(self.splitter, text)
        # Each `İ.` is a single letter: before another, a name never written lower-case; before `a`, a word never
        # written lower-case after a sure sentence boundary.
        self.assertEqual(self.shown(marks), ["A>A:initial", "A>A:initial", "A>A:orthographic"])
        _, context, _ = self.both([text], learnt)
        self.assertEqual(context.marks(text), marks)

    def test_a_single_letter_is_one_as_written_whatever_its_lower_case_is(self):
        # `İ` is one letter and its lower case two characters. It is a single letter all the same: a possible
        # initial, counted in a pair, and never the end of a sentence by what follows it.
        text = "We met İ. Kaya there. Then İ. Kaya left. We met I. Kaya too."
        fold, context, _ = self.both([text], [])
        self.assertEqual(fold.pairs, 2)
        self.assertEqual(self.shown(context.marks(text)), ["S>A:initial", "S>S:type"] * 3)
        # Listed by the type stage or not, it is read as a single letter, not as an abbreviation that may end its
        # sentence.
        _, listed, _ = self.both([text], ["i\u0307"])
        self.assertEqual(self.shown(listed.marks(text)),
                         ["A>A:initial", "S>S:type", "A>A:initial", "S>S:type", "S>A:initial", "S>S:type"])

    def test_a_numeral_of_any_script_is_a_number_with_no_case_and_never_an_initial(self):
        # `Ⅷ` is a numeral that is also upper-case and a letter, `ⅷ` one that is lower-case, `〇` one that is a
        # letter, `٥` a digit of another script. Each is a number: counted as the one number type, with no case,
        # and never a single letter. So a text is marked the same whichever of them stands where `5` stood.
        with_ = lambda numeral: (
            "".join(f"It rained on the {numeral}. Juni and then stopped. We left. " for _ in range(40))
            + f"See page {numeral}. and rest. Then {numeral}. Smith came. It is {numeral}")
        plain = with_("5")
        fold_5, context_5, _ = self.both([plain], [])
        want = self.shown(context_5.marks(plain))
        self.assertTrue({"S>A:collocation", "S>A:orthographic"} <= set(want))
        _, off_5, _ = self.both([plain], [], ordinals=False)
        for numeral in ("Ⅷ", "ⅷ", "〇", "٥", "Ⅷ〇"):
            text = with_(numeral)
            fold, context, _ = self.both([text], [])
            self.assertEqual(self.shown(context.marks(text)), want, numeral)
            # The counts are the number type's, and it is written in no way.
            self.assertEqual(fold.counts(numeral), fold_5.counts("5"), numeral)
            self.assertEqual(fold.counts(numeral), fold.counts(self.NUMBER), numeral)
            self.assertEqual((fold.distinct, fold.pairs), (fold_5.distinct, fold_5.pairs), numeral)
            self.assertEqual((context.written(numeral), context.written("5")), ((False,) * 4,) * 2, numeral)
            self.assertEqual([c[:2] for c in context.collocations], [c[:2] for c in context_5.collocations], numeral)
            # With numbers not treated as ordinals each is a word like any other.
            _, off, _ = self.both([text], [], ordinals=False)
            self.assertEqual(self.shown(off.marks(text)), self.shown(off_5.marks(plain)), numeral)
            self.assertEqual(set(self.shown(off.marks(text))), {"S>S:type"}, numeral)

    def test_a_terminator_standing_alone_puts_what_follows_in_doubt_and_gets_no_mark(self):
        # Some languages set a space before `?` and `!`. Such a mark is a token with no letter or numeral: no token
        # of the count and no mark, but what follows it is in doubt, as after the same mark written against its
        # word, and never clearly inside a sentence.
        detached = "Is it so ? Yes it is ! Yes we do . Then we left"
        attached = "Is it so? Yes it is! Yes we do. Then we left"
        (apart, context_apart, _), (joined, context_joined, _) = self.both([detached], []), self.both([attached], [])
        for word in ("yes", "it", "then"):
            self.assertEqual(context_apart.written(word), context_joined.written(word), word)
        self.assertEqual((context_apart.written("yes"), context_apart.written("then")),
                         ((True, False, False, False),) * 2)
        # A full stop standing alone ends no token: no mark, and what follows is in doubt, where the same full stop
        # written against its word is a sure sentence boundary.
        self.assertEqual((apart.tokens, apart.sure, joined.tokens, joined.sure), (12, 0, 12, 1))
        self.assertEqual(context_apart.marks(detached), [])
        # No pair is counted across one, and the full stop before one keeps its tag.
        fold = PunktContextFold(self.splitter, ["inc"])
        fold.add("On 5 ! Mai we met J ? Smith there.")
        self.assertEqual(fold.pairs, 0)
        text = "We saw the cat. We wrote to Acme Inc. ! The cat sat. We met J. ? Smith there."
        _, context, _ = self.both([text], ["inc"])
        self.assertEqual(self.shown(context.marks(text)), ["S>S:type", "A>A:type", "S>S:type", "S>S:type", "S>S:type"])
        # A token with no letter, numeral or terminator is still nothing at all.
        dashed = "We saw the cat. We wrote to Acme Inc. — The cat sat."
        _, context, _ = self.both([dashed], ["inc"])
        self.assertEqual(self.shown(context.marks(dashed)), ["S>S:type", "A>AS:orthographic", "S>S:type"])

    def test_a_mark_says_where_its_full_stop_stands_in_characters(self):
        text = "Élan «vital». Она сказала: \"Да.\" 😀 Он (см. стр. 5) ушёл... ... 𝔘𝔫𝔡 so weiter usw. Конец."
        _, context, _ = self.both([text], ["см", "стр", "usw"])
        marks = context.marks(text)
        self.assertTrue(all(text[m.stop] == "." for m in marks))
        self.assertEqual([(text[:m.end].split()[-1], m.tag) for m in marks],
                         [("\"Да.\"", "S"), ("(см.", "A"), ("стр.", "A"), ("ушёл...", "E"), ("...", "E"),
                          ("usw.", "A"), ("Конец.", "S")])
        # The crate counts bytes; here an index is a character's, and the two differ on this text.
        self.assertLess(marks[-1].end, len(text.encode()))
        self.assertEqual(marks[-1].end, len(text))
        self.assertIsInstance(marks[0], PunktMark)
        self.assertEqual(marks[0], context.marks(text)[0])
        self.assertNotEqual(marks[0], marks[1])

    def test_the_counts_are_the_texts_and_a_fold_of_parts_merged_is_the_fold_of_the_whole(self):
        text = "Stop. Go on? Yes. No! Wait... Go. A. Lee and 7. Mai. It is U.S. law. Go"
        fold, context, _ = self.both([text], ["u.s"])
        self.assertEqual((fold.tokens, fold.sure, fold.distinct, fold.pairs), (17, 5, 13, 2))
        self.assertEqual([fold.counts(w) for w in ("go", "a", "7", "123", "wait", "nowhere")],
                         [(3, 2), (1, 1), (1, 0), (1, 0), (0, 0), (0, 0)])
        self.assertEqual((context.written("yes"), context.written("on"), context.written("wait")),
                         ((True, False, False, False), (False, True, False, False), None))
        texts = [self.figure_1(), text, "We met J. Smith at 5. Then K. Novak came... The end."]
        whole, _, _ = self.both(texts, self.LIST + ["u.s"])
        left, right = (PunktContextFold(self.splitter, self.LIST + ["u.s"]) for _ in range(2))
        left.add(texts[0])
        right.add(texts[1])
        right.add(texts[2])
        left.merge(right)
        self.assertEqual(left.result(), whole.result())
        self.assertEqual((left.tokens, left.sure, left.distinct, left.pairs),
                         (whole.tokens, whole.sure, whole.distinct, whole.pairs))
        # A text is not its two halves: a text's first token is in doubt, and no pair is counted across two texts.
        halves, one = (PunktContextFold(self.splitter, []) for _ in range(2))
        halves.add("We met J.")
        halves.add("Smith there.")
        one.add("We met J. Smith there.")
        self.assertEqual(((halves.tokens, halves.pairs), (one.tokens, one.pairs)), ((5, 0), (5, 1)))
        # Folds made with other values do not merge, and stay as they were.
        for other in (PunktContextFold(self.splitter, ["inc"]),
                      PunktContextFold(self.splitter, self.LIST + ["u.s"], ordinals=False),
                      PunktContextFold(self.splitter, self.LIST + ["u.s"], collocation=F(789, 100)),
                      PunktContextFold(self.splitter, self.LIST + ["u.s"], starter=31),
                      PunktContextFold(Splitter.read(SPLITTER.replace(". ! ?", ". !")), self.LIST + ["u.s"])):
            with self.assertRaises(OutsideDomain):
                left.merge(other)
        self.assertEqual(left.result(), whole.result())
        self.assertEqual(punkt_marks(self.splitter, ""), [])
        self.assertEqual(PunktContextFold(self.splitter, []).result().marks("No stop here"), [])

    def test_thresholds_of_any_size_and_what_is_refused(self):
        text, top = self.figure_1(), 2**127 - 1
        with_ = lambda **values: self.context(text, **values)
        none = with_(collocation=top, starter=top)
        self.assertEqual((none.starters, none.collocations, none.thresholds), ([], [], (F(top), F(top))))
        most, all_ = with_(collocation=F(1, top), starter=F(1, top)), with_(collocation=-top, starter=-top)
        self.assertEqual((most.starters, most.collocations), (all_.starters, all_.collocations))
        self.assertTrue(len(most.starters) > 3 and len(most.collocations) > 2)
        self.assertTrue(all(ratio.ordering == 1 for _, ratio in most.starters))
        # A threshold a ratio's interval holds proves neither answer: the tie is not taken, and is counted.
        paper = with_()
        ratio = next(r for first, _, r in paper.collocations if first == "j").ratio
        self.assertLess(ratio.lo, ratio.hi)
        open_ = with_(collocation=F((ratio.lo + ratio.hi) / 2))
        self.assertEqual((paper.undecided, open_.undecided), (0, 1))
        self.assertNotIn("j", [first for first, _, _ in open_.collocations])
        # An abbreviation is written as the type stage writes a type, and what is refused of the one is refused of
        # the other in the same words.
        for bad, why in (("", "is empty or holds a space"), ("a b", "is empty or holds a space"),
                         ("Dr", "is not lower-cased"), ("dr.", "is written without its final full stop")):
            for what, make in (("abbreviation", lambda: PunktContextFold(self.splitter, [bad])),
                               ("type", lambda: PunktFold(self.splitter).add_counts(bad, 1, 0))):
                with self.assertRaises(OutsideDomain, msg=bad) as caught:
                    make()
                self.assertIn(f"the {what} `{bad}` {why}", str(caught.exception))
        # Whatever the type stage takes as a type, the token stage takes as an abbreviation.
        for word in ("i\u0307", "di\u0307", ".dr", "(dr", "…", "x²", "٣"):
            PunktFold(self.splitter).add_counts(word, 1, 0)
            PunktContextFold(self.splitter, [word])
        kept = PunktContextFold(self.splitter, ["u.s", "dr", "dr", "5", "ß", "x²"]).result().abbreviations()
        self.assertEqual(kept, ["5", "dr", "u.s", "x²", "ß"])
        # A list is a list, and a threshold an exact number.
        with self.assertRaises(TypeError):
            PunktContextFold(self.splitter, "dr")
        with self.assertRaises(InexactRefused):
            PunktContextFold(self.splitter, [], collocation=7.88)
        with self.assertRaises(Overflow):
            PunktContextFold(self.splitter, [], starter=2**127)

    def context(self, text, **values):
        fold = PunktContextFold(self.splitter, self.LIST, **values)
        fold.add(text)
        return fold.result()


if __name__ == "__main__":
    unittest.main()
