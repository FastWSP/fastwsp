"""The naive Bayes prefix against a plain reference written apart (`tests/reference/data.py`, standard library only).

Three kinds of test, each on the built package as a black box. The worked values of the design, which the reference
reproduces to the digest, and the package beside it. Every small fold and document, with the reference's answer and
its text beside the package's, what each prefix proves held to exact fractions, and the checker on every answer.
And forged values: each field of a true value changed in turn, each refused by the constructor exactly where the
reference says it is no value, and otherwise named by the checker unless it is itself the answer at its own odds and
places; beside them the true value built again from its fields, which passes.
"""
import functools
import hashlib
import importlib.util
import itertools
import unittest
from fractions import Fraction as F
from pathlib import Path

from fastwsp import InexactRefused, OutsideDomain, Overflow
from fastwsp.ground.num import log2_fixed
from fastwsp.make.data import BayesPrefix, NaiveBayesFold, bayes_prefix, verify_bayes_prefix

_spec = importlib.util.spec_from_file_location("data_reference", Path(__file__).parent / "reference" / "data.py")
ref = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(ref)

I128_MAX = 2**127 - 1
I128_MIN = -(2**127)
U64 = 2**64 - 1


@functools.lru_cache(maxsize=None)
def log2(x, f):
    return log2_fixed(x, f)


def fold(terms, classes, adds):
    f = NaiveBayesFold(terms, classes)
    for document, c in adds:
        f.add(document, c)
    return f


def fold_of(counts):
    """A fold over two terms with, for class `c`, `counts[c] = (n0, n1, d)`: `d` documents holding `n0` tokens of
    term 0 and `n1` of term 1 between them."""
    f = NaiveBayesFold(2, len(counts))
    for c, (n0, n1, d) in enumerate(counts):
        f.add([0] * n0 + [1] * n1, c)
        for _ in range(d - 1):
            f.add([], c)
    return f


def fold_m():
    """Two terms, two classes, every count `u64::MAX`."""
    acc, x = NaiveBayesFold(2, 2), fold(2, 2, [([0], 0), ([1], 1)])
    for k in range(64):
        acc.merge(x)
        if k < 63:
            x.merge(x)
    return acc


E = lambda: fold(4, 2, [([0, 0, 0, 1], 0), ([2, 2, 2, 3], 1)])  # noqa: E731
N = lambda: fold(3, 2, [([0, 0, 1], 0), ([2, 2, 1], 1)])  # noqa: E731
Q = lambda: fold(2, 2, [([], 0)] * 7 + [([], 1)])  # noqa: E731
T = lambda: fold(3, 3, [([0, 0, 1], 0), ([1, 1, 2], 1), ([2, 2, 0], 2)])  # noqa: E731

