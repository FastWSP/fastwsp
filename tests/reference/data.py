"""A plain reference for the naive Bayes prefix of `fastwsp.make.data`: the slow, obvious method, standard library only.

Written from the laws as the design states them, apart from the crate: nothing here is taken from its code, and
nothing here is fast. A fold is read through its public readers alone (`terms`, `classes`, `documents`, `tokens`,
`count`); a document is a list of term indices; the odds are a `Fraction`. The one logarithm, `log2`, is passed in
by the caller: it is the fixed-point logarithm of another capability, which defines the scores. The scores, the
leader, the runner-up, the bar, the search for the least prefix, the refusals and the text are written again here,
and `exact` holds a prefix to the real posterior with `Fraction` alone and no logarithm at all.

    snapshot(fold)                              the fold's counts, read once through its readers
    refusal(counts, document, odds, f)          the first refusal of the method, in order, or None
    check_refusal(counts, document)             the first refusal of the checker, or None
    bar(log2, odds, f)                          the odds as a lead in units, with the slack
    scores(log2, counts, prefix, f)             (the score of every class, the tokens of the vocabulary)
    answer(log2, counts, document, odds, f)     the value as a dict of its ten fields
    text(value)                                 the one canonical text
    digest(value)                               SHA-256 of its UTF-8 bytes, lower-case hex
    valid(value)                                whether the constructor takes these ten fields
    exact(counts, prefix)                       every class's numerator of the posterior, as a Fraction
"""
import hashlib
from fractions import Fraction

MAX_PLACES = 48
MAX_CLASSES = 1 << 16
MAX_WORK = 1 << 24
SCORE_CAP = 1 << 100

FIELDS = ("odds", "places", "bar", "total", "words", "known", "leader", "runner_up", "leader_score", "runner_up_score")


class Counts:
    """The counts of a fold: `V` terms, `K` classes, `D[c]` documents and `N[c]` tokens of class `c`, and `n(c, t)`."""

    def __init__(self, V, D, N, n):
        self.V, self.D, self.N, self._n = V, list(D), list(N), n
        self.K = len(self.D)
        self._seen = {}

    def n(self, c, t):
        if (c, t) not in self._seen:
            self._seen[(c, t)] = self._n(c, t)
        return self._seen[(c, t)]


def snapshot(fold):
    return Counts(fold.terms, fold.documents, fold.tokens, fold.count)


def refusal(counts, document, odds, f):
    """The first of the method's refusals that holds, by its number in the design's table; None when it answers."""
    if f > MAX_PLACES:
        return 1
    if odds < 1:
        return 2
    return check_refusal(counts, document)


def check_refusal(counts, document):
    """Refusals 3 to 6, which the checker shares."""
    K = counts.K
    if K < 2:
        return 3
    if K > MAX_CLASSES:
        return 4
    if len(document) * K > MAX_WORK:
        return 5
    if sum(counts.D) == 0:
        return 6
    if any(d == 0 for d in counts.D):
        return 6
    return None


def lowest_empty_class(counts):
    return next((c for c, d in enumerate(counts.D) if d == 0), None)


def power_of_two(x):
    return x.denominator == 1 and x.numerator > 0 and x.numerator & (x.numerator - 1) == 0


def bar(log2, odds, f):
    return log2(odds, f) + (0 if power_of_two(odds) else 2)


def prior(log2, counts, c, f):
    return log2(Fraction(counts.D[c], sum(counts.D)), f)


def weight(log2, counts, c, t, f):
    return log2(Fraction(1 + counts.n(c, t), counts.V + counts.N[c]), f)


def scores(log2, counts, prefix, f):
    """The score of every class after `prefix`, one prior and one weight a token of the vocabulary, and the number
    of those tokens."""
    s = [prior(log2, counts, c, f) for c in range(counts.K)]
    m = 0
    for t in prefix:
        if 0 <= t < counts.V:
            m += 1
            for c in range(counts.K):
                s[c] += weight(log2, counts, c, t, f)
    return s, m


