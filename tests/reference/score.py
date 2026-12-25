"""A plain reference for `fastwsp.measure.score`: the slow, obvious method, standard library only.

Written from the definitions and from the byte form as the design gives them, apart from the crate: nothing here
is taken from its code, and nothing here is fast. A table is a dict from `(truth, given)` to a count above 0,
beside its number of classes. A share is a `Fraction`, or `None` where its denominator is 0. What the crate
refuses, this raises as `Refusal`, whose `kind` is the name of the refusal.

    table(truth, given, classes)          the cells of two label lists
    add_count(cells, classes, t, g, n)    one cell raised, with the crate's limits
    merge(a, ka, b, kb)                   two tables as one
    class_counts(cells, classes, c)       (both, given_only, true_only) of a class
    precision, recall, f1                 the three shares of three counts
    mean(cells, classes, share)           (sum, defined, classes, over_defined, over_all)
    items, agreed, pooled                 the totals and the share agreed
    table_bytes, table_digest, table_read the one byte form, written and read
    check(truth, given, classes, cells)   whether a claimed table is the table of the lists
"""
import hashlib
from fractions import Fraction

MAX_CLASSES = 1024
U64_MAX = 2**64 - 1
I128_MAX = 2**127 - 1


class Refusal(Exception):
    """What the crate refuses; `kind` is the refusal's name."""

    def __init__(self, kind, what=""):
        super().__init__(f"{kind}: {what}" if what else kind)
        self.kind = kind


def fits(value):
    """Whether a fraction in lowest terms has a numerator and a denominator of at most 127 bits."""
    return abs(value.numerator) <= I128_MAX and value.denominator <= I128_MAX


# --- the table --------------------------------------------------------------------------------------------------


def items(cells):
    return sum(cells.values())


def agreed(cells):
    return sum(n for (t, g), n in cells.items() if t == g)


def add_count(cells, classes, truth, given, count):
    """A new dict with one cell raised by `count`; the old one is left as it was."""
    if not 1 <= classes <= MAX_CLASSES:
        raise Refusal("OutsideDomain", "a confusion table")
    if not (0 <= truth < classes and 0 <= given < classes):
        raise Refusal("OutsideDomain", "a confusion table")
    if not 0 <= count <= U64_MAX:
        raise Refusal("OutsideDomain", "a confusion table")
    if items(cells) + count > U64_MAX:
        raise Refusal("Overflow", "a confusion table")
    out = dict(cells)
    if count:
        out[(truth, given)] = out.get((truth, given), 0) + count
    return out


def table(truth, given, classes):
    """The cells of two label lists of one length: one item a position."""
    if not 1 <= classes <= MAX_CLASSES:
        raise Refusal("OutsideDomain", "a confusion table")
    if len(truth) != len(given):
        raise Refusal("OutsideDomain", "a confusion table")
    cells = {}
    for t, g in zip(truth, given):
        cells = add_count(cells, classes, t, g, 1)
    return cells


def merge(a, classes_a, b, classes_b):
    """Two tables of one number of classes as one: cell by cell."""
    if classes_a != classes_b:
        raise Refusal("OutsideDomain", "a confusion table")
    if items(a) + items(b) > U64_MAX:
        raise Refusal("Overflow", "a confusion table")
    out = dict(a)
    for cell, n in b.items():
        out[cell] = out.get(cell, 0) + n
    return out


def transpose(cells):
    return {(g, t): n for (t, g), n in cells.items()}


def relabel(cells, permutation):
    return {(permutation[t], permutation[g]): n for (t, g), n in cells.items()}


# --- the counts of a class and its shares -----------------------------------------------------------------------


def class_counts(cells, classes, c):
    """(both, given_only, true_only): given c and truly c; given c and truly another; truly c and given another."""
    if not 0 <= c < classes:
        raise Refusal("OutsideDomain", "a confusion table")
    both = cells.get((c, c), 0)
    given_only = sum(n for (t, g), n in cells.items() if g == c and t != c)
    true_only = sum(n for (t, g), n in cells.items() if t == c and g != c)
    return both, given_only, true_only