# The design's worked values: fold, document, odds, places, and the digest of the text.
WORKED = [
    ("1", E, [0, 0, 0, 0], F(8), 16, "8e656b67a401f2394106c874eb21ff29ed8460051254df493442bc79bcddf2ed"),
    ("2", E, [0, 0, 0, 0], F(16), 16, "cb8abf20e4497156e4fa465fc6626bcc715f6476da66e1eaa6d39fdd1a8c9a7d"),
    ("3", E, [0, 2, 0, 2], F(1), 16, "0af57e4feba9bfca8eb97131d71b53aeb5944c1e778a5d839457d84f2aff26e5"),
    ("4", E, [0, 9, 0, 0], F(8), 16, "7cdc3c426c6a32b2304cd60e29f95b339e104af3e92a7e554f0eac481d308a9c"),
    ("5", E, [], F(1), 16, "5afd31039b569f29f55d7f298899bde5bb1b73a2cfdbc0bc7c79aeab20e01f93"),
    ("5b", E, [0], F(1), 16, "cd64dee961da8c537c21a53c1b70c8a3d1309db5cf5acf228813f5fb4ccb22f0"),
    ("5c", E, [0], F(1), 0, "f0bff613b9b905912e1b1df74461a593d98f7fcfc7e3a71737b71141af44e93d"),
    ("5c, three words", E, [0, 0, 0], F(1), 0, "a049b8856a08630f125a55824f5096801125343893df0e809e018e8508f624ab"),
    ("6", N, [0, 0, 0, 0], F(19), 16, "82ea3313339213f59d009792f70ab7667d5a9db5ed68b0f1a1496f6b2ceab566"),
    ("7", N, [0, 0, 0, 0], F(19), 48, "899026d117861965ebd0c71eb255fa0943fb47a441aeae45c77c5026dd7a211b"),
    ("8", N, [1, 1, 1, 1], F(1), 16, "5a60f1593f7e2d91acf7d653a1588cc31b7bdd5151e46eeb061c2830aad9284a"),
    ("9", N, [2, 0, 2, 2, 2], F(3, 2), 16, "97d2c7e576b542548fef2e4c29ff1b843d4de54576ecd8e86a462b472f4fc839"),
    ("10", Q, [], F(4), 16, "ae8fa6f9653549a53b59e2bebf1ed8748f5b3891431f799d4dcf99fa8dfa09fe"),
    ("10, two words", Q, [1, 1], F(4), 16, "155fdbea3689c7e22fedcbd1713724bdeb38e61f0c841ccfa90429bfb03e62fa"),
    ("10c", Q, [], F(7), 16, "aca7b83a44809ad175e7c2415a131f4d456a22c7ad2fae4598b44dd8820f5a19"),
    ("10d", Q, [0, 1], F(8), 16, "b21fe7253e7782b436e089eb596ba607c31412463555fcda4aee2a50db0bb53d"),
    ("11", T, [0, 0, 0, 0, 0], F(3), 16, "1dd68e15467e9f775bf3173b1d6f40a36acc7eb65acc7acda88a399d38f31196"),
    ("12", T, [0, 1, 2, 0, 1, 2], F(1), 16, "0d06cf46948ef8fa194625ebf603e584ca3ba8351f5f833da784e081eae88a6a"),
    ("13", N, [0] * 5, F(I128_MAX), 48, "f58b5fe57ba57e9c7bf89c8468b3fe54b7b99b9e99074e633dfeff2019bb54ca"),
    ("14", N, [0] * 5, F(I128_MAX, I128_MAX - 1), 48, "6ac48e2cb46340397e52f3757293e6bb2f94aa583df45689133096546bec23a6"),
    ("15", fold_m, [0, 0], F(2), 48, "f90c20f3e2c7330ebd036bd00bd430abb2cd2c0bcf5f6bf60d98fd2a40745769"),
    ("15b", fold_m, [0], F(2), 48, "52c18eeddaaa6defc1e1da662330a6bebec3df0ddb5af5db2d4baab845294a62"),
    ("16", E, [0, 0, 0, 0], F(9), 16, "a539e3665cbda236e707099b08319ee1fdc3c71fe1903b9d319e93e40a435f6d"),
    ("16b", E, [0, 0, 0, 0], F(9 * 2**100 + 1, 2**100), 16, "1e07e995231de999f9820c2db24c5fe0387fbc5ecabfefa47a0b1c93c1ac9ba7"),
]


def fields(v):
    """The ten fields of a built value, as the reference holds them."""
    return {"odds": F(v.odds), "places": v.frac_bits, "bar": v.bar, "total": v.total, "words": v.words,
            "known": v.known, "leader": v.leader, "runner_up": v.runner_up, "leader_score": v.leader_score,
            "runner_up_score": v.runner_up_score}


def build(x):
    return BayesPrefix(x["odds"], x["places"], x["bar"], x["total"], x["words"], x["known"], x["leader"],
                       x["runner_up"], x["leader_score"], x["runner_up_score"])


