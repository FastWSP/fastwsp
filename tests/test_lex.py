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
import math
import random
import re
import unittest
from decimal import Decimal, localcontext
from fractions import Fraction as F
from pathlib import Path

from fastwsp import GrammarError, InexactRefused, OutsideDomain, Overflow
from fastwsp.ground.lex import (
    LogLikelihood,
    Pieces,
    PunktFold,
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


if __name__ == "__main__":
    unittest.main()
