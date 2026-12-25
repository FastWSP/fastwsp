"""A plain reference of int16 codes and of the space a vector was made in, written apart from the library.

The standard library only, and nothing of fastwsp: each function below is the definition of the design
(FASTWSP-SPEC-LLD.md, the section of VEC-INT16 and VEC-SPACE) written out in the slowest plain way, in exact
whole numbers and fractions, so that tests/test_vec_reference.py can hold the built package to it.

A refusal is raised as `Refused`, carrying the name of the variant the library gives: "OutsideDomain" or
"Overflow". A row is a list of `(slot, value)` pairs.
"""
import hashlib
import math
import re
import struct
from fractions import Fraction

TOP16 = 32767
TOP8 = 127
I64_MIN, I64_MAX = -(1 << 63), (1 << 63) - 1
I128_MIN, I128_MAX = -(1 << 127), (1 << 127) - 1
U64_MAX = (1 << 64) - 1
USIZE_MAX = (1 << 64) - 1
I32_MIN, I32_MAX = -(1 << 31), (1 << 31) - 1
COS_FRAC_BITS = 62


class Refused(Exception):
    """A refusal, with the name of its variant."""

    def __init__(self, variant, why):
        super().__init__(f"{variant}: {why}")
        self.variant = variant


def outside(why):
    return Refused("OutsideDomain", why)


def overflow(why):
    return Refused("Overflow", why)


# The scale and the codes.


def floor_log2(t):
    """The whole number n with 2^n <= t < 2^(n + 1), for a positive fraction t."""
    n = t.numerator.bit_length() - t.denominator.bit_length()
    while Fraction(2) ** n > t:
        n -= 1
    while Fraction(2) ** (n + 1) <= t:
        n += 1
    return n


def scale_of(peak, top):
    """The least m * 2^e with 2^23 <= m < 2^24 and top * m * 2^e >= peak, for a positive peak."""
    t = Fraction(peak) / top
    e = floor_log2(t) - 23
    m = math.ceil(t / Fraction(2) ** e)
    if m == 1 << 24:
        m, e = 1 << 23, e + 1
    return m, e


def value_of(scale):
    m, e = scale
    return Fraction(m) * Fraction(2) ** e


def code_vector(values, top):
    """The codes and the scale of one vector of exact values."""
    peak = max((abs(x) for x in values), default=Fraction(0))
    if peak == 0:
        return [0] * len(values), (0, 0)
    scale = scale_of(peak, top)
    s = value_of(scale)
    return [round(Fraction(x) / s) for x in values], scale


class Vectors:
    """A set of vectors of one dimension as codes of a width, each vector with its scale."""

    def __init__(self, top, dim, codes, scales):
        self.top = top
        self.dim = dim
        self.codes = [list(c) for c in codes]
        self.scales = list(scales)

    def __len__(self):
        return len(self.codes)

    def __eq__(self, other):
        return (self.top, self.dim, self.codes, self.scales) == (other.top, other.dim, other.codes, other.scales)

    def flat(self):
        return [q for row in self.codes for q in row]


def from_values(dim, values, top):
    """Vectors from exact values, row-major; refusal 1 first."""
    if dim == 0:
        raise outside("a dimension of 0")
    if len(values) % dim:
        raise outside("a number of values that is not a multiple of the dimension")
    codes, scales = [], []
    for k in range(0, len(values), dim):
        c, s = code_vector(values[k:k + dim], top)
        codes.append(c)
        scales.append(s)
    return Vectors(top, dim, codes, scales)


def from_f64(dim, values, top=TOP16):
    if dim == 0:
        raise outside("a dimension of 0")
    if len(values) % dim:
        raise outside("a number of values that is not a multiple of the dimension")
    for x in values:
        if not math.isfinite(x):
            raise outside("a value that is not finite")
    return from_values(dim, [Fraction(x) for x in values], top)


def from_i64(dim, values, top=TOP16):
    for x in values:
        if not I64_MIN <= x <= I64_MAX:
            raise overflow("a value past i64")
    return from_values(dim, [Fraction(x) for x in values], top)


def from_sparse(dim, rows, top=TOP16):
    """Vectors from rows of (slot, value) pairs: refusal 1, then 3 row by row, then 4."""
    if dim == 0:
        raise outside("a dimension of 0")
    for row in rows:
        before = None
        for slot, value in row:
            if slot >= dim:
                raise outside("a slot at or past the dimension")
            if before is not None and slot <= before:
                raise outside("a slot not past the one before it")
            before = slot
    if len(rows) * dim * 2 > USIZE_MAX:
        raise overflow("codes past what memory can hold")
    dense = []
    for row in rows:
        full = [0] * dim
        for slot, value in row:
            full[slot] = value
        dense.extend(full)
    return from_values(dim, [Fraction(x) for x in dense], top)