def new_counts(both, given_only, true_only):
    if both + given_only + true_only > U64_MAX:
        raise Refusal("Overflow", "class counts")
    return both, given_only, true_only


def precision(both, given_only, true_only):
    return Fraction(both, both + given_only) if both + given_only else None


def recall(both, given_only, true_only):
    return Fraction(both, both + true_only) if both + true_only else None


def f1(both, given_only, true_only):
    below = 2 * both + given_only + true_only
    return Fraction(2 * both, below) if below else None


def mean(cells, classes, share):
    """(sum, defined, classes, over_defined, over_all) of one share over the classes, in the classes' order.

    Refused as `Overflow` where the running sum, or either quotient, leaves 127 bits a side.
    """
    total, defined = Fraction(0), 0
    for c in range(classes):
        value = share(*class_counts(cells, classes, c))
        if value is not None:
            total += value
            defined += 1
            if not fits(total):
                raise Refusal("Overflow", "a mean over classes")
    over_all = total / classes
    over_defined = total / defined if defined else None
    if not fits(over_all) or (over_defined is not None and not fits(over_defined)):
        raise Refusal("Overflow", "a mean over classes")
    return total, defined, classes, over_defined, over_all


def pooled(cells):
    n = items(cells)
    return Fraction(agreed(cells), n) if n else None


# --- the byte form ----------------------------------------------------------------------------------------------


def field(name, value):
    """One ledger field: the name, a space, the byte length of the value in decimal, a line feed, the value, a line feed."""
    data = value.encode("ascii")
    return name.encode("ascii") + b" " + str(len(data)).encode("ascii") + b"\n" + data + b"\n"


def table_bytes(cells, classes):
    out = field("record", "score-confusion") + field("classes", str(classes)) + field("items", str(items(cells)))
    for (t, g) in sorted(cells):
        if cells[(t, g)]:
            out += field("cell", f"{t} {g} {cells[(t, g)]}")
    return out


def table_digest(cells, classes):
    return hashlib.sha256(table_bytes(cells, classes)).hexdigest()


def _fields(data):
    """The fields of some bytes, read loosely: (name, value) pairs, or a refusal where the frame itself is broken."""
    out, at = [], 0
    while at < len(data):
        space = data.find(b" ", at)
        line = data.find(b"\n", at)
        if space < 0 or line < 0 or line < space:
            raise Refusal("OutsideDomain", "a confusion table read from bytes")
        name, width = data[at:space], data[space + 1 : line]
        if not width.isdigit() or not name:
            raise Refusal("OutsideDomain", "a confusion table read from bytes")
        end = line + 1 + int(width)
        if end >= len(data) or data[end : end + 1] != b"\n":
            raise Refusal("OutsideDomain", "a confusion table read from bytes")
        out.append((name, data[line + 1 : end]))
        at = end + 1
    return out


def table_read(data):
    """(cells, classes) of the one byte form; anything that would not be written back the same is refused."""
    no = Refusal("OutsideDomain", "a confusion table read from bytes")
    fields = _fields(bytes(data))
    if len(fields) < 3 or [n for n, _ in fields[:3]] != [b"record", b"classes", b"items"]:
        raise no
    if fields[0][1] != b"score-confusion" or not fields[1][1].isdigit() or not fields[2][1].isdigit():
        raise no
    classes = int(fields[1][1])
    if not 1 <= classes <= MAX_CLASSES:
        raise no
    cells = {}
    for name, value in fields[3:]:
        parts = value.split(b" ")
        if name != b"cell" or len(parts) != 3 or not all(p.isdigit() for p in parts):
            raise no
        t, g, n = (int(p) for p in parts)
        if t >= classes or g >= classes or n == 0 or n > U64_MAX or (t, g) in cells:
            raise no
        cells[(t, g)] = n
    if items(cells) > U64_MAX or table_bytes(cells, classes) != bytes(data):
        raise no
    return cells, classes


