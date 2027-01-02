"""tools/memory.py: the memory run in Python, and the table that sets memory runs side by side (LLD §9.6).

    python tools/memory.py                    each case in a fresh process of its own: one line a case
    python tools/memory.py --case NAME        one case, in this process (what the run above starts for each)
    python tools/memory.py --table FILE...    set the runs in FILE... side by side, as Markdown, and hold Rust's and
                                              JavaScript's lines to tests/memory-budget.txt

The cases are the ones lib/rust/tests/memory.rs and tools/memory.mjs run: `load`, the package imported; `forward`,
the timing run's workload through every exact, float and scaled pass; `stream`, an observed fold over table D5's 512
points added 1,000 times; `stream-block`, the same with the points given as two blocks, the inputs and the classes;
`result`, the first fold's result read, which compiles its lookup into a network; `table-250` and `table-1000`, an
observed table of that many distinct inputs over a 64 x 64 domain; `tiling`, `bm25`, `rank`, `bayes`, `lex`, `vectors`,
`vectors-int16`, `two-way`, `permutation`, `learning`, `averaged`, `rows`, `pagerank`, `bits`, `gain`, `ranking`, `mcnemar`, `punkt`,
`likelihood`, `punkt-token`, `align`, `span`, `strict`, `collection-bytes`, `scan-names`, `scan-matcher`, `pick`, `tally-pairs`, `tally-heavy`, `wide-64`, `wide-4096`, `token`, `claims`, `horn`, `score-confusion`, `components`, `sample`, `fact-store`, `fact-merge`, `match`, `bayes-prefix`, `pattern-growth`, `pattern-shared`, `claim-record`, `in-force`, `exposure`, `many-coders`, `block-test`, `tally-association`, `meeting`, `seed-choice`, `pairing`, `cheapest`, `concept`, `align-runs`, `strong`, `score-pairs`, `wide-sqrt-4096`, `wide-nearest-4096`, `wide-matrix-64`, `wide-matrix-cap`, `num-exp` and `pick-divisors`, as lib/rust/tests/memory.rs's module text says. A package that does not have what a case uses, as a
release from before blocks, gives no line for it. A line is

    memory <library> <version> <case> peak <bytes> [held <bytes>]

Each library measures what it can measure exactly:
- rust: the bytes the core allocates, counted by the test's own allocator; `held` is what the result still holds.
- js: the growth of the WebAssembly module's memory over the case, in a fresh Worker. That memory never shrinks.
- python: the growth of the process's peak resident memory over the case, in a fresh process. It depends on the
  machine and on Python's own heap, so it is reported and compared, never held to a limit.

Rust's and JavaScript's figures are the same on every machine, so the table fails a line of either over its limit in
tests/memory-budget.txt. Only the last run of each is held to the limits: a run before it, such as the last release
beside the new build, is set beside it for comparison. Where a later Python run of a case takes more than half as much again as the first, it prints
a GitHub Actions warning, which marks the run without failing it.
"""
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BUDGET = ROOT / "tests" / "memory-budget.txt"
CASES = ["load", "forward", "stream", "stream-block", "result", "table-250", "table-1000", "tiling", "bm25", "rank",
         "bayes", "lex", "vectors", "vectors-int16", "two-way", "permutation", "learning", "averaged", "rows", "pagerank", "bits", "gain",
         "ranking", "mcnemar", "punkt", "likelihood", "punkt-token", "align", "span", "strict", "collection-bytes", "scan-names", "scan-matcher", "pick", "tally-pairs", "tally-heavy", "wide-64", "wide-4096", "token", "claims", "horn", "score-confusion", "components", "sample", "fact-store", "fact-merge", "match", "bayes-prefix",
         "pattern-growth", "pattern-shared",
         "claim-record", "in-force", "exposure",
         "many-coders", "block-test",
         "tally-association", "meeting", "seed-choice", "pairing", "cheapest", "concept", "align-runs", "strong",
         "score-pairs", "wide-sqrt-4096", "wide-nearest-4096", "wide-matrix-64", "wide-matrix-cap", "num-exp",
         "pick-divisors"]
WORDS = ["connection", "connected", "running", "generalization", "relational", "hopefully", "agreed", "caresses",
         "ponies", "cats", "feed", "motoring", "singing", "conditional", "rational", "valency", "digitizer", "radically",
         "differently", "analogous", "vietnamization", "predication", "operator", "feudalism", "decisiveness",
         "hopefulness", "callousness", "formality", "sensitivity", "sensibility", "triplicate", "formative", "formalize",
         "electricity", "electrical", "hopeful", "goodness", "revival", "allowance", "inference", "airliner",
         "gyroscopic", "adjustable", "defensible", "irritant", "replacement", "adjustment", "dependent"]


def sentence_words(j):
    """The words of sentence j of the lex case's text, in order, as lib/rust/tests/memory.rs gives them."""
    return [WORDS[(j * 7 + i * 13) % 48] for i in range(12)]


def lex_text():
    """The lex case's text: 100 paragraphs of 20 sentences of twelve words, as lib/rust/tests/memory.rs makes it."""
    def sentence(j):
        s = " ".join(sentence_words(j))
        return s[0].upper() + s[1:] + "."
    return "\n\n".join(" ".join(sentence(p * 20 + q) for q in range(20)) for p in range(100))
JUDGED = ("rust", "js")
MORE = 1.5


