"""A plain reference for fastwsp.ground.wide, on Python's own integers and the standard library alone.

It is written from the published rules of the module and shares no code with it: the canonical bytes and their strict
reading, the long division by digits with its two counts, Euclidean division, the greatest common divisor, the two
checks by multiplication, the budget of a result, the two text grammars, the floor of a square root by bisection with
its check, and the nearest double to a fraction by its definition with its check. tests/test_wide.py compares the
built package with it. A refusal is the exception Refused, carrying the kind of the library's refusal and the field that
kind carries: the operation of OutsideDomain and Overflow, the budget of BudgetSpent.
"""
import hashlib
import math
import re
import struct
from fractions import Fraction
from math import gcd as _gcd

MAX_LIMBS = 4096
MAX_DIGITS = 262_144
WORKING_LIMBS = 2 * MAX_LIMBS  # what a part of a fraction may hold as written, before the fraction is reduced
_WHOLE = re.compile(r"-?[0-9]+", re.ASCII)
_RATIONAL = re.compile(r"(-?)([0-9]+)(?:/([0-9]+)|\.([0-9]+))?", re.ASCII)
_COUNT = re.compile(r"0|[1-9][0-9]*", re.ASCII)


class Refused(Exception):
    """A refusal: its kind (OutsideDomain, BudgetSpent, GrammarError, Overflow) and the field that kind carries."""

    def __init__(self, kind, detail=None):
        super().__init__(kind, detail)
        self.kind, self.detail = kind, detail


def budget_of(budget):
    """The budget, where it is one of 1 to 4,096 limbs."""
    if not 1 <= budget <= MAX_LIMBS:
        raise Refused("OutsideDomain", "wide budget")
    return budget


def limbs(n):
    """The 64-bit limbs of the magnitude of n, the least significant first; none for zero."""
    n, out = abs(n), []
    while n:
        out.append(n & (2**64 - 1))
        n >>= 64
    return out


def held(n, budget):
    """n, where its magnitude holds no more limbs than the budget."""
    if len(limbs(n)) > budget:
        raise Refused("BudgetSpent", budget)
    return n


# ---- canonical bytes ----

def _line(*words):
    text = " ".join(words)
    return (text + " " * (-(len(text) + 1) % 8) + "\n").encode("ascii")


def _words(magnitude):
    return b"".join(limb.to_bytes(8, "little") for limb in limbs(magnitude))


def _sign(n):
    return "0" if n == 0 else "-" if n < 0 else "+"


def integer_bytes(n):
    """The canonical bytes of a whole number."""
    return _line("wide", "integer", _sign(n), str(len(limbs(n)))) + _words(n)


def rational_bytes(p, q):
    """The canonical bytes of the fraction p/q, which is given in lowest terms with q positive."""
    return _line("wide", "rational", _sign(p), str(len(limbs(p))), str(len(limbs(q)))) + _words(p) + _words(q)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def _head(data, kind, counts, operation):
    """The sign and the limb counts of the line, and the bytes after it."""
    end = data.find(b"\n")
    refusal = Refused("OutsideDomain", operation)
    if end < 0:
        raise refusal
    try:
        words = data[:end].decode("ascii").split()
    except UnicodeDecodeError:
        raise refusal from None
    if len(words) != 3 + counts or words[:2] != ["wide", kind] or words[2] not in ("-", "0", "+"):
        raise refusal
    if not all(_COUNT.fullmatch(w) for w in words[3:]):
        raise refusal
    sizes = [int(w) for w in words[3:]]
    if any(size > MAX_LIMBS for size in sizes):
        raise refusal
    body = data[end + 1:]
    if len(body) != 8 * sum(sizes):
        raise refusal
    return words[2], sizes, body


def _number(body):
    return int.from_bytes(body, "little")


def read_integer(data, budget):
    """The whole number the bytes hold, read strictly: first the budget, then the bytes, then the budget's room."""
    budget_of(budget)
    operation = "reading a wide integer"
    sign, (count,), body = _head(data, "integer", 1, operation)
    n = _number(body) * (-1 if sign == "-" else 1)
    if integer_bytes(n) != data:
        raise Refused("OutsideDomain", operation)
    return held(n, budget)


