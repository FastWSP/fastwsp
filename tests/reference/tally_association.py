"""A plain reference for the association ratio of `fastwsp.ground.tally`: the slow, obvious method, standard library only.

Written from the laws as the design states them, apart from the crate and apart from the other references of this
folder: nothing here is taken from their code, and nothing here is fast. An association is five whole numbers,
`(pair, first, second, tokens, reach)`; marks are a list of texts and `None`, a `None` being a cut. The counts are
counted again from the marks by two plain loops, the ratio is a `Fraction`, and the order and the threshold are
compared by products of whole numbers. The method's enclosure is defined by the fixed-point logarithm of another
capability, which the caller passes in as `log2`; whether two ends hold the value is decided apart from it, by a
ladder of exact powers of two of this file's own (`floor_units`), which gives the floor of the value in units of
2^-48 or says that it cannot.

    counts(marks, reach, first, second)            D-A on the marks: the four counts, or None if a word does not occur
    refusal(pair, first, second, tokens, reach)    the first rule of the domain that five numbers break, or None
    ratio(v), adjusted_ratio(v)                    the ratio c*n/(a*b) and the ratio over the reach, as Fractions
    order(left, right)                             -1, 0 or 1, by the adjusted ratios, compared by whole numbers
    exceeds(v, bits)                               c*n > 2^bits * a*b, by whole numbers
    reduce(v, adjusted)                            D-R in its order: (numerator numbers, denominator numbers)
    enclosure(log2, v, adjusted)                   D-E: the two ends in units of 2^-48, or None where pair is 0
    floor_units(q)                                 the floor of log2(q) * 2^48 for a positive Fraction q
    holds(v, adjusted, lower, upper)               whether lower <= log2 of the value <= upper, the ends in units
    encode(v), digest(v), decode(data)             the canonical bytes, their SHA-256, and the five numbers read back
"""
import functools
import hashlib
from fractions import Fraction
from math import gcd

PLACES = 48
UNIT = 1 << PLACES
MAX_REACH = 1024
U64 = (1 << 64) - 1
U32 = (1 << 32) - 1
I128_MAX = (1 << 127) - 1
FIELDS = ("reach", "pair", "first", "second", "tokens")
RECORD = b"tally-association"


def counts(marks, reach, first, second):
    """D-A counted from the marks: (pair, first, second, tokens), or None when either word does not occur."""
    tokens = [m for m in marks if m is not None]
    if first not in tokens or second not in tokens:
        return None
    pair = 0
    for i in range(len(marks)):
        if marks[i] != first or marks[i] is None:
            continue
        for j in range(i + 1, min(len(marks), i + reach + 1)):
            if marks[j] is None:
                break
            if marks[j] == second:
                pair += 1
    return pair, tokens.count(first), tokens.count(second), len(tokens)


def refusal(pair, first, second, tokens, reach):
    """The first rule of `new`'s domain that the five numbers break, in the order the design gives, or None."""
    if not 1 <= reach <= MAX_REACH:
        return "reach"
    if first < 1 or second < 1:
        return "a word that never occurs"
    if first > tokens or second > tokens:
        return "a word counted more often than there are tokens"
    if pair > reach * min(first, second):
        return "a pair counted more often than the reach allows"
    return None


def ratio(v):
    c, a, b, n, _ = v
    return Fraction(c * n, a * b)


def adjusted_ratio(v):
    return ratio(v) / v[4]


def order(left, right):
    """-1, 0 or 1 as c*n/(r*a*b) of `left` is below, equal to or above that of `right`, by two products."""
    c, a, b, n, r = left
    d, e, f, m, s = right
    x, y = c * n * s * e * f, d * m * r * a * b
    return (x > y) - (x < y)


def exceeds(v, bits):
    """Whether c*n > 2^bits * a*b, in whole numbers alone. Every count is below 2^64, so both products are below
    2^128: past 200 bits either way the shift alone decides, and the number is not built."""
    c, a, b, n, _ = v
    if bits > 200:
        return False
    if bits < -200:
        return c * n > 0
    if bits >= 0:
        return c * n > (a * b << bits)
    return (c * n << -bits) > a * b


def reduce(v, adjusted):
    """D-R: (c, n) reduced against (a, b) and, for the adjusted ratio, r, pair by pair in the design's order."""
    c, a, b, n, r = v
    top, bottom = [c, n], [a, b] + ([r] if adjusted else [])
    for i in range(2):
        for j in range(len(bottom)):
            g = gcd(top[i], bottom[j])
            top[i], bottom[j] = top[i] // g, bottom[j] // g
    return top, bottom


def power(m):
    """e when the whole number m >= 1 is 2^e, else None."""
    return m.bit_length() - 1 if m & (m - 1) == 0 else None


def term(log2, m):
    """D-E's term of one reduced number, (low, high) in units."""
    e = power(m)
    if e is not None:
        return e * UNIT, e * UNIT
    low = log2(m, PLACES)
    return low - 1, low + 3