class Worked(unittest.TestCase):
    """The design's worked values: the reference reproduces each to the digest, and the package agrees with it in
    every field, every reader and every byte."""

    def test_each_worked_value_is_the_reference_and_the_package(self):
        for name, make, document, odds, places, expected in WORKED:
            f = make()
            counts = ref.snapshot(f)
            want = ref.answer(log2, counts, document, odds, places)
            self.assertEqual(ref.digest(want), expected, name)
            v = bayes_prefix(f, document, odds, places)
            self.assertEqual(v.text(), ref.text(want), name)
            self.assertEqual(v.bytes(), ref.text(want).encode(), name)
            self.assertEqual(v.digest(), expected, name)
            self.assertEqual(v.digest(), hashlib.sha256(v.bytes()).hexdigest(), name)
            self.assertEqual(fields(v), want, name)
            self.assertEqual(v.at, ref.at(want), name)
            self.assertEqual(v.width, ref.width(want), name)
            self.assertEqual(v.proved_lead, ref.proved_lead(want), name)
            self.assertTrue(ref.sound(counts, document, want), name)
            self.assertEqual(verify_bayes_prefix(f, document, v), [], name)
            # B1: the scores are the fold's own at the reported position.
            s = f.scores(document[:v.at], places)
            self.assertEqual((s[v.leader], s[v.runner_up]), (v.leader_score, v.runner_up_score), name)

    def test_the_answers_at_odds_nine_and_just_above_differ_in_the_odds_alone_and_each_passes(self):
        """B9 reads the odds from the value: at odds 9 and at `(9 * 2^100 + 1) / 2^100` the answers differ in the
        odds line alone, and each passes the checker, as each is the answer at its own odds."""
        f, d = E(), [0, 0, 0, 0]
        a = bayes_prefix(f, d, F(9), 16)
        b = bayes_prefix(f, d, F(9 * 2**100 + 1, 2**100), 16)
        self.assertEqual([x for x in zip(a.text().split("\n"), b.text().split("\n")) if x[0] != x[1]],
                         [("odds 9", "odds 11408855402054064613470328848385/1267650600228229401496703205376")])
        self.assertEqual(verify_bayes_prefix(f, d, a), [])
        self.assertEqual(verify_bayes_prefix(f, d, b), [])
        self.assertNotEqual(a, b)


def small_folds():
    """Every fold of two classes with `N_c0`, `N_c1` in 0 to 2 and `D_c` in 1 to 2, and every fold of three classes
    with `N_c0`, `N_c1` in 0 to 1 and `D_c` 1: 324 and 64."""
    two = [(a, b, d) for a in range(3) for b in range(3) for d in (1, 2)]
    three = [(a, b, 1) for a in range(2) for b in range(2)]
    return [list(c) for c in itertools.product(two, repeat=2)] + [list(c) for c in itertools.product(three, repeat=3)]


DOCUMENTS = [list(d) for n in range(6) for d in itertools.product((0, 1, 2), repeat=n)]
ODDS = (F(1), F(3, 2), F(2), F(3), F(19))
PLACES = (0, 1, 16, 48)


def kept_scores(counts, places):
    """`scores` of the reference for one fold and places, each prefix formed once."""
    seen = {}

    def scores_of(prefix):
        key = tuple(prefix)
        if key not in seen:
            seen[key] = ref.scores(log2, counts, list(key), places)
        return seen[key]

    return scores_of