def read_rational(data, budget):
    """The fraction the bytes hold, read strictly, as (numerator, denominator)."""
    budget_of(budget)
    operation = "reading a wide rational"
    sign, (n, d), body = _head(data, "rational", 2, operation)
    p, q = _number(body[:8 * n]) * (-1 if sign == "-" else 1), _number(body[8 * n:])
    if q < 1 or _gcd(p, q) != 1 or rational_bytes(p, q) != data:
        raise Refused("OutsideDomain", operation)
    held(p, budget)
    held(q, budget)
    return p, q


# ---- long division by digits ----

def _strip(digits):
    digits = list(digits)
    while digits and digits[-1] == 0:
        digits.pop()
    return digits


def _short(digits, by, base):
    """The digits divided by one digit: the quotient's digits (as long as the input) and the remainder."""
    out, rest = [0] * len(digits), 0
    for i in range(len(digits) - 1, -1, -1):
        out[i], rest = divmod(rest * base + digits[i], by)
    return out, rest


def _times(digits, by, base, length):
    out, carry = [], 0
    for digit in digits:
        carry, low = divmod(digit * by + carry, base)
        out.append(low)
    while len(out) < length:
        out.append(carry)
        carry = 0
    assert carry == 0 and len(out) == length
    return out


def divide_digits(dividend, divisor, bits):
    """The quotient and remainder of two digit lists of base 2^bits (least significant digit first), with the number
    of times an estimated digit was lowered before the subtraction (corrections) and after it (add-backs)."""
    if not 1 <= bits <= 64:
        raise Refused("OutsideDomain", "digit division")
    if len(dividend) > MAX_DIGITS or len(divisor) > MAX_DIGITS:
        raise Refused("BudgetSpent", MAX_DIGITS)
    base = 1 << bits
    if any(not 0 <= digit < base for digit in list(dividend) + list(divisor)):
        raise Refused("OutsideDomain", "digit division")
    u, v = _strip(dividend), _strip(divisor)
    if not v:
        raise Refused("OutsideDomain", "digit division")
    n = len(v)
    if len(u) < n:
        return [], u, 0, 0
    if n == 1:
        quotient, rest = _short(u, v[0], base)
        return _strip(quotient), _strip([rest]), 0, 0
    m = len(u) - n
    scale = base // (v[-1] + 1)
    u, v = _times(u, scale, base, m + n + 1), _times(v, scale, base, n)
    quotient, corrections, add_backs = [0] * (m + 1), 0, 0
    for j in range(m, -1, -1):
        estimate, rest = divmod(u[j + n] * base + u[j + n - 1], v[n - 1])
        while estimate >= base or estimate * v[n - 2] > rest * base + u[j + n - 2]:
            estimate -= 1
            rest += v[n - 1]
            corrections += 1
            if rest >= base:
                break
        carry = borrow = 0
        for i in range(n):
            carry, low = divmod(estimate * v[i] + carry, base)
            digit = u[j + i] - low - borrow
            borrow = 1 if digit < 0 else 0
            u[j + i] = digit + base * borrow
        digit = u[j + n] - carry - borrow
        negative = digit < 0
        u[j + n] = digit + base if negative else digit
        while negative:
            carry = 0
            for i in range(n):
                carry, u[j + i] = divmod(u[j + i] + v[i] + carry, base)
            carry, u[j + n] = divmod(u[j + n] + carry, base)
            estimate -= 1
            add_backs += 1
            negative = carry == 0
        quotient[j] = estimate
    remainder, rest = _short(u[:n], scale, base)
    assert rest == 0
    return _strip(quotient), _strip(remainder), corrections, add_backs


def digits_of(n, bits):
    """The digits of a number that is not negative, in base 2^bits, the least significant first."""
    out = []
    while n:
        out.append(n & ((1 << bits) - 1))
        n >>= bits
    return out


def number_of(digits, bits):
    return sum(digit << (bits * i) for i, digit in enumerate(digits))


# ---- whole numbers ----