def header(word, n, dim):
    text = f"{word} {n} {dim}".encode()
    size = 8 * ((len(text) + 1 + 7) // 8)
    return text + b" " * (size - len(text) - 1) + b"\n"


def to_bytes(v):
    word = {TOP16: "int16", TOP8: "int8"}[v.top]
    out = header(word, len(v), v.dim)
    for m, e in v.scales:
        out += struct.pack("<Ii", m, e)
    fmt = "<h" if v.top == TOP16 else "<b"
    for q in v.flat():
        out += struct.pack(fmt, q)
    return out


def digest(data):
    return hashlib.sha256(data).hexdigest()


HEADER = re.compile(rb"int16 (0|[1-9][0-9]*) (0|[1-9][0-9]*) *")


def read(data):
    """The int16 vectors whose canonical bytes `data` is, or refusal 7."""
    end = data.find(b"\n")
    if end < 0:
        raise outside("no header line")
    found = HEADER.fullmatch(data[:end])
    if not found:
        raise outside("a header that is not the one the bytes are written with")
    n, dim = int(found.group(1)), int(found.group(2))
    if n > USIZE_MAX or dim > USIZE_MAX:
        raise outside("a header number past usize")
    head = header("int16", n, dim)
    if data[:len(head)] != head:
        raise outside("a header that is not the one the bytes are written with")
    if dim == 0:
        raise outside("a dimension of 0")
    if len(data) != len(head) + 8 * n + 2 * n * dim:
        raise outside("a length that is not the header's")
    codes, scales = [], []
    at = len(head)
    for i in range(n):
        scales.append(struct.unpack_from("<Ii", data, at))
        at += 8
    for i in range(n):
        codes.append(list(struct.unpack_from(f"<{dim}h", data, at)))
        at += 2 * dim
    for row, (m, e) in zip(codes, scales):
        if -32768 in row:
            raise outside("a code of -32768")
        if not any(row):
            if (m, e) != (0, 0):
                raise outside("a vector of zeros whose scale is not (0, 0)")
            continue
        if not (1 << 23) <= m < (1 << 24):
            raise outside("a mantissa outside [2^23, 2^24)")
        if max(abs(q) for q in row) != TOP16:
            raise outside("no code of magnitude 32767")
    return Vectors(TOP16, dim, codes, scales)


# What the codes give.


def pair(v, i, w, j):
    """Refusal 5: vector i of v and vector j of w, of one dimension."""
    if i >= len(v) or j >= len(w):
        raise outside("no such vector")
    if v.dim != w.dim:
        raise outside("two dimensions that differ")
    return v.codes[i], w.codes[j]


def code_dot(v, i, w, j):
    a, b = pair(v, i, w, j)
    dot = sum(x * y for x, y in zip(a, b))
    if not I64_MIN <= dot <= I64_MAX:
        raise overflow("a code dot product past i64")
    return dot


def isqrt(n):
    return math.isqrt(n)


def cos_fixed(dot, na, nb, f):
    """sign(dot) * floor(|dot| * 2^f / sqrt(na * nb)), exactly."""
    if na <= 0 or nb <= 0 or f > COS_FRAC_BITS or dot * dot > na * nb:
        raise outside("no cosine")
    c = isqrt((dot * dot << (2 * f)) // (na * nb))
    return -c if dot < 0 else c


def cosine(v, i, w, j, f):
    a, b = pair(v, i, w, j)
    if not any(a) or not any(b):
        raise outside("a vector of zeros has no direction")
    if f > COS_FRAC_BITS:
        raise outside("more places than 62")
    return cos_fixed(sum(x * y for x, y in zip(a, b)), sum(x * x for x in a), sum(y * y for y in b), f)


def cosines(v, i, w, f):
    if i >= len(v):
        raise outside("no such vector")
    if v.dim != w.dim:
        raise outside("two dimensions that differ")
    a = v.codes[i]
    if not any(a):
        raise outside("a vector of zeros has no direction")
    if f > COS_FRAC_BITS:
        raise outside("more places than 62")
    return [cosine(v, i, w, j, f) if any(w.codes[j]) else None for j in range(len(w))]


def dyadic(p, k):
    """p * 2^k where it is a Rational of the library: in lowest terms a numerator in i128 over 2^j, j at most 126.

    The exponent may be far past what a fraction can be formed at, so the twos are taken out of p first and the
    value is formed only once it is known to fit.
    """
    if p == 0:
        return Fraction(0)
    twos = (p & -p).bit_length() - 1
    p, k = p >> twos, k + twos
    if k >= 0:
        if (abs(p).bit_length() + k > 128) or not I128_MIN <= p << k <= I128_MAX:
            raise overflow("a value past a Rational")
        return Fraction(p << k)
    if -k > 126 or not I128_MIN <= p <= I128_MAX:
        raise overflow("a value past a Rational")
    return Fraction(p, 1 << -k)


def similarity(v, i, w, j):
    a, b = pair(v, i, w, j)
    (mi, ei), (mj, ej) = v.scales[i], w.scales[j]
    return dyadic(mi * mj * sum(x * y for x, y in zip(a, b)), ei + ej)


def bound(v, i, w, j):
    a, b = pair(v, i, w, j)
    (mi, ei), (mj, ej) = v.scales[i], w.scales[j]
    one = 2 * sum(abs(x) for x in a) + 2 * sum(abs(y) for y in b) + v.dim
    return dyadic(mi * mj * one, ei + ej - 2)


# The space.

FAMILIES = ("none", "fnv1a64", "fnv1a64-signed")
CODINGS = ("counts", "int8", "int16")
TOPS = {"counts": None, "int8": TOP8, "int16": TOP16}
HEX = re.compile(r"[0-9a-f]{64}")


class Space:
    def __init__(self, splitter, rules, family, width, coding):
        self.splitter, self.rules, self.family, self.width, self.coding = splitter, rules, family, width, coding

    def text(self):
        return (f"vec-space\nsplitter {self.splitter or 'none'}\nrules {self.rules or 'none'}\n"
                f"family {self.family}\nwidth {self.width}\ncoding {self.coding}\n")

    def bytes(self):
        return self.text().encode()

    def digest(self):
        return digest(self.bytes())


def space(splitter, rules, family, width, coding):
    """A space, or refusal 10 or 11."""
    if family not in FAMILIES or coding not in CODINGS:
        raise outside("a word that is not one of the three")
    for d in (splitter, rules):
        if d is not None and not HEX.fullmatch(d):
            raise outside("a digest that is not 64 lower-case hex characters")
    if width == 0:
        raise outside("a width of 0")
    return Space(splitter, rules, family, width, coding)


def same(a, b):
    if a.digest() != b.digest():
        raise outside(f"two spaces that differ: {a.digest()} and {b.digest()}")


def fnv1a64(data):
    h = 0xCBF29CE484222325
    for byte in data:
        h = ((h ^ byte) * 0x100000001B3) & U64_MAX
    return h


def hashed_counts(tokens, slots, signed):
    counts = {}
    for token in tokens:
        h = fnv1a64(token.encode())
        slot = h % slots
        counts[slot] = counts.get(slot, 0) + (-1 if signed and h >> 63 else 1)
    return [(slot, c) for slot, c in sorted(counts.items()) if c]


def counts(sp, tokens):
    if sp.family == "none":
        raise outside("a space that does not hash")
    return hashed_counts(tokens, sp.width, sp.family == "fnv1a64-signed")


def holds(sp, coding, dim):
    """holds_int8 (coding "int8") and holds_int16 (coding "int16") of a set of vectors of dimension dim."""
    if sp.coding != coding:
        raise outside("another coding")
    if dim != sp.width:
        raise outside("a dimension that is not the width")


# The meeting.


class Meeting:
    def __init__(self, space_digest, shared, first, dot):
        self.space, self.shared, self.first, self.dot = space_digest, shared, first, dot

    def fields(self):
        return (self.space, self.shared, self.first, self.dot)

    def is_disjoint(self):
        return self.shared == 0

    def text(self):
        word = "disjoint" if self.shared == 0 else "scored"
        first = "none" if self.first is None else str(self.first)
        dot = "none" if self.dot is None else str(self.dot)
        return (f"vec-meeting\nspace {self.space}\nverdict {word}\nshared {self.shared}\nfirst {first}\n"
                f"dot {dot}\n")

    def bytes(self):
        return self.text().encode()

    def digest(self):
        return digest(self.bytes())


def meeting(space_digest, shared, first=None, dot=None):
    """A meeting, or refusal 15."""
    if not HEX.fullmatch(space_digest):
        raise outside("a digest that is not 64 lower-case hex characters")
    if shared == 0 and (first is not None or dot is not None):
        raise outside("no slot shared, yet a first slot or a dot product")
    if shared > 0 and (first is None or dot is None):
        raise outside("a slot shared, yet no first slot or no dot product")
    return Meeting(space_digest, shared, first, dot)


def check_row(sp, row):
    """Refusal 16, entry by entry."""
    top = TOPS[sp.coding]
    before = None
    for slot, value in row:
        if slot >= sp.width:
            raise outside("a slot at or past the width")
        if before is not None and slot <= before:
            raise outside("a slot not past the one before it")
        if top is not None and abs(value) > top:
            raise outside("a value past the coding's top")
        before = slot


def truth(sa, a, sb, b):
    """The fields of the meeting of two rows: refusals 12, 16 and 17 in order."""
    same(sa, sb)
    check_row(sa, a)
    check_row(sb, b)
    left = {slot: value for slot, value in a if value != 0}
    both = sorted(slot for slot, value in b if value != 0 and slot in left)
    if not both:
        return sa.digest(), 0, None, None
    right = dict(b)
    dot = sum(left[k] * right[k] for k in both)
    if not I128_MIN <= dot <= I128_MAX:
        raise overflow("a dot product past i128")
    return sa.digest(), len(both), both[0], dot


def meet(sa, a, sb, b):
    return Meeting(*truth(sa, a, sb, b))


def verify_meeting(sa, a, sb, b, m):
    """The reasons a meeting does not hold of two rows; empty when it holds."""
    want = truth(sa, a, sb, b)
    reasons = []
    for name, got, true in zip(("space", "shared", "first", "dot"), m.fields(), want):
        if got != true:
            reasons.append(f"{name} is {got}, not {true}")
    return reasons
