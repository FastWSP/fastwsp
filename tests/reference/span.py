"""A plain reference for `fastwsp.ground.span`: the slow, obvious method, standard library only.

Written from the definitions and from the byte forms as the design gives them, apart from the crate: nothing here
is taken from its code, and nothing here is fast. A text is a Python `str` without a lone surrogate. A span is a
tuple `(start, end, label)`, the half-open `[start, end)`. What the crate refuses, this raises as `Refusal`, with
the crate's words where the words are part of the answer.

    boundaries(text)                      every boundary as (bytes, scalar values, UTF-16 units)
    neighbours(text, offset, unit)        the two boundaries beside an offset
    convert(text, offset, source, target) an offset in another unit
    marks(text, stride), index_bytes(...) the sparse marks of an index, and its bytes
    cover(length, spans), cover_bytes     the one partition into maximal runs, and its bytes
    nest(spans), forest_bytes, crossing_bytes, depth, chain, innermost
"""
import hashlib
import struct

UNITS = ("byte", "scalar", "utf16")
ROOT = 2**64 - 1  # what a root's parent is in bytes


class Refusal(Exception):
    """What the crate refuses; the text is the reason where the reason is fixed."""


def digest(data):
    return hashlib.sha256(data).hexdigest()


# --- units -----------------------------------------------------------------------------------------------------


def boundaries(text):
    """Every boundary of a text, by Python's own encoders: before it, after each character, at its end."""
    out, b, u = [(0, 0, 0)], 0, 0
    for s, ch in enumerate(text, start=1):
        b += len(ch.encode("utf-8"))
        u += len(ch.encode("utf-16-le")) // 2
        out.append((b, s, u))
    return out


def neighbours(text, offset, unit):
    """The last boundary at or before the offset and the first at or after it, in that unit."""
    k = UNITS.index(unit)
    places = [b[k] for b in boundaries(text)]
    if offset > places[-1]:
        raise Refusal(f"{unit} offset {offset} is past the end, {places[-1]}")
    return max(p for p in places if p <= offset), min(p for p in places if p >= offset)


def convert(text, offset, source, target):
    """The target field of the one boundary whose source field is the offset."""
    lo, hi = neighbours(text, offset, source)
    if lo != hi:
        raise Refusal(f"{source} offset {offset} is inside a character; the boundaries beside it are {lo} and {hi}")
    k, t = UNITS.index(source), UNITS.index(target)
    (found,) = [b[t] for b in boundaries(text) if b[k] == offset]
    return found


def marks(text, stride):
    """Mark k, for k from 1 to floor(bytes / stride): the first boundary at or after byte k * stride."""
    all_of_them = boundaries(text)
    return [next(b for b in all_of_them if b[0] >= k * stride) for k in range(1, all_of_them[-1][0] // stride + 1)]


def index_bytes(stride, totals, the_marks):
    """`span-units 1`, the stride, the three totals, the number of marks, then each mark as three 64-bit fields."""
    out = b"span-units 1\n" + struct.pack("<5Q", stride, *totals, len(the_marks))
    return out + b"".join(struct.pack("<3Q", *m) for m in the_marks)


def index_of(text, stride):
    return index_bytes(stride, boundaries(text)[-1], marks(text, stride))


# --- cover -----------------------------------------------------------------------------------------------------


def labels_at(spans, position):
    """The labels of the spans that contain a position, increasing."""
    return tuple(sorted({label for start, end, label in spans if start <= position < end}))


def cover(length, spans):
    """The runs `(start, end, labels)`: position by position, a new run wherever the set of labels changes."""
    for start, end, _ in spans:
        if start > end or end > length:
            raise Refusal("a span does not lie within the sequence")
    runs = []
    for p in range(length):
        here = labels_at(spans, p)
        if runs and runs[-1][2] == here:
            runs[-1] = (runs[-1][0], p + 1, here)
        else:
            runs.append((p, p + 1, here))
    return runs


def cover_bytes(length, runs):
    """`span-cover 1`, the length, the number of runs, then each run: start, end, count, the labels in 32 bits."""
    out = b"span-cover 1\n" + struct.pack("<2Q", length, len(runs))
    for start, end, labels in runs:
        out += struct.pack("<3Q", start, end, len(labels)) + b"".join(struct.pack("<I", x) for x in labels)
    return out


# --- nesting ---------------------------------------------------------------------------------------------------


def crosses(a, b):
    """Whether span a crosses span b from the left."""
    return a[0] < b[0] < a[1] < b[1]


def canonical(spans):
    """The indices by start ascending, then end descending, then as given."""
    return sorted(range(len(spans)), key=lambda i: (spans[i][0], -spans[i][1], i))


def contains(spans, outer, inner):
    """Whether one span contains another; of two equal ones the one given later is the inner."""
    a, b = spans[outer], spans[inner]
    if (a[0], a[1]) == (b[0], b[1]):
        return outer < inner
    return a[0] <= b[0] and b[1] <= a[1]


def nest(spans):
    """`("crossing", first, second)` by a search of all pairs, or `("laminar", parents)`."""
    for start, end, _ in spans:
        if start >= end:
            raise Refusal("an empty span has no place in a nesting")
    order = canonical(spans)
    for second in order:  # the first in canonical order that some span crosses from the left
        from_the_left = [i for i in order if crosses(spans[i], spans[second])]
        if from_the_left:
            return ("crossing", from_the_left[-1], second)  # the last of them in canonical order
    parents = []
    for i in range(len(spans)):
        around = [q for q in range(len(spans)) if q != i and contains(spans, q, i)]
        inner = [q for q in around if all(contains(spans, c, q) for c in around if c != q)]
        assert len(inner) == (1 if around else 0), "in a family that nests the containers of a span are a chain"
        parents.append(inner[0] if inner else None)
    return ("laminar", parents)


def depth(spans, i):
    """How many spans contain span i."""
    return sum(1 for q in range(len(spans)) if q != i and contains(spans, q, i))


def chain(spans, position):
    """Every span that contains the position, outermost first (for a family that nests)."""
    holding = [i for i, (start, end, _) in enumerate(spans) if start <= position < end]
    return sorted(holding, key=lambda i: depth(spans, i))


def innermost(spans, position):
    along = chain(spans, position)
    return along[-1] if along else None


def forest_bytes(spans, parents):
    """`span-forest 1`, the number of spans, then each as given: start, end, label in 32 bits, parent."""
    out = b"span-forest 1\n" + struct.pack("<Q", len(spans))
    for (start, end, label), parent in zip(spans, parents):
        out += struct.pack("<2QIQ", start, end, label, ROOT if parent is None else parent)
    return out


def crossing_bytes(first, second):
    return b"span-crossing 1\n" + struct.pack("<2Q", first, second)