class Exhaustive(unittest.TestCase):
    """Every small fold, every document of up to five words over the two terms and one token outside the
    vocabulary, five odds and four places: 388 * 364 * 20 values."""

    def test_every_small_value_is_the_reference_is_sound_and_passes_the_checker(self):
        count = cleared = 0
        for spec in small_folds():
            f = fold_of(spec)
            counts = ref.snapshot(f)
            exact = {}
            for places in PLACES:
                scores_of = kept_scores(counts, places)
                for odds in ODDS:
                    for document in DOCUMENTS:
                        want = ref.answer(log2, counts, document, odds, places, scores_of)
                        v = bayes_prefix(f, document, odds, places)
                        if v.text() != ref.text(want):
                            self.fail((spec, document, odds, places, v.text(), ref.text(want)))
                        if verify_bayes_prefix(f, document, v) != []:
                            self.fail(("the checker refuses the answer", spec, document, odds, places))
                        if want["words"] is not None:
                            cleared += 1
                            key = tuple(document[:want["words"]])
                            if key not in exact:
                                exact[key] = ref.exact(counts, list(key))
                            p, a, K = exact[key], want["leader"], counts.K
                            if any(p[a] <= odds * p[c] for c in range(K) if c != a):
                                self.fail(("B4: the leader is not past the odds", spec, document, odds, places))
                            if not p[a] / sum(p) > odds / (odds + K - 1):
                                self.fail(("B4: the share", spec, document, odds, places))
                        count += 1
        self.assertEqual(count, 388 * 364 * 20)
        self.assertGreater(cleared, 0)

    def test_the_laws_of_prefix_outside_token_and_relabelling_hold_on_small_values(self):
        """B5, B6 and B7 on every fold of two classes, documents of up to four words, at 16 places."""
        docs = [d for d in DOCUMENTS if len(d) <= 4]
        for spec in small_folds()[:324]:
            f, g = fold_of(spec), fold_of(spec[::-1])
            for odds in ODDS:
                for d in docs:
                    v = bayes_prefix(f, d, odds, 16)
                    lines = v.text().split("\n")
                    no_total = [x for x in lines if not x.startswith("total ")]
                    # B5: the answer rests on the first `n` words alone.
                    for j in range(len(d) + 1):
                        u = bayes_prefix(f, d[:j], odds, 16)
                        if v.words is not None and j >= v.words:
                            self.assertEqual([x for x in u.text().split("\n") if not x.startswith("total ")], no_total)
                        elif v.words is not None:
                            self.assertIsNone(u.words)
                    # B6: a token outside the vocabulary moves no score.
                    for k in range(len(d) + 1):
                        u = bayes_prefix(f, d[:k] + [2**64 - 1] + d[k:], odds, 16)
                        self.assertEqual(u.total, v.total + 1)
                        if v.words is not None and k < v.words:
                            self.assertEqual(u.words, v.words + 1)
                        else:
                            self.assertEqual(u.words, v.words)
                        self.assertEqual((u.known, u.leader, u.runner_up, u.leader_score, u.runner_up_score),
                                         (v.known, v.leader, v.runner_up, v.leader_score, v.runner_up_score))
                    # B7: the classes numbered the other way round.
                    w = bayes_prefix(g, d, odds, 16)
                    self.assertEqual((w.words, w.known, w.bar, w.leader_score, w.runner_up_score),
                                     (v.words, v.known, v.bar, v.leader_score, v.runner_up_score))
                    if v.leader_score != v.runner_up_score:
                        self.assertEqual((w.leader, w.runner_up), (1 - v.leader, 1 - v.runner_up))


def forgeries(x, classes):
    """Every value that differs from `x` in one field: the odds doubled, the places, the bar, the total, the
    words from a count to none and back, the known tokens, the leader, the runner-up and each score."""
    out = []

    def changed(name, value):
        y = dict(x)
        y[name] = value
        out.append((name, y))

    changed("odds", x["odds"] * 2)
    changed("places", x["places"] + 1 if x["places"] < 48 else x["places"] - 1)
    changed("places", x["places"] - 1 if x["places"] > 0 else 49)
    for name in ("bar", "total", "known", "leader_score", "runner_up_score"):
        changed(name, x[name] + 1)
        if x[name] > 0 or name.endswith("score"):
            changed(name, x[name] - 1)
    if x["words"] is None:
        for n in range(x["total"] + 1):
            changed("words", n)
    else:
        changed("words", None)
        changed("words", x["words"] + 1)
        if x["words"] > 0:
            changed("words", x["words"] - 1)
    for c in range(classes + 1):
        if c != x["leader"]:
            changed("leader", c)
        if c != x["runner_up"]:
            changed("runner_up", c)
    y = dict(x)
    y["leader"], y["runner_up"] = x["runner_up"], x["leader"]
    out.append(("both classes", y))
    return out