def leader_and_runner_up(s):
    """The lowest class of the largest score, and the lowest of the largest among the others."""
    a = min(range(len(s)), key=lambda c: (-s[c], c))
    b = min((c for c in range(len(s)) if c != a), key=lambda c: (-s[c], c))
    return a, b


def clears(s, m, b_):
    a, b = leader_and_runner_up(s)
    return s[a] - s[b] - 2 * (1 + m) >= b_


def answer(log2, counts, document, odds, f, scores_of=None):
    """The value, as a dict of its ten fields: the least position whose lead less its width reaches the bar, or
    None, with the leader, the runner-up and their scores there (at the whole document where none clears).
    `scores_of(prefix)`, where given, stands for `scores(log2, counts, prefix, f)` (a caller may keep them)."""
    r = refusal(counts, document, odds, f)
    if r is not None:
        raise ValueError(r)
    if scores_of is None:
        scores_of = lambda prefix: scores(log2, counts, prefix, f)  # noqa: E731
    b_ = bar(log2, odds, f)
    words = None
    for j in range(len(document) + 1):
        s, m = scores_of(document[:j])
        if clears(s, m, b_):
            words = j
            break
    at = len(document) if words is None else words
    s, m = scores_of(document[:at])
    a, b = leader_and_runner_up(s)
    return {"odds": Fraction(odds), "places": f, "bar": b_, "total": len(document), "words": words, "known": m,
            "leader": a, "runner_up": b, "leader_score": s[a], "runner_up_score": s[b]}


def at(value):
    return value["total"] if value["words"] is None else value["words"]


def width(value):
    return 2 * (1 + value["known"])


def proved_lead(value):
    return value["leader_score"] - value["runner_up_score"] - width(value)


def text(value):
    odds = value["odds"]
    words = "none" if value["words"] is None else str(value["words"])
    return ("bayes-prefix\n"
            f"odds {odds.numerator if odds.denominator == 1 else f'{odds.numerator}/{odds.denominator}'}\n"
            f"places {value['places']}\n"
            f"bar {value['bar']}\n"
            f"total {value['total']}\n"
            f"words {words}\n"
            f"known {value['known']}\n"
            f"leader {value['leader']}\n"
            f"runner-up {value['runner_up']}\n"
            f"leader-score {value['leader_score']}\n"
            f"runner-up-score {value['runner_up_score']}\n")


def digest(value):
    return hashlib.sha256(text(value).encode()).hexdigest()


def valid(value):
    """Whether the constructor takes these ten fields (the design's refusal 8)."""
    v = value
    if v["odds"] < 1 or v["places"] > MAX_PLACES or not 0 <= v["bar"] <= SCORE_CAP:
        return False
    if v["total"] > MAX_WORK or (v["words"] is not None and v["words"] > v["total"]):
        return False
    if v["known"] > at(v) or v["leader"] == v["runner_up"]:
        return False
    if not all(-SCORE_CAP <= v[k] <= SCORE_CAP for k in ("leader_score", "runner_up_score")):
        return False
    if v["leader_score"] < v["runner_up_score"]:
        return False
    if v["leader_score"] == v["runner_up_score"] and v["leader"] > v["runner_up"]:
        return False
    return True


def exact(counts, prefix):
    """`P_c` for every class: `D_c / D` times `(1 + N_ct) / (V + N_c)` for each token of the vocabulary."""
    D = sum(counts.D)
    out = []
    for c in range(counts.K):
        p = Fraction(counts.D[c], D)
        for t in prefix:
            if 0 <= t < counts.V:
                p *= Fraction(1 + counts.n(c, t), counts.V + counts.N[c])
        out.append(p)
    return out


def sound(counts, document, value):
    """What a prefix proves, by exact fractions: the leader's numerator above the odds times every other's, and its
    share of the sum above `odds / (odds + K - 1)`. True where `words` is None (nothing is claimed)."""
    if value["words"] is None:
        return True
    p = exact(counts, document[:value["words"]])
    a, odds, K = value["leader"], value["odds"], counts.K
    if any(p[a] <= odds * p[c] for c in range(K) if c != a):
        return False
    return p[a] / sum(p) > odds / (odds + K - 1)
