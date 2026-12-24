"""A plain reference for fastwsp.ground.fact, written apart from the library and from its stated form alone: a
statement as a tuple, a store as a plain set of them, its bytes and their digest, the union of two stores, every
finding by a search over all pairs, a page of findings, the bytes of a list of findings, and a reader of a store's
bytes that refuses every form the writer does not give. Standard library only; it has no walk in step, no
stretch and no count by groups. tests/test_fact.py holds the built package against it.

A statement is the tuple (subject, relation, kind, value, denied, source, sureness): kind "name" or "whole",
value an int, denied a bool, sureness a Fraction from 0 to 1."""
import hashlib
from fractions import Fraction

MAX_FACTS = 1 << 22
MAX_PAGE = 1 << 16
I128 = (-(1 << 127), (1 << 127) - 1)
KINDS = ("agrees", "denied", "two_values")


def head(words):
    """A head line: the text, the fewest spaces that make the line with its line feed a multiple of 8 bytes."""
    line = words.encode("ascii")
    return line + b" " * (-(len(line) + 1) % 8) + b"\n"


def u64(n):
    return n.to_bytes(8, "little")


def i128(n):
    return n.to_bytes(16, "little", signed=True)


def key(f):
    """The canonical order: every part as a number, a name before a whole number, not denied before denied, the
    sureness as its reduced pair, numerator first."""
    s, r, kind, v, d, src, q = f
    return (s, r, 0 if kind == "name" else 1, v, 1 if d else 0, src, q.numerator, q.denominator)


def statement_bytes(f):
    s, r, kind, v, d, src, q = f
    return (u64(s) + u64(r) + u64(0 if kind == "name" else 1) + i128(v) + u64(1 if d else 0) + u64(src)
            + i128(q.numerator) + i128(q.denominator))


def valid(f, k):
    """Whether a statement may stand in a store over a table of k names."""
    s, r, kind, v, d, src, q = f
    if not (0 <= q <= 1) or not all(0 <= x < k for x in (s, r, src)):
        return False
    return 0 <= v < k if kind == "name" else I128[0] <= v <= I128[1]


class Store:
    """A store: the table's bytes and size, a set of singles, a set of statements and a limit."""

    def __init__(self, names_bytes, k, single, limit, facts=()):
        self.names_bytes, self.k, self.single, self.limit = names_bytes, k, frozenset(single), limit
        self.facts = set(facts)

    def ordered(self):
        return sorted(self.facts, key=key)

    def bytes(self):
        facts, single = self.ordered(), sorted(self.single)
        return (head(f"facts {len(facts)} {len(single)}") + hashlib.sha256(self.names_bytes).digest() + u64(self.k)
                + b"".join(u64(r) for r in single) + b"".join(statement_bytes(f) for f in facts))

    def digest(self):
        return hashlib.sha256(self.bytes()).hexdigest()


def new(names_bytes, k, single, limit):
    """The empty store, or None where it is refused: a limit above MAX_FACTS, a single that is not a name's number."""
    if limit > MAX_FACTS or any(not 0 <= r < k for r in single):
        return None
    return Store(names_bytes, k, single, limit)


def insert(store, f):
    """True, False, or None for a refusal (the store unchanged)."""
    if not valid(f, store.k):
        return None
    if f in store.facts:
        return False
    if len(store.facts) >= store.limit:
        return None
    store.facts.add(f)
    return True


def merge(a, b):
    """The union, or None where it is refused: two tables, or more statements than the larger limit."""
    if hashlib.sha256(a.names_bytes).digest() != hashlib.sha256(b.names_bytes).digest() or a.k != b.k:
        return None
    limit, facts = max(a.limit, b.limit), a.facts | b.facts
    if len(facts) > limit:
        return None
    return Store(a.names_bytes, a.k, a.single | b.single, limit, facts)


def is_pair(found, single, f, g):
    """Whether two distinct statements f < g are a finding of the kind, from the definitions alone."""
    if found == "agrees":
        return f[:5] == g[:5] and f[5] != g[5]
    if found == "denied":
        return f[:4] == g[:4] and f[4] != g[4]
    return f[1] in single and f[:2] == g[:2] and not f[4] and not g[4] and f[2:4] != g[2:4]