def enclosure(log2, v, adjusted):
    """D-E: (lower, upper) in units of 2^-48, or None where the pair is 0 (no logarithm)."""
    if v[0] == 0:
        return None
    top, bottom = reduce(v, adjusted)
    tops = [term(log2, m) for m in top]
    bottoms = [term(log2, m) for m in bottom]
    lower = sum(t[0] for t in tops) - sum(t[1] for t in bottoms)
    upper = sum(t[1] for t in tops) - sum(t[0] for t in bottoms)
    return lower, upper


def _halve(x):
    return x >> 1, -((-x) >> 1)


@functools.lru_cache(maxsize=None)
def floor_units(q, precision=256):
    """The floor of log2(q) * 2^48 for a positive Fraction q, exactly, or ValueError where the ladder cannot tell.

    q = 2^e * x with x in [1, 2). The bits of log2(x) are read by squaring x 48 times, a bit being 1 when the square
    reaches 2, which is then halved. x is carried as two whole numbers lo <= x * 2^precision <= hi, every square and
    every halving rounded down in lo and up in hi, so a bit is decided only where both agree."""
    q = Fraction(q)
    if q <= 0:
        raise ValueError("not positive")
    p, d = q.numerator, q.denominator
    e = p.bit_length() - d.bit_length()
    if Fraction(p, d) < Fraction(2) ** e:
        e -= 1
    num, den = (p << precision, d << e) if e >= 0 else (p << (precision - e), d)
    lo, hi = num // den, -((-num) // den)
    one, two = 1 << precision, 2 << precision
    if lo < one or hi > two:
        raise ValueError("mantissa out of [1, 2)")
    bits = 0
    for _ in range(PLACES):
        lo, hi = (lo * lo) >> precision, -((-(hi * hi)) >> precision)
        bits <<= 1
        if lo >= two:
            bits |= 1
            lo, hi = lo >> 1, -((-hi) >> 1)
        elif hi >= two:
            raise ValueError("undecided")
    return e * UNIT + bits


def holds(v, adjusted, lower, upper):
    """Whether lower <= log2(ratio, or ratio / reach) <= upper, the two ends whole numbers of units of 2^-48."""
    q = adjusted_ratio(v) if adjusted else ratio(v)
    if q == 0:
        return False
    if q.denominator == 1 and power(q.numerator) is not None:
        point = power(q.numerator) * UNIT
        return lower <= point <= upper
    if q.numerator == 1 and power(q.denominator) is not None:
        point = -power(q.denominator) * UNIT
        return lower <= point <= upper
    f = floor_units(q)
    # The value is not a whole number of units (log2 of a rational that is not a power of two is irrational).
    return lower <= f and f + 1 <= upper


def field(name, value):
    value = value if isinstance(value, bytes) else str(value).encode()
    return name.encode() + b" " + str(len(value)).encode() + b"\n" + value + b"\n"


def encode(v):
    c, a, b, n, r = v
    return field("record", RECORD) + b"".join(field(k, x) for k, x in zip(FIELDS, (r, c, a, b, n)))


def digest(v):
    return hashlib.sha256(encode(v)).hexdigest()


def decode(data):
    """The five numbers, if `data` is exactly the canonical bytes of five numbers `new` takes; else None."""
    rest, out = bytes(data), []
    for _ in range(1 + len(FIELDS)):
        head, sep, rest = rest.partition(b"\n")
        if not sep:
            return None
        name, sp, length = head.partition(b" ")
        if not sp or not length.isdigit() or not all(48 <= ch <= 57 for ch in length):
            return None
        k = int(length)
        if len(rest) < k + 1 or rest[k:k + 1] != b"\n":
            return None
        out.append((name, rest[:k]))
        rest = rest[k + 1:]
    if rest:
        return None
    if out[0] != (b"record", RECORD):
        return None
    numbers = []
    for (name, value), want, top in zip(out[1:], FIELDS, (U32, U64, U64, U64, U64)):
        if name != want.encode() or not value or not all(48 <= ch <= 57 for ch in value):
            return None
        if len(value) > 1 and value[:1] == b"0":
            return None
        x = int(value)
        if x > top:
            return None
        numbers.append(x)
    r, c, a, b, n = numbers
    v = (c, a, b, n, r)
    if refusal(*v) is not None or encode(v) != bytes(data):
        return None
    return v


def domain(tokens_max, reach_max):
    """Every five numbers `new` takes with tokens <= tokens_max and reach <= reach_max."""
    out = []
    for r in range(1, reach_max + 1):
        for n in range(1, tokens_max + 1):
            for a in range(1, n + 1):
                for b in range(1, n + 1):
                    for c in range(0, r * min(a, b) + 1):
                        out.append((c, a, b, n, r))
    return out
