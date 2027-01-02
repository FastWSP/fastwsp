"""The regression suite: fixed calls through every name the Python package carries, and what each gives.

    python tools/regress.py                       print one line per case, from the installed fastwsp
    python tools/regress.py --compare OLD NEW     NEW must give what OLD gives, for every case both ran
    python tools/regress.py --names               print the installed version and every name it carries
    python tools/regress.py --removed OLD NEW     NEW carries every name OLD carried, but for a removal declared where allowed

The names are those of the seven strata (`stratum.module.name`), the registry (`registry.name`) and the package itself
(`Refused`, `capabilities` and the other refusals), so the index and the refusals' classes are compared too.

Each case names the package's names it calls, and the methods it needs that a release added to a name it already
had. It runs only when the installed fastwsp carries every one of them, so the same suite runs on an earlier release,
which leaves out what it does not have. A line is `<case> <text>`: what
the calls gave, written exactly. A Fraction is written p/q, a float by its repr, a string as JSON, a fastwsp value by
its text or, without one, by its public attributes, and a refusal by its class and message. A text longer than 400
characters is written as its SHA-256 and length. Anything other than a fastwsp refusal stops the suite: a case that
does not run is a fault of the suite, not a result.

The check workflow runs this suite against the new build and against the last release installed from PyPI, on every
wheel platform, and compares the two (LLD §9.3). A difference made on purpose is declared in tests/regress-declared.txt
by the change that makes it: `<case> <why>`. A declared case must differ, so a declaration does not outlive its
release. A value is written with every public attribute it has, so an attribute a release adds to a returned value is
a difference too, and is declared.

A name the last release carried and the new build does not is a fault. Before 1.0.0 a minor release may remove a name
it declares there as `-<name> <why>`, and from 1.0.0 on only a major release may; any other release removes nothing,
declared or not, so a release candidate and its release carry the same names. A declared removal of a name still carried
is a fault. tests/test_regress.py holds the suite to every name the package carries.
"""
import argparse
import functools
import hashlib
import importlib
import json
import pathlib
import sys
from fractions import Fraction as F

import fastwsp

SEED = 20261204
ARCH = "arch 3-6-3-3 relu relu linear"
NAMES = (["fuel", "load", "dist"], ["wait", "refuel", "deliver"])
N0 = ("arch 3-4-4-2 relu relu linear\n"
      "L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n"
      "L1.b[:] = [1/2, -1, 1/4, 0]\n"
      "L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n"
      "L2.b[:] = [-1/4, 1/2, 0, 3/4]\n"
      "L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n"
      "L3.b[:] = [0, 1/4]")
TANH = ("arch 2-2-1 tanh linear\n"
        "L1.W[:, :] = [1, -1/2, 1/4, 2]\n"
        "L1.b[:] = [0, 1/2]\n"
        "L2.W[:, :] = [1, -1]\n"
        "L2.b[:] = [1/4]")
CUBE = [(F(-2), F(2))] * 3
Y0 = ([F(1), F(0)], F(0))
LONG = 400

CASES = []


def case(*names, needs=()):
    """Register the next case: it calls `names` (each `stratum.module.name`) and the methods `needs` (each
    `stratum.module.Name.method`)."""
    def register(body):
        CASES.append((body.__name__, names, needs, body))
        return body
    return register


def the(name):
    """The object a dotted package name names (`stratum.module.name`, `registry.name`, or a name of the package
    itself), or None when the installed fastwsp does not carry it."""
    *path, attr = name.split(".")
    try:
        return getattr(importlib.import_module(".".join(["fastwsp", *path])), attr)
    except (ImportError, AttributeError):
        return None


def show(v, depth=0):
    """The exact text of a value."""
    if v is None or isinstance(v, (bool, int)):
        return repr(v)
    if isinstance(v, float):
        return repr(v)
    if isinstance(v, F):
        return f"{v.numerator}/{v.denominator}"
    if isinstance(v, str):
        return json.dumps(v, ensure_ascii=False)
    if isinstance(v, (bytes, bytearray)):
        return "b" + json.dumps(bytes(v).decode("latin-1"), ensure_ascii=True)
    if isinstance(v, (list, tuple, range)):
        inner = ", ".join(show(x, depth) for x in v)
        return f"({inner})" if isinstance(v, tuple) else f"[{inner}]"
    if isinstance(v, dict):
        return "{" + ", ".join(f"{show(k, depth)}: {show(x, depth)}" for k, x in v.items()) + "}"
    name = type(v).__name__
    text = str(v)
    if " object at 0x" not in text and type(v).__str__ is not object.__str__:
        return f"{name}({json.dumps(text, ensure_ascii=False)})"
    if depth > 4:
        raise TypeError(f"{name} nests too deeply to write")
    parts = []
    for attr in sorted(a for a in dir(v) if not a.startswith("_")):
        try:
            got = getattr(v, attr)
        except fastwsp.Refused as e:
            parts.append(f"{attr}=!{type(e).__name__}: {e}")
            continue
        if callable(got):
            continue
        parts.append(f"{attr}={show(got, depth + 1)}")
    return name + "{" + ", ".join(parts) + "}"


def digest_of(rule):
    """A success rule's digest: a property up to 0.6.x, a method from 0.8.0, as on every record and fold."""
    d = rule.digest
    return d() if callable(d) else d


def line(text):
    """A text short enough to read, or its SHA-256 and length."""
    if len(text) <= LONG:
        return text
    return f"sha256:{hashlib.sha256(text.encode()).hexdigest()} ({len(text)} chars)"


def run(body):
    """What a case gives: its value's text, or its refusal's class and message."""
    try:
        return line(show(body()))
    except fastwsp.Refused as e:
        return line(f"!{type(e).__name__}: {json.dumps(str(e), ensure_ascii=False)}")


def carried(method):
    """True when the installed fastwsp has the method a dotted name names, `stratum.module.Name.method`."""
    stratum, module, name, attr = method.split(".")
    return hasattr(the(f"{stratum}.{module}.{name}"), attr)


def suite():
    """Every case the installed fastwsp can run, as `(case, text)`, in order."""
    out = []
    for label, names, needs, body in CASES:
        if any(the(n) is None for n in names) or not all(carried(m) for m in needs):
            continue
        out.append((label, run(body)))
    return out


# Shared values, built once. Each case that needs a host builds its own, because a host spends.

@functools.lru_cache(None)
def d5():
    from fastwsp.make.data import from_rule
    return from_rule("D5", SEED)


@functools.lru_cache(None)
def parts():
    from fastwsp.make.data import split
    return split(d5(), SEED, 16)


@functools.lru_cache(None)
def n0():
    from fastwsp.ground.text import parse
    return parse(N0)


@functools.lru_cache(None)
def hot():
    from fastwsp.make.fault import plant
    return plant(d5().reference, "hot_unit", unit=3)


@functools.lru_cache(None)
def spec():
    from fastwsp.know.read import RuleList
    t = d5()
    return RuleList.from_rules(t.rules, t.default, len(t.features), len(t.classes))


def host(budget=0, **kw):
    from fastwsp.measure.oracle import Budget, Host
    return Host(d5(), parts(), Budget(budget), **kw)


def text(net):
    from fastwsp.ground.text import render
    return render(net)


# ground

@case("ground.block.Block")
def block_values():
    from fastwsp.ground.block import Block
    b = Block.from_i32([2, 3], [2, -4, 6, 8, 10, 12], 14)
    wide = Block.from_i64([2], [1 << 40, 2], 4)
    out = [(b.shape, b.kind, b.denominator, len(b), b.values(), b.rows(), b.value(1), b.digest(), b.bytes()),
           (wide.kind, wide.denominator, wide.values(), wide.digest()),
           Block.from_rationals([2, 2], [F(1, 2), F(1, 3), F(-1, 6), 2]).digest(), Block.read(b.bytes()) == b]
    out.append(run(lambda: Block.from_i32([2, 2], [1, 2, 3])))
    out.append(run(lambda: Block.from_i32([1], [1], 0)))
    out.append(run(lambda: Block.from_i32([0, 1 << 62, 4], [])))
    out.append(run(lambda: Block.from_rationals([1], [F(1, 1 << 63)])))
    out.append(run(lambda: Block.read(b"block i32 2 4  \n" + bytes([2, 0, 0, 0, 4, 0, 0, 0]))))
    return out


@case("ground.block.Block", "law.table.AgreementFold", "make.data.ObservedFold",
      needs=("law.table.AgreementFold.add_block", "make.data.ObservedFold.add_block"))
def folds_take_blocks():
    from fastwsp.ground.block import Block
    from fastwsp.law.table import AgreementFold
    from fastwsp.make.data import ObservedFold
    t = d5()
    xs = Block.from_rationals([len(t.points), len(t.domain)], [v for x, _ in t.points for v in x])
    ys = Block.from_i32([len(t.points)], [y for _, y in t.points])
    agreement = AgreementFold(hot())
    agreement.add_block(xs, ys)
    observed = ObservedFold(t.domain, t.classes)
    observed.add_block(xs, ys, "aim")
    refused = [run(lambda: agreement.add_block(xs, Block.from_i32([2], [0, 1]))),
               run(lambda: observed.add_block(xs, ys, "report")),
               run(lambda: observed.add_block(xs, Block.from_rationals([len(t.points)], [F(1, 2)] * len(t.points)), "aim"))]
    return agreement.result(), agreement.digest(), observed.digest(), observed.seen, refused


SPLITTER = ("splitter\nterminators . ! ?\nclosers \" ' ) ]\n"
    "openers \" ' ( [\nabbreviations dr e.g etc i.e mr mrs no\ninitials yes\nlist-markers A) 9. 9) - *\n"
    "apostrophes ' ’\njoiners . ,\n")
RULES = ("suffix-rules\nletters a b c d e f g h i j k l m n o p q r s t u v w x y z\nvowels a e i o u\nsemivowels y\n"
         "cvc-not w x y\nshortest 3\nstep 1a\nSSES -> SS\nIES -> I\nSS -> SS\nS ->\nstep 1b\n(m>0) EED -> EE\n"
         "(*v*) ED -> then 1b+\n(*v*) ING -> then 1b+\nstep 1b+ follow-up\nAT -> ATE\nBL -> BLE\nIZ -> IZE\n"
         "(*d and not (*L or *S or *Z)) -> single letter\n(m=1 and *o) -> E\n")


@case("ground.lex.Splitter", "ground.lex.Pieces")
def lex_split():
    from fastwsp.ground.lex import Pieces, Splitter
    s = Splitter.read(SPLITTER)
    p = s.split("We said no. Then we left!  Dr. J. Smith (the host) agreed.\r\n\r\nWhich?\na) the first\n1. The second.")
    return [s.digest(), s.text(), p.paragraphs(), p.digest(), Pieces.read(p.text()) == p, Pieces(p.paragraphs()) == p,
            s.words("The cat’s 2.5 kg, 1,000 mice; o'clock! 'Tis 3rd-rate"),
            run(lambda: Splitter.read(SPLITTER.replace("initials yes", "initials maybe").replace(" ?", " . ?"))),
            run(lambda: Pieces([["one", " two"]])), run(lambda: Pieces.read("pieces\n\nOne.\n"))]


@case("ground.lex.SuffixRules", "ground.lex.TermMap")
def lex_suffix_rules():
    from fastwsp.ground.lex import SuffixRules, TermMap
    r = SuffixRules.read(RULES)
    words = ["caresses", "ponies", "cats", "agreed", "plastered", "motoring", "conflated", "hopping", "filing", "as", "Ties"]
    m = TermMap.read("term-map\nmice\tmouse\nran\trun\n")
    return [r.digest(), r.text(), [(w, r.stem(w), r.measure(w)) for w in words], m.digest(), m.pairs(),
            m.map(["the", "mice", "ran"]), run(lambda: SuffixRules.read(RULES.replace("(m>0) EED", "(m>) EED"))),
            run(lambda: TermMap.read("term-map\nmice\tmouse\nmice\trat\n"))]


@case("ground.lex.hashed_counts", "ground.lex.fnv1a64", "ground.lex.Vocabulary")
def lex_hashing():
    from fastwsp.ground.lex import Vocabulary, fnv1a64, hashed_counts
    tokens = ["the", "cat", "the", "mat", "sat", "", "école"]
    v = Vocabulary(["cat", "mat", "the"])
    return [[fnv1a64(t.encode()) for t in tokens], hashed_counts(tokens, 16), hashed_counts(tokens, 16, False),
            hashed_counts(tokens, (1 << 64) - 1), v.digest(), v.counts(tokens), v.index("mat"),
            Vocabulary.read(v.text()) == v, run(lambda: hashed_counts(tokens, 0)),
            run(lambda: Vocabulary(["cat", "cat"])), run(lambda: Vocabulary.read("vocabulary\n"))]


@case("ground.lex.block_scores", "ground.lex.tile", "ground.lex.Tiling")
def lex_texttiling():
    from fastwsp.ground.lex import block_scores, tile
    tokens = [0, None, 0, 1, 1, 1, 2, None, 3, 2, 3, 4, 0, 4, 4, None, 1, 0, 5, 5, 6, 5, None, 6]
    scores = block_scores(tokens, 3, 2, 16)
    tilings = [tile(scores, width, rounds, cutoff, apart)
               for width, rounds, cutoff, apart in [(0, 0, "liberal", 1), (2, 1, "conservative", 1), (4, 2, "liberal", 3)]]
    return [scores, block_scores(tokens, 4, 1, 0), [(t.smoothed, t.depths, t.boundaries) for t in tilings],
            tile([0, 2, 3, 6, 5, 2], 0, 0, "liberal", 1).boundaries, tile([5, 6, 3, 2, 2, 0], 0, 0, "liberal", 1).boundaries,
            [tile([5, 3, 1, 3, 5, 4, 2, 4], 0, 0, at, 1).boundaries for at in (3, 5, 8)],
            run(lambda: block_scores(tokens, 0, 1, 16)), run(lambda: tile([1, 2], 0, 0, 0.5, 1)),
            run(lambda: tile([1, 2], 1, 1, "liberal", 1)), run(lambda: tile([2**126, 0, 2**126], 0, 0, "liberal", 1))]


@case("ground.lex.PunktFold", "ground.lex.PunktTypes", "ground.lex.PunktType", "ground.lex.punkt_types",
      needs=("ground.lex.Splitter.with_abbreviations",))
def lex_punkt():
    from fastwsp.ground.lex import PunktFold, Splitter, punkt_types
    s = Splitter.read(SPLITTER)
    text = ("Mr. Lee met Dr. Kay at 5 p.m. (see fig. 2, p. 14). \"Wait...\" she said. The U.S.A. sent Dr. Kay, "
            "Prof. Lee etc. to St. Ives; Dr. Kay was late. Was it 6 p.m.? It was... The end. No fig. was left, "
            "no p. unread, and Mr. Lee said: \"Dr. Kay, at 7 p.m. we go.\" They went — at 7 p.m. sharp.")
    table = PunktFold(s)
    for word, k, c in [("n.h", 5, 0), ("alex", 8, 2), ("ga", 4, 0), ("ore", 5, 1), ("1990s", 5, 1), ("mo", 8, 3),
                       ("depositor", 3, 0)]:
        table.add_counts(word, k, c)
    table.add_counts("a" * 40, 20_994 - 38, 0)
    table.add_tokens(351_529 - table.tokens)
    halves = [PunktFold(s), PunktFold(s)]
    halves[0].add(text[:200])
    halves[1].add(text[200:])
    halves[0].merge(halves[1])
    found = punkt_types(s, text)
    edge = PunktFold(s, F(1, 2), F(3, 2))
    edge.add_counts("x", 1, 0)
    edge.add_tokens(1)
    tiny = PunktFold(s, F(99, 100), F(1, 3 << 100))
    tiny.add_counts("x", 99, 0)
    tiny.add_tokens(1)
    return [table.result(), found, found.abbreviations(), halves[0].tokens, halves[0].distinct,
            s.with_abbreviations(found.abbreviations()).digest(), edge.result(), punkt_types(s, ""),
            run(lambda: PunktFold(s, F(1), F(3, 10))), tiny.result(),
            run(lambda: table.add_counts("ab", (1 << 64) - 1, 1)), run(lambda: table.add_counts("", 1, 0)),
            run(lambda: table.merge(edge)), run(lambda: s.with_abbreviations(["Dr"])),
            run(lambda: s.with_abbreviations([""]))]


@case("ground.lex.log_likelihood", "ground.lex.pair_likelihood", "ground.lex.LogLikelihood")
def lex_dunning():
    from fastwsp.ground.lex import log_likelihood, pair_likelihood
    top = (1 << 64) - 1
    # Dunning 1993, Table 2's first rows by rows and by columns, two with a count of 0; Kiss & Strunk 2006, Table 1.
    rows = [log_likelihood(*c) for c in [(110, 2552, 111, 29225), (110, 221, 2442, 31556), (10, 10, 3, 31767),
                                         (3, 3, 0, 31774), (30, 100, 10, 100), (1, 1, 0, 1), (1, 3, 0, 3)]]
    table_1 = [pair_likelihood(pair, 35775, second, 847207) for second, pair in [(9758, 182), (7643, 71), (231, 80),
                                                                                 (38, 21)]]
    swiss, equal = rows[0], log_likelihood(3, 10, 30, 100)
    reached = [swiss.reaches(F(788, 100)), swiss.reaches(F(swiss.ratio.lo)), swiss.reaches(F(swiss.ratio.hi)),
               swiss.reaches(271), swiss.reaches(-1), equal.reaches(0), equal.reaches(F(1, 1 << 100))]
    ends = [log_likelihood(top, top, 1, top), log_likelihood(1 << 62, (1 << 63) - 1, 1, (1 << 63) - 1),
            log_likelihood(3, top, 5, top - 4), log_likelihood(0, 5, 0, 9), log_likelihood(1, 2, 2, 3)]
    return [[show(v) for v in rows], [show(v) for v in table_1], reached, show(equal), [show(v) for v in ends],
            run(lambda: log_likelihood(top - 2, top, 5, top - 4)), run(lambda: log_likelihood(0, 0, 1, 2)),
            run(lambda: log_likelihood(3, 2, 1, 2)), run(lambda: log_likelihood(-1, 2, 1, 2)),
            run(lambda: pair_likelihood(5, 4, 9, 100)), run(lambda: pair_likelihood(1, 60, 50, 100)),
            run(lambda: pair_likelihood(0, 0, 3, 100)), run(lambda: pair_likelihood(100, 100, 100, 100)),
            run(lambda: swiss.reaches(7.88))]


@case("ground.lex.PunktContextFold", "ground.lex.PunktContext", "ground.lex.PunktMark", "ground.lex.punkt_marks")
def lex_punkt_token():
    from fastwsp.ground.lex import PunktContextFold, Splitter, punkt_marks
    s = Splitter.read(SPLITTER)
    # Forty rounds give the counts; in what follows every change of Kiss & Strunk 2006's Figure 1 happens.
    text = "".join("The cat sat with J. Smith and Lee on the mat. However we left it with Lee. "
                   f"It rained on the {1 + i % 28}. Juni and then stopped. " for i in range(40)) + (
        "We wrote to Acme Inc. about it. We wrote to Acme Inc. The cat sat. They sold pears etc. However we left. "
        "He waited... and left. He waited... The cat sat. So it went on ... However we left. We met K. Lee there. "
        "See plan B. The cat sat. Take vitamin C. and rest. It rained in 1990. The cat sat. See page 7. and rest. "
        "We met Dr. Smith and Dr. Novak")
    listed = ["inc", "etc", "dr"]

    def fold_of(texts, *values, **named):
        fold = PunktContextFold(s, *values, **named)
        for t in texts:
            fold.add(t)
        return fold

    def shown(marks):
        return [f"{m.stop} {m.end} {m.first}>{m.tag}:{m.reason}" for m in marks]
    fold = fold_of([text], listed)
    context = fold.result()
    marks = context.marks(text)
    other = "We met J. Smith at 5. Then K. Novak came... The end."
    left, right = fold_of([text], listed), fold_of([other], listed)
    left.merge(right)
    plain = fold_of([text], listed, ordinals=False)
    top = 2**127 - 1
    none, every = fold_of([text], listed, top, top).result(), fold_of([text], listed, -top, F(1, top)).result()
    scripts = "Élan «vital». Она сказала: \"Да.\" 😀 Он (см. стр. 5) ушёл... ... 𝔘𝔫𝔡 so weiter usw. Конец."
    return [context, marks[0], shown(marks[:5]), [m.tag for m in marks[:200]] == ["A", "S", "S", "A", "S"] * 40,
            shown(marks[200:]),
            context.abbreviations(), [context.written(w) for w in ("the", "smith", "7", "juni", "nowhere")],
            [context.is_starter(w) for w in ("however", "lee", "12")],
            [fold.tokens, fold.sure, fold.distinct, fold.pairs, fold.counts("the"), fold.counts("28"),
             fold.counts("nowhere")],
            left.result() == fold_of([text, other], listed).result(), [left.tokens, left.sure, left.distinct, left.pairs],
            shown(plain.result().marks(text)[200:]), [none.starters, none.collocations, none.thresholds],
            [[w for w, _ in every.starters], [c[:2] for c in every.collocations], every.undecided],
            shown(punkt_marks(s, text)[200:]), shown(fold_of([scripts], ["см", "стр", "usw"]).result().marks(scripts)),
            punkt_marks(s, ""), context.marks("No stop here"),
            run(lambda: PunktContextFold(s, ["Dr"])), run(lambda: PunktContextFold(s, ["a b"])),
            run(lambda: PunktContextFold(s, [""])), run(lambda: PunktContextFold(s, ["dr."])),
            run(lambda: fold.merge(plain)), run(lambda: fold.merge(fold_of([], ["inc"]))),
            run(lambda: PunktContextFold(s, listed, 7.88)), run(lambda: PunktContextFold(s, listed, 30, 2**127))]


@case("ground.lex.PunktContextFold", "ground.lex.punkt_marks")
def lex_punkt_token_edges():
    from fastwsp.ground.lex import PunktContextFold, PunktFold, Splitter, punkt_marks
    s = Splitter.read(SPLITTER)

    def of(text, listed=()):
        fold = PunktContextFold(s, list(listed))
        fold.add(text)
        return fold, fold.result()

    def shown(marks):
        return [f"{m.first}>{m.tag}:{m.reason}" for m in marks]
    # A learnt type whose lower case ends with a mark that is no letter, and a single letter told as written.
    dotted, kaya = "İ. İ. İ. a b c d e f g h i j k", "We met İ. Kaya there. Then İ. Kaya left."
    # A numeral that is a cased letter too: a number, with no case, and no single letter.
    roman = "It rained on the Ⅷ. Juni and stopped. See page Ⅷ. and rest. Then Ⅷ. Smith came. It is Ⅷ"
    numbers, said = of(roman)
    # A terminator standing alone.
    apart, facts = of("Is it so ? Yes it is ! Yes we do . Then we left")
    set_apart = "We wrote to Acme Inc. ! The cat sat. We met J. ? Smith there."
    return [shown(punkt_marks(s, dotted)), shown(of(kaya)[1].marks(kaya)), of(kaya)[0].pairs,
            numbers.counts("Ⅷ"), said.written("Ⅷ"), shown(said.marks(roman)), numbers.pairs,
            [apart.tokens, apart.sure, apart.pairs], facts.written("yes"), facts.written("then"),
            shown(of(set_apart, ["inc"])[1].marks(set_apart)),
            run(lambda: PunktContextFold(s, ["dr."])), run(lambda: PunktFold(s).add_counts("dr.", 1, 0)),
            PunktContextFold(s, [".dr", "(dr", "i\u0307"]).result().abbreviations()]


@case("ground.vec.Int8Vectors")
def vec_int8():
    from fastwsp.ground.vec import Int8Vectors
    v = Int8Vectors.from_f64(3, [1.0, 2.0, 3.0, 100.0, 200.0, 300.0, -3.0, 0.5, 0.0, 0.0, -0.0, 0.0, 127.0, 2.5, 3.5,
                                 1e-300, 2.0 ** -1074, -3 * 2.0 ** -1074])
    w = Int8Vectors.from_i64(2, [5, -7, -(1 << 63), (1 << 63) - 1, 127 * (1 << 24) - 1, 0])
    pairs = [(0, 1), (0, 2), (2, 2), (1, 4)]
    return [v.codes(), [v.scale(i) for i in range(len(v))], w.codes(), [w.scale(i) for i in range(len(w))],
            [(v.code_dot(i, v, j), v.cosine(i, v, j, 16), v.similarity(i, v, j), v.bound(i, v, j)) for i, j in pairs],
            v.digest(), w.digest(), Int8Vectors.read(v.bytes()) == v, run(lambda: v.cosine(3, v, 0, 16)),
            run(lambda: v.similarity(5, v, 5)), run(lambda: Int8Vectors.from_f64(2, [1.0])),
            run(lambda: Int8Vectors.from_f64(1, [float("nan")])), run(lambda: v.code_dot(0, w, 0))]