def findings(store, found):
    """Every finding of the kind, each once as (first, second) with first < second, in increasing (first, second)."""
    facts = store.ordered()
    return [(found, facts[i], facts[j]) for i in range(len(facts)) for j in range(i + 1, len(facts))
            if is_pair(found, store.single, facts[i], facts[j])]


def page(store, found, skip, most):
    """The findings numbered skip to skip + most - 1, or None where most is above MAX_PAGE."""
    if most > MAX_PAGE:
        return None
    return findings(store, found)[skip:skip + most]


def findings_bytes(list_):
    return head(f"findings {len(list_)}") + b"".join(
        u64(KINDS.index(found)) + statement_bytes(f) + statement_bytes(g) for found, f, g in list_)


def stretch_pairs(store):
    """The comparisons a recount by stretches of one (subject, relation) needs."""
    sizes = {}
    for f in store.facts:
        sizes[f[:2]] = sizes.get(f[:2], 0) + 1
    return sum(n * (n - 1) // 2 for n in sizes.values())


def verify(store, found, given, budget):
    """"accept" where the list is exactly the findings of the kind in order, "refuse" where it is not and a fault
    shows before any recount, "budget" where every finding given is true and in order and the recount costs more
    than the budget."""
    truth = findings(store, found)
    truths = set(truth)
    prior = None
    for g in given:
        if g not in truths:
            return "refuse"
        if prior is not None and (key(g[1]), key(g[2])) <= (key(prior[1]), key(prior[2])):
            return "refuse"
        prior = g
    if stretch_pairs(store) > budget:
        return "budget"
    return "accept" if len(given) == len(truth) else "refuse"


def verify_merge(a, b, merged):
    """Whether merged is exactly the union of a and b over one table (its limit aside)."""
    same = {hashlib.sha256(x.names_bytes).digest() for x in (a, b, merged)}
    return (len(same) == 1 and a.k == b.k == merged.k and merged.facts == a.facts | b.facts
            and merged.single == a.single | b.single)


def read(data, names_bytes, k, limit):
    """The store whose bytes these are, or None where they are refused: every form bytes() does not write."""
    if limit > MAX_FACTS:
        return None
    end = data.find(b"\n")
    if end < 0 or (end + 1) % 8:
        return None
    line = data[:end]
    if not line.isascii():
        return None
    words = line.rstrip(b" ").split(b" ")
    if len(words) != 3 or words[0] != b"facts" or head(line.rstrip(b" ").decode("ascii")) != data[:end + 1]:
        return None
    if not all(w.isdigit() and (w == b"0" or not w.startswith(b"0")) for w in words[1:]):
        return None
    n, j = int(words[1]), int(words[2])
    at = end + 1
    if len(data) != at + 40 + 8 * j + 88 * n or n > limit:
        return None
    if data[at:at + 32] != hashlib.sha256(names_bytes).digest() or int.from_bytes(data[at + 32:at + 40], "little") != k:
        return None
    at += 40
    single = [int.from_bytes(data[at + 8 * i:at + 8 * i + 8], "little") for i in range(j)]
    if any(r >= k for r in single) or any(single[i] >= single[i + 1] for i in range(j - 1)):
        return None
    at += 8 * j
    facts = []
    for i in range(n):
        b = data[at + 88 * i:at + 88 * i + 88]
        s, r, kind = (int.from_bytes(b[o:o + 8], "little") for o in (0, 8, 16))
        v = int.from_bytes(b[24:40], "little", signed=True)
        d, src = (int.from_bytes(b[o:o + 8], "little") for o in (40, 48))
        num = int.from_bytes(b[56:72], "little", signed=True)
        den = int.from_bytes(b[72:88], "little", signed=True)
        if kind > 1 or d > 1 or den <= 0 or num < 0 or num > den or Fraction(num, den).denominator != den:
            return None
        f = (s, r, "name" if kind == 0 else "whole", v, d == 1, src, Fraction(num, den))
        if not valid(f, k):
            return None
        facts.append(f)
    if any(key(facts[i]) >= key(facts[i + 1]) for i in range(n - 1)):
        return None
    return Store(names_bytes, k, single, limit, facts)
