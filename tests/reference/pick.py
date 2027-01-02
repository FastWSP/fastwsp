"""A plain reference for `fastwsp.ground.pick`: the slow, obvious method, standard library only.

Written from the laws as the design states them, apart from the crate: nothing here is taken from its code, and
nothing here is fast. A score or a claim is an `int` or a `Fraction`. What the crate refuses, this raises as
`Refusal`, its text the refusal's name.

    sub(a, b)                                  a subtraction of two 128-bit fractions, with its refusals
    decide(scores, above, at_least, margin)    (options, best, tied, gap), by the definition
    scale(claims, seats)                       the whole claims and their total, the refusals in their order
    fair(claims, seats, method, answer)        whether a seat vector is a fair answer, by the definition
    answers(claims, seats, method)             every fair answer, by trying every vector of that length and sum
    stands_for(sure, tied, open)               the set of answers a compact value stands for
    shares(claims, seats, method)              the compact value, by sorting every remainder or every quotient
    text_decision, text_shares, digest         the texts, and the SHA-256 of one
"""
import hashlib
from fractions import Fraction
from itertools import combinations
from math import gcd

TOP, LOW = 2**127 - 1, -(2**127)
MAX_OPTIONS, MAX_CLAIMS, MAX_SEATS, MAX_TOTAL = 2**20, 2**16, 2**20, 2**100
METHODS = ("hamilton", "jefferson", "webster", "adams", "dean", "huntington")


class Refusal(Exception):
    """What the crate refuses; the text is the refusal's name."""


def fits(n):
    return LOW <= n <= TOP


