"""A plain reference for fastwsp.measure.sample, on Python's own integers and fractions and the standard library alone.

It is written from the published rules of the module and shares no code with it: the nine rules of a sample quantile
with the end rule, its check by counting, the limits for a share of an endless pool found by a plain search over the
grid, the exact "at least", the check of a claimed pair, and the canonical bytes with their strict reading.
tests/test_sample.py compares the built package with it. A refusal is the exception Refused, carrying the kind of the
library's refusal and the field that kind carries: the operation of OutsideDomain and Overflow, the budget of
BudgetSpent.
"""
import hashlib
from fractions import Fraction
from math import comb

I128_MIN, I128_MAX = -(1 << 127), (1 << 127) - 1
U64_MAX = (1 << 64) - 1
MAX_LIMBS = 4096
MAX_BITS = 64
QUANTILE = "sample quantile"
PROPORTION = "sample proportion"


class Refused(Exception):
    """A refusal: its kind (OutsideDomain, BudgetSpent, Overflow) and the field that kind carries."""

    def __init__(self, kind, detail=None):
        super().__init__(kind, detail)
        self.kind, self.detail = kind, detail


def fits(q):
    """Whether a fraction is one the library's Rational holds: both parts within i128, in lowest terms."""
    return I128_MIN <= q.numerator <= I128_MAX and q.denominator <= I128_MAX


def floor_of(q):
    return q.numerator // q.denominator


def place(n, p, rule):
    """The rule's table with the end rule: (lower index, upper index, weight), each index 1-based."""
    shift = {1: Fraction(0), 2: Fraction(0), 3: Fraction(-1, 2), 4: Fraction(0), 5: Fraction(1, 2), 6: p, 7: 1 - p,
             8: (p + 1) / 3, 9: p / 4 + Fraction(3, 8)}[rule]
    h = n * p + shift
    j = floor_of(h)
    g = h - j
    if rule == 1:
        weight = Fraction(0) if g == 0 else Fraction(1)
    elif rule == 2:
        weight = Fraction(1, 2) if g == 0 else Fraction(1)
    elif rule == 3:
        weight = Fraction(0) if g == 0 and j % 2 == 0 else Fraction(1)
    else:
        weight = g
    return min(max(j, 1), n), min(max(j + 1, 1), n), weight


def quantile(values, p, rule):
    """(rule, p, count, lower index, upper index, weight, lower, upper, value), or Refused in the stated order."""
    if not 1 <= rule <= 9:
        raise Refused("OutsideDomain", QUANTILE)
    if not 0 <= p <= 1:
        raise Refused("OutsideDomain", QUANTILE)
    if not values:
        raise Refused("OutsideDomain", QUANTILE)
    if any(values[i] > values[i + 1] for i in range(len(values) - 1)):
        raise Refused("OutsideDomain", QUANTILE)
    n = len(values)
    lo, hi, weight = place(n, p, rule)
    lower, upper = values[lo - 1], values[hi - 1]
    value = (1 - weight) * lower + weight * upper
    if not (fits(weight) and fits(value)):
        raise Refused("Overflow", QUANTILE)
    return (rule, p, n, lo, hi, weight, lower, upper, value)


def check_quantile(sample, claim):
    """Whether a claim is the quantile of the sample, the sample in any order, judged by counting alone."""
    rule, p, count, lo, hi, weight, lower, upper, value = claim
    if count != len(sample) or count < 1 or not 1 <= rule <= 9 or not 0 <= p <= 1:
        return False
    for index, member in ((lo, lower), (hi, upper)):
        if not sum(1 for s in sample if s < member) < index <= sum(1 for s in sample if s <= member):
            return False
    if place(count, p, rule) != (lo, hi, weight):
        return False
    return (1 - weight) * lower + weight * upper == value


def up(n, x, t):
    """P(X >= x) for X the count of n trials of share t."""
    return sum(comb(n, i) * t**i * (1 - t) ** (n - i) for i in range(x, n + 1))


def down(n, x, t):
    """P(X <= x) for X the count of n trials of share t."""
    return sum(comb(n, i) * t**i * (1 - t) ** (n - i) for i in range(0, x + 1))


