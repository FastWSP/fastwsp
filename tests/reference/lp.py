"""A plain reference for rows with strict ones (LP-STRICT), written apart from the crate: the standard library only.

Rows are pairs `(a, β)` that say `a · x ≤ β`; beside each a mark makes it `a · x < β`. An answer is
`("point", x, gap)` or `("none", y)`. Nothing here is fast, and nothing here is shared with the crate: the decision
is by Fourier–Motzkin elimination, where the crate's is by the simplex method, and the checker is written from the
words of the checker's documentation, in `Fraction`s that never overflow.

- `decide(rows, strict)`: whether one point meets every row, by elimination with the marks carried.
- `largest_gap(rows, strict)`: the largest gap at most 1 that a point keeps from every strict row, by elimination
  on the rows with the gap as one more unknown; `None` where no point meets the rows even without their marks.
- `check(rows, strict, answer)`: the checker's reasons, word for word; `Refused` where the input itself is refused.
- `overflows(rows, strict, answer)`: whether a number of the checker's sums needs more than 4,096 limbs of 64
  bits, each sum held over the least common multiple of its products' denominators.
- `to_bytes(answer)`, `read(data)`, `digest(answer)`: the canonical bytes, their strict reading and their SHA-256.
"""

import hashlib
import math
from fractions import Fraction

TOP = (1 << 127) - 1
LOW = -(1 << 127)


class Refused(Exception):
    """A refusal: the variant's name, the operation and the reason."""

    def __init__(self, variant, operation, reason):
        super().__init__(f"{variant}: {operation}: {reason}")
        self.variant, self.operation, self.reason = variant, operation, reason


def width(rows):
    """The number of unknowns: the width of row 0, or 0 where there is no row."""
    return len(rows[0][0]) if rows else 0


def shape(rows, strict):
    """The refusals of the input itself, in order: the marks' count, then each row's width."""
    if len(strict) != len(rows):
        raise Refused("OutsideDomain", "rows with strict ones", f"{len(rows)} rows and {len(strict)} marks")
    n = width(rows)
    for r, (a, _) in enumerate(rows):
        if len(a) != n:
            raise Refused(
                "OutsideDomain", "rows with strict ones", f"row {r} has {len(a)} coefficients for {n} variables"
            )
    return len(rows), n


def eliminate(system, unknowns):
    """Fourier–Motzkin: the rows left when the first `unknowns` unknowns are gone. A row is `(a, β, strict)`;
    a pair of rows with opposite signs at the unknown is added with positive weights, strict if either is."""
    for j in range(unknowns):
        above = [row for row in system if row[0][j] > 0]
        below = [row for row in system if row[0][j] < 0]
        system = [row for row in system if row[0][j] == 0]
        for a, b, s in above:
            for c, d, t in below:
                p, q = -c[j], a[j]
                system.append((tuple(p * u + q * v for u, v in zip(a, c)), p * b + q * d, s or t))
    return system


def decide(rows, strict):
    """True where one point meets every row, the strict ones strictly."""
    m, n = shape(rows, strict)
    system = [(tuple(Fraction(v) for v in a), Fraction(b), bool(s)) for (a, b), s in zip(rows, strict)]
    return all(b > 0 or (b == 0 and not s) for _, b, s in eliminate(system, n))


def largest_gap(rows, strict):
    """The largest `δ ≤ 1` for which some `x` has `a_r · x + δ ≤ β_r` on every strict row and `a_r · x ≤ β_r`
    on the others; `None` where no `x` meets the rows even with their marks taken off."""
    m, n = shape(rows, strict)
    system = [
        (tuple(Fraction(v) for v in a) + (Fraction(1 if s else 0),), Fraction(b), False)
        for (a, b), s in zip(rows, strict)
    ]
    system.append((tuple(Fraction(0) for _ in range(n)) + (Fraction(1),), Fraction(1), False))
    left = eliminate(system, n)
    if any(a[n] == 0 and b < 0 for a, b, _ in left):
        return None
    above = min(b / a[n] for a, b, _ in left if a[n] > 0)
    below = [b / a[n] for a, b, _ in left if a[n] < 0]
    if below and max(below) > above:
        return None
    return above


def check(rows, strict, answer):
    """The checker's reasons, in its order; the list is empty where the answer holds."""
    m, n = shape(rows, strict)
    reasons = []
    if answer[0] == "point":
        _, x, gap = answer
        if len(x) != n:
            return [f"x has {len(x)} entries for {n} variables"]
        x, gap = [Fraction(v) for v in x], Fraction(gap)
        if gap <= 0:
            reasons.append(f"the gap {gap} is not above zero")
        for r, (a, beta) in enumerate(rows):
            ax, beta = sum((Fraction(u) * v for u, v in zip(a, x)), Fraction(0)), Fraction(beta)
            if ax > beta:
                reasons.append(f"x does not meet row {r}: a · x = {ax} > {beta}")
            elif strict[r] and ax + gap > beta:
                reasons.append(f"x does not meet strict row {r} by the gap: a · x + gap = {ax + gap} > {beta}")
        return reasons
    _, y = answer
    if len(y) != m:
        return [f"y has {len(y)} entries for {m} rows"]
    y = [Fraction(v) for v in y]
    for r, v in enumerate(y):
        if v < 0:
            reasons.append(f"y[{r}] = {v} is negative")
    if any(sum((y[r] * Fraction(rows[r][0][j]) for r in range(m)), Fraction(0)) != 0 for j in range(n)):
        reasons.append("the rows combined by y are not 0")
    t = sum((y[r] * Fraction(rows[r][1]) for r in range(m)), Fraction(0))
    if t > 0:
        reasons.append(f"Σ y_r β_r = {t} is above zero")
    elif t == 0 and not any(strict[r] and y[r] > 0 for r in range(m)):
        reasons.append("Σ y_r β_r = 0 and y uses no strict row")
    return reasons