def sub(a, b):
    """`a - b` as the crate's fraction subtracts: refused where a step of it leaves a sign and 127 bits."""
    a, b = Fraction(a), Fraction(b)
    if b.numerator == LOW:
        raise Refusal("Overflow")
    if b == 0:
        return a
    if a == 0:
        return -b
    if a.denominator == 1 and b.denominator == 1:
        if not fits(a.numerator - b.numerator):
            raise Refusal("Overflow")
        return a - b
    g = gcd(a.denominator, b.denominator)
    x, y = a.numerator * (b.denominator // g), -b.numerator * (a.denominator // g)
    if not (fits(x) and fits(y) and fits(x + y) and fits(a.denominator * (b.denominator // g))):
        raise Refusal("Overflow")
    return a - b


def decide(scores, above=None, at_least=None, margin=0):
    """(options, best, tied, gap): the options within the margin of the best, or none where the best fails."""
    scores, margin = [Fraction(s) for s in scores], Fraction(margin)
    if margin < 0 or len(scores) > MAX_OPTIONS:
        raise Refusal("OutsideDomain")
    if not scores:
        return 0, None, (), None
    best = max(scores)
    if (above is not None and not best > above) or (at_least is not None and not best >= at_least):
        return len(scores), best, (), None
    if margin != 0:
        sub(best, margin)
    tied = tuple(i for i, s in enumerate(scores) if best - s <= margin)
    rest = [s for s in scores if best - s > margin]
    gap = sub(best, max(rest)) if rest else None
    return len(scores), best, tied, gap


def scale(claims, seats):
    """The claims as whole numbers over their common denominator, and their total."""
    claims = [Fraction(c) for c in claims]
    if len(claims) > MAX_CLAIMS or seats > MAX_SEATS or any(c < 0 for c in claims):
        raise Refusal("OutsideDomain")
    common = 1
    for c in claims:
        common = common * c.denominator // gcd(common, c.denominator)
    whole = [int(c * common) for c in claims]
    if common > MAX_TOTAL or sum(whole) > MAX_TOTAL:
        raise Refusal("Overflow")
    if sum(whole) == 0 and seats > 0:
        raise Refusal("OutsideDomain")
    return whole, sum(whole)


def rank(method, c, k):
    """`c / D(k)` as a key that orders as the value does, with Balinski and Young's divisors: `k + 1` (Jefferson),
    `k + 1/2` (Webster), `k` (Adams), `2k(k + 1)/(2k + 1)` (Dean) and `sqrt(k(k + 1))` (Huntington), the last by its
    square, which orders as it does. Where `D(0)` is 0 the key is `(1, c)`, their convention that `p/0 > q/0` for
    `p > q`; every other key is `(0, a fraction)`, and a claim of 0 is 0."""
    if c == 0:
        return 0, Fraction(0)
    if method == "jefferson":
        return 0, Fraction(c, k + 1)
    if method == "webster":
        return 0, Fraction(2 * c, 2 * k + 1)
    if k == 0:
        return 1, c
    if method == "adams":
        return 0, Fraction(c, k)
    if method == "dean":
        return 0, Fraction(c * (2 * k + 1), 2 * k * (k + 1))
    return 0, Fraction(c * c, k * (k + 1))


def fair(claims, seats, method, answer):
    """Whether `answer` is a fair answer, by the definition and nothing else."""
    whole, total = scale(claims, seats)
    if len(answer) != len(whole) or sum(answer) != seats or any(a < 0 for a in answer):
        return False
    if seats == 0:
        return True
    if method == "hamilton":
        floors = [c * seats // total for c in whole]
        left = [c * seats % total for c in whole]
        if any(a not in (f, f + 1) for a, f in zip(answer, floors)):
            return False
        down = [r for r, a, f in zip(left, answer, floors) if a == f]
        up = [r for r, a, f in zip(left, answer, floors) if a == f + 1]
        return not down or not up or max(down) <= min(up)
    most = max(rank(method, c, a) for c, a in zip(whole, answer))
    least = min(rank(method, c, a - 1) for c, a in zip(whole, answer) if a >= 1)
    return most <= least


def vectors(n, total):
    """Every list of `n` counts that sum to `total`."""
    if n == 0:
        if total == 0:
            yield ()
        return
    for first in range(total + 1):
        for rest in vectors(n - 1, total - first):
            yield (first,) + rest


def answers(claims, seats, method):
    """Every fair answer, as a set of tuples."""
    return {a for a in vectors(len(claims), seats) if fair(claims, seats, method, a)}


def stands_for(sure, tied, open):
    """The set a compact value stands for: `sure`, and one seat more for each of `open` of the tied."""
    return {tuple(s + (i in chosen) for i, s in enumerate(sure)) for chosen in map(set, combinations(tied, open))}


def shares(claims, seats, method):
    """(sure, tied, open): the seats above the level are sure; a level that does not fit whole is the tie."""
    whole, total = scale(claims, seats)
    sure = [0] * len(whole)
    if seats == 0:
        return tuple(sure), (), 0
    if method == "hamilton":
        sure = [c * seats // total for c in whole]
        asks = [(Fraction(c * seats % total), i) for i, c in enumerate(whole)]
    else:
        asks = [(rank(method, c, k), i) for i, c in enumerate(whole) if c > 0 for k in range(seats)]
    left = seats - sum(sure)
    if left == 0:
        return tuple(sure), (), 0
    level = sorted((v for v, _ in asks), reverse=True)[left - 1]
    for v, i in asks:
        sure[i] += v > level
    at = sorted(i for v, i in asks if v == level)
    left = seats - sum(sure)
    if left == len(at):
        for i in at:
            sure[i] += 1
        return tuple(sure), (), 0
    return tuple(sure), tuple(at), left


def fraction(x):
    return "none" if x is None else str(Fraction(x))


def items(xs):
    return " ".join(str(x) for x in xs) or "none"


def text_decision(above, at_least, margin, options, best, tied, gap):
    verdict = ("nothing", "chosen", "tied")[min(len(tied), 2)]
    return (f"pick-decision\nabove {fraction(above)}\nat-least {fraction(at_least)}\nmargin {fraction(margin)}\n"
            f"options {options}\nbest {fraction(best)}\nverdict {verdict}\ntied {items(tied)}\ngap {fraction(gap)}\n")


def text_shares(method, seats, sure, tied, open):
    return f"pick-shares\nmethod {method}\nseats {seats}\nsure {items(sure)}\ntied {items(tied)}\nopen {open}\n"


def digest(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()