class Forged(unittest.TestCase):
    """A value that is not the answer is named by the checker or refused by the constructor; the true one passes."""

    def check_forgeries(self, f, document, v):
        x = fields(v)
        control = build(x)
        self.assertEqual(control, v)
        self.assertEqual(verify_bayes_prefix(f, document, control), [], "the control passes")
        named = 0
        for what, y in forgeries(x, f.classes):
            if max(abs(y["odds"].numerator), y["odds"].denominator) > I128_MAX:
                with self.assertRaises(Overflow):
                    build(y)
                continue
            try:
                forged = build(y)
            except OutsideDomain:
                self.assertFalse(ref.valid(y), (what, y))
                continue
            self.assertTrue(ref.valid(y), (what, y))
            if ref.refusal(ref.snapshot(f), document, y["odds"], y["places"]) is None:
                own = bayes_prefix(f, document, y["odds"], y["places"])
            else:
                own = None
            reasons = verify_bayes_prefix(f, document, forged)
            if own is not None and own == forged:
                self.assertEqual(reasons, [], (what, forged.text()))
            else:
                self.assertNotEqual(reasons, [], (what, forged.text()))
                self.assertTrue(all(isinstance(r, str) and r for r in reasons))
                named += 1
        # The same value is not the answer for a document one word longer.
        self.assertNotEqual(verify_bayes_prefix(f, document + [U64], v), [])
        return named

    def test_every_field_forged_on_small_values(self):
        named = 0
        for spec in small_folds()[::7]:
            f = fold_of(spec)
            for places in (0, 16, 48):
                for odds in ODDS:
                    for document in DOCUMENTS[:40]:
                        named += self.check_forgeries(f, document, bayes_prefix(f, document, odds, places))
        self.assertGreater(named, 10000)

    def test_every_field_forged_on_the_worked_values(self):
        for name, make, document, odds, places, _ in WORKED:
            f = make()
            self.check_forgeries(f, document, bayes_prefix(f, document, odds, places))

    def test_a_value_is_not_the_answer_for_another_fold(self):
        f, g, d = E(), N(), [0, 0, 0, 0]
        v = bayes_prefix(f, d, F(8), 16)
        self.assertNotEqual(verify_bayes_prefix(g, d, v), [])
        self.assertEqual(verify_bayes_prefix(f, d, v), [])