@case("ground.vec.Int8Vectors", "ground.lex.hashed_counts", needs=("ground.vec.Int8Vectors.from_sparse",))
def vec_int8_sparse():
    from fastwsp.ground.lex import hashed_counts
    from fastwsp.ground.vec import Int8Vectors
    rows = [hashed_counts(["the", "cat", "sat", "on", "the", "mat"], 32), [], [(0, -(1 << 63)), (31, (1 << 63) - 1)],
            [(3, 7), (4, 0), (30, -2)]]
    v = Int8Vectors.from_sparse(32, rows)
    return (v.codes(), [v.scale(i) for i in range(len(v))], v.digest(), run(lambda: Int8Vectors.from_sparse(0, [])),
            run(lambda: Int8Vectors.from_sparse(4, [[(4, 1)]])), run(lambda: Int8Vectors.from_sparse(4, [[(2, 1), (2, 1)]])),
            run(lambda: Int8Vectors.from_sparse(4, [[(0, 1 << 63)]])))


@case("ground.vec.Int8Vectors", needs=("ground.vec.Int8Vectors.cosines",))
def vec_int8_cosines():
    from fastwsp.ground.vec import Int8Vectors
    other = Int8Vectors.from_i64(3, [1, 2, 3, 0, 0, 0, -3, 5, 7, 100, -100, 1, 2, -1, 4])
    v = Int8Vectors.from_i64(3, [2, -1, 4])
    return (v.cosines(0, other, 16), v.cosines(0, other, 62), v.cosines(0, other, 0), run(lambda: other.cosines(1, v, 16)),
            run(lambda: v.cosines(0, other, 63)), run(lambda: v.cosines(0, Int8Vectors.from_i64(2, [1, 1]), 16)))


@case("ground.vec.Int16Vectors")
def vec_int16():
    from fastwsp.ground.vec import Int16Vectors
    v = Int16Vectors.from_f64(3, [1.0, 2.0, 3.0, 100.0, 200.0, 300.0, -3.0, 0.5, 0.0, 0.0, -0.0, 0.0, 32767.0, 2.5,
                                  3.5, 1e-300, 2.0 ** -1074, -3 * 2.0 ** -1074])
    w = Int16Vectors.from_i64(2, [5, -7, -(1 << 63), (1 << 63) - 1, 32767 * (1 << 24) - 1, 0])
    s = Int16Vectors.from_sparse(4, [[(0, 3), (3, -(1 << 63))], [], [(1, 0), (2, 9)]])
    pairs = [(0, 1), (0, 2), (2, 2), (1, 4)]
    return [v.codes(), [v.scale(i) for i in range(len(v))], w.codes(), [w.scale(i) for i in range(len(w))],
            [(v.code_dot(i, v, j), v.cosine(i, v, j, 16), v.similarity(i, v, j), v.bound(i, v, j)) for i, j in pairs],
            v.cosines(0, v, 62), v.digest(), w.digest(), s.codes(), s.digest(), Int16Vectors.read(v.bytes()) == v,
            run(lambda: v.cosine(3, v, 0, 16)), run(lambda: v.similarity(5, v, 5)),
            run(lambda: Int16Vectors.from_f64(2, [1.0])), run(lambda: Int16Vectors.from_f64(1, [float("nan")])),
            run(lambda: v.code_dot(0, w, 0)), run(lambda: Int16Vectors.from_sparse(4, [[(4, 1)]])),
            run(lambda: Int16Vectors.read(v.bytes()[:-1]))]


@case("ground.vec.Space", "ground.vec.Meeting", "ground.vec.meet", "ground.vec.verify_meeting")
def vec_space():
    from fastwsp.ground.vec import Meeting, Space, meet, verify_meeting
    s = Space(1024, "counts", "fnv1a64")
    t = Space(1024, "int8", "fnv1a64-signed", splitter="ab" * 32, rules="0" * 64)
    a, b = s.counts(["to", "be", "or", "not", "to", "be"]), s.counts(["to", "be"])
    low, high = -(1 << 63), (1 << 63) - 1
    meetings = [meet(s, a, s, b), meet(s, a, s, s.counts(["that", "is"])), meet(s, [(3, 1), (5, 1)], s, [(3, 1), (5, -1)]),
                meet(s, [(0, low), (1, low), (2, 1)], s, [(0, low), (1, low), (2, -1)]),
                meet(s, [(0, low), (1, low), (2, low)], s, [(0, high), (1, high), (2, 2)])]
    forged = Meeting(s.digest(), 2, 164, 6)
    return [s.text(), s.digest(), t.text(), t.digest(), [(m.text(), m.digest()) for m in meetings],
            [verify_meeting(s, a, s, b, m) for m in (meetings[0], forged, Meeting(s.digest(), 0))],
            run(lambda: s.same(t)), run(lambda: meet(s, a, t, b)), run(lambda: meet(s, [(5, 1), (3, 1)], s, [])),
            run(lambda: meet(t, [(0, 128)], t, [])), run(lambda: meet(s, [(0, low), (1, low)], s, [(0, low), (1, low)])),
            run(lambda: Space(0, "counts", "none")), run(lambda: Space(1, "int32", "none")),
            run(lambda: Space(1, "counts", "none").counts(["a"])), run(lambda: Meeting(s.digest(), 1, 3)),
            run(lambda: Meeting(s.digest(), 0, 3))]


@case("ground.lp.maximize", "ground.lp.verify")
def lp_simplex():
    from fastwsp.ground.lp import maximize, verify
    top = (1 << 127) - 1
    programs = [([([1, 2], 4), ([3, 1], 6), ([-1, 0], 0), ([0, -1], 0)], [1, 1]), ([([-1], 0)], [1]),
                ([([1], -1), ([-1], 0)], [1]), ([([1, 0], -1), ([-1, 0], 0)], [0, 1]), ([([], 3), ([], -1)], []),
                ([], [2, -3, 0]), ([([F(1, 2), 1], F(7, 3)), ([-1, 0], 0), ([0, -1], 0)], [F(1, 2), 1]),
                ([([1], top), ([-1], 0)], [1]), ([([-1, -1], -2), ([1, 0], 3), ([-1, 0], 0), ([0, -1], 0)], [-1, -2])]
    answers = [maximize(rows, g) for rows, g in programs]
    rows = programs[0][0]
    return (answers, [verify(r, g, a) for (r, g), a in zip(programs, answers)],
            verify(rows, [1, 1], ("optimal", 3, *answers[0][2:])), verify(rows, [1, 1], ("nope",)),
            run(lambda: maximize([([1], 1)], [1, 1])), run(lambda: maximize([([1 << 127], 1)], [1])))


@case("ground.lp.feasible", "ground.lp.verify_feasible", "ground.lp.feasible_bytes", "ground.lp.feasible_read",
      "ground.lp.feasible_digest")
def lp_strict():
    from fastwsp.ground.lp import feasible, feasible_bytes, feasible_digest, feasible_read, verify_feasible
    top = (1 << 127) - 1
    edge = [([1], 1), ([-1], -1)]
    systems = [([([-1, 1], -2), ([1, -1], 1), ([-1, 0], 0), ([0, -1], 0)], [True] * 4), ([([1], 25), ([-1], -32)], [False, False]),
               (edge, [False, False]), (edge, [True, False]), (edge, [True, True]), ([([1], 1), ([-1], 0)], [True, True]),
               ([], []), ([([], 0)], [True]), ([([1, 1], 2), ([-1, 0], -1), ([0, -1], -1)], [True, False, False]),
               ([([1], F(1, 3)), ([-1], F(-1, 4))], [True, True]), ([([top], top)], [True]), ([([1], -top - 1)], [False])]
    answers = [feasible(rows, strict) for rows, strict in systems]
    return (answers, [verify_feasible(r, s, a) for (r, s), a in zip(systems, answers)],
            [feasible_bytes(a).hex() for a in answers], [feasible_digest(a) for a in answers],
            [feasible_read(feasible_bytes(a)) for a in answers],
            verify_feasible(edge, [False, False], ("none", [1, 1])), verify_feasible(edge, [True, False], ("point", [1], 1)),
            verify_feasible(edge, [False, False], ("nope",)), run(lambda: feasible([([1], 1)], [])),
            run(lambda: feasible([([1], 1), ([1, 1], 1)], [False, False])), run(lambda: feasible([([0] * 1021, 0)], [False])),
            run(lambda: feasible([([-top - 1], 0)], [True])), run(lambda: verify_feasible([([top], 0)], [False], ("point", [2], 1))),
            run(lambda: feasible_read(b"feasible none 1\n")), run(lambda: feasible_bytes(("nope",))),
            run(lambda: feasible_digest(("point", [1]))))


@case("ground.assign.Matching", "ground.assign.matching", "ground.assign.verify_matching")
def assign_matching():
    from fastwsp.ground.assign import Matching, matching, verify_matching
    relations = [(3, 3, [(0, 0), (0, 1), (1, 0), (2, 0)]), (0, 0, []), (2, 2, []), (1, 1, [(0, 0), (0, 0)]),
                 (3, 2, [(0, 0), (1, 0), (1, 1), (2, 1)]), (2, 3, [(0, 2), (1, 2)]),
                 (4, 4, [(0, 1), (1, 0), (1, 1), (2, 1), (2, 3), (3, 2), (3, 3)]),
                 (4, 4, [(0, 0), (0, 1), (1, 1), (1, 2), (2, 2), (2, 3), (3, 0)])]
    answers = [matching(*r) for r in relations]
    forged = Matching(3, 3, [(1, 0), (2, 0)], [0], [0])
    return (answers, [a.bytes().hex() for a in answers], [a.digest() for a in answers],
            [verify_matching(*r, a) for r, a in zip(relations, answers)], verify_matching(*relations[0], forged),
            Matching.read(answers[0].bytes()) == answers[0], run(lambda: matching((1 << 20) + 1, 0, [])),
            run(lambda: matching(1, 1, [(0, 1)])), run(lambda: matching(1, 1, [(1 << 32, 0)])),
            run(lambda: Matching(2, 2, [(1, 0), (0, 1)], [], [])), run(lambda: Matching.read(b"assign-matching 1\n")))


@case("ground.assign.Assignment", "ground.assign.cheapest", "ground.assign.verify_cheapest",
      "ground.assign.cheapest_bytes", "ground.assign.cheapest_read", "ground.assign.cheapest_digest",
      "ground.assign.Matching")
def assign_cheapest():
    from fastwsp.ground.assign import Assignment, cheapest, cheapest_bytes, cheapest_digest, cheapest_read, verify_cheapest
    x = 1 << 100
    tables = [(3, [4, 1, 3, 2, 0, 5, 3, 2, 2]), (2, [1, 2, 2, 3]), (1, [7]), (2, [None, 1, 2, None]), (2, [x, -x, -x, x]),
              (3, [0] * 9), (2, [-5, -3, -4, -1]), (3, [1, None, None, None, 1, 5, None, 2, None]), (0, []), (1, [None]),
              (3, [5, None, None, None, None, 6, None, None, 7]), (3, [0, 0, None, None, 0, 0, 0, None, 0])]
    answers = [cheapest(*t) for t in tables]
    forged = ("found", Assignment([0, 1], 4, [0, 0], [2, 3], second=[1, 0]))
    return (answers, [cheapest_bytes(a).hex() for a in answers], [cheapest_digest(a) for a in answers],
            [verify_cheapest(*t, a) for t, a in zip(tables, answers)], [cheapest_read(cheapest_bytes(a)) for a in answers],
            verify_cheapest(2, [1, 2, 2, 3], forged), verify_cheapest(1, [7], ("other", None)),
            run(lambda: cheapest(1025, [])), run(lambda: cheapest(2, [0, 0, 0])), run(lambda: cheapest(1, [x + 1])),
            run(lambda: cheapest(1, [1 << 127])), run(lambda: Assignment([0], 0, [0], [0])),
            run(lambda: cheapest_read(b"assign-short 1\n")), run(lambda: cheapest_bytes(("found", None))))


@case("ground.graph.Rows", "ground.graph.Propagated", "ground.graph.propagate")
def graph_rows_and_propagate():
    from fastwsp.ground.graph import Rows, propagate
    edges = [(0, 1, 3), (0, 2, 1), (1, 0, 1), (1, 3, 2), (2, 2, 1), (2, 4, 5), (3, 1, 7)]
    rows = Rows(5, edges)
    top = (1 << 64) - 1
    big = Rows(2, [(0, 0, top), (0, 1, top)])
    halves = Rows.from_weights(2, [(0, 0, F(1, 3)), (0, 1, F(1, 6)), (0, 1, F(1, 6))])
    runs = [propagate(rows, start, d, steps) for d in (F(17, 20), F(1, 3), 0, 1)
            for start in ([(0, 1)], [(1, F(1, 3)), (3, F(2, 3))]) for steps in (0, 1, 9)]
    return (show(rows), [rows.row(u) for u in range(5)], [rows.total(u) for u in range(5)],
            [rows.share(0, v) for v in range(5)], rows.bytes, show(big), big.total(0), big.share(0, 1),
            show(halves), Rows(3, [(2, 0, 1), (1, 1, 0), (0, 2, 4), (0, 2, 2)]) == Rows(3, [(0, 2, 6), (2, 0, 1)]),
            [(p.scaled, p.scaled_slack, p.slack, [(p.lower(v), p.upper(v)) for v in range(5)], p.top(3))
             for p in runs],
            run(lambda: Rows(2, [(0, 2, 1)])), run(lambda: Rows(2, [(0, 1, -1)])),
            run(lambda: Rows(2, [(0, 1, 1 << 64)])), run(lambda: Rows(2, [(0, 1, top), (0, 1, 1)])),
            run(lambda: Rows.from_weights(2, [(0, 1, F(-1, 2))])),
            run(lambda: Rows.from_weights(2, [(0, 0, F(1, (1 << 61) - 1)), (0, 1, F(1, (1 << 31) - 1))])),
            run(lambda: propagate(rows, [(0, 1)], F(3, 2), 1)), run(lambda: propagate(rows, [(0, F(1, 2))], 1, 1)),
            run(lambda: propagate(rows, [(5, 1)], 1, 1)), run(lambda: propagate(rows, [(0, F(1, 1 << 65))], 0, 1)))


@case("ground.bits.Bits")
def bits_set():
    from fastwsp.ground.bits import Bits
    out = []
    for n in (0, 1, 63, 64, 65, 130):
        a = Bits(n, [m for m in range(n) if m % 3 == 0])
        b = Bits(n, [m for m in range(n) if m % 5 < 2])
        i, u, d = a.copy(), a.copy(), a.copy()
        i.intersect_with(b)
        u.union_with(b)
        d.difference_with(b)
        out.append((show(a), (a & b).members, (a | b).members, (a - b).members, a.intersection_count(b), i == a & b,
                    u == a | b, d == a - b, Bits.full(n).words, Bits.from_words(n, a.words) == a))
    s = Bits(70)
    steps = [s.insert(69), s.insert(69), s.insert(0), s.remove(69), s.remove(69), s.remove(70), s.members]
    return (out, steps, run(lambda: Bits(10, [10])), run(lambda: Bits(70).insert(70)),
            run(lambda: Bits(70) & Bits(71)), run(lambda: Bits(70).intersect_with(Bits(71))),
            run(lambda: Bits.from_words(70, [0, 1 << 6])), run(lambda: Bits.from_words(70, [0])),
            run(lambda: Bits(1 << 32)))


@case("ground.edit.Edit")
def edit_text():
    from fastwsp.ground.edit import Edit
    e = Edit("L1.b[0] += 1\nL1.W[1, 2] = 1/2")
    return len(e), str(e)


@case("ground.edit.apply", "ground.edit.diff")
def edit_apply_and_diff():
    from fastwsp.ground.edit import apply, diff
    moved = apply(d5().reference, "L1.b[0] += 1")
    return text(moved), str(diff(hot(), d5().reference)), text(apply(hot(), diff(hot(), d5().reference)))


@case("ground.edit.project_out")
def edit_project_out():
    from fastwsp.ground.edit import project_out
    return str(project_out(n0(), "L1", d=[1, 1, 1, 1], columns=[0, 2]))


@case("ground.gate.check")
def gate_check():
    from fastwsp.ground.gate import check
    return check(text(d5().reference), 3, 3, 100), check(text(d5().reference), 3, 3, 10), check("arch 3", 3, 3, 9)


@case("ground.gate.spot_check")
def gate_spot_check():
    from fastwsp.ground.gate import spot_check
    cases = list(d5().points[:64])
    return spot_check(d5().reference, cases), spot_check(hot(), cases)


@case("ground.net.Address", "ground.net.Network")
def net_address_and_network():
    from fastwsp.ground.net import Address, Network
    net = n0()
    return (isinstance(net, Network), net.widths, net.acts, net.get(Address("L1", 0, 1)), net.get(Address("L2", 3)),
            text(Network.zeros_like(net)), text(Network.random([3, 4, 2], SEED)), show(Address("L3", 1, 0)))


@case("ground.net.decide", "ground.net.decide_or_abstain")
def net_decide():
    from fastwsp.ground.net import decide, decide_or_abstain
    xs = [[0, 0, 0], [1, 2, 3], [7, 7, 7], [3, 0, 5]]
    return ([decide(d5().reference, x) for x in xs],
            [decide_or_abstain(d5().reference, x, m) for x in xs for m in (F(0), F(1, 4), F(4))])


@case("ground.net.decide_or_abstain_among")
def net_decide_or_abstain_among():
    from fastwsp.ground.net import decide_or_abstain_among
    xs = [[0, 0, 0], [1, 2, 3], [7, 7, 7], [3, 0, 5]]
    legal = [[], [0], [1], [0, 2], [2, 1], [0, 1, 2]]
    return [decide_or_abstain_among(d5().reference, x, a, m, mode)
            for x in xs for a in legal for m in (F(0), F(1, 4)) for mode in ("exact", "float")]


@case("ground.net.forward")
def net_forward():
    from fastwsp.ground.net import forward
    x = [F(1), F(-1), F(1, 2)]
    return forward(n0(), x), forward(n0(), x, mode="float")


@case("ground.net.scaled", "ground.net.Scaled")
def net_scaled():
    from fastwsp.ground.net import Network, scaled
    net = Network.random([3, 4, 4, 2], seed=20261204, denominators=[7, 9, 10])
    s = scaled(net, [range(-2, 3)] * 3)
    xs = [[0, 0, 0], [1, -2, 2], [-2, -2, -2]]
    wide = scaled(n0(), [[0, F(1, 2)]] * 3)
    return s, [s.forward(x) for x in xs], s.network, wide, wide.forward([F(1, 2), 0, F(1, 2)])


@case("ground.num.Rational")
def num_rational():
    from fastwsp.ground.num import Rational
    r = Rational(3, 6)
    return show(r), r.numerator, r.denominator, show(Rational.parse("-2.5")), show(Rational.parse("7/21"))


def refusal_or(f):
    """What `f()` gives, or its refusal's class and message, so a case can hold both."""
    try:
        return show(f())
    except fastwsp.Refused as e:
        return f"!{type(e).__name__}: {e}"


@case("ground.num.Rational")
def num_rational_ends():
    """A number at either end of i128, and one past each, read as a rational."""
    from fastwsp.ground.num import Rational
    least, most = -2**127, 2**127 - 1
    return [refusal_or(lambda t=t: Rational.parse(t)) for t in (str(least), str(most), str(least - 1), str(most + 1))]


@case("ground.net.Network", "ground.text.parse", "ground.text.render", "ground.edit.apply", "ground.edit.diff",
      needs=("ground.net.Network.random", "ground.net.Network.zeros_like"))
def text_ends():
    """A network holding both ends of i128 read back from its text, and an edit to it from its text."""
    from fastwsp.ground.edit import apply, diff
    from fastwsp.ground.net import Network
    from fastwsp.ground.text import parse, render
    least, most = -2**127, 2**127 - 1
    net = Network.random([2, 3, 2], SEED, [least, most, -1, 1], [1, 3, most])
    zero = Network.zeros_like(net)
    return refusal_or(lambda: parse(render(net)) == net), refusal_or(lambda: apply(zero, str(diff(zero, net))) == net)


@case("ground.net.Network", "ground.text.render", needs=("ground.net.Network.random",))
def net_random_wide():
    """Random networks whose layers have more than 64 units, whose keys collide, whose values reach the ends of i128 or
    come from a long list, and one a count refuses: drawn as every release draws them."""
    from fastwsp.ground.net import Network
    from fastwsp.ground.text import render
    least, most = -2**127, 2**127 - 1
    long = [n for n in range(-500, 501) if n]
    return (render(Network.random([2, 125, 1], SEED, [1, 2, 3, 4, 5], [1])),
            render(Network.random([9, 300, 1], SEED, [1, 2], [1])),
            render(Network.random([2, 100, 1], SEED, [least, most, -1, 1], [1, most])),
            render(Network.random([1, 1, 1], SEED, long, list(range(1, 21)))),
            refusal_or(lambda: Network.random([1, 145], SEED, list(range(1, 13)), [1])))


@case("ground.num.Interval")
def num_interval():
    from fastwsp.ground.num import Interval
    i = Interval.of(F(1, 3))
    a = Interval.around(F(1, 3), F(1, 8))
    m = (1 << 127) - 1
    ends = [(e.lo.hex(), e.hi.hex()) for e in map(Interval.of, (F(m), F(-m - 1), F(1, m),
                                                               F(1, ((1 << 53) + 3) << 22)))]
    return (i.lo, i.hi, a.lo, a.hi, a.contains(F(1, 3)), Interval(1.0, 2.0).contains(F(5, 2)), ends)


@case("ground.num.float_error")
def num_float_error():
    from fastwsp.ground.num import float_error
    return float_error(n0(), [range(-2, 3)] * 3)


@case("ground.num.log2_fixed", "ground.num.cos_fixed")
def num_fixed_point():
    from fastwsp.ground.num import cos_fixed, log2_fixed
    xs = [F(3, 2), F(1, 3), 10, F(2) ** 100, F(1, 2) ** 126, F(2 ** 127 - 1), F(1, 2 ** 127 - 1), F(355, 113)]
    logs = [[log2_fixed(x, f) for f in (0, 1, 16, 48)] for x in xs]
    cosines = [cos_fixed(d, na, nb, f) for d, na, nb in ((0, 2, 3), (4, 4, 4), (-4, 4, 4), (5, 9, 7), (-1, 3, 3))
               for f in (0, 16, 62)]
    refused = [run(lambda: log2_fixed(0, 16)), run(lambda: log2_fixed(1, 49)), run(lambda: cos_fixed(1, 0, 1, 16)),
               run(lambda: cos_fixed(3, 2, 4, 16)), run(lambda: cos_fixed(2 ** 127 - 1, 2 ** 127 - 1, 1, 16))]
    return logs, cosines, refused


@case("ground.seed.Seed")
def seed_draws():
    from fastwsp.ground.seed import Seed
    s = Seed(SEED)
    return s.value, [s.draw("protocol.order", k) for k in range(4)], s.draw("data.split", 0)


@case("ground.text.parse", "ground.text.render", "ground.text.length")
def text_round_trip():
    from fastwsp.ground.text import length, parse, render
    net = parse(N0)
    return render(net), render(net, decimals=3), length(net), length(net, decimals=2), render(parse(render(net))) == N0


@case("ground.align.Script", "ground.align.edit_distance", "ground.align.edit_script", "ground.align.error_rate")
def align_edit():
    from fastwsp.ground.align import Script, edit_distance, edit_script, error_rate
    pairs = [("kitten", "sitting"), ("Sunday", "Saturday"), ("flaw", "lawn"), ("ABCABBA", "CBABAC"), ("ab", "ba"),
             ("a", "bcd"), ("aa", "a"), ("", "abc"), ("abc", ""), ("", "")]
    words = "the cat sat on the mat".split(), "the cat sat down on a mat".split()
    scripts = [edit_script(list(a), list(b), 2 ** 64 - 1) for a, b in pairs] + [edit_script(*words, 56)]
    values = [(s.kind, s.runs, s.kept, s.substituted, s.deleted, s.inserted, s.cost, s.first_len, s.second_len,
               s.text(), s.bytes(), s.digest(), Script.read(s.text()) == s, Script(s.kind, s.runs) == s)
              for s in scripts]
    distances = [edit_distance(list(a), list(b), 2 ** 64 - 1) for a, b in pairs] + [edit_distance(*words, 56)]
    rates = [run(lambda: error_rate(list(a), list(b), 100)) for a, b in pairs] + [error_rate(*words, 56)]
    checks = [run(lambda: Script("edit", [("keep", 1)]).check(["a"], ["b"])),
              run(lambda: Script("edit", [("substitute", 1)]).check(["a"], ["a"])),
              run(lambda: Script("edit", [("keep", 2)]).check(["a"], ["a"])),
              Script("edit", [("delete", 1), ("insert", 1)]).check(["a"], ["b"])]
    refused = [run(lambda: edit_distance(["a"], ["b"], 3)), run(lambda: edit_script(["a"], ["b"], 3)),
               run(lambda: edit_script(["a"] * 8192, ["a"] * 8192, 2 ** 64 - 1)), run(lambda: Script("edit", [("keep", 0)])),
               run(lambda: Script("diff", [("substitute", 1)])), run(lambda: Script("merge", [])),
               run(lambda: Script("edit", [("delete", 2 ** 64 - 1), ("keep", 1)])),
               run(lambda: Script.read("alignment\nkind edit\nkeep 03\n")),
               run(lambda: Script.read("alignment\nkind diff\nsubstitute 1\n"))]
    return values, distances, rates, checks, refused