# --- the check --------------------------------------------------------------------------------------------------


def check(truth, given, classes, cells):
    """Whether the claimed table, of `classes` classes, is the table of the two lists at that number of classes."""
    if len(truth) != len(given):
        raise Refusal("OutsideDomain", "a confusion table")
    if any(not 0 <= label < classes for label in list(truth) + list(given)):
        return False
    counted = {}
    for pair in zip(truth, given):
        counted[pair] = counted.get(pair, 0) + 1
    return counted == {cell: n for cell, n in cells.items() if n}


# --- pairs in order ---------------------------------------------------------------------------------------------
#
# The second part, for the share of (high, low) pairs a score puts in order, by the same plain means:
#
#     pairs(high, low)                      (greater, tied, less, high, low), every pair taken one by one
#     pairs_value(g, t, l, high, low)       the five numbers as a value, with the crate's limits
#     share(value)                          twice / (2 high low) as a Fraction; None where there is no pair
#     Fold                                  a plain multiset of (side, score) with its counts, merged by adding
#     pairs_bytes, pairs_digest, pairs_read the one byte form of the five numbers, written and read
#     pairs_check(high, low, value, budget) whether the five numbers are those of the two lists
#
# A score is an int or a Fraction, and is compared as a number; a float is refused as inexact. The
# order of scores is the order of the numbers, so 1 and Fraction(2, 2) are one score.

from fractions import Fraction as _Fraction

MAX_SCORES = 65_536
PAIRS_LIMIT = 2**126  # high · low must stay below it
U128_MAX = 2**128 - 1
U32_MAX = 2**32 - 1
PAIRS = "pairs in order"
PAIRS_READ = "pairs in order read from bytes"


def score(value):
    """A score as an exact number; a float is refused as inexact, anything not a number as outside the domain."""
    if isinstance(value, float):
        raise Refusal("InexactRefused", "a float where a score is expected")
    if isinstance(value, (int, _Fraction)):
        number = _Fraction(value)
        if not (-(2**127) <= number.numerator <= I128_MAX and number.denominator <= I128_MAX):
            raise Refusal("Overflow", "an exact number")
        return number
    raise Refusal("OutsideDomain", "an exact number")


def pairs_value(greater, tied, less, high, low):
    """The five numbers as a value: high · low below 2^126, and the three counts summing to it."""
    for n in (greater, tied, less):
        if not 0 <= n <= U128_MAX:
            raise Refusal("OutsideDomain", PAIRS)
    for n in (high, low):
        if not 0 <= n <= U64_MAX:
            raise Refusal("OutsideDomain", PAIRS)
    if high * low >= PAIRS_LIMIT:
        raise Refusal("Overflow", PAIRS)
    if greater + tied + less != high * low:
        raise Refusal("OutsideDomain", PAIRS)
    return (greater, tied, less, high, low)


def pairs(high, low):
    """(greater, tied, less, high, low) of two lists of scores: every (h, l) pair counted one by one.

    Refused as the crate's one fold would refuse it: past `MAX_SCORES` distinct scores over the two sides.
    """
    high = [score(s) for s in high]
    low = [score(s) for s in low]
    if len(set(high) | set(low)) > MAX_SCORES:
        raise Refusal("OutsideDomain", PAIRS)
    greater = tied = less = 0
    for h in high:
        for l in low:
            if h > l:
                greater += 1
            elif h == l:
                tied += 1
            else:
                less += 1
    return pairs_value(greater, tied, less, len(high), len(low))


def twice(value):
    greater, tied, _, _, _ = value
    return 2 * greater + tied


def share(value):
    """The share of the pairs put in order, a tied pair one half: twice / (2 high low); None where there is no pair."""
    _, _, _, high, low = value
    return _Fraction(twice(value), 2 * high * low) if high * low else None