class Refusals(unittest.TestCase):
    """Each refusal, its variant, and its order: where two are met, the message is the first one's alone."""

    def message(self, call):
        with self.assertRaises(OutsideDomain) as caught:
            call()
        return str(caught.exception)

    def test_the_method_refuses_in_order(self):
        e, one, d = E(), NaiveBayesFold(3, 1), [0]
        one.add([0], 0)
        empty = NaiveBayesFold(2, 2)
        half = fold(2, 2, [([1], 0)])
        m1 = self.message(lambda: bayes_prefix(e, d, F(1), 49))
        self.message(lambda: bayes_prefix(e, d, F(1), 2**32 - 1))
        m2 = self.message(lambda: bayes_prefix(e, d, F(1, 2), 16))
        for odds in (F(0), F(-3), F(I128_MIN), F(1, I128_MAX), 0, -1):
            self.message(lambda: bayes_prefix(e, d, odds, 16))
        m3 = self.message(lambda: bayes_prefix(one, d, F(1), 16))
        m6 = self.message(lambda: bayes_prefix(empty, d, F(1), 16))
        m6b = self.message(lambda: bayes_prefix(half, d, F(1), 16))
        self.assertEqual(len({m1, m2, m3, m6, m6b}), 5)
        # In order: places before odds before the fold.
        self.assertEqual(self.message(lambda: bayes_prefix(one, d, F(0), 49)), m1)
        m0 = self.message(lambda: bayes_prefix(e, d, F(0), 16))
        self.assertEqual(self.message(lambda: bayes_prefix(one, d, F(0), 16)), m0)
        self.assertEqual(self.message(lambda: bayes_prefix(empty, d, F(0), 16)), m0)
        self.assertEqual(self.message(lambda: bayes_prefix(one, d, F(1), 16)), m3)
        # The checker shares refusals 3 to 6, each in words of its own.
        v = bayes_prefix(e, d, F(1), 16)
        self.message(lambda: verify_bayes_prefix(one, d, v))
        self.message(lambda: verify_bayes_prefix(empty, d, v))
        self.message(lambda: verify_bayes_prefix(half, d, v))

    def test_the_work_cap_is_met_exactly_and_refused_one_word_past(self):
        many = NaiveBayesFold(2, 1 << 16)
        for c in range(1 << 16):
            many.add([], c)
        outside = [7]
        v = bayes_prefix(many, outside * 256, F(1), 16)
        self.assertEqual(v.total, 256)
        self.assertEqual(verify_bayes_prefix(many, outside * 256, v), [])
        m5 = self.message(lambda: bayes_prefix(many, outside * 257, F(1), 16))
        self.message(lambda: verify_bayes_prefix(many, outside * 257, v))
        too_many = NaiveBayesFold(2, (1 << 16) + 1)
        m4 = self.message(lambda: bayes_prefix(too_many, [], F(1), 16))
        self.message(lambda: verify_bayes_prefix(too_many, [], v))
        self.assertNotEqual(m4, m5)
        # Each says its count of classes in plain words.
        self.assertIn("65537 classes; at most 65536", m4)
        self.assertIn("257 words times 65536 classes", m5)

    def test_a_reason_names_its_figures(self):
        f, d = E(), [0, 0, 0, 0]
        x = fields(bayes_prefix(f, d, F(8), 16))
        self.assertEqual(verify_bayes_prefix(f, d, build(dict(x, bar=x["bar"] + 1))),
                         ["a bar of 196609, where the odds give 196608"])

    def test_the_constructor_refuses_what_is_no_value(self):
        good = fields(bayes_prefix(E(), [0, 0, 0, 0], F(8), 16))
        self.assertTrue(ref.valid(good))
        for name, value in (("odds", F(1, 2)), ("places", 49), ("bar", -1), ("bar", 2**100 + 1),
                            ("total", 2**24 + 1), ("words", 5), ("known", 3), ("leader", 1), ("runner_up", 0),
                            ("leader_score", 2**100 + 1), ("runner_up_score", -(2**100) - 1),
                            ("runner_up_score", 0)):
            y = dict(good)
            y[name] = value
            self.assertFalse(ref.valid(y), name)
            with self.assertRaises(OutsideDomain):
                build(y)
        tie = dict(good, leader_score=-5, runner_up_score=-5, leader=1, runner_up=0)
        with self.assertRaises(OutsideDomain):
            build(tie)
        build(dict(tie, leader=0, runner_up=1))
        edge = dict(good, bar=2**100, leader_score=2**100, runner_up_score=-(2**100), total=2**24, words=None,
                    known=2**24)
        self.assertTrue(ref.valid(edge))
        build(edge)

    def test_the_readers_of_whole_numbers_refuse_as_the_surface_does(self):
        good = fields(bayes_prefix(E(), [0, 0, 0, 0], F(8), 16))
        for name in ("places", "total", "words", "known", "leader", "runner_up"):
            for bad, variant in ((1.0, OutsideDomain), (True, OutsideDomain), (-1, OutsideDomain),
                                 (2**64, Overflow)):
                with self.assertRaises(variant, msg=(name, bad)):
                    build(dict(good, **{name: bad}))
        for bad, variant in ((1.0, OutsideDomain), (True, OutsideDomain), (-1, OutsideDomain), (2**64, Overflow)):
            with self.assertRaises(variant, msg=bad):
                bayes_prefix(E(), [0], F(1), bad)
            with self.assertRaises(variant, msg=bad):
                bayes_prefix(E(), [0, bad], F(1), 16)
            with self.assertRaises(variant, msg=bad):
                verify_bayes_prefix(E(), [0, bad], bayes_prefix(E(), [0], F(1), 16))
        for name in ("bar", "leader_score", "runner_up_score"):
            for bad, variant in ((1.0, OutsideDomain), (True, OutsideDomain), (2**127, Overflow),
                                 (-(2**127) - 1, Overflow), (2**100 + 1, OutsideDomain)):
                with self.assertRaises(variant, msg=(name, bad)):
                    build(dict(good, **{name: bad}))
        with self.assertRaises(InexactRefused):
            build(dict(good, odds=8.0))
        with self.assertRaises(InexactRefused):
            bayes_prefix(E(), [0], 8.0, 16)


if __name__ == "__main__":
    unittest.main()
