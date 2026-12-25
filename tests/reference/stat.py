"""A plain reference for the agreement of many coders and the block test of `fastwsp.measure.stat`: the slow,
obvious method, standard library only.

Written from the laws as the design states them, apart from the crate: nothing here is taken from its code, and
nothing here is fast. A fraction is a `Fraction`; a refusal is the name of its kind, `"OutsideDomain"` or
`"Overflow"`, returned in place of a value. The agreement is counted pair by pair of judgements, the block test
over every arrangement listed by `itertools.permutations` within each block, and its drawn form deals each
arrangement from the stream as the design of the seeded streams gives it, ported here line by line.

    many_coders(table, coders)                      a dict of the value, or the name of the refusal
    many_coders_bytes(value) / digest(data)         the canonical bytes of a value and their SHA-256
    stream(seed, name) / draw(seed, name, k)        a seeded stream and its draw k
    dealt(blocks, seed, name, k)                    arrangement k of a drawn test, the unit put in each place
    statistic(values, weights, arrangement)         the weighted sum, with the exact fractions' own refusal
    block_test(values, weights, blocks, tail, draws, seed, name)   a dict of the value, or the refusal
    block_data_bytes(values, weights, blocks) / block_test_bytes(value)
"""
import hashlib
import itertools
from fractions import Fraction
from math import factorial, gcd, prod

U64 = (1 << 64) - 1
I128_MAX = (1 << 127) - 1
I128_MIN = -(1 << 127)
CATEGORIES = 1 << 20
UNITS = 1 << 16
STEPS = 1 << 26


# ---- the canonical text, as the ledger's fields are written

def show(v):
    """A count in decimal, a fraction as `p` or `p/q` in lowest terms."""
    v = Fraction(v)
    return str(v.numerator) if v.denominator == 1 else f"{v.numerator}/{v.denominator}"


def field(name, value):
    b = value.encode("utf-8")
    return name.encode("utf-8") + b" " + str(len(b)).encode() + b"\n" + b + b"\n"


def digest(data):
    return hashlib.sha256(data).hexdigest()


# ---- many coders

def pairs_agreeing(row):
    """The ordered pairs of judgements of one item that agree: counted pair by pair where the item has at most
    sixteen judgements, and past that as the number of ordered pairs within each category."""
    if sum(row) > 16:
        return sum(n * (n - 1) for n in row)
    labels = [k for k, n in enumerate(row) for _ in range(n)]
    return sum(1 for a in range(len(labels)) for b in range(len(labels)) if a != b and labels[a] == labels[b])


def many_coders(table, coders):
    """The value of a table of counts, `table[i][k]` the coders who put item i in category k, by the plain
    definitions: the share of agreeing pairs of judgements, item by item, against one distribution for all."""
    if not table:
        return "OutsideDomain"
    k = len(table[0])
    if k == 0 or k > CATEGORIES or coders < 2:
        return "OutsideDomain"
    if coders * (coders - 1) > U64:
        return "Overflow"
    for i, row in enumerate(table):
        if len(row) != k or sum(row) != coders:
            return "OutsideDomain"
        if (i + 1) * coders * (coders - 1) > U64:
            return "Overflow"
    items = len(table)
    total = items * coders
    counts = [sum(row[j] for row in table) for j in range(k)]
    pairs = [pairs_agreeing(row) for row in table]
    agreeing = sum(pairs)
    if sum(n * n for n in counts) == total * total:
        return "OutsideDomain"
    observed = sum(Fraction(x, coders * (coders - 1)) for x in pairs) / items
    expected = sum(Fraction(n, total) ** 2 for n in counts)
    pi = (observed - expected) / (1 - expected)
    return {"coders": coders, "items": items, "counts": counts, "agreeing": agreeing,
            "observed": observed, "expected": expected, "pi": pi}


def many_coders_bytes(v):
    return (field("record", "many-coders") + field("coders", str(v["coders"])) + field("items", str(v["items"]))
            + field("counts", " ".join(str(n) for n in v["counts"])) + field("agreeing", str(v["agreeing"]))
            + field("observed", show(v["observed"])) + field("expected", show(v["expected"]))
            + field("pi", show(v["pi"])))


def row_of_labels(labels, categories):
    row = [0] * categories
    for x in labels:
        row[x] += 1
    return row


# ---- the seeded stream, as the design of SEED-STREAMS gives it

def mix(z):
    z ^= z >> 30
    z = (z * 0xbf58476d1ce4e5b9) & U64
    z ^= z >> 27
    z = (z * 0x94d049bb133111eb) & U64
    z ^= z >> 31
    return z


def fnv1a(name):
    h = 0xcbf29ce484222325
    for byte in name.encode("utf-8"):
        h = ((h ^ byte) * 0x100000001b3) & U64
    return h


