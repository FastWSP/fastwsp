"""A plain reference for fastwsp.ground.wide, on Python's own integers and the standard library alone.

It is written from the published rules of the module and shares no code with it: the canonical bytes and their strict
reading, the long division by digits with its two counts, Euclidean division, the greatest common divisor, the two
checks by multiplication, the budget of a result, and the two text grammars. tests/test_wide.py compares the built
package with it. A refusal is the exception Refused, carrying the kind of the library's refusal and the field that
kind carries: the operation of OutsideDomain and Overflow, the budget of BudgetSpent.
"""
import hashlib
import re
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
    first, then one product and one sum, each refused where it passes 4,096 limbs."""
    if d == 0:
        raise Refused("OutsideDomain", "wide division")
    if r < 0 or r >= abs(d):
        return False
    return held(held(q * d, MAX_LIMBS) + r, MAX_LIMBS) == n


def check_fraction(p, q, numerator, denominator):
    """Whether numerator/denominator is the value of p/q, by the two cross products, each refused where it passes
    4,096 limbs."""
    if q == 0:
        raise Refused("OutsideDomain", "wide rational")
    return held(p * denominator, MAX_LIMBS) == held(numerator * q, MAX_LIMBS)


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