def _limbs(j, n):
    return -(-(j * n) // 64) + 3


def _proportion_domain(x, n, alpha):
    if x > n:
        raise Refused("OutsideDomain", PROPORTION)
    if not 0 < alpha < 1:
        raise Refused("OutsideDomain", PROPORTION)


def _budget(budget):
    if not 1 <= budget <= MAX_LIMBS:
        raise Refused("OutsideDomain", "wide budget")


def proportion(x, n, alpha, bits=16, budget=64):
    """(x, n, alpha, bits reached, lower, upper), each end found by a plain search over the grid of the bits reached."""
    _proportion_domain(x, n, alpha)
    if not 1 <= bits <= MAX_BITS:
        raise Refused("OutsideDomain", PROPORTION)
    _budget(budget)
    reached = bits if n == 0 else min(bits, max((j for j in range(0, bits + 1) if _limbs(j, n) <= budget), default=0))
    if reached == 0:
        raise Refused("BudgetSpent", budget)
    step = Fraction(1, 1 << reached)
    half = alpha / 2
    if x == 0:
        lower = Fraction(0)
    else:  # the largest grid point with up <= alpha/2: a search from the top, as plain as it can be written
        a, b = 0, (1 << reached) - 1  # up(0) = 0 holds; up(1) = 1 does not
        while a < b:
            mid = (a + b + 1) // 2
            if up(n, x, mid * step) <= half:
                a = mid
            else:
                b = mid - 1
        lower = a * step
    if x == n:
        upper = Fraction(1)
    else:  # the smallest grid point with down <= alpha/2
        a, b = 1, 1 << reached
        while a < b:
            mid = (a + b) // 2
            if down(n, x, mid * step) <= half:
                b = mid
            else:
                a = mid + 1
        upper = a * step
    return (x, n, alpha, reached, lower, upper)


def proportion_at_least(x, n, alpha, share):
    """Whether share <= L, decided exactly (the budget is the caller's; here every decision is made)."""
    _proportion_domain(x, n, alpha)
    if not 0 <= share <= 1:
        raise Refused("OutsideDomain", PROPORTION)
    return share == 0 or (x >= 1 and up(n, x, share) <= alpha / 2)


def check_proportion(claim):
    """Whether a claimed pair is the enclosure on its grid: the domain, the grid, then the four inequalities."""
    x, n, alpha, bits, lower, upper = claim
    if x > n or not 0 < alpha < 1 or not 0 <= bits <= MAX_BITS:
        return False
    step = Fraction(1, 1 << bits)
    for end in (lower, upper):
        if not 0 <= end <= 1 or (end / step).denominator != 1:
            return False
    half = alpha / 2
    if x == 0:
        if lower != 0:
            return False
    elif not (up(n, x, lower) <= half and lower + step <= 1 and up(n, x, lower + step) > half):
        return False
    if x == n:
        return upper == 1
    return down(n, x, upper) <= half and upper - step >= 0 and down(n, x, upper - step) > half


def _rational(q):
    return q.numerator.to_bytes(16, "little", signed=True) + q.denominator.to_bytes(16, "little", signed=True)


def _line(text):
    line = text + " " * ((-(len(text) + 1)) % 8) + "\n"
    return line.encode("ascii")


def quantile_bytes(claim):
    rule, p, count, lo, hi, weight, lower, upper, value = claim
    head = _line(f"sample quantile {rule}") + b"".join(v.to_bytes(8, "little") for v in (count, lo, hi))
    return head + b"".join(_rational(q) for q in (p, weight, lower, upper, value))


def proportion_bytes(claim):
    x, n, alpha, bits, lower, upper = claim
    head = _line(f"sample proportion {bits}") + x.to_bytes(8, "little") + n.to_bytes(8, "little")
    return head + b"".join(_rational(q) for q in (alpha, lower, upper))


def digest(data):
    return hashlib.sha256(data).hexdigest()


def _read_rational(data, operation):
    num = int.from_bytes(data[:16], "little", signed=True)
    den = int.from_bytes(data[16:32], "little", signed=True)
    q = Fraction(num, den) if den >= 1 else None
    if q is None or q.numerator != num or q.denominator != den:
        raise Refused("OutsideDomain", operation)
    return q


def read_quantile(data):
    operation = "reading a sample quantile"
    if len(data) != 208:
        raise Refused("OutsideDomain", operation)
    rules = {_line(f"sample quantile {r}"): r for r in range(1, 10)}
    rule = rules.get(bytes(data[:24]))
    if rule is None:
        raise Refused("OutsideDomain", operation)
    count, lo, hi = (int.from_bytes(data[24 + 8 * i:32 + 8 * i], "little") for i in range(3))
    p, weight, lower, upper, value = (_read_rational(data[48 + 32 * i:80 + 32 * i], operation) for i in range(5))
    return (rule, p, count, lo, hi, weight, lower, upper, value)


def read_proportion(data):
    operation = "reading a sample proportion"
    if len(data) != 136:
        raise Refused("OutsideDomain", operation)
    lines = {_line(f"sample proportion {b}"): b for b in range(0, MAX_BITS + 1)}
    bits = lines.get(bytes(data[:24]))
    if bits is None:
        raise Refused("OutsideDomain", operation)
    x, n = int.from_bytes(data[24:32], "little"), int.from_bytes(data[32:40], "little")
    alpha, lower, upper = (_read_rational(data[40 + 32 * i:72 + 32 * i], operation) for i in range(3))
    return (x, n, alpha, bits, lower, upper)