def peak_rss():
    """The process's peak resident memory so far, in bytes."""
    if sys.platform == "win32":
        import ctypes
        from ctypes import wintypes

        class Counters(ctypes.Structure):
            _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
                (name, ctypes.c_size_t) for name in (
                    "PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage",
                    "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage")]

        kernel32, psapi = ctypes.WinDLL("kernel32"), ctypes.WinDLL("psapi")
        kernel32.GetCurrentProcess.restype = wintypes.HANDLE
        psapi.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(Counters), wintypes.DWORD]
        psapi.GetProcessMemoryInfo.restype = wintypes.BOOL
        counters = Counters()
        counters.cb = ctypes.sizeof(counters)
        if not psapi.GetProcessMemoryInfo(kernel32.GetCurrentProcess(), ctypes.byref(counters), counters.cb):
            raise SystemExit("memory: GetProcessMemoryInfo failed")
        return counters.PeakWorkingSetSize
    import resource
    peak = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return peak if sys.platform == "darwin" else peak * 1024  # bytes on macOS, KiB elsewhere


def case(name):
    """Run one case in this process and print its line."""
    before = peak_rss()
    import fastwsp
    if name == "load":
        return report(fastwsp.__version__, name, peak_rss() - before)
    from fastwsp.make import data
    if name == "forward":
        from fastwsp.ground.net import Network, forward, scaled
        widths = [16, 64, 64, 16]
        kinds = [([-1, 1], [1]), ([-1, 0, 1], [1]), ([0] * 12 + [-3, -2, -1, 1, 2, 3], [1]), (None, None),
                 ([-5, -4, -3, -2, -1, 1, 2, 3, 4, 5], [7, 9, 10])]
        xs = [[(7 * p + 3 * i + p * i) % 6 for i in range(widths[0])] for p in range(1000)]
        box = [range(6)] * widths[0]
        before = peak_rss()
        for nums, dens in kinds:
            net = Network.random(widths, 1, nums, dens)
            for mode in ("exact", "float"):
                for x in xs:
                    forward(net, x, mode)
            whole = scaled(net, box)
            for x in xs:
                whole.forward(x)
    elif name in ("stream", "result"):
        table = data.from_rule("D5", 20261204)
        points = table.points
        before = peak_rss()
        fold = data.ObservedFold(table.domain, table.classes)
        for _ in range(1000):
            fold.add_all(points, "aim")
        if name == "result":
            before = peak_rss()
            lookup = fold.result()  # noqa: F841, held while the peak is read
    elif name == "stream-block":
        try:
            from fastwsp.ground.block import Block
        except ImportError:
            return None  # a release from before blocks: no line
        table = data.from_rule("D5", 20261204)
        points = table.points
        xs = Block.from_rationals([len(points), len(table.domain)], [v for x, _ in points for v in x])
        ys = Block.from_i32([len(points)], [y for _, y in points])
        before = peak_rss()
        fold = data.ObservedFold(table.domain, table.classes)
        for _ in range(1000):
            fold.add_block(xs, ys, "aim")
    elif name.startswith("table-"):
        n = int(name.removeprefix("table-"))
        domain = [list(range(64))] * 2
        points = [([i % 64, i // 64], i % 3) for i in range(n)]
        before = peak_rss()
        observed = data.from_points(domain, ["a", "b", "c"], points)  # noqa: F841, held while the peak is read
    elif name == "tiling":
        try:
            from fastwsp.ground.lex import block_scores, tile
        except ImportError:
            return None  # a release from before TextTiling: no line
        tokens = [i * 7919 % 997 if i % 5 else None for i in range(100_000)]
        before = peak_rss()
        tiling = tile(block_scores(tokens, 20, 10, 16), 2, 1, "conservative", 3)  # noqa: F841, held while read
    elif name == "bm25":
        try:
            from fastwsp.measure.rank import Collection
        except ImportError:
            return None  # a release from before BM25: no line
        from fractions import Fraction
        documents = [[(j * 7919 + i * 104729) % 997 for i in range(100)] for j in range(1000)]
        before = peak_rss()
        collection = Collection()
        for d in documents:
            collection.add(d)
        scores = [collection.bm25([1, 17, 300, 512, 996], d, Fraction(6, 5), Fraction(3, 4), 16)  # noqa: F841
                  for d in documents]
    elif name == "rank":
        try:
            from fastwsp.measure.rank import Collection
        except ImportError:
            return None  # a release from before BM25: no line
        if not hasattr(Collection, "rank"):
            return None  # a release from before BM25's rank: no line
        from fractions import Fraction
        documents = [[(j * 7919 + i * 104729) % 997 for i in range(100)] for j in range(1000)]
        collection = Collection()
        for d in documents:
            collection.add(d)
        before = peak_rss()
        top = collection.rank([1, 17, 300, 512, 996], documents, Fraction(6, 5), Fraction(3, 4), 16, 10)  # noqa: F841
    elif name == "bayes":
        try:
            from fastwsp.make.data import NaiveBayesFold
        except ImportError:
            return None  # a release from before naive Bayes: no line
        documents = [[(j * 7919 + i * 104729) % 997 for i in range(100)] for j in range(1000)]
        before = peak_rss()
        fold = NaiveBayesFold(997, 4)
        for j, d in enumerate(documents):
            fold.add(d, j % 4)
        scores = [fold.scores(d, 16) for d in documents]  # noqa: F841
        network = fold.network(16)  # noqa: F841
    elif name == "lex":
        try:
            from fastwsp.ground.lex import Splitter, SuffixRules, hashed_counts
        except ImportError:
            return None  # a release from before the lex values: no line
        splitter = Splitter.read((ROOT / "tests" / "lex-splitter.txt").read_text(encoding="utf-8"))
        rules = SuffixRules.read((ROOT / "tests" / "lex-porter-1980.txt").read_text(encoding="utf-8"))
        text = lex_text()
        before = peak_rss()
        pieces = splitter.split(text)  # noqa: F841
        stems = [rules.stem(w) for w in splitter.words(text)]
        counts = hashed_counts(stems, 1 << 16, True)  # noqa: F841
    elif name == "vectors":
        try:
            from fastwsp.ground.vec import Int8Vectors
        except ImportError:
            return None  # a release from before the int8 vectors: no line
        if not hasattr(Int8Vectors, "cosines"):
            return None  # a release from before cosines: no line
        from fastwsp.ground.lex import SuffixRules, hashed_counts
        rules = SuffixRules.read((ROOT / "tests" / "lex-porter-1980.txt").read_text(encoding="utf-8"))
        documents = [[rules.stem(w) for w in sentence_words(j)] for j in range(2000)]
        before = peak_rss()
        rows = [hashed_counts(d, 4096, True) for d in documents]
        vectors = Int8Vectors.from_sparse(4096, rows)
        cosines = vectors.cosines(0, vectors, 16)  # noqa: F841
        digest = vectors.digest()  # noqa: F841
    elif name == "vectors-int16":
        try:
            from fastwsp.ground.vec import Int16Vectors
        except ImportError:
            return None  # a release from before the int16 vectors: no line
        from fastwsp.ground.lex import SuffixRules, hashed_counts
        rules = SuffixRules.read((ROOT / "tests" / "lex-porter-1980.txt").read_text(encoding="utf-8"))
        documents = [[rules.stem(w) for w in sentence_words(j)] for j in range(2000)]
        before = peak_rss()
        rows = [hashed_counts(d, 4096, True) for d in documents]
        vectors = Int16Vectors.from_sparse(4096, rows)
        cosines = vectors.cosines(0, vectors, 16)  # noqa: F841
        digest = vectors.digest()  # noqa: F841
    elif name == "two-way":
        try:
            from fastwsp.measure.stat import TwoWayFold
        except ImportError:
            return None  # a release from before the two-way analysis: no line
        rows = [[(i * 7919 + j * 104729) % 997 for j in range(100)] for i in range(2000)]
        before = peak_rss()
        fold = TwoWayFold(100)
        for row in rows:
            fold.add_row(row)
        analysis = fold.result()  # noqa: F841
    elif name == "permutation":
        try:
            from fastwsp.measure.stat import Permutations
        except ImportError:
            return None  # a release from before the permutation test: no line
        before = peak_rss()
        test = Permutations([100] * 10, 999, 7, "memory")
        statistics = [sum(i * u for i, u in enumerate(test.arrangement(k))) for k in range(test.count)]
        p = test.p_value(sum(i * i for i in range(1000)), statistics)  # noqa: F841
    elif name == "learning":
        try:
            from fastwsp.search.repair import perceptron, winnow
        except ImportError:
            return None  # a release from before the learners: no line
        from fastwsp.ground.text import parse
        counted = [([(i * 7919 + j * 104729) % 5 for j in range(64)], i * 31 % 4) for i in range(1000)]
        bits = [[int((i * 7919 + j * 104729) % 7 < 3) for j in range(64)] for i in range(1000)]
        bits = [(x, x[0] | x[5]) for x in bits]
        start = parse("arch 64-4 linear")
        before = peak_rss()
        learned = (perceptron(start, counted, 5), winnow(bits, 2, 32, "demote", 5))  # noqa: F841
    elif name == "averaged":
        try:
            from fastwsp.search.repair import averaged_perceptron
        except ImportError:
            return None  # a release from before the averaged perceptron: no line
        from fastwsp.ground.text import parse
        counted = [([(i * 7919 + j * 104729) % 5 for j in range(64)], i * 31 % 4) for i in range(1000)]
        start = parse("arch 64-4 linear")
        before = peak_rss()
        averaged = averaged_perceptron(start, counted, 5)  # noqa: F841
    elif name in ("rows", "pagerank"):
        try:
            from fastwsp.ground.graph import Rows
            from fastwsp.measure.rank import pagerank
        except ImportError:
            return None  # a release from before the graph: no line
        from fractions import Fraction
        edges = [(u, (u * 7919 + i * 104729) % 2000, 1 + (u + i) % 5) for u in range(2000) for i in range(50)]
        if name == "rows":
            before = peak_rss()
            rows = Rows(2000, edges)
        else:
            rows = Rows(2000, edges)
            before = peak_rss()
            ranked = pagerank(rows, [(0, 1)], Fraction(17, 20), 10, 1000)  # noqa: F841
    elif name in ("bits", "gain"):
        try:
            from fastwsp.ground.bits import Bits
            from fastwsp.measure.stat import ChoiceFold, split_gain
        except ImportError:
            return None  # a release from before bit sets: no line
        lists = [[m for m in range(10000) if (m * 7919 + (s // 10) * 104729 + m * (s // 10)) % 10007 % 10 == s % 10]
                 for s in range(500)]
        if name == "bits":
            before = peak_rss()
            sets = [Bits(10000, members) for members in lists]
        else:
            sets = [Bits(10000, members) for members in lists]
            before = peak_rss()
            alive = Bits.full(10000)
            for _ in range(3):
                fold = ChoiceFold()
                for a in range(50):
                    fold.add(split_gain([alive.intersection_count(sets[10 * a + v]) for v in range(10)]))
                alive.intersect_with(sets[10 * fold.choice.best[0]])
    elif name == "ranking":
        try:
            from fastwsp.measure.rank import (average_precision, discounted_cumulated_gain,
                                              normalized_discounted_cumulated_gain)
        except ImportError:
            return None  # a release from before the ranking measures: no line
        level = [0, 0, 0, 0, 0, 0, 0, 1, 2, 3]
        gains = [level[i * 7919 % 101 % 10] for i in range(10000)]
        recall_base = gains + [1] * 1000
        relevant = sum(1 for g in recall_base if g > 0)
        before = peak_rss()
        measured = (average_precision(gains, relevant), discounted_cumulated_gain(gains, 2),  # noqa: F841
                    normalized_discounted_cumulated_gain(gains, recall_base, 2))
    elif name == "mcnemar":
        try:
            from fastwsp.measure.stat import mcnemar
        except ImportError:
            return None  # a release from before the McNemar test: no line
        before = peak_rss()
        tested = (mcnemar(1 << 20, (1 << 20) + 1024), mcnemar(6, 16))  # noqa: F841
    elif name == "punkt":
        try:
            from fastwsp.ground.lex import PunktFold, Splitter
        except ImportError:
            return None  # a release from before Punkt's type stage: no line
        splitter = Splitter.read((ROOT / "tests" / "lex-splitter.txt").read_text(encoding="utf-8"))
        text = " ".join(f"t{i * 7919 % 5000}{'.' if i % 7 == 0 else ''}" for i in range(100000))
        before = peak_rss()
        fold = PunktFold(splitter)
        fold.add(text)
        types = fold.result()  # noqa: F841
    elif name == "likelihood":
        try:
            from fastwsp.ground.lex import pair_likelihood
        except ImportError:
            return None  # a release from before the log-likelihood ratio: no line
        before = peak_rss()
        for i in range(10000):
            last = pair_likelihood(i % 97, 97 + i, 97 + i % 89, 1000000)  # noqa: F841
    elif name == "punkt-token":
        try:
            from fastwsp.ground.lex import PunktContextFold, Splitter
        except ImportError:
            return None  # a release from before Punkt's token stage: no line
        splitter = Splitter.read((ROOT / "tests" / "lex-splitter.txt").read_text(encoding="utf-8"))
        text = " ".join((str(i % 13) if i % 11 == 5 else f"{'T' if i % 7 == 1 else 't'}{i * 7919 % 5000}")
                        + ("." if i % 7 == 0 else "") for i in range(100000))
        before = peak_rss()
        fold = PunktContextFold(splitter, [])
        fold.add(text)
        context = fold.result()
        marks = context.marks(text)  # noqa: F841
    elif name == "align":
        try:
            from fastwsp.ground.align import diff_script, edit_script
        except ImportError:
            return None  # a release from before the alignment of two token sequences: no line
        first = [f"t{i % 97}" for i in range(1000)]
        second = [f"t{i * 7 % 89}" for i in range(1000)]
        before = peak_rss()
        edit = edit_script(first, second, 2**64 - 1).cost
        diff = diff_script(first, second, 2**64 - 1)
        if (edit, diff.cost, diff.kept) != (985, 1640, 180):
            raise SystemExit("memory: align aligned other sequences")
    elif name == "span":
        try:
            from fastwsp.ground.span import Span, UnitIndex, cover, nest
        except ImportError:
            return None  # a release from before spans: no line
        text = "aé€😀z" * 95325 + "a"
        spans = [s for i in range(50000)
                 for s in (Span(20 * i, 20 * i + 10, i % 7), Span(20 * i + 2, 20 * i + 5, 7 + i % 3))]
        before = peak_rss()
        index = UnitIndex(text, 64)  # noqa: F841
        runs = cover(1000000, spans)  # noqa: F841
        nesting = nest(spans)  # noqa: F841
    elif name == "strict":
        try:
            from fastwsp.ground.lp import feasible, verify_feasible
        except ImportError:
            return None  # a release from before rows with strict ones: no line
        rows = [([r * (j + 1) * 7919 % 7 - 3 for j in range(8)], 4 + r % 5) for r in range(64)]
        marks = [r % 3 == 0 for r in range(64)]
        before = peak_rss()
        answer = feasible(rows, marks)
        reasons = verify_feasible(rows, marks, answer)  # noqa: F841
    elif name == "collection-bytes":
        try:
            from fastwsp.measure.rank import Collection, collection_bytes, collection_read
        except ImportError:
            return None  # a release from before a collection's bytes: no line
        written = Collection()
        written.add(list(range(65536)))
        before = peak_rss()
        data = collection_bytes(written)
        read = collection_read(data)  # noqa: F841
    elif name in ("scan-names", "scan-matcher"):
        try:
            from fastwsp.ground.scan import Matcher, Names
        except ImportError:
            return None  # a release from before the table of names: no line
        names = [b"n%d" % ((i * 7919 + 104729) % 1000003) for i in range(20000)]
        if name == "scan-names":
            before = peak_rss()
            table = Names(names, 1 << 24)  # noqa: F841
        else:
            table = Names(names, 1 << 24)
            text = b" ".join(names)
            before = peak_rss()
            matcher = Matcher(table, b"n0123456789")
            hits = matcher.find(text, 2**32 - 1)  # noqa: F841
    elif name == "pick":
        from fractions import Fraction
        try:
            from fastwsp.ground.pick import Rule, apportion, decide
        except ImportError:
            return None  # a release from before choosing and sharing out: no line
        scores = [Fraction(i % 97, 7) for i in range(100000)]
        claims = [1 + i % 89 for i in range(10000)]
        before = peak_rss()
        decision = decide(scores, Rule(1))  # noqa: F841
        shares = [apportion(claims, 100000, method) for method in ("hamilton", "jefferson", "webster")]  # noqa: F841
    elif name in ("tally-pairs", "tally-heavy"):
        try:
            from fastwsp.ground.tally import HeavyFold, PairFold
        except ImportError:
            return None  # a release from before the tallies: no line
        names = 64 if name == "tally-pairs" else 1000
        tokens = [f"w{(i * 2654435761 % 4294967296) * names >> 32}" for i in range(100000)]
        before = peak_rss()
        fold = PairFold(5, 8192) if name == "tally-pairs" else HeavyFold(64)
        for at in range(0, 100000, 1000):
            fold.push(tokens[at:at + 1000])
    elif name in ("wide-64", "wide-4096"):
        try:
            from fastwsp.ground.wide import WideRational
        except ImportError:
            return None  # a release from before wide numbers: no line
        limbs = int(name[5:])
        unit = WideRational(1, 1, limbs)
        root = WideRational(1, (1 << 64) - 59, limbs)
        while root.denominator.limbs < limbs // 2:
            root = root * root
        half = root.denominator
        before = peak_rss()
        whole = half * half
        division = whole.div_rem(half)
        divisor = whole.gcd(half)
        small = root * root
        rest = unit - small
        total = rest + small
        if not (division.quotient == half and division.remainder.signum == 0 and divisor == half
                and small.denominator == whole and total == unit):
            raise SystemExit("memory: wide summed to another number")
    elif name == "token":
        try:
            from fastwsp.ground.lex import Splitter
            from fastwsp.ground.token import sentences, words
        except ImportError:
            return None  # a release from before tokens as offsets: no line
        splitter = Splitter.read((ROOT / "tests" / "lex-splitter.txt").read_text(encoding="utf-8"))
        text = "Ab cd ef gh ij. " * 65536
        before = peak_rss()
        found = words(splitter, text)  # noqa: F841
        parted = sentences(splitter, text)  # noqa: F841
    elif name == "claims":
        try:
            from fastwsp.ground.logic import clauses, digest
        except ImportError:
            return None  # a release from before formulas over linear comparisons: no line
        lines = [f"real x{j}\n" for j in range(50)]
        for i in range(2000):
            a, b, c, d, e, f = ((i * m + m) % 50 for m in (7, 11, 13, 17, 19, 23))
            k = i % 9
            lines.append(f"c{i}: not (x{a} <= {k} and x{b} > {k}) or (x{c} = {k} implies x{d} != {k}) or not x{e} + x{f} < {k}\n")
        text = "".join(lines)
        before = peak_rss()
        pinned = digest(text)  # noqa: F841
        found = clauses(text)  # noqa: F841
    elif name == "horn":
        try:
            from fastwsp.know.infer import HornRules, horn_closure
        except ImportError:
            return None  # a release from before what follows from rules: no line
        chain = [([], 0)] + [([i - 1], i) for i in range(1, 65536)]
        before = peak_rss()
        rules = HornRules(65536, chain)
        closure = horn_closure(rules)  # noqa: F841
    elif name == "score-confusion":
        try:
            from fastwsp.measure.score import Confusion
        except ImportError:
            return None  # a release from before the table of true against given classes: no line
        before = peak_rss()
        table = Confusion(1024)
        for i in range(100000):
            table.add(i * 7919 % 1024, i % 1024)
        mean = table.mean_f1()  # noqa: F841
    elif name == "components":
        try:
            from fastwsp.ground.graph import Rows, components
        except ImportError:
            return None  # a release from before the connected parts: no line
        ring = Rows(100000, [(v, (v + 1) % 100000, 1) for v in range(100000)])
        before = peak_rss()
        parts = components(ring)  # noqa: F841
    elif name == "sample":
        try:
            from fastwsp.measure.sample import proportion, quantile
        except ImportError:
            return None  # a release from before the sample quantile: no line
        from fractions import Fraction
        values = [Fraction(i, 3) for i in range(100000)]
        before = peak_rss()
        limits = proportion(150, 300, Fraction(1, 20), 16, 128)  # noqa: F841
        at = quantile(values, Fraction(3, 4), 8)  # noqa: F841
    elif name in ("fact-store", "fact-merge"):
        try:
            from fastwsp.ground.fact import Store, merge
            from fastwsp.ground.scan import Names
        except ImportError:
            return None  # a release from before the store of statements: no line
        words = Names([b"n%d" % i for i in range(1000)], 1 << 24)
        said = [(i // 100, i // 10 % 10, "whole", i % 10, False, 0, 1) for i in range(100000)]
        if name == "fact-store":
            before = peak_rss()
            store = Store(words, [1], 1 << 22)
            for fact in said:
                store.insert(fact)
        else:
            first, second = Store(words, [1], 1 << 22), Store(words, [1], 1 << 22)
            for fact in said:
                first.insert(fact)
            for i, (s, r, k, v, _, _, c) in enumerate(said):
                second.insert((s, r, k, v, i % 2 == 1, 1, c))
            del said
            before = peak_rss()
            joined = merge(first, second)
            counts = [joined.count(f) for f in ("agrees", "denied", "two_values")]
            page = joined.findings("two_values", 0, 1 << 16)
            if (len(joined), counts, len(page)) != (200000, [50000, 50000, 100000], 65536):
                raise SystemExit("memory: fact-merge joined other stores")
    elif name == "match":
        try:
            from fastwsp.ground.pick import Rule
            from fastwsp.measure.rank import Collection, best_match
        except ImportError:
            return None  # a release from before a match that can say nothing: no line
        from fractions import Fraction
        documents = [[(j * 7919 + i * 104729) % 997 for i in range(100)] for j in range(1000)]
        collection = Collection()
        for d in documents:
            collection.add(d)
        wide = Rule(1 << 40)
        before = peak_rss()
        found = best_match(collection, [1, 17, 300, 512, 996], documents, Fraction(6, 5), Fraction(3, 4), 16, wide)
        if len(found.decision.tied) != 1000:
            raise SystemExit("memory: match tied another group")
    elif name == "bayes-prefix":
        try:
            from fastwsp.make.data import NaiveBayesFold, bayes_prefix, verify_bayes_prefix
        except ImportError:
            return None  # a release from before the fewest words that prove a class: no line
        fold = NaiveBayesFold(16, 1 << 16)
        for c in range(1 << 16):
            fold.add([c % 16], c)
        document = list(range(16))
        before = peak_rss()
        prefix = bayes_prefix(fold, document, 3, 16)
        if verify_bayes_prefix(fold, document, prefix):
            raise SystemExit("memory: bayes-prefix gave an answer its check refuses")
    elif name in ("pattern-growth", "pattern-shared"):
        try:
            from fastwsp.ground import pattern
        except ImportError:
            return None  # a release from before the patterns: no line
        if name == "pattern-growth":
            ab = pattern.Pattern.symbols([(97, 98)])
            p = pattern.Pattern.seq([ab.star(), pattern.Pattern.symbols([(97, 97)])] + [ab] * 10)
            budget, want = 4096, (2049, 4)
        else:
            c = pattern.Pattern.symbols([(2 * i, 2 * i) for i in range(512)])
            p = pattern.Pattern.seq([c.star()] + [c] * 15)
            budget, want = 17, (17, 1024)
        before = peak_rss()
        machine = pattern.Automaton.compile(p, budget)
        if (machine.states, len(machine.cuts)) != want:
            raise SystemExit(f"memory: {name} built another automaton")
    elif name == "claim-record":
        try:
            from fastwsp.measure.ledger import Claim
        except ImportError:
            return None  # a release from before claim records: no line
        claim = b"c" * (1 << 20)
        reasons = [f"{i:064}" for i in range(16)]
        before = peak_rss()
        record = Claim(claim, b"", "a checker", "refused", reasons).bytes()  # noqa: F841
    elif name == "in-force":
        try:
            from fastwsp.measure.ledger import Ruling, in_force, verify_in_force
        except ImportError:
            return None  # a release from before rulings: no line
        rulings = []
        for key in ("rate", "other"):
            prev = "0" * 64
            for i in range(4096):
                r = Ruling(key, prev, str(i))
                prev = r.id
                rulings.append(r)
        rulings.reverse()
        before = peak_rss()
        answer = in_force(rulings, "rate")
        if len(answer.ids) != 4096 or verify_in_force(rulings, "rate", answer):
            raise SystemExit("memory: in-force gave another answer")
    elif name == "exposure":
        try:
            from fastwsp.measure.ledger import exposure, verify_exposure
        except ImportError:
            return None  # a release from before exposures: no line
        differ = [i.to_bytes(4, "big") for i in range(4096)]
        calls = [((i * 2654435761) % 2**32 % 8192).to_bytes(4, "big") for i in range(65536)]
        before = peak_rss()
        counted = exposure(calls, differ)
        if verify_exposure(calls, differ, counted):
            raise SystemExit("memory: exposure counted another way")
    elif name in ("many-coders", "block-test"):
        try:
            from fastwsp.measure.stat import ManyCodersFold, block_test
        except ImportError:
            return None  # a release from before the agreement of many coders and the block test: no line
        if name == "many-coders":
            k = 1 << 16
            labels = [[i % k, 7 * i % k, 13 * i % k] for i in range(100000)]
            before = peak_rss()
            fold = ManyCodersFold(k, 3)
            for item in labels:
                fold.add_labels(item)
            if fold.result().items != 100000:
                raise SystemExit("memory: many-coders counted other items")
        else:
            n = 1 << 16
            values, weights = [i % 7 for i in range(n)], [1 - 2 * (i % 2) for i in range(n)]
            before = peak_rss()
            test = block_test(values, weights, [2] * (n // 2), "both", 100, 1, "memory")
            if (test.arrangements, test.exact) != (100, False):
                raise SystemExit("memory: block-test judged other arrangements")
    elif name == "tally-association":
        try:
            from fastwsp.ground.tally import Association, order
        except ImportError:
            return None  # a release from before the association ratio: no line

        def drawn(i):
            h = i * 2654435761 % 4294967296
            first, second, reach = 1 + h % 1000, 1 + (h >> 10) % 1000, 1 + (h >> 20) % 8
            return Association(1 + (h >> 3) % (reach * min(first, second)), first, second, 1000000 + h, reach)

        before = peak_rss()
        last = drawn(0)
        for i in range(1, 100000):
            v = drawn(i)
            v.information(), v.adjusted(), v.bytes(), order(v, last)
            last = v
    elif name == "meeting":
        try:
            from fastwsp.ground.vec import Space, meet, verify_meeting
        except ImportError:
            return None  # a release from before spaces: no line
        space = Space(1 << 20, "counts", "none")
        a = [(2 * k, k - 50000) for k in range(100000)]
        b = [(3 * k, 1) for k in range(100000)]
        before = peak_rss()
        met = meet(space, a, space, b)
        if met.shared != 33334 or verify_meeting(space, a, space, b, met):
            raise SystemExit("memory: meeting met other slots")
    elif name == "seed-choice":
        try:
            from fastwsp.ground.seed import choose, verify_choice
        except ImportError:
            return None  # a release from before the weighted draw: no line
        ones = [1] * (1 << 20)
        before = peak_rss()
        choice = choose(ones, "plain", 7, "choice", 0, 64)
        if choice.index != 866739 or verify_choice(ones, 7, "choice", choice):
            raise SystemExit("memory: seed-choice drew another option")
    elif name == "pairing":
        try:
            from fastwsp.ground.assign import matching, verify_matching
        except ImportError:
            return None  # a release from before pairings: no line
        pairs = [(a, (17 * a + 257 * t) % 4096) for a in range(4096) for t in range(16)]
        before = peak_rss()
        m = matching(4096, 4096, pairs)
        if m.size != 4096 or verify_matching(4096, 4096, pairs, m):
            raise SystemExit("memory: the pairing is not whole")
    elif name == "cheapest":
        try:
            from fastwsp.ground.assign import cheapest, verify_cheapest
        except ImportError:
            return None  # a release from before assignments: no line
        n = 128
        costs = [None if k == 0 else (7 * (k // n) * (k % n) + k // n + 3 * (k % n)) % 101 for k in range(n * n)]
        before = peak_rss()
        answer = cheapest(n, costs)
        if answer[0] != "found" or verify_cheapest(n, costs, answer):
            raise SystemExit("memory: the table has no cheapest assignment")
    elif name == "concept":
        try:
            from fastwsp.make.concept import Context, concepts, implications, verify_basis, verify_listing
        except ImportError:
            return None  # a release from before the closed sets of a table: no line
        lacking = Context(12, [[a for a in range(12) if a != g] for g in range(12)])
        alone = Context(64, [[g] for g in range(64)])
        whole = concepts(alone, None, 1 << 16)
        before = peak_rss()
        listing = concepts(lacking, None, 1 << 16)
        base = implications(alone, 2**32 - 1)
        if len(listing) != 4096 or len(base) != 2016 or verify_listing(lacking, listing) or verify_basis(alone, whole, base):
            raise SystemExit("memory: concept listed other sets")
    elif name == "align-runs":
        try:
            from fastwsp.ground.align import common_runs, overlap
        except ImportError:
            return None  # a release from before shared runs: no line
        first = [f"t{i % 97}" for i in range(1000)]
        second = [f"t{i % 89}" for i in range(1000)]
        before = peak_rss()
        runs = common_runs(first, second, 1, 2**64 - 1)
        found = (runs.count, runs.longest, runs.window_pairs(2))
        del runs
        o = overlap(first, second, 2, 2**64 - 1)
        if found != (132, 89, 10219) or (o.first_distinct, o.second_distinct, o.shared, o.pairs) != (97, 89, 88, 10219):
            raise SystemExit("memory: align-runs found other runs")
    elif name == "strong":
        try:
            from fastwsp.ground.graph import Rows, strong_check, strong_components
        except ImportError:
            return None  # a release from before the strongly connected parts: no line
        ring = Rows(100000, [(v, (v + 1) % 100000, 1) for v in range(100000)])
        before = peak_rss()
        parts = strong_components(ring)
        if parts.count() != 1 or len(parts.cycle()) != 100000 or strong_check(ring, parts) is not None:
            raise SystemExit("memory: strong parted another graph")
    elif name == "score-pairs":
        try:
            from fastwsp.measure.score import PairsFold
        except ImportError:
            return None  # a release from before pairs in order: no line
        from fractions import Fraction
        scores = [Fraction(i * 7919 % 65536, 7) for i in range(200000)]
        before = peak_rss()
        fold = PairsFold()
        for i, score in enumerate(scores):
            if i % 2 == 0:
                fold.add_high(score)
            else:
                fold.add_low(score)
        pairs = fold.result()
        if (fold.scores, pairs.high, pairs.low) != (65536, 100000, 100000):
            raise SystemExit("memory: score-pairs counted other items")
    elif name in ("wide-sqrt-4096", "wide-nearest-4096"):
        try:
            from fastwsp.ground.wide import WideInteger, WideRational, check_nearest, check_root
        except ImportError:
            return None  # a release from before the square root and the nearest float: no line
        top = (1 << 262144) - 1
        if name == "wide-sqrt-4096":
            n = WideInteger(top, 4096)
            before = peak_rss()
            root = n.sqrt_rem()
            if int(root.root) != (1 << 131072) - 1 or not check_root(n, root):
                raise SystemExit("memory: wide-sqrt-4096 found another root")
        else:
            near = WideRational(top, top - 2, 4096)
            before = peak_rss()
            float_ = near.nearest_f64()
            if float_ != 1.0 or not check_nearest(near, float_):
                raise SystemExit("memory: wide-nearest-4096 found another float")
    elif name in ("wide-matrix-64", "wide-matrix-cap"):
        try:
            from fastwsp.ground.wide import Matrix, eliminate, solve, verify_elimination, verify_solution
        except ImportError:
            return None  # a release from before wide matrices: no line
        state = [1]

        def step():
            state[0] = (state[0] * 6364136223846793005 + 1442695040888963407) % (1 << 64)
            return state[0]

        if name == "wide-matrix-64":
            m, n, budget = 64, 64, 64
            entries = [step() >> 44 for _ in range(m * n)]
        else:
            m, n, budget = 2, 4, 1024
            entries = []
            for _ in range(m * n):
                limbs = [step() for _ in range(500)]
                limbs[-1] |= 1 << 63
                entries.append(sum(limb << (64 * k) for k, limb in enumerate(limbs)))
        b = list(range(1, m + 1))
        before = peak_rss()
        a = Matrix(m, n, entries, budget)
        e = eliminate(a)
        x = solve(a, b)
        if e.rank != m or not x.is_solved or verify_elimination(a, e) or verify_solution(a, b, x):
            raise SystemExit(f"memory: {name} found another elimination")
    elif name == "num-exp":
        try:
            from fastwsp.ground.num import exp_below, exp_fixed, verify_exp_fixed
        except ImportError:
            return None  # a release from before the exponential: no line
        from fractions import Fraction
        q = Fraction(154019550987823383580677224005633, 154019547927729872281849439453184)
        before = peak_rss()
        e = exp_fixed(4096, 65536)
        d = exp_below(Fraction(1, 3 << 24), q, 11)
        if e.terms != 5916 or verify_exp_fixed(4096, e) or (d.verdict, d.evaluations) != ("at_least", 3):
            raise SystemExit("memory: num-exp found another enclosure")
    elif name == "pick-divisors":
        from fastwsp.ground.pick import apportion
        try:
            apportion([1], 1, "adams")
        except fastwsp.OutsideDomain:
            return None  # a release from before the methods of Adams, Dean and Huntington: no line
        claims = [2**64 + i % 89 for i in range(10000)]
        before = peak_rss()
        shares = [apportion(claims, 100000, method) for method in ("adams", "dean", "huntington")]
        if any(s.seats != 100000 for s in shares):
            raise SystemExit("memory: pick-divisors shared out other seats")
    else:
        raise SystemExit(f"memory: no case {name}; the cases are {', '.join(CASES)}")
    report(fastwsp.__version__, name, peak_rss() - before)


def report(version, name, peak):
    print(f"memory python {version} {name} peak {peak}", flush=True)


def run():
    """Run every case, each in a fresh process with this interpreter."""
    for name in CASES:
        done = subprocess.run([sys.executable, __file__, "--case", name], capture_output=True, text=True)
        if done.returncode:
            sys.stderr.write(done.stderr)
            raise SystemExit(f"memory: the case {name} failed")
        sys.stdout.write(done.stdout)
        sys.stdout.flush()


def read(path):
    """A run's lines: {case: (library version, peak, held or None)}."""
    runs = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            w = line.split()
            if len(w) in (6, 8) and w[0] == "memory" and w[4] == "peak" and (len(w) == 6 or w[6] == "held"):
                runs[w[3]] = (f"{w[1]} {w[2]}", int(w[5]), int(w[7]) if len(w) == 8 else None)
    if not runs:
        raise SystemExit(f"{path}: no memory lines")
    return runs


def budget():
    """The limits: {(library, case): bytes}."""
    limits = {}
    for line in BUDGET.read_text(encoding="utf-8").splitlines():
        if line.strip() and not line.startswith("#"):
            library, name, limit = line.split()
            limits[library, name] = int(limit)
    return limits


def mb(n):
    return f"{n / 1048576:.2f}"


def table(paths):
    runs = [read(p) for p in paths]
    limits = budget()
    # The run held to the limits: the last of each library's runs.
    judged = {next(iter(r.values()))[0].split()[0]: k for k, r in enumerate(runs)}
    names = [c for c in CASES if any(c in r for r in runs)] + sorted({c for r in runs for c in r} - set(CASES))
    faults, warnings = [], []
    head = ["case"]
    for r in runs:
        library = next(iter(r.values()))[0]
        head.append(f"{library} peak")
        if any(v[2] is not None for v in r.values()):
            head.append(f"{library} held")
    rows = ["| " + " | ".join(head) + " |", "|---" + "|--:" * (len(head) - 1) + "|"]
    for name in names:
        cells = [name]
        first = {}
        for k, r in enumerate(runs):
            has_held = any(v[2] is not None for v in r.values())
            if name not in r:
                cells += [""] * (2 if has_held else 1)
                continue
            library, peak, held = r[name]
            lib = library.split()[0]
            limit = limits.get((lib, name))
            cell = mb(peak)
            if lib in JUDGED and judged[lib] == k:
                if limit is None:
                    faults.append(f"{library} {name}: tests/memory-budget.txt has no limit for it")
                else:
                    cell += f" ({100 * peak / limit:.0f}%)"
                    if peak > limit:
                        faults.append(f"{library} {name}: {peak} bytes, over its limit of {limit}")
            elif lib not in JUDGED and lib in first and peak > MORE * max(first[lib][1], 1 << 20):
                warnings.append(f"{name}: {library} takes {mb(peak)} MB, {first[lib][0]} {mb(first[lib][1])} MB")
            first.setdefault(lib, (library, peak))
            cells.append(cell)
            if has_held:
                cells.append("" if held is None else mb(held))
        rows.append("| " + " | ".join(cells) + " |")
    print("\n".join(rows))
    print("\nMB (2^20 bytes) above what was held before the case; (k%) is the share of the case's limit in "
          "tests/memory-budget.txt. Rust counts the core's bytes, JavaScript the module memory's growth, Python the "
          "process's peak resident memory.")
    if os.environ.get("GITHUB_ACTIONS"):
        for w in warnings:
            print(f"::warning title=memory::{w}")
    for f in faults:
        print(f"memory: {f}", file=sys.stderr)
    return not faults


def main(argv):
    if argv[:1] == ["--table"] and argv[1:]:
        return 0 if table(argv[1:]) else 1
    if argv[:1] == ["--case"] and len(argv) == 2:
        case(argv[1])
        return 0
    if not argv:
        run()
        return 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