@case("ground.align.common_length", "ground.align.diff_script")
def align_diff():
    from fastwsp.ground.align import common_length, diff_script
    pairs = [("kitten", "sitting"), ("Sunday", "Saturday"), ("flaw", "lawn"), ("ABCABBA", "CBABAC"), ("ab", "ba"),
             ("a", "bcd"), ("aa", "a"), ("", "abc"), ("abc", ""), ("", "")]
    scripts = [diff_script(list(a), list(b), 2 ** 64 - 1) for a, b in pairs] + [diff_script(["ab", "c"], ["a", "bc"], 9)]
    values = [(s.kind, s.runs, s.kept, s.cost, s.text(), s.digest()) for s in scripts]
    lengths = [common_length(list(a), list(b), 2 ** 64 - 1) for a, b in pairs]
    refused = [run(lambda: common_length([], [], 0)), run(lambda: diff_script(["a"], ["b"], 3)),
               run(lambda: diff_script(["a"] * 8192, ["a"] * 8192, 2 ** 64 - 1))]
    return values, lengths, refused


@case("ground.align.SharedRuns", "ground.align.common_runs")
def align_common_run():
    from fastwsp.ground.align import SharedRuns, common_runs
    pairs = [("ABCABBA", "CBABAC"), ("kitten", "sitting"), ("aaa", "aa"), ("abab", "baba"), ("abcabc", "abc"),
             ("abc", "abc"), ("a", "a"), ("", "abc"), ("", "")]
    words = "a rose is a rose is a rose".split()
    found = [common_runs(list(a), list(b), least, 2 ** 64 - 1) for a, b in pairs for least in (1, 2, 3)]
    found += [common_runs(words, words, 4, 81), common_runs(["ab", "c"], ["a", "bc"], 1, 9)]
    values = [(r.least, r.first_len, r.second_len, r.runs, r.count, r.longest, run(lambda r=r: r.window_pairs(3)),
               r.text(), r.bytes(), r.digest(), SharedRuns.read(r.text()) == r,
               SharedRuns(r.least, r.first_len, r.second_len, r.runs) == r) for r in found]
    checks = [run(lambda: SharedRuns(1, 1, 1, [(0, 0, 1)]).check(["a"], ["b"])),
              run(lambda: SharedRuns(1, 2, 2, [(1, 1, 1)]).check(["a", "b"], ["a", "b"])),
              run(lambda: SharedRuns(1, 2, 2, [(0, 0, 1)]).check(["a", "b"], ["a", "b"])),
              SharedRuns(1, 2, 2, []).check(["a", "b"], ["a", "b"])]
    top = 2 ** 64 - 1
    refused = [run(lambda: common_runs(["a"], ["a"], 0, 9)), run(lambda: common_runs(["a"], ["a"], 1, 3)),
               run(lambda: common_runs([], [], 1, 0)), run(lambda: SharedRuns(0, 1, 1, [])),
               run(lambda: SharedRuns(2, 3, 3, [(0, 0, 1)])), run(lambda: SharedRuns(1, 3, 3, [(2, 0, 2)])),
               run(lambda: SharedRuns(1, 3, 3, [(1, 0, 1), (0, 1, 1)])), run(lambda: SharedRuns(1, top, top, [(top, 0, 1)])),
               run(lambda: SharedRuns(2, 5, 5, []).window_pairs(1)),
               run(lambda: SharedRuns(1, top, top, [(0, 0, top), (0, 1, top - 1)]).window_pairs(1)),
               run(lambda: SharedRuns.read("shared-runs\nleast 0\nfirst 1\nsecond 1\n"))]
    return values, checks, refused


@case("ground.align.Overlap", "ground.align.overlap")
def align_resemblance():
    from fastwsp.ground.align import Overlap, common_runs, overlap
    pairs = [("ABCABBA", "CBABAC"), ("kitten", "sitting"), ("aaa", "aa"), ("abab", "baba"), ("abcabc", "abc"),
             ("abc", "abc"), ("a", "a"), ("", "abc"), ("", "")]
    words = "a rose is a rose is a rose".split()
    found = [overlap(list(a), list(b), width, 2 ** 64 - 1) for a, b in pairs for width in (1, 2, 3)]
    found += [overlap(words, words, 4, 64), overlap(words, words[:5], 4, 28)]
    values = [(o.width, o.first_len, o.second_len, o.first_windows, o.second_windows, o.first_distinct,
               o.second_distinct, o.shared, o.either, o.pairs, run(o.resemblance), run(o.first_contained),
               run(o.second_contained), o.text(), o.bytes(), o.digest(), Overlap.read(o.text()) == o,
               Overlap(o.width, o.first_len, o.second_len, o.first_distinct, o.second_distinct, o.shared,
                       o.pairs) == o) for o in found]
    first, second = list("ABCABBA"), list("CBABAC")
    value = overlap(first, second, 2, 2 ** 64 - 1)
    checks = [value.check(first, second, 242), run(lambda: value.check(first, second, 241)),
              run(lambda: Overlap(2, 7, 6, 5, 4, 1, 4).check(first, second, 242)),
              value.check_runs(common_runs(first, second, 1, 56)),
              run(lambda: value.check_runs(common_runs(first, second, 3, 56))),
              run(lambda: Overlap(2, 7, 6, 5, 4, 2, 3).check_runs(common_runs(first, second, 2, 56)))]
    top = 2 ** 64 - 1
    refused = [run(lambda: overlap(["a"], ["a"], 0, 9)), run(lambda: overlap(["a"], ["a"], 1, 1)),
               run(lambda: Overlap(0, 1, 1, 0, 0, 0, 0)), run(lambda: Overlap(1, 2, 2, 3, 1, 1, 1)),
               run(lambda: Overlap(1, 2, 2, 1, 1, 1, 0)), run(lambda: Overlap(1, 2, 2, 0, 1, 0, 0)),
               run(lambda: Overlap(1, top, top, top, top, 0, 0)), run(lambda: overlap([], [], 1, 0).resemblance()),
               run(lambda: Overlap.read("overlap\nwidth 01\n"))]
    return values, checks, refused


@case("ground.span.UnitIndex", "ground.span.check_index")
def span_units():
    from fastwsp.ground.span import UnitIndex, check_index
    text = "aé€😀z"
    index = UnitIndex(text, 4)
    units = ("byte", "scalar", "utf16")
    converted = [[run(lambda o=offset, a=source, b=target: index.convert(text, o, a, b))
                  for offset in range(13)] for source in units for target in units]
    beside = [[run(lambda o=offset, a=unit: index.neighbours(text, o, a)) for offset in range(13)] for unit in units]
    lengths = [index.length(unit) for unit in units]
    read = UnitIndex.read(index.bytes())
    return (converted, beside, lengths, index.stride, index.marks, index.bytes().hex(), index.digest(), read == index,
            repr(index), check_index(text, index), check_index("😀€éaz", index), run(lambda: UnitIndex(text, 0)),
            run(lambda: index.length("chars")), run(lambda: UnitIndex.read(index.bytes()[:-1])),
            UnitIndex("", 1).digest(), [UnitIndex(text, stride).digest() for stride in (1, 5, 64)])


@case("ground.span.Span", "ground.span.Run", "ground.span.Cover", "ground.span.cover", "ground.span.check_cover")
def span_cover():
    from fastwsp.ground.span import Cover, Run, Span, check_cover, cover
    spans = [Span(2, 6, 7), Span(4, 9, 3), Span(6, 9, 7), Span(10, 10, 5)]
    c = cover(12, spans)
    runs = [(type(r) is Run, r.start, r.end, r.labels, repr(r)) for r in c.runs()]
    return (runs, c.length, c.count, c.run(2) == c.runs()[2], c.run(4), c.bytes().hex(), c.digest(), repr(c),
            Cover.read(c.bytes()) == c, check_cover(12, spans, c), check_cover(12, spans[:1], c),
            [(s.start, s.end, s.label, repr(s), hash(s) == hash(Span(s.start, s.end, s.label))) for s in spans],
            cover(0, []).digest(), cover(5, []).digest(), cover(2 ** 64 - 1, [Span(0, 2 ** 64 - 1, 2 ** 32 - 1)]).digest(),
            run(lambda: Span(5, 4, 0)), run(lambda: cover(3, [Span(0, 4, 0)])), run(lambda: Cover.read(c.bytes()[:-1])),
            run(lambda: Span(0, 1, 2 ** 32)), run(lambda: Span(-1, 1, 0)))


@case("ground.span.Nesting", "ground.span.Forest", "ground.span.nest", "ground.span.check_nesting")
def span_nest():
    from fastwsp.ground.span import Forest, Nesting, Span, check_nesting, nest
    spans = [Span(0, 10, 1), Span(2, 5, 2), Span(2, 5, 3), Span(6, 9, 2), Span(7, 8, 4), Span(12, 14, 1)]
    nesting = nest(spans)
    forest = nesting.forest
    crossing = [Span(0, 4, 0), Span(2, 6, 0), Span(5, 9, 0), Span(1, 3, 0)]
    crossed = nest(crossing)
    return (type(nesting) is Nesting, type(forest) is Forest, nesting.kind, nesting.crossing, len(forest),
            [(forest.parent(i), forest.depth(i), forest.span(i) == spans[i] if i < 6 else forest.span(i))
             for i in range(7)],
            [(forest.chain(p), forest.innermost(p)) for p in range(16)], nesting.bytes().hex(), nesting.digest(),
            repr(nesting), repr(forest), Nesting.read(nesting.bytes()) == nesting, check_nesting(spans, nesting),
            check_nesting(spans[:5], nesting), crossed.kind, crossed.crossing, crossed.forest, crossed.bytes().hex(),
            crossed.digest(), repr(crossed), check_nesting(crossing, crossed), check_nesting(spans, crossed),
            nest([]).digest(), run(lambda: nest([Span(0, 4, 0), Span(3, 3, 0)])),
            run(lambda: Nesting.read(nesting.bytes()[:-1])))


@case("ground.scan.Matcher", "ground.scan.Names", "ground.scan.ScanState", "ground.scan.hits_bytes",
      "ground.scan.hits_digest", "ground.scan.verify")
def scan_names_and_hits():
    from fastwsp.ground.scan import Matcher, Names, hits_bytes, hits_digest, verify
    out = []
    for names, boundary, text in (([b"he", b"she", b"his", b"hers"], b"", b"ushers"),
                                  ([b"a", b"ab", b"bab", b"bc", b"bca", b"c", b"caa"], b"", b"abccab"),
                                  ([b"he", b"she"], bytes(range(97, 123)), b"he she ushers he"),
                                  ([b"a", b"aa", b"aaa"], b"b", b"aaaabaa"), ([], b"x", b"anything")):
        table = Names(names, 1 << 24)
        matcher = Matcher(table, boundary)
        state = matcher.start()
        first, read = matcher.push(state, text[:3], matcher.most_at_once())
        handed = matcher.read_state(matcher.state_bytes(state))
        rest, more = matcher.push(handed, text[read:], 1000)
        hits = first + rest + matcher.close(handed)
        out.append((len(table), table.nodes(), table.digest(), [table.name(i) for i in range(len(table))],
                    table.longest_prefix(text), table.number(text[:2]), Names.read(table.bytes(), 1 << 24) == table,
                    matcher.digest(), matcher.boundary(), matcher.most_at_once(), read, more, handed.position(),
                    matcher.state_digest(handed), hits, hits == matcher.find(text, 1000), hits_bytes(hits),
                    hits_digest(hits), verify(table, boundary, text, hits), verify(table, boundary, text, hits[1:])))
    return out


@case("ground.pick.Rule", "ground.pick.Decision", "ground.pick.decide", "ground.pick.verify_decision")
def pick_decide():
    from fastwsp.ground.pick import Decision, Rule, decide, verify_decision
    rules = [Rule(), Rule(F(1, 2)), Rule(1, above=0), Rule(0, at_least=F(1, 2)), Rule(2, above=-1, at_least=1)]
    lists = [[], [0], [3, 5, 5, 1], [F(1, 2), F(1, 3)], [0, 0], [10, 9, 7], [-1, F(-1, 2), -2], [2**127 - 1, 2**127 - 2]]
    out = []
    for rule in rules:
        for scores in lists:
            d = decide(scores, rule)
            out.append((d.text(), d.digest(), d.options, d.best, d.tied, d.gap, d.verdict, d.choice,
                        d.rule.text(), verify_decision(scores, d)))
    forged = Decision(rules[1], 3, 10, [0], 3)
    return ([(r.text(), r.digest(), r.margin, r.above, r.at_least, r.bytes()) for r in rules], out,
            forged.text(), verify_decision([10, 9, 7], forged), forged == decide([10, 9, 7], rules[1]))


@case("ground.pick.Shares", "ground.pick.apportion", "ground.pick.verify_shares")
def pick_apportion():
    from fastwsp.ground.pick import Shares, apportion, verify_shares
    tables = [([1500, 1500, 900, 500, 500, 200], (25, 26)), ([46000, 25100, 12210, 8350, 8340], (21,)),
              ([F(1, 2), F(1, 3), F(1, 6)], (0, 5, 6)), ([1, 1, 1], (1, 2, 2**20)), ([0, 5], (3,)), ([2, 1], (2,)),
              ([3, 1], (2,)), ([2**100 - 1, 1], (2**20,)), ([], (0,))]
    out = []
    for claims, sizes in tables:
        for seats in sizes:
            for method in ("hamilton", "jefferson", "webster"):
                s = apportion(claims, seats, method)
                out.append((s.text(), s.digest(), s.method, s.seats, s.sure, s.tied, s.open, s.only,
                            s.answer(s.tied[:s.open]), s.contains(s.sure), verify_shares(claims, s), s.bytes()))
    forged = Shares("jefferson", 2, [1, 1], [], 0)
    return out, forged.text(), verify_shares([3, 1], forged), forged == apportion([3, 1], 2, "jefferson")


@case("ground.pick.Shares", "ground.pick.apportion", "ground.pick.verify_shares")
def pick_divisors():
    from fastwsp.ground.pick import Shares, apportion, verify_shares
    tables = [([726, 539, 335], (15, 16, 17)), ([10, 1], (27,)), ([5, 3, 3, 1], (1, 2, 4)), ([1, 1, 1], (2,)),
              ([0, 5], (1, 3)), ([2, 1], (2,)), ([3, 1], (2,)), ([F(1, 2), F(1, 3), F(1, 6)], (0, 5)),
              ([2**100 - 1, 1], (2**20,)), ([2**99, 2**99 - 1], (2**20,)), ([], (0,))]
    out = []
    for claims, sizes in tables:
        for seats in sizes:
            for method in ("adams", "dean", "huntington"):
                s = apportion(claims, seats, method)
                out.append((s.text(), s.digest(), s.method, s.seats, s.sure, s.tied, s.open, s.only,
                            s.answer(s.tied[:s.open]), s.contains(s.sure), verify_shares(claims, s), s.bytes()))
    forged = [Shares(m, 2, [0, 0, 0, 0], [0, 1, 2], 2) for m in ("adams", "dean", "huntington")]
    return out, [(f.text(), verify_shares([5, 3, 3, 1], f)) for f in forged]


@case("ground.tally.PairFold", "ground.tally.check_pairs")
def tally_pairs():
    from fastwsp.ground.tally import PairFold, check_pairs
    marks = ["a", "b", "a", "b", None, "c", "a", "b", "c"]
    out = []
    for reach in (1, 2, 5):
        fold = PairFold(reach, 100)
        fold.push(["a", "b", "a", "b"])
        fold.cut()
        fold.push(["c", "a"])
        other = PairFold(reach, 100)
        other.push(["b", "c"])
        fold.merge(other)
        out.append((fold.reach(), fold.budget(), fold.tokens(), fold.cuts(), fold.entries(), fold.head(), fold.tail(),
                    fold.ones(), fold.pairs(), fold.count("a"), fold.pair("a", "b"), fold.digest(), fold.bytes(),
                    check_pairs(marks, reach, fold), check_pairs(marks[:-1], reach, fold),
                    PairFold.read(fold.bytes(), 100).digest() == fold.digest()))
    small = PairFold(1, 3)
    small.push(["a", "b"])
    return (out, run(lambda: small.push(["c"])), small.entries(), run(lambda: PairFold(0, 1)),
            run(lambda: PairFold(1025, 1)), run(lambda: PairFold.read(b"x", 1)), run(lambda: small.merge(PairFold(2, 3))),
            run(lambda: PairFold.read(small.bytes(), 2)), run(lambda: small.push(["x" * 65536])))


@case("ground.tally.HeavyFold", "ground.tally.check_heavy")
def tally_heavy():
    from fastwsp.ground.tally import HeavyFold, check_heavy
    tokens = list("abacabdaabcccd")
    out = []
    for counters in (1, 2, 3):
        fold = HeavyFold(counters)
        fold.push(tokens[:7])
        other = HeavyFold(counters)
        other.push(tokens[7:])
        fold.merge(other)
        out.append((fold.counters(), fold.seen(), fold.kept(), fold.slack(), fold.items(), fold.floor("a"),
                    fold.ceiling("a"), fold.ceiling("z"), fold.digest(), fold.bytes(), check_heavy(tokens, fold),
                    check_heavy(tokens[:-1], fold), HeavyFold.read(fold.bytes()).digest() == fold.digest()))
    return (out, run(lambda: HeavyFold(0)), run(lambda: HeavyFold(1048577)), run(lambda: HeavyFold.read(b"x")),
            run(lambda: HeavyFold(2).merge(HeavyFold(3))), run(lambda: HeavyFold(1).push(["x" * 65536])))


@case("ground.tally.Association", "ground.tally.order", "ground.tally.check_association",
      "ground.tally.check_enclosure")
def tally_association():
    from fastwsp.ground.tally import Association, PairFold, check_association, check_enclosure, order
    marks = "Library workers were prohibited from saving books from this heap of ruins".split()
    most = 2**64 - 1
    values = [Association(2, 1, 2, 12, 4), Association(463, 13046, 20693, 44344077, 1), Association(1, 2, 2, 8, 1),
              Association(0, 1, 1, 1, 1), Association(1, most, most, most, 1024), Association(most, 2**63, 2**63, most, 1024)]
    out = []
    for v in values:
        out.append((v.pair(), v.first(), v.second(), v.tokens(), v.reach(), run(v.ratio), v.exceeds(3), v.exceeds(-3),
                    run(v.information), run(v.adjusted), run(v.likelihood), v.bytes(), v.digest(),
                    Association.read(v.bytes()) == v, repr(v), [order(v, w) for w in values]))
    v = values[0]
    lo, hi = v.information()
    fold = PairFold(4, 100)
    fold.push(marks)
    out.append((Association.of(fold, "prohibited", "from") == v, check_association(marks, "prohibited", "from", v),
                check_association(marks, "prohibited", "books", v), check_enclosure(v, False, lo, hi),
                check_enclosure(v, True, lo, hi), check_enclosure(v, False, -2**100, 2**100)))
    out += [run(lambda: Association(1, 1, 1, 1, 0)), run(lambda: Association(0, 0, 1, 1, 1)),
            run(lambda: Association(0, 2, 1, 1, 1)), run(lambda: Association(2, 1, 2, 12, 1)),
            run(lambda: Association.of(fold, "prohibited", "ruin")), run(lambda: Association.read(b"x")),
            run(lambda: values[0].exceeds(2**31)), run(lambda: Association(1, 2, 2, 2, 1).likelihood())]
    return out


@case("ground.wide.WideInteger", "ground.wide.Division", "ground.wide.DigitDivision", "ground.wide.check_division",
      "ground.wide.divide_digits")
def wide_integer():
    from fastwsp.ground.wide import Division, WideInteger, check_division, divide_digits

    def refused(call):
        try:
            return call()
        except fastwsp.Refused as e:
            return f"!{type(e).__name__}: {e}"

    ends = [-2**127, -2**64, -7, 0, 7, 2**64, 2**127 - 1]
    out = []
    for a in ends:
        x = WideInteger(a, 5)
        out.append((str(x), x.limbs, x.bits, x.signum, x.budget, x.digest(), x.bytes().hex(), int(-x)))
        for b in ends:
            y = WideInteger(b, 4)
            d = x.div_rem(y) if b else None
            out.append((str(x + y), str(x - y), str(x * y), str(x.gcd(y)), x < y, x == y,
                        d and (str(d.quotient), str(d.remainder), check_division(x, y, d),
                               check_division(x, y, Division(d.quotient, d.remainder + 1)))))
    digit = [divide_digits(u, v, bits) for u, v, bits in (([3, 0, 8], [1, 0, 2], 4), ([0, 0, 0, 1], [2, 0, 1], 4),
                                                         ([3, 0, 1 << 63], [1, 0, 1 << 61], 64), ([5, 1], [3], 3))]
    refusals = [refused(lambda: WideInteger(1, 0)), refused(lambda: WideInteger(2**127, 1)),
                refused(lambda: WideInteger.parse("1.5")), refused(lambda: WideInteger(1).div_rem(0)),
                refused(lambda: WideInteger.read(b"wide integer + 1       \n")),
                refused(lambda: divide_digits([4], [1], 2)), refused(lambda: divide_digits([1], [], 4))]
    return (out, [(d.quotient, d.remainder, d.corrections, d.add_backs) for d in digit], refusals,
            str(WideInteger.read(WideInteger("-12345678901234567890123456789").bytes()).with_budget(2)))


@case("ground.wide.WideRational", "ground.wide.check_fraction")
def wide_rational():
    from fastwsp.ground.num import Rational
    from fastwsp.ground.wide import WideInteger, WideRational, check_fraction

    def refused(call):
        try:
            return call()
        except fastwsp.Refused as e:
            return f"!{type(e).__name__}: {e}"

    values = [WideRational(n, d, 4) for n, d in ((-2**127, 3), (-3, 2), (0, 1), (7, 8), (2**127 - 1, 2**64))]
    out = []
    for x in values:
        out.append((str(x), str(x.numerator), str(x.denominator), x.budget, x.digest(), x.bytes().hex(), str(-x)))
        for y in values:
            out.append((str(x + y), str(x - y), str(x * y), refused(lambda: str(x / y)), x < y, x == y))
    power = WideRational(1)
    for _ in range(48):
        power = power * F(7, 8)
    checks = [check_fraction(WideInteger(6), WideInteger(-4), values[1]), check_fraction(WideInteger(6), WideInteger(4), values[1])]
    refusals = [refused(lambda: WideRational(1, 0)), refused(lambda: WideRational.parse("1/-2")),
                refused(lambda: power.to_rational()), refused(lambda: power.with_budget(2)),
                refused(lambda: WideRational.read(b"")), refused(lambda: WideRational.from_rational(2**127 - 1, 1))]
    return (out, str(power), power.digest(), checks, refusals, str(WideRational.from_rational(Rational(-3, 2)).to_rational()),
            str(WideRational.parse("-12.5", 3)), str(WideRational.read(values[3].bytes(), 2)))