def div_rem(n, d, budget=MAX_LIMBS):
    """The Euclidean quotient and remainder: n = q d + r with 0 <= r < |d|."""
    if d == 0:
        raise Refused("OutsideDomain", "wide division")
    r = n % abs(d)
    return held((n - r) // d, budget), held(r, budget)


def gcd(a, b):
    """The greatest common divisor, never negative; gcd(0, 0) is 0."""
    return _gcd(a, b)


def check_division(n, d, q, r):
    """Whether q and r are the Euclidean quotient and remainder of n by d: the sign and the range of the remainder
    first, then one product and one sum, with no budget on either, so that nothing but a divisor of zero is
    refused."""
    if d == 0:
        raise Refused("OutsideDomain", "wide division")
    if r < 0 or r >= abs(d):
        return False
    return q * d + r == n


def check_fraction(p, q, numerator, denominator):
    """Whether numerator/denominator is the value of p/q, by the two cross products, with no budget on either, so
    that nothing but a denominator of zero is refused."""
    if q == 0:
        raise Refused("OutsideDomain", "wide rational")
    return p * denominator == numerator * q


# ---- fractions ----

def fraction(p, q, budget):
    """p/q in lowest terms with a positive denominator, where each part holds no more limbs than the budget."""
    budget_of(budget)
    if q == 0:
        raise Refused("OutsideDomain", "wide rational")
    value = Fraction(p, q)
    held(value.numerator, budget)
    held(value.denominator, budget)
    return value


def combine(operation, x, x_budget, y, y_budget):
    """The sum, difference, product or quotient of two fractions and its budget, the smaller of the two; refused
    only where a part of the reduced result holds more limbs than that."""
    budget = min(x_budget, y_budget)
    if operation == "/" and y == 0:
        raise Refused("OutsideDomain", "wide rational")
    value = {"+": lambda: x + y, "-": lambda: x - y, "*": lambda: x * y, "/": lambda: x / y}[operation]()
    held(value.numerator, budget)
    held(value.denominator, budget)
    return value, budget


# ---- text ----

def parse_integer(text, budget):
    """A whole number from its text: an optional minus sign and then ASCII digits, nothing else."""
    budget_of(budget)
    if not _WHOLE.fullmatch(text):
        raise Refused("GrammarError", f'"{text}" is not a whole number')
    return held(int(text), budget)


def parse_rational(text, budget):
    """A fraction from its text: a whole number, p/q, or a decimal, in ASCII digits. A zero denominator is refused
    first, then a part that as written holds more than 8,192 limbs, then a reduced part past the budget."""
    budget_of(budget)
    match = _RATIONAL.fullmatch(text)
    if not match:
        raise Refused("GrammarError", f'"{text}" is not a rational number')
    minus, whole, under, places = match.groups()
    if under is not None:
        p, q = int(whole), int(under)
    elif places is not None:
        p, q = int(whole + places), 10 ** len(places)
    else:
        p, q = int(whole), 1
    if q == 0:
        raise Refused("OutsideDomain", "wide rational")
    held(p, WORKING_LIMBS)
    held(q, WORKING_LIMBS)
    return fraction(-p if minus else p, q, budget)


# ---- the floor of a square root ----

ROOT = "a wide square root"


def root_by_bisection(n):
    """The largest s with s·s <= n, by a plain bisection: lo·lo <= n < hi·hi throughout."""
    lo, hi = 0, 1 << ((n.bit_length() + 1) // 2 + 1)
    while hi - lo > 1:
        mid = (lo + hi) // 2
        if mid * mid <= n:
            lo = mid
        else:
            hi = mid
    return lo


def is_floor_root(n, s):
    """Whether s is the floor of the square root of n, by the definition: s >= 0 and s·s <= n < (s + 1)·(s + 1)."""
    return s >= 0 and s * s <= n < (s + 1) * (s + 1)


def sqrt_rem(n, budget=MAX_LIMBS):
    """The root s and the remainder n - s·s, each at n's budget; a negative n is refused. The root is found by the
    bisection, so this is for numbers of a few thousand bits; a larger root is held to is_floor_root."""
    if n < 0:
        raise Refused("OutsideDomain", ROOT)
    s = root_by_bisection(n)
    return held(s, budget), held(n - s * s, budget)


def check_root(n, root, remainder):
    """The check of a claimed root and remainder, in its order: a negative n is refused; false for a negative root or
    remainder, for a root of more bits than half those of n, rounded up, and for a remainder above twice the root;
    then true exactly where root·root + remainder is n. It never refuses a number that is not negative."""
    if n < 0:
        raise Refused("OutsideDomain", ROOT)
    if root < 0 or remainder < 0 or root.bit_length() > (n.bit_length() + 1) // 2 or remainder > 2 * root:
        return False
    return root * root + remainder == n


# ---- the nearest 64-bit float ----

NEAREST = "the nearest float"
LARGEST = 0x7FEFFFFFFFFFFFFF  # the bits of the largest finite double
TWO_1024 = Fraction(2**1024)  # the double after the largest, the exponent unbounded: significand 2^52, even
OVERFLOW_AT = Fraction(2**1024 - 2**970)  # the midpoint of the largest double and 2^1024: the least magnitude refused


def bits_of(d):
    """The 64-bit encoding of a double."""
    return struct.unpack("<Q", struct.pack("<d", d))[0]


def double_of(b):
    """The double of a 64-bit encoding."""
    return struct.unpack("<d", struct.pack("<Q", b))[0]


def _below(a):
    """The largest double g with g <= a, for a Fraction 0 <= a < 2^1024. A candidate is formed on whole numbers by
    truncation and then held to the definition: moved by math.nextafter until g <= a < the next double."""
    if a < Fraction(1, 2**1074):
        return 0.0
    p, q = a.numerator, a.denominator
    e = p.bit_length() - q.bit_length()
    if Fraction(2) ** e > a:
        e -= 1
    shift = max(e, -1022) - 52
    m = (p << -shift) // q if shift < 0 else p // (q << shift)
    g = math.ldexp(float(m), shift)
    while Fraction(g) > a:
        g = math.nextafter(g, 0.0)
    while True:
        up = math.nextafter(g, math.inf)
        if up == math.inf or Fraction(up) > a:
            return g
        g = up


def nearest(p, q=1):
    """The double nearest to p/q by the definition: the two doubles either side of |p/q| compared with it as
    Fractions, the nearer taken and a tie to the one whose bits are even, the subnormals among them and 2^1024 past
    the largest; p/q's sign kept, a zero result included; 0 gives +0.0. Refused with Overflow where the nearer, or
    the even at a tie, is 2^1024."""
    if q == 0:
        raise Refused("OutsideDomain", "wide rational")
    x = Fraction(p, q)
    if x == 0:
        return 0.0
    a = abs(x)
    if a >= TWO_1024:
        raise Refused("Overflow", NEAREST)
    g = _below(a)
    up = math.nextafter(g, math.inf)
    upper = TWO_1024 if up == math.inf else Fraction(up)
    down, rise = a - Fraction(g), upper - a
    if down < rise or (down == rise and bits_of(g) % 2 == 0):
        d = g
    else:
        d = up
    if d == math.inf:
        raise Refused("Overflow", NEAREST)
    return -d if x < 0 else d


def check_nearest(p, q, claimed):
    """The check of a claimed double, as its rule is stated: false for a NaN or an infinity; for 0, true exactly for
    the bits 0; false where the sign bit is not p/q's sign; then, g being |claimed| and lo and hi the midpoints to its
    neighbours (lo 0 for g = 0, and hi past the largest double halfway to 2^1024), true exactly where
    lo <= |p/q| <= hi, an end allowed only where the claimed bits are even. It never refuses."""
    if not math.isfinite(claimed):
        return False
    x, b = Fraction(p, q), bits_of(claimed)
    if x == 0:
        return b == 0
    if b >> 63 != (x < 0):
        return False
    g_bits = b & (2**63 - 1)
    g = Fraction(double_of(g_bits))
    lo = Fraction(0) if g_bits == 0 else (Fraction(double_of(g_bits - 1)) + g) / 2
    hi = (g + (TWO_1024 if g_bits == LARGEST else Fraction(double_of(g_bits + 1)))) / 2
    a = abs(x)
    if a < lo or a > hi:
        return False
    return b % 2 == 0 or lo < a < hi


# ---- a wide fraction as a double in a chosen direction, and a double as a wide fraction ----

ROUNDINGS = ("nearest_even", "floor", "ceiling", "towards_zero")
EDGES = ("refuse", "extended", "largest")
TINY = Fraction(1, 2**1074)  # the least subnormal double


def exact_of_bits(b):
    """The exact value of the double with the encoding b, from its three fields read by struct: the sign bit, the
    eleven bits of the exponent and the 52 of the fraction. Exponent 0 is the subnormals, f·2^-1074; exponent 2047 is
    not finite and is refused; otherwise (2^52 + f)·2^(exponent − 1075). -0.0 gives 0."""
    sign, exponent, f = b >> 63, (b >> 52) & 0x7FF, b & (2**52 - 1)
    if exponent == 0x7FF:
        raise Refused("OutsideDomain", "an exact float")
    if exponent == 0:
        value = Fraction(f, 2**1074)
    else:
        value = Fraction(2**52 + f) * Fraction(2) ** (exponent - 1075)
    return -value if sign else value


def from_f64(x, budget=64):
    """A double as its exact fraction, as the bindings read it: what is not a float is refused first (operation "a
    float"); then a budget outside 1 to 4,096; then NaN and the infinities; then a part past the budget."""
    if not isinstance(x, float):
        raise Refused("OutsideDomain", "a float")
    budget_of(budget)
    value = exact_of_bits(bits_of(x))
    held(value.numerator, budget)
    held(value.denominator, budget)
    return value


def is_double_value(c):
    """Whether the Fraction c is the exact value of some finite double, by a search of the encodings: the largest
    encoding of magnitude at or below |c|, found by bisection on the ordered encodings of the non-negative doubles."""
    a = abs(c)
    if a > exact_of_bits(LARGEST):
        return False
    lo, hi = 0, LARGEST
    while lo < hi:
        mid = (lo + hi + 1) // 2
        if exact_of_bits(mid) <= a:
            lo = mid
        else:
            hi = mid - 1
    return exact_of_bits(lo) == a


def _signed(d, v):
    """The double d (not below zero) with the sign of the Fraction v, read by its order alone."""
    return -d if v < 0 else d


def _rounding(word):
    if word not in ROUNDINGS:
        raise Refused("OutsideDomain", "a rounding")
    return word


def _edge(word):
    if word not in EDGES:
        raise Refused("OutsideDomain", "an edge")
    return word


def _neighbours(v):
    """For |v| <= the largest double: the largest double at or below v and the smallest at or above, each found from a
    candidate by math.nextafter and compared with v as Fractions; the two are one double where v is one, and a zero
    end takes the sign of v (+0.0 for 0)."""
    a = abs(v)
    g = _below(a)  # the largest double at or below |v|
    if Fraction(g) == a:
        low = high = g
    else:
        low, high = g, math.nextafter(g, math.inf)
    assert Fraction(low) <= a <= Fraction(high)
    if v < 0:
        low, high = -high, -low
    if v == 0:
        return 0.0, 0.0
    if low == 0:
        low = _signed(0.0, v)
    if high == 0:
        high = _signed(0.0, v)
    return low, high


MAX_DOUBLE = exact_of_bits(LARGEST)
PAST = "past the largest double"  # a result of the unbounded exponent beyond the largest finite double


def _unbounded(v, rounding):
    """The result of a direction with the exponent unbounded: a double where it is within the largest finite one,
    else PAST. Past the largest double the next value of the doubles' pattern is 2^1024, whose significand 2^52 is
    even."""
    a = abs(v)
    if a <= MAX_DOUBLE:
        low, high = _neighbours(v)
    else:
        low = _signed(math.inf, v) if a >= TWO_1024 else _signed(float(MAX_DOUBLE), v)
        high = _signed(math.inf, v)
        if v < 0:
            low, high = high, low
    # low and high: the two values either side of v, an infinity standing for the pattern's values past MAX
    if rounding == "towards_zero":
        rounding = "floor" if v >= 0 else "ceiling"
    if rounding == "floor":
        r = low
    elif rounding == "ceiling":
        r = high
    else:
        def value(d):
            return (TWO_1024 if d > 0 else -TWO_1024) if math.isinf(d) else Fraction(d)
        down, rise = v - value(low), value(high) - v
        if down < rise:
            r = low
        elif rise < down:
            r = high
        else:  # a tie: the even significand; 2^1024's is even, and so is a zero's
            def even(d):
                return True if math.isinf(d) else bits_of(d) % 2 == 0
            r = low if even(low) else high
    return PAST if math.isinf(r) else r


def to_f64(v, rounding="nearest_even", edge="refuse"):
    """The double the direction gives for the Fraction v with the exponent unbounded, then the edge where that is
    beyond the largest finite double: "refuse" refuses with Overflow; "largest" gives the largest double with the sign
    of v; "extended" gives ±∞ to nearest, and the directed modes read on the doubles with −∞ and +∞ added (floor the
    largest of them at or below v, ceiling the smallest at or above, towards zero the one of those two nearer zero)."""
    _rounding(rounding)
    _edge(edge)
    r = _unbounded(v, rounding)
    if r is not PAST:
        return r
    if edge == "refuse":
        raise Refused("Overflow", NEAREST)
    largest = _signed(float(MAX_DOUBLE), v)
    if edge == "largest":
        return largest
    if rounding == "nearest_even":
        return _signed(math.inf, v)
    floor = largest if v > 0 else -math.inf
    ceiling = math.inf if v > 0 else largest
    if rounding == "floor":
        return floor
    if rounding == "ceiling":
        return ceiling
    return floor if v >= 0 else ceiling


def enclose_f64(v, edge="refuse"):
    """(to_f64 towards −∞, to_f64 towards +∞) under the edge; "largest" is refused for every value."""
    _edge(edge)
    if edge == "largest":
        raise Refused("OutsideDomain", "an enclosure")
    return to_f64(v, "floor", edge), to_f64(v, "ceiling", edge)


def f64_of(r, rounding="nearest_even"):
    """The double of a Rational of i128 parts in a direction: never refused, as |r| <= 2^127."""
    return to_f64(Fraction(r), rounding, "refuse")


def check_f64(v, claimed, rounding="nearest_even", edge="refuse"):
    """True exactly when the claimed double has the bits of to_f64(v, rounding, edge): false where that is refused,
    and for a NaN. Only an unknown choice is refused."""
    _rounding(rounding)
    _edge(edge)
    try:
        r = to_f64(v, rounding, edge)
    except Refused:
        return False
    return bits_of(claimed) == bits_of(r)


def check_f64_exact(v, claimed, rounding="nearest_even", edge="refuse"):
    """True exactly when the Fraction claimed is the value of a finite double and equals the exact value of
    to_f64(v, rounding, edge): a zero claim matches either zero, an infinite result no claim."""
    _rounding(rounding)
    _edge(edge)
    try:
        r = to_f64(v, rounding, edge)
    except Refused:
        return False
    if math.isinf(r) or not is_double_value(claimed):
        return False
    return Fraction(r) == claimed


def check_nearest_exact(v, claimed):
    return check_f64_exact(v, claimed, "nearest_even", "refuse")


def check_enclosure(v, lo, hi, edge="refuse"):
    """True exactly when (lo, hi) has the bits of enclose_f64(v, edge): false for every pair under "largest"."""
    _edge(edge)
    try:
        low, high = enclose_f64(v, edge)
    except Refused:
        return False
    return bits_of(lo) == bits_of(low) and bits_of(hi) == bits_of(high)


def from_rational(x, budget=64):
    """Python's WideRational.from_rational as repaired: text refused (OutsideDomain, "an exact number"), then a float
    (InexactRefused), then a bool (OutsideDomain, "an integer"); an int or an object with integer numerator and
    denominator read exactly at any size, refused only past the budget (BudgetSpent)."""
    if isinstance(x, str):
        raise Refused("OutsideDomain", "an exact number")
    if isinstance(x, float):
        raise Refused("InexactRefused")
    if isinstance(x, bool):
        raise Refused("OutsideDomain", "an integer")
    budget_of(budget)
    if isinstance(x, int):
        value = Fraction(x)
    else:
        value = Fraction(int(x.numerator), int(x.denominator))
    held(value.numerator, budget)
    held(value.denominator, budget)
    return value


# ---- an exact number to a whole number or a decimal place in a chosen direction, and a quotient by a rounding ----

I128_MIN, I128_MAX = -(2**127), 2**127 - 1
assert 10**38 <= I128_MAX < 10**39  # so 10^|digits| fits i128 exactly for |digits| <= 38
assert 10**20 > 2**64  # so 10^|digits| needs more than b limbs wherever |digits| >= 20·b
CEILING_DIGITS = 78_913  # the largest k with 10^k below 2^262144, held by a test
DIVISION = "wide division"


def _floor_by_search(p, q):
    """The largest whole n with n <= p/q (q > 0), by the order of fractions (n <= p/q exactly when n·q <= p). The
    largest t with t·q <= |p| is searched bit by bit from the top, as a long division in base 2 does it: each bit is
    the larger of 0 and 1 that keeps t·q at or below the same leading bits of |p|; for p below zero the floor is −t,
    or −t − 1 where t·q is not |p|. The answer is then held to the definition."""
    assert q > 0
    a = abs(p)
    bits = format(a, "b") if a else ""
    lead = min(q.bit_length() - 1, len(bits))  # the leading bits of |p| below q give the quotient no bit
    rest, chosen = int(bits[:lead] or "0", 2), []
    for bit in bits[lead:]:
        rest = 2 * rest + (bit == "1")
        chosen.append("1" if rest >= q else "0")
        if rest >= q:
            rest -= q
    t = int("".join(chosen) or "0", 2)
    assert t * q <= a < (t + 1) * q
    n = t if p >= 0 else (-t if t * q == a else -t - 1)
    assert n * q <= p < (n + 1) * q
    return n


def _choose(p, q, rounding):
    """The whole number a direction gives of p/q (q > 0) by its definition: floor the largest n <= p/q; ceiling the
    smallest n >= p/q, stepped from the floor; towards zero the one of those two nearer zero; to nearest the nearer
    of the two, at a distance of exactly a half the even one."""
    _rounding(rounding)
    low = _floor_by_search(p, q)
    high = low if low * q == p else low + 1
    assert high * q >= p and (high - 1) * q < p
    if rounding == "floor":
        return low
    if rounding == "ceiling":
        return high
    if rounding == "towards_zero":
        return low if abs(low) <= abs(high) else high  # the one nearer zero: low for p >= 0, high below
    down, up = Fraction(p, q) - low, high - Fraction(p, q)
    if down != up:
        return low if down < up else high
    return low if low % 2 == 0 else high


def whole(v, rounding="nearest_even", budget=MAX_LIMBS):
    """The whole number a direction gives of the Fraction v, at the value's budget; it never refuses a value whose
    numerator holds (|result| <= |numerator|)."""
    v = Fraction(v)
    w = _choose(v.numerator, v.denominator, rounding)
    assert abs(w) <= abs(v.numerator)
    return held(w, budget)


def _step(digits):
    """The step 10^−digits as a Fraction."""
    return Fraction(1, 10**digits) if digits >= 0 else Fraction(10 ** -digits)


def _multiple(v, digits, rounding):
    """The multiple of 10^−digits a direction gives of the Fraction v, by its definition: among the multiples k·u
    either side of v (u the step), the largest at or below for floor, the smallest at or above for ceiling, the one
    nearer zero for towards zero, the nearer for nearest with a tie to the even k. Each k is found by search: k·u <= v
    exactly when k·(u's numerator)·q <= p·(u's denominator)."""
    u, v = _step(digits), Fraction(v)
    k = _choose(v.numerator * u.denominator, v.denominator * u.numerator, rounding)
    return k * u


def round_to(v, digits, rounding="nearest_even", budget=64):
    """WideRational.round_to: the multiple of 10^−digits a direction gives of v under the value's budget. Refused with
    BudgetSpent (the budget) where 10^|digits|, the scaled value (reduced) or the result (reduced) needs more limbs than
    the budget; a |digits| of 20·budget or more without the power being formed."""
    _rounding(rounding)
    v, k = Fraction(v), abs(digits)
    if k >= 20 * budget:
        raise Refused("BudgetSpent", budget)
    held(10**k, budget)
    scaled = v * 10**digits if digits >= 0 else v / 10**k
    held(scaled.numerator, budget)
    held(scaled.denominator, budget)
    result = _multiple(v, digits, rounding)
    held(result.numerator, budget)
    held(result.denominator, budget)
    return result


def _fits_i128(x):
    return I128_MIN <= x.numerator <= I128_MAX and x.denominator <= I128_MAX


def whole_of(r, rounding="nearest_even"):
    """The whole number a direction gives of a Rational; it never refuses one."""
    w = whole(r, rounding)
    assert I128_MIN <= w <= I128_MAX
    return w


def round_of(r, digits, rounding="nearest_even"):
    """The multiple of 10^−digits a direction gives of a Rational, refused exactly where Rational::round refuses: a
    power 10^|digits| past i128 ("rational rounding"), then a reduced scaled value past i128, then (the result) a
    product past i128 ("rational multiplication")."""
    _rounding(rounding)
    r, k = Fraction(r), abs(digits)
    if k >= 39:
        raise Refused("Overflow", "rational rounding")
    scaled = r * 10**digits if digits >= 0 else r / 10**k
    if not _fits_i128(scaled):
        raise Refused("Overflow", "rational multiplication")
    result = _multiple(r, digits, rounding)
    if not _fits_i128(result):
        raise Refused("Overflow", "rational multiplication")
    return result


def div_rem_rounded(n, d, rounding, budget=MAX_LIMBS):
    """The quotient a direction gives of n/d and the remainder n − d·q, by Boute's statement, each held to his three
    conditions (q whole, n = d·q + r, |r| < |d|); a zero divisor refused first, then a part past the budget."""
    _rounding(rounding)
    if d == 0:
        raise Refused("OutsideDomain", DIVISION)
    q = whole(Fraction(n, d), rounding)
    r = n - d * q
    assert isinstance(q, int) and n == d * q + r and abs(r) < abs(d)
    return held(q, budget), held(r, budget)


def check_whole(v, claimed, rounding="nearest_even"):
    """True exactly where the claimed whole number is the direction's whole number of v; it never refuses."""
    _rounding(rounding)
    v = Fraction(v)
    return claimed == _choose(v.numerator, v.denominator, rounding)


def check_rounded(v, digits, claimed, rounding="nearest_even"):
    """True exactly where the claimed fraction is the direction's multiple of 10^−digits of v, with no budget; refused
    with BudgetSpent (4,096) only where 10^|digits| holds more than 4,096 limbs."""
    _rounding(rounding)
    if abs(digits) > CEILING_DIGITS:
        raise Refused("BudgetSpent", MAX_LIMBS)
    return Fraction(claimed) == _multiple(v, digits, rounding)


def check_division_rounded(n, d, q, r, rounding):
    """True exactly where (q, r) is the direction's quotient of n/d with its remainder, with no budget; a zero
    divisor refused, and nothing else."""
    _rounding(rounding)
    if d == 0:
        raise Refused("OutsideDomain", DIVISION)
    return (q, r) == div_rem_rounded(n, d, rounding, budget=WORKING_LIMBS + 1)


def euclidean_div_rem(n, d):
    """Euclid's theorem as Boute gives it: the one q and r with n = d·q + r and 0 <= r < |d|, by search on q."""
    if d == 0:
        raise Refused("OutsideDomain", DIVISION)
    for rounding in ("floor", "ceiling"):
        q = whole(Fraction(n, d), rounding)
        r = n - d * q
        if 0 <= r < abs(d):
            return q, r
    raise AssertionError("no Euclidean quotient")


# ---- Python's protocols on an exact number, by their definitions ----

def digits_read(n, kind, budget=64):
    """The n of round(x, n) as the released reader reads it: not an int, or a bool, OutsideDomain ("an integer");
    past i128, Overflow ("an integer"); then outside i32, Overflow ("rational rounding") for a Rational and BudgetSpent
    (the value's budget) for a WideRational."""
    if isinstance(n, bool) or not isinstance(n, int):
        raise Refused("OutsideDomain", "an integer")
    if not I128_MIN <= n <= I128_MAX:
        raise Refused("Overflow", "an integer")
    if not -(2**31) <= n < 2**31:
        if kind == "Rational":
            raise Refused("Overflow", "rational rounding")
        raise Refused("BudgetSpent", budget)
    return n


def protocol(name, v, n=None, kind="Rational", budget=64):
    """math.floor, math.ceil, math.trunc, int, round(x) and round(x, n) of an exact value by the definitions above."""
    v = Fraction(v)
    if name == "floor":
        return _choose(v.numerator, v.denominator, "floor")
    if name == "ceil":
        return _choose(v.numerator, v.denominator, "ceiling")
    if name in ("trunc", "int"):
        return _choose(v.numerator, v.denominator, "towards_zero")
    if name == "round" and n is None:
        return _choose(v.numerator, v.denominator, "nearest_even")
    digits = digits_read(n, kind, budget)
    if kind == "Rational":
        return round_of(v, digits)
    return round_to(v, digits, "nearest_even", budget)


def floor_division(n, d, budget=MAX_LIMBS):
    """WideInteger's //, % and divmod: the floor quotient and its remainder, a zero divisor OutsideDomain."""
    return div_rem_rounded(n, d, "floor", budget)