def fits(value):
    """Whether a fraction in lowest terms is two numbers of 128 bits."""
    return LOW <= value.numerator <= TOP and value.denominator <= TOP


LIMBS = 4096


def limbs(v):
    """The 64-bit limbs a whole number's magnitude needs."""
    return (abs(v).bit_length() + 63) // 64


def overflows(rows, strict, answer):
    """True where a number of the checker's sums needs more than 4,096 limbs. A sum is `N / E`, `E` the least
    common multiple of its products' denominators: a product `u · v` with no zero in it is `c / d`, its numerator
    and denominator multiplied unreduced; with `g = gcd(E, d)`, `N` becomes `N · (d / g) + c · (E / g)` and `E`
    becomes `E · (d / g)`; a sum is compared with a right side `β` as `N · den(β)` against `num(β) · E`. Its
    order: each `a_r · x`, with the gap added on a strict row that `x` meets; `Σ y_r a_r` a column at a time;
    then `Σ y_r β_r`. A product is refused from its parts' limbs before it is formed, where they add to more than
    the ceiling and one."""
    m, n = shape(rows, strict)

    def product(a, b):
        if a and b and limbs(a) + limbs(b) - 1 > LIMBS:
            return None
        v = a * b
        return None if limbs(v) > LIMBS else v

    def total(pairs, beta=None, gap=None):
        top, bottom = 0, 1
        terms = list(pairs) + ([(gap, 1)] if gap is not None else [])
        for u, v in terms:
            u, v = Fraction(u), Fraction(v)
            if u == 0 or v == 0:
                continue
            c, d = product(u.numerator, v.numerator), product(u.denominator, v.denominator)
            if c is None or d is None:
                return None
            g = math.gcd(bottom, d)
            parts = (product(top, d // g), product(c, bottom // g), product(bottom, d // g))
            if None in parts or limbs(parts[0] + parts[1]) > LIMBS:
                return None
            top, bottom = parts[0] + parts[1], parts[2]
        if beta is not None:
            beta = Fraction(beta)
            if product(top, beta.denominator) is None or product(beta.numerator, bottom) is None:
                return None
        return top, bottom

    if answer[0] == "point":
        _, x, gap = answer
        if len(x) != n:
            return False
        for r, (a, beta) in enumerate(rows):
            if total(zip(a, x), beta) is None:
                return True
            met = sum((Fraction(u) * Fraction(v) for u, v in zip(a, x)), Fraction(0)) <= Fraction(beta)
            if met and strict[r] and total(zip(a, x), beta, gap) is None:
                return True
        return False
    _, y = answer
    if len(y) != m:
        return False
    for j in range(n):
        if total((y[r], rows[r][0][j]) for r in range(m)) is None:
            return True
    return total((y[r], rows[r][1]) for r in range(m)) is None


def to_bytes(answer):
    """The canonical bytes: a line of text filled with spaces to a multiple of 8 with its line feed, then each
    number as numerator and denominator, 16 bytes each, little-endian two's complement."""
    if answer[0] == "point":
        numbers, line = list(answer[1]) + [answer[2]], f"feasible point {len(answer[1])}"
    else:
        numbers, line = list(answer[1]), f"feasible none {len(answer[1])}"
    out = line.encode("ascii")
    out += b" " * (-(len(out) + 1) % 8) + b"\n"
    for value in numbers:
        value = Fraction(value)
        out += value.numerator.to_bytes(16, "little", signed=True)
        out += value.denominator.to_bytes(16, "little", signed=True)
    return out


def read(data):
    """The answer whose canonical bytes are exactly `data`; `Refused` for every other input."""
    operation = "reading an answer for rows with strict ones"
    data = bytes(data)
    end = data.find(b"\n")
    if end < 0:
        raise Refused("OutsideDomain", operation, "no line feed ends the first line")
    words = data[:end].rstrip(b" ").split(b" ")
    if len(words) != 3 or words[0] != b"feasible" or words[1] not in (b"point", b"none"):
        raise Refused("OutsideDomain", operation, "the first line is not an answer's")
    if not words[2] or any(c not in b"0123456789" for c in words[2]):
        raise Refused("OutsideDomain", operation, "the count is not a number")
    count = int(words[2]) + (1 if words[1] == b"point" else 0)
    body = data[end + 1:]
    if len(body) != 32 * count:
        raise Refused("OutsideDomain", operation, "the length is not the one the count promises")
    numbers = []
    for at in range(0, len(body), 32):
        top = int.from_bytes(body[at:at + 16], "little", signed=True)
        bottom = int.from_bytes(body[at + 16:at + 32], "little", signed=True)
        if bottom <= 0:
            raise Refused("OutsideDomain", operation, "a denominator is not above zero")
        numbers.append(Fraction(top, bottom))
    answer = ("point", numbers[:-1], numbers[-1]) if words[1] == b"point" else ("none", numbers)
    if to_bytes(answer) != data:
        raise Refused("OutsideDomain", operation, "the bytes are not the ones the answer writes")
    return answer


def digest(answer):
    """The SHA-256 of the canonical bytes, in lowercase hex."""
    return hashlib.sha256(to_bytes(answer)).hexdigest()