@case("ground.wide.Root", "ground.wide.check_root", "ground.wide.check_nearest")
def wide_root_and_float():
    import struct
    from fastwsp.ground.wide import Root, WideInteger, WideRational, check_nearest, check_root

    def refused(call):
        try:
            return call()
        except fastwsp.Refused as e:
            return f"!{type(e).__name__}: {e}"

    def bits(x):
        return struct.unpack("<Q", struct.pack("<d", x))[0]

    roots = []
    for n in (0, 1, 2, 3, 4, 17, 123456789, 2**64 - 1, 2**64, 2**127 - 1, 2**254, 2**4000 + 12345):
        r = WideInteger(n, 64).sqrt_rem()
        roots.append((str(r.root), str(r.remainder), r.root.budget, check_root(WideInteger(n), r),
                      check_root(WideInteger(n), Root(r.root, r.remainder + 1))))
    w = lambda n: WideInteger(n)
    claims = [check_root(w(17), Root(w(a), w(b))) for a, b in ((4, 1), (3, 8), (5, -8), (-4, 1))]
    floats = []
    for n, d in ((0, 1), (1, 3), (-1, 10), (2**53 + 1, 1), (2**53 + 3, 1), (1, 2**1074), (1, 2**1075), (3, 2**1075),
                 (-1, 2**1076), (2**53 - 1, 2**1075), ((2**53 - 1) * 2**971, 1), (2**1024 - 2**970 - 1, 1), (314159, 100000)):
        x = WideRational(n, d, 64)
        f = x.nearest_f64()
        floats.append((bits(f), bits(float(x)), check_nearest(x, f), check_nearest(x, -f),
                       check_nearest(x, float("nan"))))
    refusals = [refused(lambda: w(-1).sqrt_rem()), refused(lambda: check_root(w(-1), Root(w(0), w(0)))),
                refused(lambda: WideRational(2**1024 - 2**970).nearest_f64()),
                refused(lambda: float(WideRational(-2**1024))),
                refused(lambda: check_nearest(WideRational(1, 3), 1))]
    return roots, claims, floats, refusals


@case("ground.wide.check_enclosure", "ground.wide.check_f64", "ground.wide.check_f64_exact",
      "ground.wide.check_nearest_exact", "ground.wide.f64_of", "ground.wide.nearest_f64_of",
      needs=("ground.wide.WideRational.to_f64", "ground.wide.WideRational.enclose_f64",
             "ground.wide.WideRational.from_f64"))
def wide_float_directions():
    import struct
    from fastwsp.ground.num import Rational
    from fastwsp.ground.wide import (WideRational, check_enclosure, check_f64, check_f64_exact, check_nearest_exact,
                                     f64_of, nearest_f64_of)

    def refused(call):
        try:
            return call()
        except fastwsp.Refused as e:
            return f"!{type(e).__name__}: {e}"

    def bits(x):
        return struct.unpack("<Q", struct.pack("<d", x))[0]

    directions = ("nearest_even", "floor", "ceiling", "towards_zero")
    rows = []
    for n, d in ((0, 1), (1, 3), (-1, 3), (1, 10), (1, 2**1100), (-1, 2**1100), (2**1024 - 2**971 + 1, 1),
                 (2**1100, 1), (-2**1100, 1), (2**1024 - 2**970, 1), (3, 2**1076)):
        x = WideRational(n, d, 64)
        for edge in ("refuse", "extended", "largest"):
            got = [refused(lambda: x.to_f64(r, edge)) for r in directions]
            rows.append(([bits(g) if isinstance(g, float) else g for g in got],
                         [check_f64(x, g, r, edge) for r, g in zip(directions, got) if isinstance(g, float)],
                         refused(lambda: x.enclose_f64(edge)),
                         refused(lambda: check_enclosure(x, -1.0, 1.0, edge))))
    v1 = Rational(1252281126245216946637, 9938239455012149)
    of = ([bits(f64_of(v1, r)) for r in directions], bits(nearest_f64_of(v1)), bits(nearest_f64_of(-2**127)))
    exact = []
    for x in (0.1, 5e-324, -0.0, -2.5, 1.7976931348623157e308):
        w = WideRational.from_f64(x)
        exact.append((str(w), check_nearest_exact(w, w), check_f64_exact(WideRational(1, 3), w, "ceiling")))
    claims = [check_nearest_exact(WideRational(1, 3), WideRational(1, 3)), check_nearest_exact(1, 1),
              check_nearest_exact(WideRational(-1, 2**1080, 64), 0), check_f64_exact(WideRational(1, 10), 0, "floor")]
    refusals = [refused(lambda: WideRational.from_f64(float("nan"))), refused(lambda: WideRational.from_f64(1)),
                refused(lambda: WideRational.from_f64(5e-324, 16)), refused(lambda: WideRational(1, 3).to_f64("down")),
                refused(lambda: WideRational(1, 3).enclose_f64("saturate")),
                refused(lambda: WideRational.from_rational(True)), refused(lambda: nearest_f64_of(2**127)),
                str(WideRational.from_rational(2**127, 3)), refused(lambda: check_nearest_exact(1, 0.5))]
    return rows, of, exact, claims, refusals


@case("ground.wide.check_division_rounded", "ground.wide.check_rounded", "ground.wide.check_whole",
      "ground.wide.round_of", "ground.wide.whole_of",
      needs=("ground.wide.WideRational.whole", "ground.wide.WideRational.round_to",
             "ground.wide.WideInteger.div_rem_rounded", "ground.wide.WideInteger.__floordiv__",
             "ground.num.Rational.__floor__"))
