"""fastwsp.make.data, the naive Bayes prefix: the fewest words that prove the leading class past given odds, or that
none do, its one text and digest, its checker, and every refusal by its name."""
import itertools
import unittest
from fractions import Fraction as F

import fastwsp
from fastwsp.make.data import BayesPrefix, NaiveBayesFold, bayes_prefix, verify_bayes_prefix

TOP, LOW = 2**127 - 1, -2**127
# What is not a count, with the refusal the reader of a whole number gives it.
NOT_COUNTS = ((1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (-1, fastwsp.OutsideDomain),
              (2**64, fastwsp.Overflow))
# What is not a score in units, with the refusal it is given.
NOT_UNITS = ((1.0, fastwsp.OutsideDomain), (True, fastwsp.OutsideDomain), (2**127, fastwsp.Overflow),
             (-2**127 - 1, fastwsp.Overflow), (2**100 + 1, fastwsp.OutsideDomain))


def fold(terms, classes, documents):
    f = NaiveBayesFold(terms, classes)
    for d, c in documents:
        f.add(d, c)
    return f


E = lambda: fold(4, 2, [([0, 0, 0, 1], 0), ([2, 2, 2, 3], 1)])
N = lambda: fold(3, 2, [([0, 0, 1], 0), ([2, 2, 1], 1)])
Q = lambda: fold(2, 2, [([], 0)] * 7 + [([], 1)])
T = lambda: fold(3, 3, [([0, 0, 1], 0), ([1, 1, 2], 1), ([2, 2, 0], 2)])


def m_fold():
    """Every count at 2^64 - 1: 2^64 - 1 copies of two documents, by folds merged into themselves."""
    doubled = [fold(2, 2, [([0], 0), ([1], 1)])]
    for _ in range(63):
        g = fold(2, 2, [])
        g.merge(doubled[-1])
        g.merge(doubled[-1])
        doubled.append(g)
    whole = fold(2, 2, [])
    for g in doubled:
        whole.merge(g)
    assert whole.documents == [2**64 - 1] * 2 and whole.count(0, 0) == 2**64 - 1
    return whole


# (fold, document, odds, places, bar, (words, known, leader, runner_up, leader_score, runner_up_score), size, digest)
EXAMPLES = [
    ("E", [0, 0, 0, 0], 8, 16, 196608, (2, 2, 0, 1, -196608, -458752), 131,
     "8e656b67a401f2394106c874eb21ff29ed8460051254df493442bc79bcddf2ed"),
    ("E", [0, 0, 0, 0], 16, 16, 262144, (3, 3, 0, 1, -262144, -655360), None,
     "cb8abf20e4497156e4fa465fc6626bcc715f6476da66e1eaa6d39fdd1a8c9a7d"),
    ("E", [0, 2, 0, 2], 1, 16, 0, (1, 1, 0, 1, -131072, -262144), 126,
     "0af57e4feba9bfca8eb97131d71b53aeb5944c1e778a5d839457d84f2aff26e5"),
    ("E", [0, 9, 0, 0], 8, 16, 196608, (3, 2, 0, 1, -196608, -458752), None,
     "7cdc3c426c6a32b2304cd60e29f95b339e104af3e92a7e554f0eac481d308a9c"),
    ("E", [], 1, 16, 0, (None, 0, 0, 1, -65536, -65536), None,
     "5afd31039b569f29f55d7f298899bde5bb1b73a2cfdbc0bc7c79aeab20e01f93"),
    ("E", [0], 1, 16, 0, (1, 1, 0, 1, -131072, -262144), 126,
     "cd64dee961da8c537c21a53c1b70c8a3d1309db5cf5acf228813f5fb4ccb22f0"),
    ("E", [0], 1, 0, 0, (None, 1, 0, 1, -2, -4), 118,
     "f0bff613b9b905912e1b1df74461a593d98f7fcfc7e3a71737b71141af44e93d"),
    ("E", [0, 0, 0], 1, 0, 0, (None, 3, 0, 1, -4, -10), 119,
     "a049b8856a08630f125a55824f5096801125343893df0e809e018e8508f624ab"),
    ("N", [0, 0, 0, 0], 19, 16, 278394, (3, 3, 0, 1, -262144, -573763), 132,
     "82ea3313339213f59d009792f70ab7667d5a9db5ed68b0f1a1496f6b2ceab566"),
    ("N", [0, 0, 0, 0], 19, 48, 1195685297915090, (3, 3, 0, 1, -1125899906842624, -2464281755775877), None,
     "899026d117861965ebd0c71eb255fa0943fb47a441aeae45c77c5026dd7a211b"),
    ("N", [1, 1, 1, 1], 1, 16, 0, (None, 4, 0, 1, -481028, -481028), 129,
     "5a60f1593f7e2d91acf7d653a1588cc31b7bdd5151e46eeb061c2830aad9284a"),
    ("N", [2, 0, 2, 2, 2], F(3, 2), 16, 38338, (1, 1, 1, 0, -131072, -234945), None,
     "97d2c7e576b542548fef2e4c29ff1b843d4de54576ecd8e86a462b472f4fc839"),
    ("Q", [], 4, 16, 131072, (0, 0, 0, 1, -12626, -196608), 130,
     "ae8fa6f9653549a53b59e2bebf1ed8748f5b3891431f799d4dcf99fa8dfa09fe"),
    ("Q", [1, 1], 4, 16, 131072, (0, 0, 0, 1, -12626, -196608), 130,
     "155fdbea3689c7e22fedcbd1713724bdeb38e61f0c841ccfa90429bfb03e62fa"),
    ("Q", [], 7, 16, 183984, (None, 0, 0, 1, -12626, -196608), 133,
     "aca7b83a44809ad175e7c2415a131f4d456a22c7ad2fae4598b44dd8820f5a19"),
    ("Q", [0, 1], 8, 16, 196608, (None, 2, 0, 1, -143698, -327680), 134,
     "b21fe7253e7782b436e089eb596ba607c31412463555fcda4aee2a50db0bb53d"),
    ("T", [0, 0, 0, 0, 0], 3, 16, 103874, (3, 3, 0, 2, -300481, -415492), None,
     "1dd68e15467e9f775bf3173b1d6f40a36acc7eb65acc7acda88a399d38f31196"),
    ("T", [0, 1, 2, 0, 1, 2], 1, 16, 0, (1, 1, 0, 2, -169409, -207746), 126,
     "0d06cf46948ef8fa194625ebf603e584ca3ba8351f5f833da784e081eae88a6a"),
    ("N", [0, 0, 0, 0, 0], TOP, 48, 35747322042253313, (None, 5, 0, 1, -1688849860263936, -3919486275152691), 203,
     "f58b5fe57ba57e9c7bf89c8468b3fe54b7b99b9e99074e633dfeff2019bb54ca"),
    ("N", [0, 0, 0, 0, 0], F(TOP, TOP - 1), 48, 2, (1, 1, 0, 1, -562949953421312, -1009077236399063), 223,
     "6ac48e2cb46340397e52f3757293e6bb2f94aa583df45689133096546bec23a6"),
    ("E", [0, 0, 0, 0], 9, 16, 207746, (2, 2, 0, 1, -196608, -458752), 131,
     "a539e3665cbda236e707099b08319ee1fdc3c71fe1903b9d319e93e40a435f6d"),
    ("E", [0, 0, 0, 0], F(9 * 2**100 + 1, 2**100), 16, 207746, (2, 2, 0, 1, -196608, -458752), 194,
     "1e07e995231de999f9820c2db24c5fe0387fbc5ecabfefa47a0b1c93c1ac9ba7"),
]
FOLDS = {"E": E, "N": N, "Q": Q, "T": T}


def row(p):
    return (p.words, p.known, p.leader, p.runner_up, p.leader_score, p.runner_up_score)


def fields(p, **changed):
    given = dict(odds=p.odds, frac_bits=p.frac_bits, bar=p.bar, total=p.total, words=p.words, known=p.known,
                 leader=p.leader, runner_up=p.runner_up, leader_score=p.leader_score,
                 runner_up_score=p.runner_up_score)
    given.update(changed)
    return given


class WorkedExamples(unittest.TestCase):
    def test_every_worked_example_in_its_one_text_and_digest(self):
        for name, document, odds, places, bar, want, size, digest in EXAMPLES:
            f = FOLDS[name]()
            p = bayes_prefix(f, document, odds, places)
            self.assertEqual(row(p), want, (name, document, odds, places))
            self.assertEqual((p.bar, p.total, p.frac_bits, p.odds), (bar, len(document), places, F(odds)))
            self.assertIsInstance(p.odds, F)
            if size is not None:
                self.assertEqual(len(p.bytes()), size)
            self.assertEqual(p.digest(), digest)
            self.assertEqual(p.bytes(), p.text().encode())
            self.assertEqual(verify_bayes_prefix(f, document, p), [])
            self.assertEqual(BayesPrefix(**fields(p)), p)

    def test_the_first_example_reads_back_whole(self):
        p = bayes_prefix(E(), [0, 0, 0, 0], 8, 16)
        self.assertEqual(p.text(), "bayes-prefix\nodds 8\nplaces 16\nbar 196608\ntotal 4\nwords 2\nknown 2\nleader 0\n"
                                   "runner-up 1\nleader-score -196608\nrunner-up-score -458752\n")
        self.assertEqual((p.at, p.width, p.proved_lead), (2, 6, 262138))
        one = bayes_prefix(E(), [0], 8, 16)
        self.assertIsNone(one.words)
        self.assertEqual(one.leader_score - one.runner_up_score, 131072)
        self.assertIn("odds 11408855402054064613470328848385/1267650600228229401496703205376\n",
                      bayes_prefix(E(), [0, 0, 0, 0], F(9 * 2**100 + 1, 2**100), 16).text())

    def test_every_count_at_the_largest(self):
        m = m_fold()
        for document, size, digest in (([0, 0], 160, "f90c20f3e2c7330ebd036bd00bd430abb2cd2c0bcf5f6bf60d98fd2a40745769"),
                                       ([0], 160, "52c18eeddaaa6defc1e1da662330a6bebec3df0ddb5af5db2d4baab845294a62")):
            p = bayes_prefix(m, document, 2, 48)
            self.assertEqual(row(p), (1, 1, 0, 1, -281474976710657, -18295873486192641))
            self.assertEqual((p.bar, len(p.bytes()), p.digest()), (281474976710656, size, digest))
            self.assertEqual(verify_bayes_prefix(m, document, p), [])
        p = bayes_prefix(E(), [2**64 - 1, 0, 0], 8, 16)
        self.assertEqual((p.words, p.known, p.total), (3, 2, 3))


class Laws(unittest.TestCase):
    def test_an_answer_rests_on_its_prefix_and_an_unknown_token_is_a_word(self):
        f, d = N(), [0, 0, 0, 0, 1, 2]
        p = bayes_prefix(f, d, 19, 16)
        n = p.words
        for j in range(n, len(d) + 1):
            q = bayes_prefix(f, d[:j], 19, 16)
            self.assertEqual((row(q), q.total), (row(p), j))
        for j in range(n):
            self.assertIsNone(bayes_prefix(f, d[:j], 19, 16).words)
        q = bayes_prefix(f, d[:1] + [3] + d[1:], 19, 16)
        self.assertEqual((q.words, q.known, q.leader_score, q.runner_up_score),
                         (n + 1, p.known, p.leader_score, p.runner_up_score))
        q = bayes_prefix(f, d[:n] + [2**64 - 1] + d[n:], 19, 16)
        self.assertEqual((row(q), q.total), (row(p), len(d) + 1))
        swapped = fold(3, 2, [([0, 0, 1], 1), ([2, 2, 1], 0)])
        q = bayes_prefix(swapped, d, 19, 16)
        self.assertEqual((q.words, q.known, q.bar, q.leader_score, q.runner_up_score),
                         (p.words, p.known, p.bar, p.leader_score, p.runner_up_score))
        self.assertEqual((q.leader, q.runner_up), (1, 0))

    def test_a_prefix_that_clears_proves_the_odds_in_exact_fractions(self):
        cleared = 0
        documents = [list(d) for k in range(4) for d in itertools.product(range(3), repeat=k)]
        for n0, n1, m0, m1, d0, d1 in itertools.product(range(3), range(3), range(3), range(3), (1, 2), (1, 2)):
            f = fold(2, 2, [([0] * n0 + [1] * n1, 0), ([0] * m0 + [1] * m1, 1)] + [([], 0)] * (d0 - 1)
                     + [([], 1)] * (d1 - 1))
            for d in documents:
                for odds in (1, F(3, 2), 19):
                    for places in (0, 16):
                        p = bayes_prefix(f, d, odds, places)
                        s = f.scores(d[:p.at], places)
                        self.assertEqual((s[p.leader], s[p.runner_up]), (p.leader_score, p.runner_up_score))
                        self.assertEqual(p.words is not None, p.proved_lead >= p.bar)
                        if p.words is None:
                            continue
                        cleared += 1
                        exact = []
                        for c in range(2):
                            q = F(f.documents[c], sum(f.documents))
                            for t in (t for t in d[:p.words] if t < 2):
                                q *= F(1 + f.count(c, t), 2 + f.tokens[c])
                            exact.append(q)
                        self.assertGreater(exact[p.leader], odds * exact[p.runner_up])
        self.assertGreater(cleared, 1000)


class Checker(unittest.TestCase):
    def test_every_field_changed_is_refused_unless_it_is_the_answer_too(self):
        for name, document, odds, places, *_ in EXAMPLES[:18]:
            f = FOLDS[name]()
            p = bayes_prefix(f, document, odds, places)
            for changed in (dict(odds=2 * p.odds), dict(frac_bits=p.frac_bits + 1), dict(bar=p.bar + 1),
                            dict(total=p.total + 1), dict(words=None if p.words is not None else p.total),
                            dict(known=p.known + 1), dict(leader=p.runner_up, runner_up=p.leader),
                            dict(leader_score=p.leader_score + 1), dict(runner_up_score=p.runner_up_score - 1)):
                try:
                    v = BayesPrefix(**fields(p, **changed))
                except fastwsp.OutsideDomain:
                    continue
                truth = bayes_prefix(f, document, v.odds, v.frac_bits)
                self.assertEqual(verify_bayes_prefix(f, document, v) == [], v == truth, (name, changed))

    def test_the_checker_refuses_what_the_method_refuses(self):
        p = bayes_prefix(E(), [0, 0], 2, 16)
        for bad in (NaiveBayesFold(3, 1), NaiveBayesFold(3, 2), fold(3, 3, [([0], 0)])):
            with self.assertRaises(fastwsp.OutsideDomain):
                verify_bayes_prefix(bad, [0, 0], p)


class Refusals(unittest.TestCase):
    def test_each_refusal_of_the_method_in_its_order(self):
        e = E()
        for places in (49, 2**32 - 1):
            with self.assertRaisesRegex(fastwsp.OutsideDomain, "binary places"):
                bayes_prefix(e, [0], 0, places)
        for odds in (0, F(1, 2), -3, LOW, F(1, TOP)):
            with self.assertRaisesRegex(fastwsp.OutsideDomain, "odds"):
                bayes_prefix(e, [0], odds, 16)
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "one class"):
            bayes_prefix(NaiveBayesFold(3, 1), [0], 2, 16)
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "at most 65536"):
            bayes_prefix(NaiveBayesFold(1, 65537), [], 2, 16)
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "at most 16777216"):
            bayes_prefix(e, [9] * (2**23 + 1), 2, 16)
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "no documents"):
            bayes_prefix(NaiveBayesFold(3, 2), [0], 2, 16)
        with self.assertRaisesRegex(fastwsp.OutsideDomain, "class 1 has no documents"):
            bayes_prefix(fold(3, 3, [([0], 0)]), [0], 2, 16)
        with self.assertRaises(fastwsp.InexactRefused):
            bayes_prefix(e, [0], 2.5, 16)

    def test_the_caps_themselves_are_answered(self):
        p = bayes_prefix(E(), [9] * 2**23, 2, 16)
        self.assertEqual((p.words, p.known, p.total), (None, 0, 2**23))

    def test_what_is_not_a_count_is_refused_by_its_reader(self):
        e = E()
        for bad, error in NOT_COUNTS:
            with self.assertRaises(error):
                bayes_prefix(e, [bad], 2, 16)
            with self.assertRaises(error):
                bayes_prefix(e, [0], 2, bad)
        p = bayes_prefix(e, [0, 0, 0, 0], 8, 16)
        for key in ("frac_bits", "total", "words", "known", "leader", "runner_up"):
            for bad, error in NOT_COUNTS:
                with self.assertRaises(error, msg=(key, bad)):
                    BayesPrefix(**fields(p, **{key: bad}))
        for key in ("bar", "leader_score", "runner_up_score"):
            for bad, error in NOT_UNITS:
                with self.assertRaises(error, msg=(key, bad)):
                    BayesPrefix(**fields(p, **{key: bad}))
        with self.assertRaises(fastwsp.InexactRefused):
            BayesPrefix(**fields(p, odds=8.0))

    def test_the_constructor_refuses_what_no_answer_holds(self):
        p = bayes_prefix(E(), [0, 0, 0, 0], 8, 16)
        for changed in (dict(odds=F(1, 2)), dict(frac_bits=49), dict(bar=-1), dict(bar=2**100 + 1),
                        dict(total=2**24 + 1), dict(words=5), dict(words=1, known=2), dict(leader=1),
                        dict(leader_score=-2**100 - 1), dict(runner_up_score=2**100 + 1),
                        dict(leader_score=-10**7), dict(leader_score=p.runner_up_score, leader=1, runner_up=0)):
            with self.assertRaises(fastwsp.OutsideDomain, msg=changed):
                BayesPrefix(**fields(p, **changed))
        top = BayesPrefix(1, 48, 2**100, 2**24, None, 2**24, 0, 1, 2**100, -2**100)
        self.assertEqual(top.proved_lead, 2**101 - 2 * (1 + 2**24))
        self.assertEqual(top.width, 2 * (1 + 2**24))


if __name__ == "__main__":
    unittest.main()