class Stream:
    def __init__(self, seed, name):
        self.key = mix(seed ^ fnv1a(name))
        self.j = 0

    def next(self):
        self.j += 1
        return mix((self.key + 0x9e3779b97f4a7c15 * self.j) & U64)

    def below(self, n):
        x = self.next()
        while x >= ((1 << 64) // n) * n:
            x = self.next()
        return x % n


def draw(seed, name, k):
    s = Stream(seed, name)
    x = 0
    for _ in range(k + 1):
        x = s.next()
    return x


def dealt(blocks, seed, name, k):
    """Arrangement k of a drawn test: block after block, from the top, place `top` exchanged with place
    `below(top + 1)` of the block, on the stream of `draw(seed, name, k)` with the same name."""
    s = Stream(draw(seed, name, k), name)
    out, start = [], 0
    for size in blocks:
        units = list(range(start, start + size))
        for top in range(size - 1, 0, -1):
            j = s.below(top + 1)
            units[top], units[j] = units[j], units[top]
        out.extend(units)
        start += size
    return out


# ---- the exact fractions' own refusals, copied

class Refused(Exception):
    pass


def fits(n):
    if not I128_MIN <= n <= I128_MAX:
        raise Refused


def mul(x, y):
    if x == 0 or y == 0:
        return Fraction(0)
    a, b, c, d = x.numerator, x.denominator, y.numerator, y.denominator
    g1, g2 = gcd(a, d), gcd(c, b)
    num, den = (a // g1) * (c // g2), (b // g2) * (d // g1)
    fits(num)
    fits(den)
    return Fraction(num, den)


def add(x, y):
    a, b, c, d = x.numerator, x.denominator, y.numerator, y.denominator
    g = gcd(b, d)
    left, right, den = a * (d // g), c * (b // g), b * (d // g)
    fits(left)
    fits(right)
    fits(left + right)
    fits(den)
    return Fraction(left + right, den)


def statistic(values, weights, arrangement):
    """The weighted sum at one arrangement, summed in the order of the places; `Refused` where the exact
    fractions refuse."""
    acc = Fraction(0)
    for i, unit in enumerate(arrangement):
        acc = add(acc, mul(Fraction(weights[i]), Fraction(values[unit])))
    return acc


def arrangements_within(blocks):
    """Every arrangement within the blocks, listed plainly."""
    starts = [sum(blocks[:j]) for j in range(len(blocks))]
    per = [list(itertools.permutations(range(s, s + n))) for s, n in zip(starts, blocks)]
    for choice in itertools.product(*per):
        yield [u for part in choice for u in part]


def in_tail(tail, s, t):
    if tail == "upper":
        return s >= t
    if tail == "lower":
        return s <= t
    return abs(s) >= abs(t)


def block_data_bytes(values, weights, blocks):
    return (field("record", "block-data") + field("blocks", " ".join(str(b) for b in blocks))
            + field("values", " ".join(show(v) for v in values))
            + field("weights", " ".join(show(w) for w in weights)))


def block_test(values, weights, blocks, tail, draws, seed, name):
    """The value of a block test, or the name of its refusal, in the refusals' order."""
    if tail not in ("upper", "lower", "both"):
        return "OutsideDomain"
    n = len(values)
    if len(weights) != n or n > UNITS:
        return "OutsideDomain"
    if not blocks or any(b == 0 for b in blocks) or draws == 0:
        return "OutsideDomain"
    if sum(blocks) > U64:
        return "Overflow"
    if sum(blocks) != n:
        return "OutsideDomain"
    total = prod(factorial(b) for b in blocks)
    exact = total - 1 <= draws
    m = total - 1 if exact else draws
    if m * n > STEPS:
        return "OutsideDomain"
    values = [Fraction(v) for v in values]
    weights = [Fraction(w) for w in weights]
    try:
        t = statistic(values, weights, list(range(n)))
        if tail == "both":
            if t.numerator == I128_MIN:
                raise Refused
        if exact:
            stats = [statistic(values, weights, a) for a in arrangements_within(blocks)]
            b = sum(1 for s in stats if in_tail(tail, s, t)) - 1
        else:
            stats = [statistic(values, weights, dealt(blocks, seed, name, k)) for k in range(draws)]
            b = sum(1 for s in stats if in_tail(tail, s, t))
    except Refused:
        return "Overflow"
    data = digest(block_data_bytes(values, weights, blocks))
    return {"blocks": list(blocks), "tail": tail, "draws": draws, "seed": seed, "name": name, "data": data,
            "observed": t, "extreme": b, "arrangements": m, "exact": exact, "p": Fraction(b + 1, m + 1)}


def block_test_bytes(v):
    return (field("record", "block-test") + field("blocks", " ".join(str(b) for b in v["blocks"]))
            + field("tail", v["tail"]) + field("draws", str(v["draws"])) + field("seed", str(v["seed"]))
            + field("stream", v["name"]) + field("data", v["data"]) + field("observed", show(v["observed"]))
            + field("extreme", str(v["extreme"])) + field("arrangements", str(v["arrangements"]))
            + field("exact", "yes" if v["exact"] else "no") + field("p", show(v["p"])))