class Fold:
    """A plain multiset of (side, score): for each score held, its count on the high side and on the low side.

    A score is held while either count is above 0, so a count of 0 adds no score. Every change is made on a copy
    and kept only when nothing is refused, so a refused call leaves the fold as it was.
    """

    def __init__(self):
        self.counts = {}  # score -> [high count, low count]

    def copy(self):
        out = Fold()
        out.counts = {s: list(c) for s, c in self.counts.items()}
        return out

    def high(self):
        return sum(c[0] for c in self.counts.values())

    def low(self):
        return sum(c[1] for c in self.counts.values())

    def scores(self):
        return len(self.counts)

    def _taken(self, other):
        """The counts of this fold and another added score by score, refused where the crate refuses them."""
        out = {s: list(c) for s, c in self.counts.items()}
        for s, (h, l) in other.items():
            if h == 0 and l == 0:
                continue
            if s not in out:
                if len(out) >= MAX_SCORES:
                    raise Refusal("OutsideDomain", PAIRS)
                out[s] = [0, 0]
            out[s][0] += h
            out[s][1] += l
        if sum(c[0] for c in out.values()) > U64_MAX or sum(c[1] for c in out.values()) > U64_MAX:
            raise Refusal("Overflow", PAIRS)
        return out

    def add(self, side, value, count=1):
        """One score added `count` times to the side "high" or "low"."""
        s = score(value)
        if not 0 <= count <= U64_MAX:
            raise Refusal("OutsideDomain", "a count")
        self.counts = self._taken({s: [count, 0] if side == "high" else [0, count]})

    def merge(self, other):
        self.counts = self._taken(other.counts)

    def result(self):
        """The five numbers, from every pair of held scores weighted by their counts."""
        high, low = self.high(), self.low()
        if high * low >= PAIRS_LIMIT:
            raise Refusal("Overflow", PAIRS)
        greater = tied = less = 0
        for s, (h, _) in self.counts.items():
            for t, (_, l) in self.counts.items():
                if s > t:
                    greater += h * l
                elif s == t:
                    tied += h * l
                else:
                    less += h * l
        return pairs_value(greater, tied, less, high, low)


def pairs_bytes(value):
    greater, tied, less, high, low = value
    return (field("record", "score-pairs-in-order") + field("high", str(high)) + field("low", str(low))
            + field("greater", str(greater)) + field("tied", str(tied)) + field("less", str(less)))


def pairs_digest(value):
    return hashlib.sha256(pairs_bytes(value)).hexdigest()


def pairs_read(data):
    """The five numbers of the one byte form; anything that is not a value, or not written back the same, is refused."""
    no = Refusal("OutsideDomain", PAIRS_READ)
    data = bytes(data)
    try:
        fields = _fields(data)
    except Refusal:
        raise no from None
    names = [b"record", b"high", b"low", b"greater", b"tied", b"less"]
    if [n for n, _ in fields] != names or fields[0][1] != b"score-pairs-in-order":
        raise no
    if not all(v.isdigit() for _, v in fields[1:]):
        raise no
    high, low, greater, tied, less = (int(v) for _, v in fields[1:])
    try:
        value = pairs_value(greater, tied, less, high, low)
    except Refusal:
        raise no from None
    if pairs_bytes(value) != data:
        raise no
    return value


def pairs_check(high, low, value, budget):
    """Whether the five numbers are those of the two lists, judged by counting every pair within `budget` pairs.

    Refused as `BudgetSpent` where the lists hold more pairs than the budget, before any pair is compared.
    """
    high = [score(s) for s in high]
    low = [score(s) for s in low]
    if not 0 <= budget <= U32_MAX:
        raise Refusal("OutsideDomain", "a budget")
    if len(high) * len(low) > budget:
        raise Refusal("BudgetSpent", str(budget))
    greater, tied, less, claimed_high, claimed_low = value
    if (claimed_high, claimed_low) != (len(high), len(low)):
        return False
    if greater + tied + less != len(high) * len(low):
        return False
    counted = [0, 0, 0]
    for h in high:
        for l in low:
            counted[0 if h > l else 1 if h == l else 2] += 1
    return counted == [greater, tied, less]