def wide_rounding():
    import math
    from fastwsp.ground.num import Rational
    from fastwsp.ground.wide import (Division, WideInteger, WideRational, check_division_rounded, check_rounded,
                                     check_whole, round_of, whole_of)

    def refused(call):
        try:
            return call()
        except fastwsp.Refused as e:
            return f"!{type(e).__name__}: {e}"

    directions = ("floor", "ceiling", "towards_zero", "nearest_even")
    wholes = []
    for n, d in ((-7, 2), (5, 2), (1, 3), (-1, 3), (0, 1), (2**100 + 1, 2), (2**127 - 1, 2), (-2**127, 3)):
        x = WideRational(n, d, 64)
        got = [x.whole(r) for r in directions]
        wholes.append(([str(g) for g in got], [check_whole(x, g, r) for r, g in zip(directions, got)],
                       [check_whole(x, g + 1, r) for r, g in zip(directions, got)],
                       [whole_of(Rational(n, d), r) for r in directions if abs(n) < 2**127]))
    places = []
    for v, k in (("1/4", 1), ("-1/4", 1), ("1250", -2), ("2/3", 3), ("3/200", 2), ("1/3", 38)):
        x = WideRational.parse(v, 64)
        got = [x.round_to(k, r) for r in directions]
        places.append(([str(g) for g in got], [check_rounded(x, k, g, r) for r, g in zip(directions, got)],
                       [str(round_of(Rational.parse(v), k, r)) for r in directions]))
    quotients = []
    for n, d in ((-7, 2), (7, -2), (-7, -2), (-6, 4), (-5, 10), (-(2**100 + 1), 3)):
        a, b = WideInteger(n), WideInteger(d)
        got = [a.div_rem_rounded(b, r) for r in directions]
        quotients.append(([(str(g.quotient), str(g.remainder)) for g in got],
                          [check_division_rounded(a, b, g, r) for r, g in zip(directions, got)],
                          check_division_rounded(a, b, Division(got[0].quotient, got[0].remainder), "ceiling"),
                          (str(a // b), str(a % b), [str(x) for x in divmod(a, b)], str(n // b), str(n % b),
                           [str(x) for x in divmod(n, b)])))
    hosts = []
    for v in (Rational(2**127 - 1, 3), Rational(-(2**64) - 1, 2), WideRational(2**200 + 1, 2)):
        hosts.append((math.floor(v), math.ceil(v), math.trunc(v), int(v), str(round(v)), str(refused(lambda: round(v, 2)))))
    refusals = [refused(lambda: WideInteger(7).div_rem_rounded(WideInteger(0), "floor")),
                refused(lambda: WideRational(1, 3, 2).round_to(39)),
                refused(lambda: WideRational(1, 3).whole("nearest")),
                refused(lambda: round_of(Rational(2**127 - 1), 1)),
                refused(lambda: round_of(Rational(1, 3), 39)),
                refused(lambda: check_rounded(WideRational(1, 2), 81920, WideRational(1, 2))),
                refused(lambda: check_division_rounded(WideInteger(7), WideInteger(0), Division(WideInteger(0),
                                                                                                  WideInteger(7)),
                                                       "floor")),
                refused(lambda: check_whole(WideRational(1, 2), "0"))]
    return wholes, places, quotients, hosts, refusals


@case("ground.wide.float_steps", "ground.wide.check_float_steps", "ground.wide.float_error",
      "ground.wide.check_float_error",
      needs=("ground.wide.WideRational.to_f64", "ground.wide.WideRational.whole", "ground.wide.WideRational.round_to",
             "ground.wide.WideInteger.div_rem_rounded"))
def wide_ulps():
    import math
    import struct
    from fastwsp.ground.wide import (WideInteger, WideRational, check_float_error, check_float_steps, float_error,
                                     float_steps)

    def refused(call):
        try:
            return call()
        except fastwsp.Refused as e:
            return f"!{type(e).__name__}: {e}"

    def double(b):
        return struct.unpack("<d", struct.pack("<Q", b))[0]

    ends = (0.0, -0.0, 5e-324, -5e-324, 1.0, 1.0000000000000002, 0.1, 0.2, -1.0, 1.7976931348623157e308, math.inf,
            -math.inf, double(0x0010000000000000), double(0x000fffffffffffff))
    steps = []
    for a, b in zip(ends, ends[1:] + ends[:1]):
        for zeros in ("same", "apart"):
            s = float_steps(a, b, zeros)
            steps.append((s, check_float_steps(a, b, s, zeros), check_float_steps(a, b, s + 1, zeros)))
    errors = []
    for v, c in ((WideRational(1252281126245216946637, 9938239455012149), double(0x40fec3655a9483fd)),
                 (WideRational(1, 10), 0.1), (WideRational(2**53 - 1, 2**53), 1.0),
                 (WideRational(3 * 2**54 - 1, 3 * 2**54), 1.0), (WideRational(1, 2**1075, 64), 0.0),
                 (WideRational(-1, 3), -0.3333333333333333)):
        for unit in ("exact", "claim_ulp", "value_ulp"):
            e = float_error(v, c, unit)
            errors.append((str(e), e.budget, check_float_error(v, c, e, unit), check_float_error(v, c, -e, unit)))
    directions = ("away_from_zero", "nearest_away")
    rounded = []
    for n, d in ((5, 2), (-5, 2), (1, 3), (-7, 4), (2**53 + 1, 1), (1, 2**1075), (2**1024 - 2**970, 1)):
        x = WideRational(n, d, 64)
        rounded.append(([str(refused(lambda: x.to_f64(r, "extended"))) for r in directions],
                        [str(x.whole(r)) for r in directions], [str(x.round_to(1, r)) for r in directions],
                        [str(WideInteger(n).div_rem_rounded(WideInteger(3), r).quotient) for r in directions]))
    refusals = [refused(lambda: float_steps(math.nan, 1.0)), refused(lambda: check_float_steps(1.0, math.nan, 0)),
                refused(lambda: float_steps(1.0, 2.0, "both")), refused(lambda: float_error(1, math.inf)),
                refused(lambda: float_error(WideRational(1, 3, 16), 5e-324, "claim_ulp")),
                refused(lambda: check_float_error(1, 1.0, 0, "ulp")), refused(lambda: float_steps(1, 2.0))]
    return steps, errors, rounded, refusals


@case("ground.wide.Elimination", "ground.wide.Matrix", "ground.wide.Solution", "ground.wide.eliminate",
      "ground.wide.solve", "ground.wide.verify_elimination", "ground.wide.verify_solution")
def wide_matrix():
    from fastwsp.ground.wide import Elimination, Matrix, Solution, eliminate, solve, verify_elimination, verify_solution

    def refused(call):
        try:
            return call()
        except fastwsp.Refused as e:
            return f"!{type(e).__name__}: {e}"

    def texts(values):
        return [str(x) for x in values]

    matrices = [(3, 3, [2, 1, 1, 1, 3, 2, 1, 0, 0], [4, 6, 1]), (3, 3, list(range(1, 10)), [1, 1, 2]),
                (3, 3, [0, 1, 2, 0, 3, 4, 5, 6, 7], [1, 2, 3]), (2, 4, [1, 2, 0, 3, 2, 4, 1, 7], [1, 2]),
                (2, 2, [F(1, 2), F(1, 3), F(1, 4), F(1, 5)], [1, 1]), (4, 1, [2, -2, 0, 1], [1, -3, -2, 3]),
                (3, 2, [1443914797, 5597297493, -8246471015, -905785474, 5, 5], [1, 0, 0]),
                (2, 2, [2**127 - 1, -2**127, -2**127, 2**127 - 1], [0, 1]), (0, 0, [], []), (3, 0, [], [0, 5, 0])]
    out = []
    for m, n, entries, b in matrices:
        a = Matrix(m, n, entries, 4)
        row = [a.digest()]
        for rule in ("first", "fewest_bits"):
            e, x = eliminate(a, rule), solve(a, b, rule)
            row.append((e.rank, e.pivot_rows, e.pivot_columns, texts(e.lower), texts(e.upper), texts(e.reduced),
                        str(e.determinant), [texts(v) for v in e.null_space()], e.digest(), verify_elimination(a, e),
                        x.is_solved, texts(x.point or x.combination or ()), x.digest(), verify_solution(a, b, x)))
        out.append(row)
    a = Matrix(3, 3, [0, 1, 2, 0, 3, 4, 5, 6, 7])
    e = eliminate(a)
    forged = [verify_elimination(a, Elimination(3, 3, e.pivot_rows, e.pivot_columns, e.lower, e.upper, e.reduced,
                                                e.determinant + 1)),
              verify_elimination(Matrix(3, 3, list(range(1, 10))), e),
              verify_solution(a, [1, 1, 1], Solution.solved([0, 0, 0])),
              verify_solution(Matrix(2, 2, [1, 2, 2, 4]), [1, 3], Solution.refuted([1, 0]))]
    refusals = [refused(lambda: Matrix(1, 1, [1], 0)), refused(lambda: Matrix(65, 0, [])),
                refused(lambda: Matrix(2, 2, [1, 2, 3])), refused(lambda: Matrix(23, 23, [0] * 529, 1024)),
                refused(lambda: Matrix(1, 1, [2**64], 1)),
                refused(lambda: eliminate(Matrix(3, 2, matrices[6][2], 1), "first")),
                refused(lambda: eliminate(Matrix(1, 1, [1]), "last")), refused(lambda: solve(Matrix(2, 1, [1, 1]), [1])),
                refused(lambda: Elimination(2, 3, [], [], [], [], [], 1))]
    return out, forged, refusals


@case("ground.token.Tokens", "ground.token.words", "ground.token.sentences", "ground.token.check_words",
      "ground.token.check_sentences")
def token_spans():
    from fastwsp.ground.lex import Splitter
    from fastwsp.ground.span import Span, UnitIndex
    from fastwsp.ground.token import Tokens, check_sentences, check_words, sentences, words
    s = Splitter.read(SPLITTER)
    text = "Dr. Lee's 2.5 cafés came. It rained!\nDid it?\n\n- one item. Two 😀.\n"
    index = UnitIndex(text, 8)
    w, t = words(s, text), sentences(s, text)
    shown = [[(p.start, p.end, p.label) for p in v.pieces()] for v in (w, t)]
    there = [[(u, [(p.start, p.end) for p in v.convert(text, index, u).tokens()]) for u in ("scalar", "utf16", "byte")]
             for v in (w, t)]
    made = Tokens("scalar", 5, [Span(0, 2, 2), Span(2, 3, 1), Span(3, 4, 0), Span(4, 5, 7)])
    return (shown, there, [(v.unit, v.length, v.count, v.bytes().hex(), v.digest(), repr(v)) for v in (w, t, made)],
            [(w.at(o), t.at(o)) for o in range(0, w.length + 2, 5)], [w.piece(i) == w.pieces()[i] for i in range(3)],
            w.piece(w.count), Tokens.read(w.bytes()) == w, Tokens.read(made.bytes()) == made,
            check_words(s, text, w), check_sentences(s, text, t), check_words(s, text, t), check_sentences(s, text, w),
            check_words(s, text + " ", w), words(s, "").digest(), sentences(s, " \n ").digest(),
            run(lambda: Tokens("byte", 5, [Span(0, 2, 1), Span(3, 5, 1)])),
            run(lambda: Tokens("byte", 5, [Span(0, 2, 0), Span(2, 5, 0)])), run(lambda: Tokens("chars", 0, [])),
            run(lambda: Tokens.read(w.bytes()[:-1])), run(lambda: w.convert(text + "!", index, "scalar")),
            run(lambda: Tokens("byte", 4, [Span(0, 2, 1), Span(2, 4, 0)]).convert("a😀", UnitIndex("a😀", 1), "utf16")),
            run(lambda: w.at(-1)), run(lambda: w.piece(2 ** 64)))


@case("ground.token.NameRules", "ground.token.name", "ground.token.name_words", "ground.token.check_name")
def token_names():
    from fastwsp.ground.span import Span, UnitIndex
    from fastwsp.ground.token import NameRules, Tokens, check_name, name, name_words
    rules = NameRules.read("names\nseparators _ - .\ncuts l|U U|Ul a|9 9|a")
    names = ["fooBar", "HTTPServer2Go", "foo_bar", "FOO__BAR", "_", "x86_64", "report.final.PDF", "étéChaud", "",
             "parseHTTPHeader_v2", "İx"]
    cut = [name(rules, n) for n in names]
    bare = NameRules.read(" names\nseparators\ncuts \n")
    scalars = cut[7].convert(names[7], UnitIndex(names[7], 4), "scalar")
    return ([[(p.start, p.end, p.label) for p in c.pieces()] for c in cut], [c.digest() for c in cut],
            [name_words(n, c) for n, c in zip(names, cut)], [check_name(rules, n, c) for n, c in zip(names, cut)],
            check_name(rules, "fooBar", Tokens("byte", 6, [Span(0, 6, 1)])), check_name(bare, "fooBar", cut[0]),
            [(p.start, p.end, p.label) for p in name(bare, "foo_Bar").pieces()],
            rules.text(), rules.bytes(), rules.digest(), rules.separators(), rules.cuts, [rules.cut(k) for k in range(5)],
            repr(rules), NameRules.read(rules.text()) == rules, hash(NameRules.read(rules.text())) == hash(rules),
            bare.text(), bare.digest(), bare.cuts, run(lambda: NameRules.read("names\nseparators _ _\ncuts q|U")),
            run(lambda: NameRules.read("names\nseparators _")), run(lambda: NameRules.read("")),
            run(lambda: name_words("fooBa", cut[0])), run(lambda: name_words(names[7], scalars)),
            run(lambda: name_words("étéChaud", Tokens("byte", 10, [Span(0, 1, 1), Span(1, 10, 1)]))),
            run(lambda: rules.cut(-1)))


@case("ground.fact.Store", "ground.fact.findings_bytes", "ground.fact.findings_digest", "ground.fact.merge",
      "ground.fact.verify", "ground.fact.verify_merge")
def fact_store_and_merge():
    from fractions import Fraction

    from fastwsp.ground.fact import Store, findings_bytes, findings_digest, merge, verify, verify_merge
    from fastwsp.ground.scan import Names
    table, least, most = Names([b"he", b"she", b"his", b"hers"], 64), -(1 << 127), (1 << 127) - 1
    a, b = Store(table, [1], 10), Store(table, [], 10)
    for s, f in ((a, (0, 1, "name", 2, False, 3, Fraction(1))), (a, (0, 1, "name", 3, False, 3, Fraction(1, 2))),
                 (b, (0, 1, "name", 2, True, 2, Fraction(3, 4))), (b, (0, 1, "name", 2, False, 2, Fraction(1))),
                 (b, (3, 3, "whole", least, False, 0, Fraction(0))), (b, (3, 3, "whole", most, True, 1, Fraction(1)))):
        s.insert(f)
    m = merge(a, b)
    out = [a.digest(), b.digest(), m.digest(), merge(b, a) == m, Store.read(m.bytes(), table, 10) == m, len(m),
           [m.get(i) for i in range(len(m) + 1)], m.contains((0, 1, "name", 2, False, 2, Fraction(1))),
           m.range(0), m.range(0, 1), m.range(3, 3), m.single(), m.names_count(), m.names_digest(), m.limit()]
    for found in ("agrees", "denied", "two_values"):
        page = m.findings(found, 0, 9)
        out.append((m.count(found), page, m.findings(found, 1, 1), findings_bytes(page), findings_digest(page),
                    verify(m, found, page, 64), verify(m, found, page[1:], 64)))
    out.append((verify_merge(a, b, m), verify_merge(a, b, a)))
    return out


@case("ground.pattern.Pattern", "ground.pattern.Automaton", "ground.pattern.simulate", "ground.pattern.check_spans")
def pattern_derivatives():
    from fastwsp.ground.pattern import Automaton, Pattern, check_spans, simulate
    a, b, c = (Pattern.symbols([(s, s)]) for s in (97, 98, 99))
    every = Pattern.nothing().complement()
    p = Pattern.both([Pattern.symbols([(97, 98)]).star(), Pattern.seq([every, b, b, every]).complement()])
    words = Pattern.alt([a, Pattern.seq([a, b]), Pattern.seq([a, b, c])])
    top = Pattern.seq([Pattern.symbols([(2**32 - 1, 2**32 - 1)]), Pattern.symbols([(0, 2**32 - 1)])])
    out = []
    for q in (p, words, top, Pattern.empty(), Pattern.seq([a, b]).star()):
        m = Automaton.compile(q, 64)
        out.append((q.text(), q.digest(), q.kind, q.nodes, q.nullable, q.parts, q.ranges, q.derivative(97).text(),
                    Pattern.read(q.text()) == q, isinstance(m, Automaton), m.text(), m.digest(), m.states, m.cuts,
                    m.pattern == q, [m.letter(s) for s in (0, 97, 98, 99, 2**32 - 1)], m.next(0, 0), m.accepts(0),
                    m.alive(0), m.matches(b"abab"), m.dead_at(b"abba"), m.longest(b"abcab", 0),
                    m.spans(b"xabcabx", 99), simulate(q, b"abab"), check_spans(q, b"xabcabx", m.spans(b"xabcabx", 99)),
                    check_spans(q, b"ab", [(0, 1), (0, 1)]), len(q.bytes()), len(m.bytes())))
    out += [run(lambda: Automaton.compile(Pattern.seq([a, b]).star(), 2)),
            run(lambda: Automaton.compile(Pattern.seq([Pattern.seq([a] * 50).star()] * 2), 4096)),
            run(lambda: Pattern.read("pattern\nclass 5-4\n")), run(lambda: simulate(a, b"a" * 2048)),
            run(lambda: Automaton.compile(a, 3).spans(b"aaaa", 2))]
    return out


# law

@case("ground.lex.punkt_fold_bytes", "ground.lex.punkt_fold_digest", "ground.lex.punkt_fold_read",
      "ground.lex.punkt_context_fold_bytes", "ground.lex.punkt_context_fold_digest",
      "ground.lex.punkt_context_fold_read")
def lex_fold_bytes():
    from fastwsp.ground.lex import (PunktContextFold, PunktFold, Splitter, punkt_context_fold_bytes,
                                    punkt_context_fold_digest, punkt_context_fold_read, punkt_fold_bytes,
                                    punkt_fold_digest, punkt_fold_read)
    s = Splitter.read(SPLITTER)
    texts = ["Dr. Lee met Dr. Kay. It rained.", "We met İ. Kaya on 3. May. Then A. Lee left ...", "No ? Yes it is !"]
    fold, context = PunktFold(s, F(1, 2), F(-7, 3)), PunktContextFold(s, ["dr", "inc"], F(5, 2), 30, False)
    fold.add_counts("x", 0, 0)
    for text in texts[:2]:
        fold.add(text)
        context.add(text)
    carried, carried_context = punkt_fold_read(punkt_fold_bytes(fold)), punkt_context_fold_read(punkt_context_fold_bytes(context))
    for f in (fold, context, carried, carried_context):
        f.add(texts[2])
    top = (1 << 64) - 1
    far = PunktFold(s)
    far.add_counts("a", top, 0)
    head = b"record 10\npunkt-fold\nstop 1\n.\nalternative 6\n99/100\nthreshold 4\n3/10\n"
    tail = b"abbreviations 0\n\ncollocation 6\n197/25\nstarter 2\n30\nordinals 2\nno\ntokens 1\n5\nsure 1\n1\n"
    start = b"record 18\npunkt-context-fold\nstop 1\n.\nterminators 5\n! . ?\n" + tail
    return [punkt_fold_bytes(fold).decode(), punkt_fold_digest(fold), punkt_fold_digest(carried),
            punkt_context_fold_bytes(context).decode(), punkt_context_fold_digest(context),
            punkt_context_fold_digest(carried_context), punkt_fold_bytes(far).decode(),
            punkt_fold_digest(punkt_fold_read(punkt_fold_bytes(far))),
            run(lambda: punkt_fold_read(b"record")), run(lambda: punkt_fold_read(punkt_context_fold_bytes(context))),
            run(lambda: punkt_fold_read(head + b"tokens 1\n1\nperiods 1\n1\ntype 5\n1 1 a\n")),
            run(lambda: punkt_fold_read(head + b"tokens 1\n1\nperiods 1\n0\ntype 5\n1 0 a\n")),
            run(lambda: punkt_fold_read(head + b"tokens 1\n1\nperiods 1\n1\ntype 6\n1 0 Dr\n")),
            punkt_fold_digest(punkt_fold_read(head + b"tokens 1\n1\nperiods 1\n1\ntype 6\n1 0 a.\n")),
            run(lambda: punkt_fold_read(head + b"tokens 2\n00\nperiods 1\n0\n")),
            run(lambda: punkt_fold_read(head + b"periods 1\n0\ntokens 1\n0\n")),
            run(lambda: punkt_fold_read(head.replace(b"stop 1\n.", b"stop 1\na") + b"tokens 1\n0\nperiods 1\n0\n")),
            run(lambda: punkt_context_fold_read(punkt_fold_bytes(fold))),
            run(lambda: punkt_context_fold_read(start + b"number 5\n1 0 0\ntype 7\n1 0 2 a\ntype 9\n2 1 3 the\npair 16\n2 ##number## the\n")),
            run(lambda: punkt_context_fold_read(start + b"number 5\n1 0 0\ntype 8\n1 0 16 a\n")),
            run(lambda: punkt_context_fold_read(start + b"number 5\n1 0 0\ntype 7\n1 0 8 a\n")),
            run(lambda: punkt_context_fold_read(start + b"number 5\n1 0 0\ntype 8\n1 0 2 12\n")),
            run(lambda: punkt_context_fold_read(start.replace(b"! . ?", b". ! ?") + b"number 5\n0 0 0\n")),
            run(lambda: punkt_context_fold_read(start.replace(b"tokens 1\n5", b"tokens 1\n0") + b"number 5\n1 0 0\n"))]


@case("ground.graph.rows_record", "ground.graph.rows_digest", "ground.graph.rows_read")
def graph_rows_record():
    from fastwsp.ground.graph import Rows, rows_digest, rows_read, rows_record
    top = (1 << 64) - 1
    rows = Rows(5, [(0, 1, 3), (0, 2, 1), (1, 0, 1), (1, 3, 2), (2, 2, 1), (2, 4, 5), (3, 1, 7), (0, 1, 2)])
    big = Rows(2, [(0, 0, top), (0, 1, top)])
    halves = Rows.from_weights(2, [(0, 0, F(1, 3)), (0, 1, F(1, 6)), (0, 1, F(1, 6))])
    read = rows_read(rows_record(rows))
    head = b"record 4\nrows\n"
    return [rows_record(rows).decode(), rows_digest(rows), rows_digest(read), read == rows, show(read),
            rows_record(big).decode(), rows_digest(big), rows_record(halves).decode(), rows_digest(halves),
            rows_record(Rows(0, [])).decode(), rows_digest(Rows(0, [])), read.bytes == rows.bytes,
            run(lambda: rows_read(b"record")), run(lambda: rows_read(b"record 10\ncollection\n")),
            run(lambda: rows_read(head + b"nodes 10\n4294967295\n")), run(lambda: rows_read(head + b"nodes 10\n4294967296\n")),
            run(lambda: rows_read(head + b"nodes 1\n2\nrow 0\n\n")), run(lambda: rows_read(head + b"nodes 1\n1\nrow 3\n1 1\n")),
            run(lambda: rows_read(head + b"nodes 1\n1\nrow 3\n0 0\n")),
            run(lambda: rows_read(head + b"nodes 1\n2\nrow 7\n1 1 0 1\nrow 0\n\n")),
            run(lambda: rows_read(head + b"nodes 1\n1\nrow 5\n0 1 1\n")), run(lambda: rows_read(head + b"nodes 2\n01\nrow 0\n\n")),
            run(lambda: rows_read(head + b"nodes 1\n0\nx 1\ny\n"))]



@case("ground.logic.canonical", "ground.logic.digest", "ground.logic.value", "ground.logic.clauses", "ground.logic.rows")
def logic_formula():
    from fastwsp.ground.logic import canonical, clauses, digest, rows, value
    top = (1 << 127) - 1
    worked = "whole n\nreal x\nstatement p\nc1: n <= 25\nc2: n >= 32\nc3: p implies x < 100\nc4: not (2 n - 3 x = 1 or p)\n"
    texts = [worked, "", "whole n\nc1: n <= 25\nc2: n >= 32\n", "real x\nreal y\n\na:  ((1 x+ 2/4 y>=0.50))",
             "real x\nreal y\na: -1/2 x + 1/3 y < 1/4\nb: x + 1 <= x + 2\nc: x = y iff not 2 x != 2 y\n",
             f"real x\na: {top} x <= 0\n", "statement p\nstatement q\nc: (p and q) and not (p or q implies p)\n"]
    ends = f"real x\na: {-top - 1} x <= 0\n"
    return ([canonical(t) for t in texts], [digest(t) for t in texts], [clauses(t) for t in texts],
            value(worked, [True], [30, 50]), value(worked, [False], [2, F(1, 2)]), value(texts[6], [True, False], []),
            rows(texts[2], [1, -2]), rows(worked, [6, -5, 2, -4]), canonical(ends), digest(ends),
            run(lambda: canonical("real x\nc: y <= 1\nreal x\nd: x <\n")), run(lambda: digest(" " * ((1 << 20) + 1))),
            run(lambda: clauses(ends)), run(lambda: value(ends, [], [2])), run(lambda: value(worked, [True], [F(1, 2), 0])),
            run(lambda: value(worked, [], [1, 0])), run(lambda: rows(texts[2], [3])), run(lambda: rows(texts[2], [1 << 40])),
            run(lambda: canonical("statement p\nc: " + "not " * 64 + "p\n")))


@case("ground.graph.components", "ground.graph.Components", "ground.graph.ComponentsFold",
      "ground.graph.components_check")
def graph_components():
    from fastwsp.ground.graph import Components, ComponentsFold, Rows, components, components_check

    def lists(parts):
        return [parts.nodes(), parts.count(), parts.labels(), parts.parents(), parts.depths(), parts.digest(),
                parts.bytes().hex(), repr(parts)]
    rows = Rows(6, [(0, 5, 1), (5, 3, 1), (3, 5, 1), (3, 4, 1), (4, 2, 1), (2, 4, 1), (1, 1, 1)])
    parts = components(rows)
    fold = ComponentsFold(6)
    pushed = [fold.push(u, v) for u, v in [(5, 4), (0, 1), (4, 3), (1, 2), (2, 0), (2, 3)]]
    other, half = ComponentsFold(6), ComponentsFold(6)
    other.push(1, 2)
    half.push(5, 0)
    half.merge(other)
    half.merge(half)
    forged = Components.from_parts([0, 1, 0, 0, 0, 0], [0, 1, 4, 5, 3, 3], [0, 0, 4, 2, 3, 1])
    return [lists(parts), components_check(rows, parts), lists(components(Rows(0, []))), pushed, fold.count(),
            lists(fold.finish()), half.count(), lists(half.finish()), repr(fold),
            Components.from_parts(parts.labels(), parts.parents(), parts.depths()) == parts,
            run(lambda: components_check(rows, forged)), run(lambda: components_check(Rows(5, []), parts)),
            run(lambda: ComponentsFold((1 << 24) + 1)), run(lambda: fold.push(0, 6)),
            run(lambda: fold.merge(ComponentsFold(5))), run(lambda: Components.from_parts([0], [], [0]))]


@case("ground.graph.strong_components", "ground.graph.StrongComponents", "ground.graph.strong_check")
def graph_strong():
    """Strong parts of the graph of Tarjan's Fig. 3 and of a few small ones, their witnesses forged, and the refusals."""
    from fastwsp.ground.graph import Rows, StrongComponents, strong_check, strong_components

    def lists(parts):
        return [parts.nodes(), parts.count(), parts.part(), parts.out_parent(), parts.out_depth(), parts.in_parent(),
                parts.in_depth(), parts.cycle(), parts.order(), parts.digest(), parts.bytes().hex(), repr(parts)]
    figure = Rows(8, [(u, v, 1) for u, v in [(0, 1), (1, 2), (1, 7), (2, 3), (2, 6), (3, 4), (4, 2), (4, 5), (6, 3),
                                              (6, 5), (7, 0), (7, 6)]])
    loops = Rows(6, [(0, 5, 1), (5, 3, 1), (3, 5, 1), (3, 4, 1), (4, 2, 1), (2, 4, 1), (1, 1, 1)])
    parts = strong_components(figure)
    forged = StrongComponents.from_parts([0, 0, 1, 1, 1, 2, 1, 0], parts.out_parent(), parts.out_depth(),
                                         parts.in_parent(), parts.in_depth(), [])
    return [lists(parts), strong_check(figure, parts), lists(strong_components(loops)),
            lists(strong_components(Rows(0, []))), lists(strong_components(Rows(1, [(0, 0, 1)]))),
            StrongComponents.from_parts(*[getattr(parts, f)() for f in ("part", "out_parent", "out_depth", "in_parent",
                                                                       "in_depth", "cycle")]) == parts,
            run(lambda: strong_check(figure, forged)), run(lambda: strong_check(loops, parts)),
            run(lambda: StrongComponents.from_parts([0], [], [0], [0], [0], [])),
            run(lambda: StrongComponents.from_parts([1], [0], [0], [0], [0], [])),
            run(lambda: StrongComponents.from_parts([1 << 32], [0], [0], [0], [0], []))]


@case("ground.num.Shown", "ground.num.verify_reading")
def num_shown():
    """Decimals as shown, at the widest and one past it, each against fractions either side, and their certificates."""
    from fastwsp.ground.num import Shown, verify_reading
    most = 2**127 - 1
    texts = ["0.50", "0.5", "-0.0", "7", "-1.25", "007.10", "9" * 36, "-" + "9" * 36, "0." + "0" * 34 + "1"]
    out = []
    for t in texts:
        s = Shown.read(t)
        out.append((s.value, s.digits, s.lo, s.hi, s.decimal(), s.text(), s.bytes(), s.digest(), repr(s),
                    [s.against(q) for q in (s.lo, s.value, s.hi, most, -most - 1)],
                    verify_reading(t, s.value, s.lo, s.hi, s.against(s.value)),
                    len(verify_reading(t, s.value, s.hi, s.lo, "below")), Shown(s.value, s.digits) == s))
    out += [run(lambda t=t: Shown.read(t)) for t in ("", "1e3", ".5", "9" * 37, str(most))]
    out += [run(lambda v=v, d=d: Shown(v, d)) for v, d in ((F(1, 3), 2), (10**36, 0), (0, 36), (1, -1))]
    out.append(run(lambda: verify_reading("1", 0, 0, 0, "above")))
    return out


@case("ground.num.ExpFixed", "ground.num.exp_fixed", "ground.num.verify_exp_fixed", "ground.num.ExpBelow",
      "ground.num.exp_below", "ground.num.verify_exp_below")
def num_exp():
    """exp of fractions between two bounds, at both ends of the argument and of the places, decisions against
    fractions either side and at the budget's end under both choices, and their checks."""
    from fastwsp.ground.num import ExpBelow, ExpFixed, exp_below, exp_fixed, verify_exp_below, verify_exp_fixed
    most = 2**127 - 1
    out = []
    for x, p in ((0, 8), (1, 0), (1, 64), (-1, 64), (F(1, 3), 32), (F(-7, 3), 32), (-10, 64), (100, 8), (F(1, most), 64),
                 (F(1, 2**40 + 1), 40), (4096, 64), (-4096, 64), (F(most, 2**115), 64), (1, 65536)):
        e = exp_fixed(x, p)
        out.append((e.x, e.places, e.halvings, e.guard, e.terms, e.digest(), repr(e), verify_exp_fixed(x, e),
                    len(verify_exp_fixed(x, ExpFixed(x, p, e.lo + 1, e.hi, e.halvings, e.guard, e.terms))),
                    ExpFixed(x, p, e.lo, e.hi, e.halvings, e.guard, e.terms) == e))
    hard = F(154019550987823383580677224005633, 154019547927729872281849439453184)
    for x, q, budget, end in ((1, 3, 11, "refuse"), (1, F(679570457, 250000000), 11, "refuse"), (0, 1, 0, "refuse"),
                              (0, F(3, 2), 0, "refuse"), (5, -7, 0, "refuse"), (88, most, 11, "refuse"),
                              (89, most, 11, "refuse"), (-100, F(1, most), 11, "refuse"),
                              (F(1, 3 << 24), hard, 11, "refuse"), (1, 3, 0, "undecided"),
                              (F(1, 3 << 24), hard, 2, "undecided")):
        d = exp_below(x, q, budget, end)
        turned = ExpBelow(x, q, "at_least" if d.verdict == "below" else "below", d.evaluations, d.enclosure)
        out.append((d.verdict, d.evaluations, d.digest(), repr(d), verify_exp_below(x, q, d),
                    len(verify_exp_below(x, q, turned)), ExpBelow(x, q, d.verdict, d.evaluations, d.enclosure) == d))
    out += [run(lambda: exp_fixed(1, 65537)), run(lambda: exp_fixed(4097, 0)), run(lambda: exp_fixed(F(8193, 2), 0)),
            run(lambda: exp_below(1, 3, 0)), run(lambda: exp_below(1, 3, 12)), run(lambda: exp_below(1, 3, 1, "never")),
            run(lambda: ExpFixed(1, 0, 3, 2, 1, 36, 11)), run(lambda: ExpFixed(1, 0, 2, 3, 17, 36, 11)),
            run(lambda: ExpBelow(1, 3, "below", 1)), run(lambda: ExpBelow(1, 3, "maybe", 0))]
    return out


@case("ground.seed.round_onto", "ground.seed.verify_rounded", "ground.seed.Rounded", "ground.seed.choose",
      "ground.seed.verify_choice", "ground.seed.Choice")
def seed_draw():
    """Fractions rounded onto grids and weighted draws, on both scales, at the ends of the integers and of a stream's
    positions, with their records, their certificates and their refusals."""
    from fastwsp.ground.seed import Choice, Rounded, choose, round_onto, verify_choice, verify_rounded
    most, last = 2**127 - 1, 2**64 - 1

    def rounded(r):
        return (r.x, r.grid, r.low, r.high, r.chance, r.at, r.used, r.up, r.result, r.text(), r.digest(), repr(r))

    def drawn(c):
        return (c.scale, c.options, c.index, c.at, c.used, c.draws, c.refused, c.text(), c.digest(), repr(c))
    out = []
    for x, grid, seed, at in ((F(7, 3), F(1, 2), 7, 0), (F(-1, 4), 1, 7, last), (5, 1, 0, 0), (-most, 2, last, 3),
                              (F(1, 2**63 + 1), 1, 7, 2), (F(15432, 125), F(1, 100), 20261204, 9)):
        r = round_onto(x, grid, seed, "round", at)
        out.append((rounded(r), verify_rounded(seed, "round", r),
                    len(verify_rounded(seed, "round", Rounded(r.x, r.grid, r.high, r.low, r.chance, r.at, r.used,
                                                              r.up)))))
    for weights, scale, seed, at in (([1, 2, 3], "plain", 7, 0), ([0, -1, F(-1, 2)], "exp", 3, last),
                                     ([0, 0, 4], "plain", 7, 5), ([0, F(-5, 2)], "exp", 7, 0),
                                     ([most, most], "exp", last, 1), ([1, F(1, last)], "plain", 7, 0)):
        c = choose(weights, scale, seed, "choice", at, 64)
        forged = Choice(c.scale, c.options, (c.index + 1) % c.options, c.at, c.used, c.draws, c.refused)
        out.append((drawn(c), verify_choice(weights, seed, "choice", c), len(verify_choice(weights, seed, "choice", forged))))
    out += [run(lambda a=a: round_onto(*a, 7, "round", 0)) for a in ((1, 0), (most, 2), (F(1, 2**64), 1))]
    out += [run(lambda a=a: choose(*a, 7, "choice", 0, 64)) for a in (([], "plain"), ([1, -1], "plain"),
                                                                       ([0, 0], "plain"), ([1, F(1, 2**64)], "plain"),
                                                                       ([-1, -most - 1], "exp"), ([1], "softmax"))]
    out += [run(lambda: choose([1, 2, 3], "plain", 3, "choice", 0, 1)), run(lambda: Rounded(1, 1, 1, 1, 1, 0, 1, False)),
            run(lambda: Choice("plain", 3, 3, 0, 1, 1, 0))]
    return out


@case("law.count.compiled_size", "law.count.edit_share", "law.count.edit_size", "law.count.params")
def count_sizes():
    from fastwsp.law.count import compiled_size, edit_share, edit_size, params
    return (compiled_size(3, 8, 4, 3), edit_share(131_072, 800_000_000), edit_size(hot(), d5().reference),
            params([500, 32, 32, 5]))


@case("law.count.rounding_shift", "law.count.signature")
def count_shift_and_signature():
    from fastwsp.law.count import rounding_shift, signature
    return rounding_shift([F(1), F(-2), F(3)], 2), signature(d5().reference)


@case("law.sym.canonical", "law.sym.flip", "law.sym.permute", "law.sym.rescale", "law.sym.symmetric_copy")
def sym_moves():
    from fastwsp.ground.text import parse
    from fastwsp.law.sym import canonical, flip, permute, rescale, symmetric_copy
    net = n0()
    return (text(canonical(net)), text(flip(parse(TANH), "L1", unit=1)), text(permute(net, "L1", [2, 0, 3, 1])),
            text(rescale(net, "L2", unit=0, c=F(7, 3))), text(symmetric_copy(d5().reference, seed=SEED)))


@case("law.table.agreement", "law.table.majority_floor", "law.table.same_function", "law.table.tabulate")
def table_counts():
    from fastwsp.law.sym import permute
    from fastwsp.law.table import agreement, majority_floor, same_function, tabulate
    from fastwsp.make.build import conj
    t = d5()
    return (agreement(hot(), t.points), agreement(hot(), t.points, mode="float"), majority_floor(t.points),
            same_function(permute(n0(), "L1", [2, 0, 3, 1]), n0(), [range(-2, 3)] * 3),
            tabulate(conj(2), [range(2)] * 2))


@case("law.table.support")
def table_support():
    from fastwsp.law.table import support
    from fastwsp.make.build import compile_truth_table
    net = compile_truth_table([0, 1, 1, 0], 0, 2)
    return support(net, [[0, 1], [0, 1]], [[([0, 0], 0)], [([0, 1], 1)], [([1, 1], 0), ([1, 0], 1)]])


@case("law.table.AgreementFold", "law.table.SupportFold")
def table_folds():
    from fastwsp.law.table import AgreementFold, SupportFold
    t = d5()
    out = []
    for mode, keep in (("exact", "all"), ("float", "only outcome wrong"), ("exact", "only class 1")):
        f = AgreementFold(hot(), mode, keep)
        f.add_all(t.points)
        out.append((f.result(), f.seen, f.kept, f.keep, f.digest()))
    out.append(run(lambda: AgreementFold(hot(), keep="last 3")))
    out.append(run(lambda: AgreementFold(hot()).result()))
    for keep in ("all", "last 7"):
        s = SupportFold(hot(), t.domain, 3, keep)
        for p, part in enumerate((parts().aim, parts().select, parts().report)):
            s.add_all(part, p)
        out.append((show(s.result()), s.seen, s.kept, s.digest(), SupportFold.read(s.bytes()).digest()))
    return out


# make

@case("make.build.Recipe", "make.build.realize")
def build_recipe():
    from fastwsp.make.build import Recipe, realize
    r = Recipe("then( beside(step([1,0],2),step([0,1],2)) ,xor( ))")
    return r.name, r.length, text(realize(r)), text(realize(Recipe("parity(3)")))


@case("make.build.compile_rules")
def build_compile_rules():
    from fastwsp.make.build import compile_rules
    rules = [([([1], ">=", 10)], 1)]
    two = [([([1, 0], "<", 2)], 1), ([([0, 1], ">=", 1), ([1, -1], ">=", 1)], 2), ([([0, 1], ">=", 1)], 1)]
    return (text(compile_rules(rules, 0, 2, [range(16)])),
            text(compile_rules(two, 0, 3, [range(4), range(3)], layout="layered")))


@case("make.build.compile_symmetric", "make.build.compile_truth_table")
def build_compile_tables():
    from fastwsp.make.build import compile_symmetric, compile_truth_table
    return text(compile_symmetric([0, 1, 0, 1])), text(compile_truth_table([0, 1, 1, 0], 0, 2))


@case("make.build.conj", "make.build.disj", "make.build.neg", "make.build.xor", "make.build.parity")
def build_gates():
    from fastwsp.make.build import conj, disj, neg, parity, xor
    return text(conj(3)), text(disj(2)), text(neg()), text(xor()), text(parity(4))


@case("make.build.priority", "make.build.priority_layer", "make.build.step", "make.build.soft_step",
      "make.build.curve")
def build_shapes():
    from fastwsp.make.build import curve, priority, priority_layer, soft_step, step
    return (priority(4), text(priority_layer(3)), text(step([1, -1], 2)), text(soft_step(0, 4)),
            text(curve([(F(0), F(0)), (F(1), F(1)), (F(2), F(4))])))


@case("make.data.Table", "make.data.from_rule")
def data_from_rule():
    from fastwsp.make.data import Table, from_rule
    t = d5()
    d1 = from_rule("D1", 1)
    return (isinstance(t, Table), t.name, t.features, t.classes, t.default, t.domain, show(t.rules), len(t.points),
            show(t.points), text(t.reference), d1.name, show(d1.rules), show(from_rule([([([1], ">=", 2)], 1)], default=0, actions=2,
                                                                                        domain=[range(4)])))


@case("make.data.Draws", "make.data.check_every_draw")
def data_draws():
    from fastwsp.make.data import Draws, check_every_draw
    d = check_every_draw("D1")
    return isinstance(d, Draws), show(d)


@case("make.data.Split", "make.data.split")
def data_split():
    from fastwsp.make.data import Split, split
    s = split(d5(), SEED, 16)
    return isinstance(s, Split), show(s)


@case("make.data.Observed", "make.data.SplitGiven", "make.data.from_points", "make.data.split_given")
def data_observed():
    from fastwsp.make.data import Observed, SplitGiven, from_points, split_given
    points = [([x], x % 2) for x in range(96)] + [([3], 0), ([5], 0), ([5], 1)]
    o = from_points([list(range(96))], ["even", "odd"], points)
    g = split_given(o.table, [([x], x % 2) for x in range(0, 40, 2)] + [([5], 1)], SEED)
    return isinstance(o, Observed), isinstance(g, SplitGiven), o.ceiling, o.conflicts, show(o.table), show(g)


@case("make.data.ObservedFold", "make.data.Lookup")
def data_observed_fold():
    from fastwsp.make.data import Lookup, ObservedFold
    points = [([x], x % 2) for x in range(96)] + [([3], 0), ([5], 0), ([5], 1)] * 4
    out = []
    for keep in ("all", "commonest 4", "last 9", "only role select", "only class 1"):
        f = ObservedFold([list(range(96))], ["even", "odd"], keep)
        f.add_all(points[:50], "aim")
        f.add_all(points[50:], "select")
        r = f.result()
        out.append((isinstance(r, Lookup), show(r), f.seen, f.kept, f.digest(), ObservedFold.read(f.bytes()).digest()))
    out.append(run(lambda: ObservedFold([[0, 1]], ["no", "yes"]).add([0], 1, "report")))
    return out


@case("make.data.ObservedFold")
def data_observed_fold_merge():
    """Two folds that keep the k commonest, merged: Agarwal et al. (2012, section 2, Theorem 1) from 0.8.0, refused before."""
    from fastwsp.make.data import ObservedFold

    def of(points):
        f = ObservedFold([[0, 1, 2]], ["n", "y"], "commonest 2")
        f.add_all(points, "aim")
        return f

    a, b, c = ([0], 0), ([1], 0), ([2], 1)
    left = of([a] * 5 + [b] * 3)
    merged = run(lambda: left.merge(of([a] * 2 + [c] * 4)))
    return merged, left.seen, left.kept, left.digest(), show(left.result())


@case("make.data.NaiveBayesFold")
def data_naive_bayes():
    from fastwsp.ground.net import decide
    from fastwsp.make.data import NaiveBayesFold
    docs = [([0, 1, 1, 2], 0), ([0, 0, 3], 0), ([2, 4, 4], 1), ([4, 5, 5, 2], 1), ([1, 4], 2), ([7, 3, 3], 2), ([], 1)]
    f = NaiveBayesFold(6, 3)
    for d, c in docs:
        f.add(d, c)
    half, rest = NaiveBayesFold(6, 3), NaiveBayesFold(6, 3)
    for d, c in docs[:3]:
        half.add(d, c)
    for d, c in docs[3:]:
        rest.add(d, c)
    rest.merge(half)
    scores = [f.scores(d, frac) for d, _ in docs + [([9, 1, 4], 0)] for frac in (0, 16, 24)]
    net = f.network(16)
    return [repr(f), f.tokens, f.outside, f.distinct, [[f.count(c, t) for t in range(7)] for c in range(3)], rest == f,
            scores, show(net), decide(net, [0, 1, 1, 0, 2, 0]), run(lambda: NaiveBayesFold(0, 2)),
            run(lambda: f.add([0], 3)), run(lambda: f.scores([0], 49)), run(lambda: f.merge(NaiveBayesFold(5, 3))),
            run(lambda: NaiveBayesFold(2, 2).scores([0], 8))]


@case("make.data.BayesPrefix", "make.data.bayes_prefix", "make.data.verify_bayes_prefix")
def data_bayes_prefix():
    from fastwsp.make.data import BayesPrefix, NaiveBayesFold, bayes_prefix, verify_bayes_prefix
    e = NaiveBayesFold(4, 2)
    e.add([0, 0, 0, 1], 0)
    e.add([2, 2, 2, 3], 1)
    f = NaiveBayesFold(6, 3)
    for d, c in [([0, 1, 1, 2], 0), ([0, 0, 3], 0), ([2, 4, 4], 1), ([4, 5, 5, 2], 1), ([1, 4], 2), ([7, 3, 3], 2)]:
        f.add(d, c)
    found = [bayes_prefix(fold, d, odds, frac) for fold, d in ((e, [0, 0, 0, 0]), (e, [2, 9, 3, 0]), (f, [4, 4, 5, 1]),
                                                                (f, [0, 0, 9, 1, 3]), (f, []))
             for odds in (1, 3, 8, F(3, 2)) for frac in (0, 16, 48)]
    one = found[7]
    return ([p.text() for p in found], [p.digest() for p in found], [(p.at, p.width, p.proved_lead) for p in found],
            [verify_bayes_prefix(e, [0, 0, 0, 0], p) for p in found[:12]],
            BayesPrefix(one.odds, one.frac_bits, one.bar, one.total, one.words, one.known, one.leader, one.runner_up,
                        one.leader_score, one.runner_up_score) == one,
            run(lambda: bayes_prefix(e, [0], 1, 49)), run(lambda: bayes_prefix(e, [0], F(1, 2), 16)),
            run(lambda: bayes_prefix(NaiveBayesFold(4, 1), [0], 1, 16)),
            run(lambda: bayes_prefix(NaiveBayesFold(4, 2), [0], 1, 16)),
            run(lambda: BayesPrefix(1, 16, -1, 0, None, 0, 0, 1, 0, 0)))


@case("make.data.feature_twin", "make.data.relabel_twin")
def data_twins():
    from fastwsp.make.data import feature_twin, relabel_twin
    return show(feature_twin(d5(), 0, 2)), show(relabel_twin(d5())), show(relabel_twin(d5(), [2, 0, 1]))


@case("make.fault.plant", "make.fault.is_invisible")
def fault_plant():
    from fastwsp.make.data import relabel_twin
    from fastwsp.make.fault import is_invisible, plant
    ref = d5().reference
    swapped = plant(ref, "swapped_outputs", rows=(0, 1))
    return (text(hot()), text(plant(ref, "output_bias", row=0)), text(swapped),
            text(plant(ref, "mirrored_inputs", columns=(0, 2))), is_invisible(swapped, ref),
            is_invisible(hot(), ref), is_invisible(relabel_twin(d5()).reference, ref))


@case("make.grow.add_identity_layer", "make.grow.add_near_identity_layer", "make.grow.add_silent_input",
      "make.grow.add_silent_unit", "make.grow.split_unit")
def grow_moves():
    from fastwsp.make.grow import (add_identity_layer, add_near_identity_layer, add_silent_input, add_silent_unit,
                                   split_unit)
    net = n0()
    return (text(add_identity_layer(net, "L1")), text(add_identity_layer(net, "L2", paired=True)),
            text(add_near_identity_layer(net, after="L1", eps=F(1, 100))), text(add_silent_input(net)),
            text(add_silent_unit(d5().reference, "L1", [1, -2, 3], -3)), text(split_unit(net, "L2", 2)))


# measure

@case("measure.ledger.Ledger", "measure.ledger.first_break", "measure.ledger.replay", "measure.ledger.sha256")
def ledger_chain():
    from fastwsp.measure.ledger import Ledger, first_break, replay, sha256
    ledger = Ledger()
    ledger.append("evaluate", [("in.candidate", "x"), ("out.score", "5/8")], streams="oracle.batch@0..8")
    ledger.append("report", [("out.score", "1")])
    records = list(ledger.records)
    broken = records[:1] + [records[1].replace(b"1", b"2")]
    return (ledger.head, ledger.bytes(), records, first_break(records), first_break(broken), replay(records),
            sha256(b"fastwsp"))


@case("measure.ledger.Session", "measure.oracle.Budget", "measure.oracle.Batch")
def ledger_session():
    from fastwsp.measure.ledger import Session
    from fastwsp.measure.oracle import Batch, Budget
    s = Session("D5", SEED, Budget(2), batch=Batch(8))
    got = [s.evaluate(text(d5().reference)), s.evaluate("not a network"), s.report(text(d5().reference))]
    done = s.finish()
    return got, Budget(2).calls, Batch(8).size, show(done)


@case("measure.ledger.Session", "measure.oracle.Ticket")
def ledger_offers():
    from fastwsp.measure.ledger import Session
    from fastwsp.measure.oracle import Batch, Budget, Ticket
    s = Session("D5", SEED, Budget(2), batch=Batch(8))
    tickets = [s.offer(a) for a in (text(hot()), text(d5().reference), "not a network", text(hot()))]

    def scored(ticket):
        try:
            return s.score(ticket)
        except fastwsp.Refused as e:
            return f"!{type(e).__name__}"

    got = [(isinstance(t, Ticket), t.offer, t.call) for t in tickets]
    got.append([scored(t) for t in reversed(tickets)])
    got.append([s.commit(t) for t in (tickets[2], tickets[0], tickets[3], tickets[1])])
    return got, show(s.finish())


@case("measure.ledger.Chain")
def ledger_chain_passing():
    from fastwsp.measure.ledger import Chain
    c = Chain()
    out = [c.append("evaluate", [("in.candidate", "x"), ("out.score", "5/8")], "oracle.batch@0..8")]
    resumed = Chain.resume(c.head, c.count)
    out += [resumed.append("report", [("out.score", "1")]), resumed.end()]
    return out, resumed.head, resumed.count, resumed.ended


@case("measure.ledger.Claim", "measure.ledger.verify_claim")
def ledger_claim():
    from fastwsp.measure.ledger import Claim, verify_claim
    made = [Claim(b"2 + 2 = 4", b"", "sum", "holds"), Claim(b"every row is met", b"x 1/2\n", "lp", "refused", ["a", "b\nc"]),
            Claim(b"", b"", "c", "unevaluated", ["Overflow"]), Claim(b"a shape", b"no node", "shape", "nothing")]
    record = made[1].bytes()
    return ([(c.claim, c.claim_bytes, c.certificate, c.verdict, c.reasons, c.kind, c.fields(), c.bytes(), c.digest())
             for c in made],
            verify_claim(record, b"every row is met", b"x 1/2\n", "lp", "refused", ["a", "b\nc"]),
            verify_claim(record, b"every row is met", b"x 1/2\n", "lp", "holds", ["a"]),
            verify_claim(record[:-1], b"", b"", "lp", "holds", []),
            run(lambda: Claim(b"", b"", "", "holds")), run(lambda: Claim(b"", b"", "c", "holds", ["x"])),
            run(lambda: Claim(b"", b"", "c", "true")))


@case("measure.ledger.Ruling", "measure.ledger.Succession", "measure.ledger.in_force", "measure.ledger.verify_in_force")
def ledger_supersede():
    from fastwsp.measure.ledger import Ruling, Succession, in_force, verify_in_force
    zero = "0" * 64
    r1 = Ruling("rate", zero, "1/4")
    r2, r3 = Ruling("rate", r1.id, "1/5"), Ruling("rate", r1.id, "1/6")
    r4, r5 = Ruling("rate", r2.id, "1/8"), Ruling("other", zero, "x")
    r6, r7 = Ruling("rate", r5.id, "1/7"), Ruling("rate", zero, "1/3")
    lists = [[], [r1], [r2, r1], [r4, r1, r2], [r1, r2, r3], [r2], [r1, r7], [r1, r6, r5]]
    found = [in_force(lst, key) for lst in lists for key in ("rate", "other")]
    return ([r.id for r in (r1, r2, r3, r4, r5, r6, r7)], Ruling.read(r2.bytes()) == r2,
            [(s.standing, s.replaces, s.ids, s.in_force, s.fields(), s.digest()) for s in found],
            verify_in_force([r1, r2, r4], "rate", Succession("rate", "chain", None, [r1.id, r2.id])),
            run(lambda: Ruling.read(r1.bytes()[:-1])), run(lambda: Ruling("", zero, "x")),
            run(lambda: in_force([r1], "")), run(lambda: Succession("k", "fork", r1.id, [r2.id])))


@case("measure.ledger.Exposure", "measure.ledger.exposure", "measure.ledger.verify_exposure")
def ledger_exposure():
    from fastwsp.measure.ledger import Exposure, exposure, verify_exposure
    pairs = [([b"a", b"b", b"a", b"c"], [b"a", b"z"]), ([b"b", b"c"], [b"a"]), ([], [b"a"]), ([b"a"], []), ([], []),
             ([b""], [b""]), ([b"a", b"b", b"c", b"a", b"b", b"a"], [b"c", b"a", b"b"]),
             ([b"\xff\x00", b"a\n"], [b"a\n", b"\xff\x00", b"a"])]
    found = [exposure(c, d) for c, d in pairs]
    e = found[0]
    top = 2**64 - 1
    return ([(x.calls, x.counts, x.exposed, x.met, x.sight, x.share, x.fields(), x.digest()) for x in found],
            verify_exposure(*pairs[0], Exposure(4, e.calls_digest, e.differ_digest, [1, 0])),
            Exposure(top, e.calls_digest, e.differ_digest, [top - 1]).share,
            run(lambda: exposure([b"a"], [b"a", b"a"])), run(lambda: Exposure(0, "", "", [])),
            run(lambda: Exposure(top, e.calls_digest, e.calls_digest, [top, 1])),
            run(lambda: Exposure(1, e.calls_digest, e.calls_digest, [2])))


@case("make.data.Table", "make.data.Split", "make.data.SplitGiven", "make.data.Observed",
      needs=("make.data.Table.bytes", "make.data.Split.bytes", "make.data.SplitGiven.bytes", "make.data.Observed.bytes"))
def table_bytes():
    from fastwsp.make.data import Observed, Split, SplitGiven, Table, from_points, split_given
    given = split_given(d5(), d5().points[:20], SEED, 16)
    seen = from_points([[0, 1, 2], [0, 1]], ["no", "yes"], [([0, 1], 1), ([0, 1], 0), ([2, 0], 1)])
    named = seen.bytes(features=["fuel", "load"])
    return ([v.digest() for v in (d5(), parts(), given, seen)], sha(named),
            [Table.read(d5().bytes()).digest(), Split.read(parts().bytes()).digest(),
             SplitGiven.read(given.bytes()).digest(), Observed.read(named).table.features])



@case("make.concept.Context", "make.concept.Listing", "make.concept.next_intent", "make.concept.concepts",
      "make.concept.verify_listing")
def concept_closure():
    from fastwsp.make.concept import Context, Listing, concepts, next_intent, verify_listing
    tables = [(4, [[0, 1], [0, 2], [1, 2, 3], [0, 1, 2]]), (5, [[0, 1, 4], [0, 2], [1, 2, 3], [0, 1, 2, 4], [3]]),
              (3, []), (0, [[], []]), (1, [[0]]), (1, [[]]), (130, [[0, 64, 129], [64, 65, 129]])]
    out = []
    for m, rows in tables:
        c = Context(m, rows)
        whole = concepts(c, None, 1 << 16)
        part = concepts(c, whole.intents[0], 2)
        out.append((c.text(), c.digest(), c.bytes(), c.objects, c.attributes, c.row(0), c.closure([]), c.extent([]),
                    c.intent([]), whole.text(), whole.digest(), whole.bytes(), whole.intents, len(whole), whole.ended,
                    whole.whole, whole.after, whole.last, part.digest(), part.after, next_intent(c, None),
                    next_intent(c, whole.intents[-1]), verify_listing(c, whole), verify_listing(c, part)))
    forged = Listing(5, None, [[], [2]])
    return out, forged.digest(), verify_listing(Context(*tables[1]), forged)


@case("make.concept.Basis", "make.concept.implications", "make.concept.verify_basis")
def concept_implications():
    from fastwsp.make.concept import Basis, Context, concepts, implications, verify_basis
    tables = [(4, [[0, 1], [0, 2], [1, 2, 3], [0, 1, 2]]), (5, [[0, 1, 4], [0, 2], [1, 2, 3], [0, 1, 2, 4], [3]]),
              (3, [[0], [1], [2]]), (3, []), (0, []), (2, [[]]), (130, [[0, 64, 129], [64, 65, 129]]),
              (5, [[0, 1], [1, 2, 3], [3, 4], [2], [0, 2], [0, 1, 2, 3, 4]])]
    out = []
    for m, rows in tables:
        c = Context(m, rows)
        base = implications(c, 2**32 - 1)
        whole = concepts(c, None, 1 << 16)
        out.append((base.text(), base.digest(), base.bytes(), base.rules, len(base), base.attributes,
                    base.closure([]), verify_basis(c, whole, base)))
    forged = Basis(5, [((4,), (0, 1))])
    c = Context(*tables[1])
    return out, forged.digest(), verify_basis(c, concepts(c, None, 100), forged)

@case("measure.oracle.Run", "measure.stat.Reply", "measure.oracle.Host",
      needs=("measure.oracle.Run.bytes", "measure.stat.Reply.bytes", "measure.oracle.Host.max_params"))
def run_bytes():
    from fastwsp.measure.oracle import Run
    from fastwsp.measure.stat import Reply
    from fastwsp.search.arm import no_edit
    run = no_edit(host(2), hot())
    replies = [Reply("answer", 2), Reply("ask", 1, tie=True), Reply("ask"), Reply("nothing")]
    data = b"".join(r.bytes() for r in replies)
    return (run.digest(), Run.read(run.bytes()).digest(), data, Reply.read_all(data) == replies,
            host().max_params, host(max_params=12).max_params)


@case("measure.oracle.Host", "measure.oracle.Aim", "measure.oracle.rescore_exact")
def oracle_host():
    from fastwsp.measure.oracle import Aim, rescore_exact
    h = host(2, seed=SEED)
    aim = h.aim
    got = [isinstance(aim, Aim), aim.evaluate(text(hot())), aim.evaluate(text(d5().reference)), aim.calls,
           aim.remaining, h.calls, h.remaining]
    got.append(h.report(d5().reference))
    return got, rescore_exact(hot(), d5().points)


@case("measure.oracle.Run", "search.arm.no_edit", "search.arm.majority", "measure.stat.Gains", "measure.stat.gains")
def arm_floors():
    from fastwsp.measure.oracle import Run
    from fastwsp.measure.stat import Gains, gains
    from fastwsp.search.arm import majority, no_edit
    a, b = no_edit(host(), hot()), majority(host(), hot())
    return isinstance(a, Run), show(a), show(b), isinstance(gains(a), Gains), show(gains(a))


@case("measure.rank.Collection")
def rank_bm25():
    from fastwsp.measure.rank import Collection
    docs = [[0, 1, 2, 0], [1, 3, 4], [0, 4, 4, 4, 2], [5], [1, 2, 3, 6, 6], [], [6, 0, 0, 0, 1]]
    c = Collection()
    for d in docs:
        c.add(d)
    half = Collection()
    for d in docs[3:]:
        half.add(d)
    rest = Collection()
    for d in docs[:3]:
        rest.add(d)
    half.merge(rest)
    scores = [[c.bm25(q, d, k1, b, f) for d in docs]
              for q, k1, b, f in [([0, 4, 6], F(6, 5), F(3, 4), 16), ([1, 1, 2, 7], 2, F(1, 2), 24), ([5, 6], 0, 1, 8),
                                  ([0], F(3, 2), 0, 0)]]
    return [repr(c), [c.containing(t) for t in range(9)], half == c, scores, run(lambda: Collection().bm25([0], [0], 1, 0, 16)),
            run(lambda: c.bm25([0], [0], -1, 0, 16)), run(lambda: c.bm25([0], [0], 1, 2, 16)),
            run(lambda: c.bm25([0], [0], 1, 0, 49))]


@case("measure.rank.Collection", needs=("measure.rank.Collection.rank",))
def rank_bm25_rank():
    from fastwsp.measure.rank import Collection
    docs = [[0, 1, 2, 0], [1, 3, 4], [0, 4, 4, 4, 2], [5], [1, 2, 3, 6, 6], [], [6, 0, 0, 0, 1]]
    c = Collection()
    for d in docs:
        c.add(d)
    blank = Collection()
    blank.add([])
    ranked = [[c.rank(q, docs, k1, b, f, top) for top in (None, 0, 1, 3, 7, 8)]
              for q, k1, b, f in [([0, 4, 6], F(6, 5), F(3, 4), 16), ([1, 1, 2, 7], 2, F(1, 2), 24), ([5, 6], 0, 1, 8),
                                  ([0], F(3, 2), 0, 0), ([9], 1, 0, 16)]]
    return [ranked, c.rank([0], [], 1, 0, 16), run(lambda: Collection().rank([0], [], 1, 0, 16)),
            run(lambda: c.rank([0], [], -1, 0, 16)), run(lambda: c.rank([0], [], 1, 2, 16)),
            run(lambda: c.rank([0], [], 1, 0, 49)), run(lambda: blank.rank([0], [[1], [0]], 1, F(1, 2), 16, 0))]


@case("measure.rank.pagerank", "measure.rank.PageRank")
def rank_pagerank():
    from fastwsp.ground.graph import Rows
    from fastwsp.measure.rank import pagerank
    twins = Rows(4, [(0, 1, 1), (0, 2, 1), (1, 0, 1), (2, 0, 1), (1, 3, 1), (2, 3, 1), (3, 0, 1)])
    edges = [(0, 1, 3), (0, 2, 1), (1, 0, 1), (1, 3, 2), (2, 2, 1), (2, 4, 5), (3, 1, 7)]
    rows = Rows(5, edges)
    out = [pagerank(g, v, d, k, steps) for g, v, d, k, steps in
           [(twins, [(0, 1)], F(17, 20), 4, 1000), (twins, [(0, 1)], F(17, 20), 1, 1000),
            (twins, [(0, 1)], F(17, 20), 2, 1000), (rows, [(0, 1)], F(1, 2), 5, 1000),
            (rows, [(1, F(1, 3)), (3, F(2, 3))], F(17, 20), 2, 1000), (rows, [(0, 1)], F(17, 20), 5, 0),
            (Rows(3, []), [(1, 1)], F(1, 2), 3, 10)]]
    return ([(p.groups, p.decided, p.radius, p.estimates, p.steps, [p.estimate(v) for v in range(len(p.estimates))])
             for p in out],
            run(lambda: pagerank(rows, [(0, 1)], 0, 1, 10)), run(lambda: pagerank(rows, [(0, 1)], 1, 1, 10)),
            run(lambda: pagerank(rows, [(0, F(1, 2))], F(1, 2), 1, 10)),
            run(lambda: pagerank(rows, [(9, 1)], F(1, 2), 1, 10)))


@case("measure.rank.precision_at_k", "measure.rank.average_precision", "measure.rank.AveragePrecision",
      "measure.rank.cumulated_gain", "measure.rank.discounted_cumulated_gain",
      "measure.rank.normalized_cumulated_gain", "measure.rank.normalized_discounted_cumulated_gain")
def rank_measures():
    from fastwsp.measure.rank import (average_precision, cumulated_gain, discounted_cumulated_gain,
                                      normalized_cumulated_gain, normalized_discounted_cumulated_gain,
                                      precision_at_k)
    g = [3, 2, 3, 0, 0, 1, 2, 2, 3, 0]
    ideal = [1, 2, 3, 0, 1, 2, 3, 1, 2, 3, 1, 0]
    late = [0] * 88
    for r in [11, 13, 17, 19, 23, 25, 29, 31, 37, 41, 43, 47, 49, 53, 59, 61, 64, 67, 71, 73, 79, 81, 83]:
        late[r - 1] = 1
    late.append(1)
    top = 2 ** 64 - 1
    return ([precision_at_k(g, k) for k in (1, 5, 10, 20)],
            [average_precision(x, r) for x, r in [([1, 1, 0, 1, 0, 0, 1], 4), ([1, 1, 0, 1, 0, 0, 1], None),
                                                  ([1, 1, 0, 1, 0, 0, 1], 5), ([0, 0], 3), ([1], top),
                                                  (late, None)]],
            cumulated_gain(g), cumulated_gain([top]),
            [discounted_cumulated_gain(x, b) for x, b in [(g, 2), (g, 3), (g, 10), ([top] * 3, 4), ([0, 0, top], 2)]],
            normalized_cumulated_gain(g, ideal), normalized_discounted_cumulated_gain(g, ideal, 2),
            normalized_cumulated_gain([5], [1]),
            run(lambda: precision_at_k(g, 0)), run(lambda: average_precision([0, 0], None)),
            run(lambda: average_precision([1], 0)), run(lambda: average_precision([1, 1], 1)),
            run(lambda: cumulated_gain([top, 1])), run(lambda: discounted_cumulated_gain(g, 1)),
            run(lambda: normalized_cumulated_gain(g, [0, 0])),
            run(lambda: normalized_discounted_cumulated_gain(g, [], 2)))


@case("measure.stat.se", "measure.stat.se_variance", "measure.stat.se_paired", "measure.stat.se_paired_variance")
def stat_errors():
    from fastwsp.measure.stat import se, se_paired, se_paired_variance, se_variance
    return se(F(3, 4), 128), se_variance(F(3, 4), 128), se_paired(2, 1, 5), se_paired_variance(2, 1, 5)


@case("measure.stat.offer", "measure.stat.width", "measure.stat.depth", "measure.stat.random_pick",
      "measure.stat.random_pick_cases", "measure.stat.above")
def stat_choice():
    from fastwsp.measure.stat import above, depth, offer, random_pick, random_pick_cases, width
    q = F(1, 5)
    return (offer(q, 4), width(q, 4), depth(q, F(1, 2), 4), random_pick(q, 4), random_pick_cases([(1, 4), (2, 4)]),
            above([F(3, 10), F(1, 10)], 2), above([F(3, 10), F(1, 10), F(1, 5)], 1))


@case("measure.stat.selection_gain")
def stat_selection_gain():
    from fastwsp.measure.stat import selection_gain
    return show(selection_gain(4, F(3, 4), 128, trials=50, seed=SEED))


@case("measure.stat.SuccessRule", "measure.stat.Evidence", "measure.stat.judge")
def stat_judge():
    from fastwsp.measure.stat import Evidence, SuccessRule, judge
    rule = SuccessRule("P2", budget=5)
    evidence = Evidence.repair(4, 1, 4, [([1, 1, 1, 1], 5), ([1, 1, 1, 0], 4), ([1, 1, 1, 0], 5)],
                               [([1, 1, 0, 0], 5)] * 3, [[1, 0, 0, 0], [0, 1, 0, 0]])
    return (rule.problem, rule.text, digest_of(rule), show(rule.values), judge(rule, evidence, digest_of(rule)),
            digest_of(SuccessRule("P1", size_limit=57)), show(evidence))


@case("measure.stat.Selective", "measure.stat.selective", "measure.stat.selective_paired")
def stat_selective():
    from fastwsp.measure.stat import Selective, selective, selective_paired
    s = selective([0, 1, None, 2, None], [0, 0, 1, 2, 2])
    return isinstance(s, Selective), show(s), selective_paired([0, None, 2, 1], [0, 1, None, 0], [0, 1, 2, 1])


@case("measure.stat.Reply", "measure.stat.reply", "measure.stat.SelectiveLean", "measure.stat.selective_lean",
      "measure.stat.SelectiveLeanFold", "measure.stat.SelectiveLeanPaired", "measure.stat.selective_lean_paired")
def stat_selective_lean():
    from fastwsp.measure.stat import (Reply, SelectiveLean, SelectiveLeanFold, SelectiveLeanPaired, reply,
                                      selective_lean, selective_lean_paired)
    replies = [Reply("answer", 0), Reply("answer", 1), Reply("ask", 1), Reply("ask", 2, tie=True), Reply("ask"),
               Reply("nothing"), Reply("answer", 2)]
    key = [0, 0, 1, 1, 2, 0, 2]
    fold = SelectiveLeanFold()
    for r, k in zip(replies, key):
        fold.add(r, k)
    s = selective_lean(replies, key)
    p = selective_lean_paired(replies, list(reversed(replies)), key, "right-asked-wrong")
    return ([show(r) for r in replies], [show(reply(d5().reference, x, m)) for x in ([1, 2, 3], [7, 7, 7])
                                         for m in (F(0), F(4))],
            isinstance(s, SelectiveLean), show(s), show(fold.result()), fold.items,
            isinstance(p, SelectiveLeanPaired), show(p),
            show(selective_lean_paired(replies, list(reversed(replies)), key, "right-or-not")))


@case("measure.stat.two_way", "measure.stat.TwoWay", "measure.stat.TwoWayFold", "measure.stat.Permutations",
      "measure.stat.PValue")
def stat_two_way_and_permutations():
    from fastwsp.measure.stat import Permutations, TwoWayFold, two_way
    table = [[3, 1, 4], [1, 5, 9], [2, 6, 5], [F(-7, 2), F(1, 3), 0]]
    fold = TwoWayFold(3)
    for row in reversed(table):
        fold.add_row(row)
    exhaustive, drawn = Permutations([3, 2], 100, 7, "regress"), Permutations([4, 3], 9, 1925, "regress")
    deal = [exhaustive.arrangement(k) for k in range(exhaustive.count)] + [drawn.arrangement(k) for k in range(9)]
    statistic = [sum(i * u for i, u in enumerate(a)) for a in deal]
    return (show(two_way(table)), show(fold.result()), fold.column_sums, fold.rows,
            run(lambda: two_way([[1, 2]])), run(lambda: fold.add_row([1])), show(two_way([[1, 1], [1, 1]])),
            deal, exhaustive.total, drawn.total, exhaustive.exhaustive, drawn.exhaustive,
            show(exhaustive.p_value(sum(i * i for i in range(5)), statistic[:exhaustive.count])),
            show(drawn.p_value(sum(i * i for i in range(7)), statistic[exhaustive.count:])),
            run(lambda: Permutations([], 1, 0, "x")), run(lambda: exhaustive.arrangement(exhaustive.count)),
            run(lambda: drawn.p_value(0, [1])))


@case("measure.stat.inter_coder", "measure.stat.InterCoder", "measure.stat.InterCoderFold")
def stat_inter_coder():
    from fastwsp.measure.stat import InterCoderFold, inter_coder
    first, second = [0, 0, 1, 2, 2, 1, 0, 2, 1, 1], [0, 1, 1, 2, 0, 1, 0, 2, 2, 1]
    fold = InterCoderFold(3)
    for a, b, n in [(0, 0, 46), (1, 0, 6), (1, 1, 32), (1, 2, 6), (2, 2, 10)]:
        fold.add_count(a, b, n)
    big = InterCoderFold(2)
    for a, b, n in [(0, 0, 2 ** 62 - 1), (1, 1, 2 ** 61 + 5), (0, 1, 2 ** 60 + 3), (1, 0, 7)]:
        big.add_count(a, b, n)
    return (show(inter_coder(first, second, 3)), show(fold.result()), fold.first_counts, fold.second_counts,
            show(big.result()), run(lambda: inter_coder([1, 1], [1, 1], 2)), run(lambda: inter_coder([], [], 2)),
            run(lambda: fold.add(3, 0)), run(lambda: InterCoderFold(0)))


@case("measure.stat.segment_probes", "measure.stat.SegmentProbes")
def stat_segment_probes():
    from fastwsp.measure.stat import segment_probes
    return (show(segment_probes(10, [4], [3, 5], 4)), show(segment_probes(10, [4], [], 2)),
            show(segment_probes(23, [1, 2, 11, 14], [1, 3, 8, 10, 13, 15, 17, 20, 21], 10)),
            show(segment_probes(2 ** 60, [10, 2 ** 60 - 2], [], 7)), run(lambda: segment_probes(10, [], [], 0)),
            run(lambda: segment_probes(10, [9], [], 2)), run(lambda: segment_probes(10, [3, 3], [], 2)))


@case("measure.stat.information_gain", "measure.stat.split_gain", "measure.stat.InformationGain",
      "measure.stat.choose", "measure.stat.Choice", "measure.stat.ChoiceFold")
def stat_information_gain():
    from fastwsp.measure.stat import ChoiceFold, choose, information_gain, split_gain
    tables = [[[2, 3], [4, 0], [3, 2]], [[2, 2], [4, 2], [3, 1]], [[3, 4], [6, 1]], [[6, 2], [3, 3]],
              [[2, 4], [1, 2]], [[3, 1], [1, 3]], [[6, 2], [2, 6]], [[7]], [[0, 0], [3, 5]]]
    gains = [information_gain(t) for t in tables]
    splits = [split_gain(c) for c in ([4, 3, 1, 1, 1, 1], [3, 2, 2, 2, 2], [5, 6], [11], [0, 9, 0], [1, 1])]
    every = gains + splits
    top, half = (1 << 64) - 1, 1 << 63
    fold = ChoiceFold()
    for g in every:
        fold.add(g)
    edge = ChoiceFold()
    edge.add(split_gain([top - 1, 1]))
    return ([show(g) for g in every], [[g.order(h) for h in every] for g in every],
            show(choose(gains)), show(choose(splits)), show(choose(every)), show(choose([])),
            show(choose([split_gain([4]), split_gain([0, 9])])), show(fold.choice), fold.seen,
            show(information_gain([[half, 0], [0, half - 1]])), show(split_gain([top - 1, 1])),
            split_gain([(1 << 40) - 1, 1]).order(split_gain([(1 << 40) - 2, 2])),
            run(lambda: split_gain([top - 1, 1]).order(split_gain([top - 2, 2]))),
            run(lambda: edge.add(split_gain([top - 2, 2]))), edge.seen,
            run(lambda: information_gain([])), run(lambda: information_gain([[]])),
            run(lambda: information_gain([[1, 2], [3]])), run(lambda: information_gain([[0, 0], [0, 0]])),
            run(lambda: information_gain([[top, 1]])), run(lambda: split_gain([0, 0])),
            run(lambda: split_gain([top, 1])))


@case("measure.stat.mcnemar", "measure.stat.McNemar")
def stat_mcnemar():
    from fastwsp.measure.stat import mcnemar
    top = (1 << 64) - 1
    pairs = [(1, 7), (7, 1), (6, 16), (0, 0), (3, 3), (63, 64), (0, 126), (1, 127), (64, 64), (400, 600),
             (0, 5000), (1 << 20, (1 << 20) + 1024), (top - 1, 1)]
    return ([show(mcnemar(w, l)) for w, l in pairs],
            run(lambda: mcnemar(top, 1)), run(lambda: mcnemar((1 << 28) + 1, (1 << 28) + 1)),
            run(lambda: mcnemar(-1, 0)))


@case("measure.stat.SelectiveFold", "measure.stat.SelectivePairedFold", "measure.stat.SelectiveLeanFold",
      "measure.stat.Reply", needs=("measure.stat.SelectiveLeanFold.bytes",))
def stat_folds():
    from fastwsp.measure.stat import Reply, SelectiveFold, SelectiveLeanFold, SelectivePairedFold
    a = [0, 1, None, 2, None, 1, 0, None, 2]
    b = [None, 1, 2, 2, 0, None, 0, 1, None]
    key = [0, 0, 1, 2, 2, 1, 0, 1, 2]
    out = []
    for keep in ("all", "only form answer outcome right", "only class 2"):
        s = SelectiveFold(keep)
        s.add_all(a, key)
        p = SelectivePairedFold(keep if keep != "only form answer outcome right" else "all")
        p.add_all(a, b, key)
        out.append((show(s.result()), s.seen, s.kept, s.digest(), p.result(), p.kept, p.digest()))
    replies = [Reply("answer", 0), Reply("ask", 1), Reply("ask", 2, tie=True), Reply("nothing"), Reply("ask")]
    lean = SelectiveLeanFold("only form ask")
    lean.add_all(replies, [0, 1, 1, 2, 0])
    out.append((show(lean.result()), lean.items, lean.seen, lean.kept, lean.keep, lean.digest(),
                SelectiveLeanFold.read(lean.bytes()).digest()))
    out.append(run(lambda: SelectivePairedFold("only form ask")))
    return out


# know

@case("know.bound.interval", "know.bound.linear", "know.bound.unit_status")
def bound_boxes():
    from fastwsp.know.bound import interval, linear, unit_status
    return interval(n0(), CUBE), linear(n0(), CUBE), unit_status(n0(), CUBE), len(interval(n0(), CUBE, layers=True))


@case("know.bound.complete", "know.bound.query", "know.bound.verify", "know.bound.decision_safe")
def bound_proofs():
    from fastwsp.ground.text import parse
    from fastwsp.know.bound import complete, decision_safe, query, verify
    cert = complete(n0(), CUBE, Y0)
    line = parse("arch 1-2 linear\nL1.W[:, 0] = [1, 0]\nL1.b[:] = [0, 1]")
    return (show(cert), verify(n0(), CUBE, Y0, cert), query(n0(), CUBE, Y0, F(9)), query(n0(), CUBE, Y0, F(1)),
            decision_safe(line, [F(1)], F(0)), decision_safe(line, [F(3)], F(1, 2)))


@case("know.read.RuleList", "know.read.by_position", "know.read.by_structure", "know.read.grade")
def read_rules():
    from fastwsp.know.read import RuleList, by_position, by_structure, grade
    ref = d5().reference
    r = by_position(ref)
    back = RuleList(str(r), 3, 3)
    return (show(r), show(by_structure(ref)), back.rules == r.rules, back.size, back.decide([1, 2, 3]),
            str(back.normal_form()), grade(r, hot(), d5().domain), show(spec()))


@case("know.read.RuleList")
def read_between_whole_numbers():
    """A reading at whole points and between them: each of the five comparisons at 0 to 3, then at 3/2. A reading
    stores `x <= c` as `x < c + 1`, the same comparison only on whole numbers, so from 0.8.19 a point between them is
    refused; up to 0.8.18 it was answered by the stored form."""
    from fastwsp.know.read import RuleList

    def between(reading):
        try:
            return reading.decide([F(3, 2)])
        except fastwsp.Refused as e:
            return type(e).__name__

    lists = {relation: RuleList(f"if x0 {relation} 1: 1\nelse: 0", 1, 2) for relation in ("<=", ">", "==", ">=", "<")}
    return ([(relation, [r.decide([k]) for k in range(4)], between(r)) for relation, r in lists.items()],
            refusal_or(lambda: lists["<="].decide([F(3, 2)])))


@case("know.read.RuleList", "know.read.grade", "ground.text.parse")
def read_grade_between_whole_numbers():
    """A right reading graded over a domain of whole numbers, and over one with 3/2 in it: the network answers 1
    where 3 > 2x, which `x0 <= 1` says of 0, 1, 3/2 and 2. Up to 0.8.18 the second grade was 3/4."""
    from fastwsp.ground.text import parse
    from fastwsp.know.read import RuleList, grade
    net = parse("arch 1-2 linear\nL1.W[:, :] = [2, 0]\nL1.b[:] = [0, 3]")
    reading = RuleList("if x0 <= 1: 1\nelse: 0", 1, 2)
    return grade(reading, net, [[0, 1, 2]]), refusal_or(lambda: grade(reading, net, [[0, 1, F(3, 2), 2]]))


@case("know.read.general", "know.read.smallest")
def read_general():
    from fastwsp.know.read import general, smallest
    from fastwsp.make.build import compile_truth_table
    net = compile_truth_table([0, 1, 1, 1], 0, 2)
    return show(general(net, [[0, 1], [0, 1]], 4)), show(smallest(net, [[0, 1], [0, 1]], weight=1, cap=4))


@case("know.shrink.drop_dead", "know.shrink.drop_identity_layers", "know.shrink.drop_unheard",
      "know.shrink.drop_unheard_input", "know.shrink.merge_duplicates")
def shrink_moves():
    from fastwsp.ground.edit import apply
    from fastwsp.know.shrink import drop_dead, drop_identity_layers, drop_unheard, drop_unheard_input, merge_duplicates
    from fastwsp.make.grow import add_identity_layer, add_silent_input, add_silent_unit, split_unit
    net = n0()
    dead = apply(add_silent_unit(net, "L1", [F(1)] * 3, F(-7)), "L2.W[:, 4] = [9, -9, 9, -9]")
    return (text(drop_dead(dead, CUBE)), text(drop_identity_layers(add_identity_layer(net, "L1"))),
            text(drop_unheard(add_silent_unit(net, "L1", [1, 1, 1], 0))),
            text(drop_unheard_input(add_silent_input(net), 3)), text(merge_duplicates(split_unit(net, "L2", 2))))


@case("know.infer.HornRules", "know.infer.HornClosure", "know.infer.horn_closure", "know.infer.horn_check")
def infer_horn():
    from fastwsp.know.infer import HornClosure, HornRules, horn_check, horn_closure
    tables = [(0, []), (3, []), (4, [([], 0), ([0], 1), ([1], 2)]),
              (5, [([], 0), ([], 1), ([0, 1], 2), ([0], 3), ([3], 2), ([0], 4), ([1], 4)]), (2, [([0], 1), ([1], 0)]),
              (2, [([0, 0], 1), ([0], 1), ([], 0), ([1], 1)]), (1, [([], 0)]),
              (300, [([], 0)] + [([i - 1], i) for i in range(1, 300)]), (2**22, [([], 2**22 - 1), ([2**22 - 1], 0)])]
    out = []
    for atoms, given in tables:
        rules = HornRules(atoms, given)
        closure = horn_closure(rules)
        shown = range(min(atoms, 8))
        out.append((rules.atoms(), len(rules), [rules.rule(i) for i in range(min(len(rules), 8) + 1)], rules.digest(),
                    closure.atoms(), closure.count(), closure.derived()[:8], closure.digest(),
                    [(closure.follows(a), closure.stage(a), closure.reason(a), closure.derivation(rules, a)) for a in shown],
                    horn_check(rules, closure), HornRules.read(rules.bytes()) == rules,
                    HornClosure.read(closure.bytes()) == closure))
    small = HornRules(4, tables[2][1])
    data = bytearray(horn_closure(small).bytes())
    data[40] = 4  # the stage of atom 2, which is 3
    forged = HornClosure.read(bytes(data))
    try:
        refusal = horn_check(small, forged)
    except Exception as e:  # the refusal, by its name and its words
        refusal = (type(e).__name__, str(e))
    return out, small.bytes(), horn_closure(small).bytes(), forged.digest(), refusal


@case("measure.score.Confusion", "measure.score.ClassCounts", "measure.score.ClassMean", "measure.score.confusion",
      "measure.score.check_confusion")
def score_confusion():
    from fastwsp.measure.score import ClassCounts, Confusion, check_confusion, confusion
    inputs = [([], [], 1), ([0, 0, 1, 1], [0, 1, 1, 1], 2), ([0, 0, 0, 1, 1, 1, 2, 2], [0, 0, 1, 1, 1, 1, 0, 1], 3),
              ([0, 1, 2, 3], [3, 2, 1, 0], 4), ([0] * 5 + [1] * 25, [0] * 5 + [1] * 5 + [0] * 10 + [1] * 10, 2),
              ([i * 7 % 5 for i in range(60)], [i * 3 % 5 for i in range(60)], 6)]
    out = []
    for truth, given, k in inputs:
        t = confusion(truth, given, k)
        classes = [(c.both, c.given_only, c.true_only, c.precision, c.recall, c.f1) for c in map(t.class_, range(k))]
        means = [(m.sum, m.defined, m.classes, m.over_defined, m.over_all)
                 for m in (t.mean_precision(), t.mean_recall(), t.mean_f1())]
        out.append((t.classes, t.items, t.agreed, t.counts, t.count(0, 0), t.pooled, classes, means, t.bytes(),
                    t.digest(), Confusion.read(t.bytes()) == t, check_confusion(truth, given, t),
                    check_confusion(given, truth, t)))
    fold, other = Confusion(2), Confusion(2)
    fold.add(0, 1)
    fold.add_count(1, 1, 2**64 - 4)
    fold.add_all([0, 1], [0, 0])
    other.add(1, 0)
    fold.merge(other)
    counts = ClassCounts(2**63, 2**63 - 1, 0)
    return (out, (fold.items, fold.counts, fold.pooled, fold.mean_recall().over_all, fold.digest()),
            (counts.both, counts.given_only, counts.true_only, counts.precision, counts.recall, counts.f1))


@case("measure.score.PairsFold", "measure.score.PairsInOrder", "measure.score.pairs_in_order",
      "measure.score.check_pairs")
def score_pairs_in_order():
    from fractions import Fraction
    from fastwsp.measure.score import PairsFold, PairsInOrder, check_pairs, pairs_in_order

    def refused(call):
        try:
            return call()
        except fastwsp.Refused as e:
            return f"!{type(e).__name__}: {e}"

    inputs = [([], []), ([3, 5, 5, 9], [1, 5, 7]), ([2, 3], [1, 1, 0]), ([4, 4], [4, 4, 4]),
              ([Fraction(1, 2)], [Fraction(1, 3), Fraction(1, 2), Fraction(2, 3)]),
              ([2**127 - 1, -2**127], [-2**127, 2**127 - 1, 0]),
              ([i * 7 % 11 for i in range(40)], [Fraction(i * 5 % 13, 2) for i in range(30)])]
    out = []
    for high, low in inputs:
        p = pairs_in_order(high, low)
        out.append((p.greater, p.tied, p.less, p.high, p.low, p.twice, p.share, p.bytes(), p.digest(),
                    PairsInOrder.read(p.bytes()) == p, check_pairs(high, low, p, 2**32 - 1),
                    check_pairs(low, high, p, 2**32 - 1)))
    fold, other = PairsFold(), PairsFold()
    fold.add_high(1)
    fold.add_low_count(Fraction(1, 2), 2**63)
    other.add_high_count(Fraction(1, 2), 2**63 - 2)
    other.add_low(-1)
    fold.merge(other)
    most = fold.result()
    return (out, (fold.high, fold.low, fold.scores, most.greater, most.tied, most.less, most.share, most.digest()),
            refused(lambda: PairsInOrder(1, 0, 0, 1, 2)), refused(lambda: pairs_in_order([0.5], [])),
            refused(lambda: check_pairs([1, 2], [1, 2], pairs_in_order([1, 2], [1, 2]), 3)))


@case("measure.sample.quantile", "measure.sample.Quantile", "measure.sample.check_quantile")
def sample_quantile():
    from fractions import Fraction
    from fastwsp.measure.sample import Quantile, check_quantile, quantile

    def refused(call):
        try:
            return call()
        except fastwsp.Refused as e:
            return f"!{type(e).__name__}: {e}"

    samples = [[1, 2, 4, 8, 16], [1, 2, 3, 4], [7], [1, 2, 2], [-2**127, 2**127 - 1],
               [Fraction(-7, 3), Fraction(-1, 2), 0, Fraction(5, 9)]]
    out = []
    for sample in samples:
        for rule in range(1, 10):
            for p in (0, Fraction(1, 10), Fraction(1, 4), Fraction(2, 5), Fraction(1, 2), Fraction(3, 4), 1):
                q = refused(lambda: quantile(sample, p, rule))
                out.append(q if isinstance(q, str) else
                           (q.rule, str(q.p), q.count, q.lower_index, q.upper_index, str(q.weight), str(q.lower),
                            str(q.upper), str(q.value), q.digest(), check_quantile(sample[::-1], q)))
    q = quantile(samples[0], Fraction(3, 4), 8)
    forged = Quantile(q.rule, q.p, q.count, q.lower_index, q.upper_index, q.weight, q.lower, q.upper, q.value + 1)
    refusals = [refused(lambda: quantile([], Fraction(1, 2), 7)), refused(lambda: quantile([2, 1], Fraction(1, 2), 7)),
                refused(lambda: quantile([1, 2], Fraction(1, 2), 0)), refused(lambda: quantile([1, 2], Fraction(1, 2), 10)),
                refused(lambda: quantile([1, 2], Fraction(3, 2), 7)), refused(lambda: quantile([1.5], Fraction(1, 2), 7)),
                refused(lambda: quantile(samples[4], Fraction(1, 2**127 - 1), 9)), refused(lambda: Quantile.read(b""))]
    return (out, q.bytes().hex(), repr(q), Quantile.read(q.bytes()) == q, check_quantile(samples[0], forged),
            check_quantile([], q), refusals)


@case("measure.sample.proportion", "measure.sample.Proportion", "measure.sample.proportion_at_least",
      "measure.sample.check_proportion")
def sample_proportion():
    from fractions import Fraction
    from fastwsp.measure.sample import Proportion, check_proportion, proportion, proportion_at_least

    def refused(call):
        try:
            return call()
        except fastwsp.Refused as e:
            return f"!{type(e).__name__}: {e}"

    alpha = Fraction(1, 20)
    out = []
    for x, n, bits, budget in ((0, 0, 8, 64), (0, 1, 8, 64), (1, 1, 8, 64), (0, 30, 16, 64), (30, 30, 16, 64),
                               (15, 30, 16, 64), (29, 30, 16, 64), (3, 10, 16, 64), (3, 10, 8, 64), (3, 10, 1, 64),
                               (1, 2, 4, 64), (15, 30, 16, 6), (140, 280, 14, 64), (2, 3, 64, 64), (0, 261_952, 1, 4096)):
        c = proportion(x, n, alpha, bits, budget)
        out.append((c.successes, c.trials, str(c.alpha), c.bits, str(c.lower), str(c.upper), c.digest(),
                    check_proportion(c, budget) if n < 1000 else None, proportion_at_least(x, n, alpha, c.lower, budget)))
    for a in (Fraction(1, 10), Fraction(1, 100), Fraction(1, 2**127 - 1)):
        out.append([(str(c.lower), str(c.upper)) for c in (proportion(x, 9, a, 12) for x in range(10))])
    c = proportion(3, 10, alpha, 8)
    step = Fraction(1, 256)
    forged = [check_proportion(Proportion(3, 10, alpha, 8, c.lower + a * step, c.upper + b * step))
              for a, b in ((1, 0), (-1, 0), (0, 1), (0, -1))]
    at_least = [proportion_at_least(30, 30, alpha, s) for s in (0, Fraction(1, 2), Fraction(7, 8), Fraction(8, 9), 1)]
    refusals = [refused(lambda: proportion(2, 1, alpha)), refused(lambda: proportion(1, 2, 0)),
                refused(lambda: proportion(1, 2, alpha, 0)), refused(lambda: proportion(1, 2, alpha, 65)),
                refused(lambda: proportion(1, 2, alpha, 16, 0)), refused(lambda: proportion(15, 30, alpha, 16, 3)),
                refused(lambda: proportion(0, 2**64 - 1, alpha, 64, 4096)),
                refused(lambda: proportion_at_least(1, 2, alpha, Fraction(3, 2))),
                refused(lambda: proportion_at_least(15, 30, alpha, Fraction(1, 2**127 - 1), 1)),
                refused(lambda: check_proportion(proportion(15, 30, alpha), 10)), refused(lambda: Proportion.read(b""))]
    return (out, c.bytes().hex(), repr(c), Proportion.read(c.bytes()) == c, forged, at_least, refusals,
            [check_proportion(Proportion(1, 2, alpha, 0, lo, hi), 1) for lo, hi in ((0, 1), (0, 0), (1, 1), (1, 0))])


# search

@case("measure.rank.collection_bytes", "measure.rank.collection_digest", "measure.rank.collection_read")
def rank_collection_bytes():
    from fastwsp.measure.rank import Collection, collection_bytes, collection_digest, collection_read
    docs = [[0, 1, 2, 0], [1, 3, 4], [0, 4, 4, 4, 2], [5], [1, 2, 3, 6, 6], [], [6, 0, 0, 0, 1]]
    c, begun = Collection(), Collection()
    for d in docs:
        c.add(d)
    for d in docs[:3]:
        begun.add(d)
    carried = collection_read(collection_bytes(begun))
    for d in docs[3:]:
        carried.add(d)
    top = str((1 << 64) - 1).encode()
    far = b"record 10\ncollection\ndocuments 20\n" + top + b"\nlength 20\n" + top + b"\nterm 22\n7 " + top + b"\n"
    head = b"record 10\ncollection\n"
    return [collection_bytes(c).decode(), collection_digest(c), collection_digest(carried), carried == c,
            collection_bytes(Collection()).decode(), collection_digest(Collection()),
            collection_digest(collection_read(far)), run(lambda: collection_read(far).add([7])),
            [carried.bm25([0, 4, 6], d, F(6, 5), F(3, 4), 16) for d in docs],
            run(lambda: collection_read(b"record")), run(lambda: collection_read(b"record 4\nrows\nnodes 1\n0\n")),
            run(lambda: collection_read(head + b"documents 1\n3\nterm 3\n0 1\n")),
            run(lambda: collection_read(head + b"documents 1\n3\nlength 1\n8\nterm 3\n0 4\n")),
            run(lambda: collection_read(head + b"documents 1\n3\nlength 1\n8\nterm 3\n1 2\nterm 3\n0 1\n")),
            run(lambda: collection_read(head + b"documents 1\n3\nlength 1\n1\nterm 3\n0 1\nterm 3\n1 1\n")),
            run(lambda: collection_read(head + b"documents 1\n0\nlength 1\n5\n")),
            run(lambda: collection_read(head + b"documents 2\n00\nlength 1\n0\n")),
            run(lambda: collection_read(head + b"documents 20\n18446744073709551616\nlength 1\n0\n")),
            run(lambda: collection_read(head + b"documents 1\n0\nlength 1\n0\nx 1\ny\n"))]


@case("measure.rank.Match", "measure.rank.best_match", "measure.rank.match_terms", "measure.rank.match_slack",
      "measure.rank.verify_match")
def rank_match():
    from fastwsp.ground.pick import Rule
    from fastwsp.measure.rank import Collection, Match, best_match, match_slack, match_terms, verify_match
    docs = [[0, 1, 1], [1, 2], [2, 2, 3], [0, 4], [4, 4, 4, 1]]
    c = Collection()
    for d in docs:
        c.add(d)
    k1, b = F(6, 5), F(3, 4)
    found = [best_match(c, q, docs, k1, b, f, r) for q in ([0], [3, 1, 0], [1], [], [4, 0, 0])
             for f in (0, 16, 48) for r in (Rule(0, above=0), Rule(F(1, 2)), Rule(0, at_least=1))]
    one = found[1]
    return ([m.text() for m in found], [m.digest() for m in found], [m.scores for m in found],
            [match_terms(c, [3, 1, 0, 4], d, k1, b, 16) for d in docs], match_slack(c, [0, 1, 2, 3, 4, 4]),
            verify_match(c, [0], docs, k1, b, 16, Rule(0, above=0), one),
            Match(one.slack, one.decision, one.carried) == one,
            run(lambda: best_match(Collection(), [0], [], k1, b, 16, Rule())),
            run(lambda: best_match(c, [0], docs, k1, b, 49, Rule())),
            run(lambda: best_match(c, [0], docs, k1, b, 16, Rule(F(1, 2**120 + 1), above=0))),
            run(lambda: Match(3, one.decision, [])))

@case("measure.stat.ManyCoders", "measure.stat.ManyCodersFold", "measure.stat.many_coders",
      "measure.stat.verify_many_coders")
def stat_many_coders():
    from fastwsp.measure.stat import ManyCoders, ManyCodersFold, many_coders, verify_many_coders
    tables = [([[2, 1]], 3), ([[2, 0], [1, 1], [0, 2], [0, 2]], 2), ([[1, 1]] * 3, 2), ([[2, 1, 1]] * 2, 4),
              ([[4, 0, 0], [2, 2, 0], [1, 1, 2], [0, 3, 1], [0, 0, 4]], 4),
              ([[1, 4, 0], [2, 0, 3], [0, 0, 5], [4, 0, 1], [3, 0, 2], [1, 4, 0], [5, 0, 0], [0, 4, 1], [1, 0, 4],
                [3, 0, 2]], 5)]
    values = [many_coders(t, c) for t, c in tables]
    fold = ManyCodersFold(2, 2)
    fold.add_count([2, 0], 1 << 62)
    fold.add_count([0, 2], (1 << 62) - 1)
    labelled = ManyCodersFold(3, 4)
    labelled.add_labels([2, 0, 0, 1])
    labelled.merge(labelled)
    one = values[0]
    return ([v.bytes() for v in values], [v.digest() for v in values], fold.result().digest(),
            (labelled.items, labelled.counts, labelled.agreeing),
            [verify_many_coders(t, c, v) for (t, c), v in zip(tables, values)],
            verify_many_coders([[1, 2]], 3, one),
            ManyCoders(one.coders, one.items, one.counts, one.agreeing, one.observed, one.expected, one.pi) == one,
            run(lambda: many_coders([[3, 0], [3, 0]], 3)), run(lambda: many_coders([], 3)),
            run(lambda: ManyCodersFold(2, (1 << 32) + 1)), run(lambda: ManyCodersFold(2, 3).add([2, 0])),
            run(lambda: fold.add([2, 0])))

@case("measure.stat.BlockTest", "measure.stat.block_test", "measure.stat.verify_block_test")
def stat_block_test():
    from fastwsp.measure.stat import BlockTest, block_test, verify_block_test
    calls = [([5, 3, 4, 1, 6, 2], [1, -1, 1, -1, 1, -1], [2, 2, 2], 100, 1, "example"),
             ([1, 2, 3, 5], [1, 1, -1, -1], [4], 23, 0, "t"), ([F(1, 2), F(1, 3), F(1, 6)], [1, 0, -1], [3], 5, 9, "f"),
             ([3, 1, 2, 5, 4], [1, 0, -1, 1, -1], [3, 2], 5, 7, "block.test"),
             ([5, 3, 4, 1, 6, 2, 9, 8], [1, -1] * 4, [2, 2, 2, 2], 6, 2**64 - 1, "pairs")]
    tests = [block_test(v, w, b, tail, d, s, n) for v, w, b, d, s, n in calls for tail in ("upper", "lower", "both")]
    one = tests[9]
    forged = BlockTest(one.blocks, one.tail, one.draws, 2, one.name, one.data, one.observed, one.extreme,
                       one.arrangements, one.exact, one.p)
    return ([t.bytes() for t in tests], [t.digest() for t in tests],
            [verify_block_test(c[0], c[1], t) for c, t in zip([c for c in calls for _ in range(3)], tests)],
            verify_block_test(calls[3][0], calls[3][1], forged),
            run(lambda: block_test([1, 2], [1, 1], [2], "two-sided", 5, 1, "x")),
            run(lambda: block_test([1] * 5, [1] * 5, [2, 2], "upper", 5, 1, "x")),
            run(lambda: block_test([1] * 16, [1] * 16, [16], "upper", 4194305, 1, "x")),
            run(lambda: block_test([2**127 - 1, 1], [1, 1], [2], "upper", 5, 1, "x")),
            run(lambda: BlockTest([2], "upper", 5, 1, "x", "xyz", 1, 0, 1, True, F(1, 2))))

@case("search.arm.placebo", "search.arm.random_search", "search.arm.reference")
def arm_runs():
    from fastwsp.measure.oracle import Batch
    from fastwsp.search.arm import placebo, random_search, reference
    return (show(placebo(host(), hot(), size=2, seed=1)),
            show(random_search(host(4, batch=Batch(8), seed=1), hot(), size=2, seed=1)),
            show(reference(host(), hot(), d5().reference)))


@case("search.arm.trained")
def arm_trained():
    from fastwsp.search.arm import trained
    return show(trained(host(), d5().reference, 64, 20, F(1, 10), 0))


@case("search.choose.pick")
def choose_pick():
    from fastwsp.search.choose import pick
    return pick(host(), [text(hot()), text(d5().reference)]), pick(host(), ["not a network", "arch 3-2 linear"])


@case("search.repair.visible", "search.repair.invisible", "search.repair.invisible_candidates",
      "search.repair.from_reading")
def repairs():
    from fastwsp.make.fault import plant
    from fastwsp.search.repair import from_reading, invisible, invisible_candidates, visible
    ref, dom = d5().reference, d5().domain
    swapped = plant(ref, "swapped_outputs", rows=(0, 1))
    return (show(visible(plant(ref, "output_bias", row=0), spec(), dom)), show(invisible(swapped, spec(), dom)),
            show(invisible_candidates(swapped)), show(from_reading(swapped, spec(), dom)))


@case("search.repair.perceptron", "search.repair.winnow", "search.repair.Learned")
def learning_repairs():
    from fastwsp.make.data import NaiveBayesFold
    from fastwsp.ground.text import parse
    from fastwsp.search.repair import perceptron, winnow
    docs = [([3, 5, 4], 0), ([3, 0, 5, 2], 0), ([1, 0, 5, 0, 1], 1), ([1, 4, 3, 0], 2), ([4, 2], 2),
            ([2, 2, 2, 5, 1], 2), ([3, 1, 5, 0], 2), ([1, 0, 4], 1)]
    f = NaiveBayesFold(6, 3)
    for d, c in docs:
        f.add(d, c)
    points = [([d.count(t) for t in range(6)], c) for d, c in docs]
    disjunction = [([1, 1, 1], 1), ([1, 0, 0], 1), ([0, 0, 1], 0), ([0, 1, 0], 1), ([1, 0, 1], 1), ([0, 1, 1], 1)]
    noisy = disjunction + [([1, 0, 0], 0), ([1, 1, 0], 0)]
    return [run(lambda: perceptron(f.network(8), points, 50)), run(lambda: perceptron(hot(), [([0, 0, 0], 0)], 1)),
            run(lambda: perceptron(parse("arch 2-2 linear"), [([1, 2], 1), ([-1, 0], 0), ([2, -3], 1)], 3)),
            [run(lambda: winnow(pts, a, t, v, 4)) for pts in (disjunction, noisy) for a, t in ((2, 2), (F(3, 2), 1))
             for v in ("eliminate", "demote")],
            run(lambda: winnow(disjunction, 1, 2, "demote", 4)), run(lambda: winnow([([1], 0)], F(7, 5), -1, "demote", 1000))]


@case("search.repair.averaged_perceptron", "search.repair.Learned")
def learning_averaged_perceptron():
    from fastwsp.make.data import NaiveBayesFold
    from fastwsp.ground.text import parse
    from fastwsp.search.repair import averaged_perceptron
    docs = [([3, 5, 4], 0), ([3, 0, 5, 2], 0), ([1, 0, 5, 0, 1], 1), ([1, 4, 3, 0], 2), ([4, 2], 2),
            ([2, 2, 2, 5, 1], 2), ([3, 1, 5, 0], 2), ([1, 0, 4], 1)]
    f = NaiveBayesFold(6, 3)
    for d, c in docs:
        f.add(d, c)
    points = [([d.count(t) for t in range(6)], c) for d, c in docs]
    zero = parse("arch 2-2 linear")
    return [[run(lambda: averaged_perceptron(f.network(8), points, t)) for t in (1, 5, 50)],
            run(lambda: averaged_perceptron(hot(), [([0, 0, 0], 0)], 1)),
            [run(lambda: averaged_perceptron(zero, [([1, 2], 1), ([-1, 0], 0), ([2, -3], 1)], t)) for t in (1, 3, 10)],
            run(lambda: averaged_perceptron(parse("arch 1-2 linear"), [([-1], 0), ([1], 1)], 1 << 63)),
            run(lambda: averaged_perceptron(zero, [], 1)), run(lambda: averaged_perceptron(zero, [([1, 2], 1)], 0))]


# host

@functools.lru_cache(None)
def tasks():
    from fastwsp.host.task import Task
    from fastwsp.make.fault import plant
    from fastwsp.make.grow import add_silent_unit
    t, ref = d5(), d5().reference
    return {
        "write": Task.write(t, NAMES, ARCH, 57, 10),
        "repair": Task.repair(t, hot(), 10, parts()),
        "grow": Task.grow(t, ref, "arch 3-7-3-3 relu relu linear", 10),
        "read": Task.read(t, ref),
        "healthy": Task.healthy(t, ref, 10),
        "choose": Task.choose(t, [hot(), ref, plant(ref, "output_bias", row=0)], 0),
        "grown": add_silent_unit(ref, "L1", [1, -2, 3], -3),
    }


class Through:
    """The `aim` a programmer is given over a session: each call offered, then scored."""

    def __init__(self, session):
        self.session = session

    def evaluate(self, candidate):
        return self.session.score(self.session.offer(candidate))


def posed(setting, task, programmer, budget):
    """One call in a setting, answered by `programmer(view, aim)`. A release that still has the socket's callback form
    (0.3.13 and before) is called through it; a later one through a session driven the same way. The regression job
    holds the session to what the callback gave."""
    callback = the(f"host.socket.{setting}")
    if callback is not None:
        return callback(task, programmer, host(budget))
    from fastwsp.host.socket import Session
    from fastwsp.measure.oracle import Budget
    session = Session(setting, task, d5(), parts(), Budget(budget))
    return session.submit(programmer(session.view, Through(session)))


def protocol(task, rule, arms, repeats, before):
    """A run of `arms`, each `(name, programmer)`: through `protocol.run` where the release has it, else its plan, each
    call's session in the plan's order, and the judgement."""
    run = the("host.protocol.run")
    if run is not None:
        return run(task, rule, digest_of(rule), arms, repeats, SEED, before)
    from fastwsp.host.protocol import judge, plan
    p = plan(task, rule, digest_of(rule), [n for n, _ in arms], repeats, SEED, before)
    answer, outcomes = dict(arms), []
    for i, call in enumerate(p.calls):
        session = p.start(i)
        outcomes.append(session.submit(answer[call[3]](session.view, Through(session))))
    return judge(p, outcomes)


@case("host.task.Task")
def task_problems():
    from fastwsp.host.task import Task
    # From 0.5.0 a task's view and score are its methods; a 0.4 release has them as functions of the task.
    view = Task.view if hasattr(Task, "view") else the("host.task.view")
    score = Task.score if hasattr(Task, "score") else the("host.task.score")
    t = tasks()
    kinds = ["write", "repair", "grow", "read", "healthy", "choose"]
    ref = text(d5().reference)
    return ([(k, isinstance(t[k], Task), t[k].kind, t[k].problem, t[k].digest()) for k in kinds],
            [view(t[k]) for k in kinds], t["write"].bytes(),
            [score(t["write"], ref), score(t["write"], ARCH), score(t["write"], "not a network"),
             score(t["repair"], "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20"), score(t["grow"], text(t["grown"])),
             score(t["read"], "else: 0"), score(t["healthy"], ""), score(t["healthy"], "L3.b[0] += 3"),
             score(t["choose"], 1), score(t["choose"], 3)])


@case("host.protocol.order", "host.protocol.Record", "host.protocol.replay")
def protocol_run():
    from fastwsp.host.protocol import Record, order, replay
    from fastwsp.host.task import Task
    from fastwsp.measure.stat import SuccessRule
    task = Task.write(d5(), NAMES, ARCH, 57, 0)
    rule = SuccessRule("P1", size_limit=57)
    right = text(d5().reference)

    def served(names, before, repeats=4):
        count = [before]

        def server(view, aim):
            count[0] += 1
            return right if (count[0] - 1) % 2 == 0 else ARCH

        return protocol(task, rule, [(n, server) for n in names], repeats, before)

    a, b = served(["A", "B"], 0), served(["A", "B"], 1)
    back = Record.read(a.bytes())
    return (order(SEED, 3, 3), isinstance(a, Record), a.digest(), show(a.judgements), b.digest(),
            replay(a, served(["A", "B"], 0)), replay(a, b), back.digest() == a.digest())


@case("host.socket.Outcome")
def socket_calls():
    from fastwsp.host.socket import Outcome
    from fastwsp.host.task import Task
    t = tasks()
    ref = text(d5().reference)
    a = posed("once", Task.write(d5(), NAMES, ARCH, 57, 0), lambda view, aim: ref, 0)

    def spender(view, aim):
        aim.evaluate(text(hot()))
        return ref

    b = posed("budgeted", t["write"], spender, 10)
    return isinstance(a, Outcome), show(a), show(b)


@case("host.socket.Session")
def socket_healthy_and_recipe():
    from fastwsp.make.build import Recipe
    t = tasks()
    rules = "if x0 < 2: 1\\nelif x1 >= 1 and x0 - x2 >= 1: 2\\nelif x1 >= 1: 1\\nelse: 0"
    return (show(posed("healthy", t["healthy"], lambda view, aim: None, 10)),
            show(posed("healthy", t["healthy"], lambda view, aim: "L3.b[0] += 3", 10)),
            show(posed("recipe", t["write"],
                       lambda view, aim: Recipe(f'compile_rules("{rules}", 0, [[0, 7], [0, 7], [0, 7]])'), 10)))


@case("host.socket.Reader", "host.socket.Readings")
def socket_reader():
    from fastwsp.host.socket import Reader, Readings
    rule = str(spec())
    reader = the("host.socket.reader")
    if reader is not None:
        r = reader(tasks()["read"], lambda view, aim: rule, SEED, 4)
    else:
        driven = Reader(tasks()["read"], SEED, 4)
        r = driven.submit({name: rule for name in driven.order})
    return isinstance(r, Readings), show(r)


@case("host.socket.Session")
def socket_session():
    from fastwsp.host.socket import Session
    from fastwsp.measure.oracle import Budget
    s = Session("budgeted", tasks()["repair"], d5(), parts(), Budget(10), seed=SEED)
    tickets = [s.offer(text(hot())), s.offer("L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20")]
    got = [s.setting, s.digest, sha(s.view), s.calls, s.remaining, [s.score(t) for t in reversed(tickets)][::-1]]
    got.append(show(s.submit("L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20")))
    from fastwsp.host.task import Task
    once = Session("once", Task.write(d5(), NAMES, ARCH, 57, 0), d5(), parts(), Budget(0))
    return got, show(once.submit(text(d5().reference)))


@case("host.socket.Reader")
def socket_reader_driven():
    from fastwsp.host.socket import Reader
    r = Reader(tasks()["read"], SEED, 4)
    rule = str(spec())
    return r.order, [sha(r.view(n)) for n in r.order], show(r.submit({n: rule for n in r.order}))


@case("host.protocol.Plan", "host.protocol.plan", "host.protocol.judge")
def protocol_plan_judge():
    from fastwsp.host.protocol import Plan, judge, plan
    from fastwsp.host.task import Task
    from fastwsp.measure.stat import SuccessRule
    task = Task.write(d5(), NAMES, ARCH, 57, 0)
    rule = SuccessRule("P1", size_limit=57)
    p = plan(task, rule, digest_of(rule), ["A", "B"], 4, SEED, 1)
    outcomes = [p.start(i).submit(text(d5().reference) if (i + 1) % 2 == 0 else ARCH) for i in range(len(p.calls))]
    record = judge(p, outcomes)
    return isinstance(p, Plan), p.order, p.calls, record.digest(), show(record.judgements)


@case("registry.capabilities", "capabilities")
def registry_capabilities():
    from fastwsp import capabilities, registry
    caps = registry.capabilities()
    return len(caps), capabilities() == caps, show(caps)


@case("registry.strata", "registry.bands", "registry.conformance")
def registry_strata_bands_and_checks():
    from fastwsp import registry
    return show(registry.strata()), show(registry.bands()), show(registry.conformance())


@case("registry.Capability", "registry.Stratum", "registry.Band", "registry.CheckGroup")
def registry_records():
    from fastwsp import registry
    kinds = ((registry.Capability, registry.capabilities()), (registry.Stratum, registry.strata()),
             (registry.Band, registry.bands()), (registry.CheckGroup, registry.conformance()))
    return [(k.__name__, k.__module__, len(rs), all(isinstance(r, k) for r in rs)) for k, rs in kinds]


@case("Refused", "GrammarError", "BudgetSpent", "ReportRead", "InexactRefused", "Overflow", "OutsideDomain")
def refusal_classes():
    import fastwsp as f
    classes = (f.Refused, f.GrammarError, f.BudgetSpent, f.ReportRead, f.InexactRefused, f.Overflow, f.OutsideDomain)
    return [(c.__name__, [b.__name__ for b in c.__mro__[1:] if b is not object]) for c in classes]


def sha(data):
    return hashlib.sha256(data).hexdigest()


def names():
    """Every name the installed package carries: `stratum.module.name`, `registry.name`, and the package's own names
    but its version."""
    import pkgutil
    from fastwsp import registry
    out = set()
    for stratum in ("ground", "law", "make", "measure", "know", "search", "host"):
        pkg = importlib.import_module(f"fastwsp.{stratum}")
        for info in pkgutil.iter_modules(pkg.__path__):
            out |= {f"{stratum}.{info.name}.{n}" for n in importlib.import_module(f"fastwsp.{stratum}.{info.name}").__all__}
    out |= {f"registry.{n}" for n in registry.__all__}
    out |= {n for n in fastwsp.__all__ if not n.startswith("__")}
    return out


def read_names(path):
    """The version and the names a `--names` file holds."""
    lines = pathlib.Path(path).read_text().splitlines()
    head = lines[0].split() if lines else []
    if len(head) != 3 or head[:2] != ["#", "fastwsp"]:
        raise SystemExit(f"{path}: the first line is not `# fastwsp <version>`")
    return head[2], {n for n in lines[1:] if n.strip()}


def major_minor(version):
    """The major and minor parts of a version, a release candidate's included (1.0.0-rc.1 is 1.0)."""
    return tuple(int(part) for part in version.split("-")[0].split(".")[:2])


def may_remove(old_version, new_version):
    """Whether NEW may remove a name OLD carried, declared: before 1.0.0 a minor release may, and from 1.0.0 on only a
    major one, so a release candidate and its release remove nothing between them."""
    (old_major, old_minor), (new_major, new_minor) = major_minor(old_version), major_minor(new_version)
    if new_major >= 1:
        return new_major > old_major
    return (new_major, new_minor) != (old_major, old_minor)


def removed(old, new, old_version, new_version, declared):
    """The faults of NEW's names against OLD's: each name OLD carried that NEW does not, unless a release that may
    remove one declares it, and each declared removal of a name NEW still carries."""
    faults = []
    kept = not may_remove(old_version, new_version)
    for name in sorted(old - new):
        if kept:
            kind = "a patch release" if major_minor(new_version)[0] == 0 else "a release that is not a major one"
            faults.append(f"{name}: removed in {kind}, {old_version} to {new_version}")
        elif f"-{name}" not in declared:
            faults.append(f"{name}: removed, and not declared")
    for label in sorted(declared):
        if label.startswith("-") and label[1:] in new:
            faults.append(f"{label[1:]}: declared removed, but still carried")
    return faults


def read_lines(path):
    out = {}
    for raw in pathlib.Path(path).read_text().splitlines():
        label, _, got = raw.partition(" ")
        if label in out:
            raise SystemExit(f"{path}: case {label} appears twice")
        out[label] = got
    return out


def read_declared(path):
    out = {}
    for raw in pathlib.Path(path).read_text().splitlines():
        if not raw.strip() or raw.startswith("#"):
            continue
        label, _, why = raw.partition(" ")
        if not why.strip():
            raise SystemExit(f"{path}: {label} is declared without a reason")
        out[label] = why.strip()
    return out


def compare(old, new, declared):
    """The faults of NEW against OLD: each case OLD ran that NEW does not run or gives differently, undeclared, and
    each declaration that names no difference."""
    faults = []
    for label, got in old.items():
        if label not in new:
            if label not in declared:
                faults.append(f"{label}: no longer runs")
        elif new[label] != got and label not in declared:
            faults.append(f"{label}: gave {got}\n{' ' * len(label)}  now {new[label]}")
    for label in declared:
        if label.startswith("-"):
            continue
        if label not in old or (label in new and new[label] == old[label]):
            faults.append(f"{label}: declared, but gives what it gave")
    return faults


def main(argv=None):
    p = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    p.add_argument("--compare", nargs=2, metavar=("OLD", "NEW"))
    p.add_argument("--names", action="store_true")
    p.add_argument("--removed", nargs=2, metavar=("OLD", "NEW"))
    p.add_argument("--declared", default=str(pathlib.Path(__file__).resolve().parent.parent / "tests" /
                                             "regress-declared.txt"))
    a = p.parse_args(argv)
    if a.compare:
        old, new = read_lines(a.compare[0]), read_lines(a.compare[1])
        faults = compare(old, new, read_declared(a.declared))
        for f in faults:
            print(f)
        both = sum(label in new for label in old)
        print(f"regress: {both} cases in both, {len(new) - both} new, {len(faults)} faults")
        return 1 if faults else 0
    if a.names:
        print(f"# fastwsp {fastwsp.__version__}")
        for name in sorted(names()):
            print(name)
        return 0
    if a.removed:
        (old_version, old), (new_version, new) = read_names(a.removed[0]), read_names(a.removed[1])
        faults = removed(old, new, old_version, new_version, read_declared(a.declared))
        for f in faults:
            print(f)
        print(f"regress: {old_version} to {new_version}, {len(old)} names before, {len(new)} after, "
              f"{len(old - new)} removed, {len(faults)} faults")
        return 1 if faults else 0
    for label, got in suite():
        print(f"{label} {got}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
