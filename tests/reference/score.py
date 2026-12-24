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
