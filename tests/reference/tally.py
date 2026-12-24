"""A plain reference of the two token tallies, written apart from the library.

The standard library only, and nothing of fastwsp: each function below is the definition of the design
(FASTWSP-SPEC-LLD.md, the section of TALLY-PAIRS and TALLY-HEAVY) written out in the slowest plain way, so
that tests/test_tally.py can hold the built package to it.

A mark is a token (a `str`) or a cut (`None`). A token's order is the order of its UTF-8 bytes.
"""

LIMIT = 2**64 - 1


def field(name, value):
    """One ledger field: the name, a space, the value's length in bytes, a line feed, the value, a line feed."""
    return name.encode() + b" " + str(len(value)).encode() + b"\n" + value + b"\n"


def number(n):
    """A whole number as its field value: decimal, no sign, no leading zero."""
    return str(n).encode()


# The pair count.


class Pairs:
    """What a pair fold holds: the reach, the counts, the head and the tail."""

    def __init__(self, reach, tokens=0, cuts=0, head=(), tail=(), ones=None, pairs=None):
        self.reach = reach
        self.tokens = tokens
        self.cuts = cuts
        self.head = list(head)
        self.tail = list(tail)
        self.ones = dict(ones or {})
        self.pairs = dict(pairs or {})

    def copy(self):
        return Pairs(self.reach, self.tokens, self.cuts, self.head, self.tail, self.ones, self.pairs)

    def same(self, other):
        return (
            self.reach == other.reach
            and self.tokens == other.tokens
            and self.cuts == other.cuts
            and self.head == other.head
            and self.tail == other.tail
            and self.ones == other.ones
            and self.pairs == other.pairs
        )

    def entries(self):
        return len(self.ones) + len(self.pairs)


def pairs_of(marks, reach):
    """The pair count of the marks at a reach, by two plain loops over positions."""
    marks = list(marks)
    out = Pairs(reach)
    for mark in marks:
        if mark is None:
            out.cuts += 1
        else:
            out.tokens += 1
            out.ones[mark] = out.ones.get(mark, 0) + 1
    for i, first in enumerate(marks):
        if first is None:
            continue
        for j in range(i + 1, len(marks)):
            if j - i > reach:
                break
            if any(marks[at] is None for at in range(i, j + 1)):
                continue
            key = (first, marks[j])
            out.pairs[key] = out.pairs.get(key, 0) + 1
    where = [at for at, mark in enumerate(marks) if mark is None]
    opening = marks[: where[0]] if where else marks
    closing = marks[where[-1] + 1 :] if where else marks
    out.head = opening[:reach]
    out.tail = closing[max(0, len(closing) - reach) :]
    return out


def pairs_merge(a, b):
    """The merge of two pair counts of one reach: the count of a's marks followed by b's."""
    if a.reach != b.reach:
        raise ValueError("two reaches")
    reach = a.reach
    out = a.copy()
    out.tokens = a.tokens + b.tokens
    out.cuts = a.cuts + b.cuts
    for token, count in b.ones.items():
        out.ones[token] = out.ones.get(token, 0) + count
    for key, count in b.pairs.items():
        out.pairs[key] = out.pairs.get(key, 0) + count
    for back in range(1, len(a.tail) + 1):
        for forth, second in enumerate(b.head):
            if back + forth <= reach:
                key = (a.tail[len(a.tail) - back], second)
                out.pairs[key] = out.pairs.get(key, 0) + 1
    out.head = list(a.head) if a.cuts else (a.head + b.head)[:reach]
    joined = a.tail + b.tail
    out.tail = list(b.tail) if b.cuts else joined[max(0, len(joined) - reach) :]
    return out


def pairs_bytes(fold):
    """The canonical bytes of a pair count."""
    out = field("record", b"tally-pairs")
    out += field("reach", number(fold.reach))
    out += field("tokens", number(fold.tokens))
    out += field("cuts", number(fold.cuts))
    out += field("head", number(len(fold.head)))
    for token in fold.head:
        out += field("token", token.encode())
    out += field("tail", number(len(fold.tail)))
    for token in fold.tail:
        out += field("token", token.encode())
    out += field("ones", number(len(fold.ones)))
    for token in sorted(fold.ones, key=str.encode):
        out += field("token", token.encode()) + field("count", number(fold.ones[token]))
    out += field("pairs", number(len(fold.pairs)))
    for key in sorted(fold.pairs, key=lambda pair: (pair[0].encode(), pair[1].encode())):
        out += field("first", key[0].encode()) + field("second", key[1].encode())
        out += field("count", number(fold.pairs[key]))
    return out


def stretches(marks):
    """The marks as the calls that build them: each run of tokens as one list, each cut as `None`."""
    calls, run = [], []
    for mark in marks:
        if mark is None:
            if run:
                calls.append(run)
                run = []
            calls.append(None)
        else:
            run.append(mark)
    if run:
        calls.append(run)
    return calls


# The frequent tokens.


class Heavy:
    """What a heavy fold holds: the number of counters, the tokens seen, and the counters."""

    def __init__(self, counters, seen=0, held=None):
        self.counters = counters
        self.seen = seen
        self.held = dict(held or {})

    def copy(self):
        return Heavy(self.counters, self.seen, self.held)

    def kept(self):
        return sum(self.held.values())

    def slack(self):
        return (self.seen - self.kept()) // (self.counters + 1)

    def items(self):
        """Count descending, then token bytes ascending."""
        return sorted(self.held.items(), key=lambda item: (-item[1], item[0].encode()))


def heavy_of(tokens, counters):
    """The summary of a stream under a fixed number of counters, token by token."""
    out = Heavy(counters)
    for token in tokens:
        if token in out.held:
            out.held[token] += 1
        elif len(out.held) < counters:
            out.held[token] = 1
        else:
            out.held = {t: c - 1 for t, c in out.held.items() if c > 1}
        out.seen += 1
    return out


def heavy_merge(a, b):
    """The merge of two summaries of one number of counters."""
    if a.counters != b.counters:
        raise ValueError("two numbers of counters")
    out = a.copy()
    out.seen = a.seen + b.seen
    for token, count in b.held.items():
        out.held[token] = out.held.get(token, 0) + count
    if len(out.held) > out.counters:
        cut = sorted(out.held.values(), reverse=True)[out.counters]
        out.held = {t: c - cut for t, c in out.held.items() if c > cut}
    return out


def heavy_bytes(fold):
    """The canonical bytes of a summary."""
    out = field("record", b"tally-heavy")
    out += field("counters", number(fold.counters))
    out += field("seen", number(fold.seen))
    out += field("held", number(len(fold.held)))
    for token in sorted(fold.held, key=str.encode):
        out += field("token", token.encode()) + field("count", number(fold.held[token]))
    return out


def heavy_holds(tokens, fold):
    """Whether a summary is one the tokens allow: the four conditions of the check, counted again."""
    tokens = list(tokens)
    true = {}
    for token in tokens:
        true[token] = true.get(token, 0) + 1
    if any(token not in true for token in fold.held):
        return False
    if fold.seen != len(tokens):
        return False
    if len(fold.held) > fold.counters or any(count < 1 for count in fold.held.values()):
        return False
    kept = sum(fold.held.values())
    if kept > fold.seen:
        return False
    slack = (fold.seen - kept) // (fold.counters + 1)
    return all(fold.held.get(token, 0) <= count <= fold.held.get(token, 0) + slack for token, count in true.items())


def sequences(letters, longest):
    """Every sequence over the letters up to a length, the shortest first."""
    level = [()]
    for _ in range(longest + 1):
        yield from level
        level = [one + (letter,) for one in level for letter in letters]
