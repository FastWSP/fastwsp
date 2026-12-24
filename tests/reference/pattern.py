"""A plain reference for fastwsp.ground.pattern, written apart from the library and from its laws alone: a pattern
as a tuple, its normal form, its text and digest, a strict reading of a text, the meaning of a pattern on a text as
the set of places each node can end at, the derivative by a symbol from its rules, the automaton of the derivatives
and its bytes, and the walks of a whole match, the longest match, the leftmost-longest spans and where a text can no
longer be completed. Standard library only. The meaning by sets of places takes no derivative, so it is the second
opinion on everything the derivatives build. tests/test_pattern_reference.py holds the built package against it."""
import bisect
import hashlib

TOP = 2**32 - 1
MAX_NODES = 256
MAX_RANGES = 512
MAX_LETTERS = 1024
MAX_STATES = 4096
MAX_CELLS = 1 << 22

NONE = ("none",)
EMPTY = ("empty",)
ANY = ("not", NONE)


class Refusal(Exception):
    """What the package refuses with: kind is "outside", "budget" or "grammar"; budget or the lines go with it."""

    def __init__(self, kind, budget=None, lines=None):
        super().__init__(kind, budget, lines)
        self.kind = kind
        self.budget = budget
        self.lines = lines


# A pattern is a tuple: ("none",), ("empty",), ("class", ((lo, hi), ...)), ("seq", parts), ("alt", parts),
# ("both", parts), ("not", r), ("star", r). The same tuples, not yet in normal form, are the trees as written.


def lines(p):
    """The node lines of p, children before their parent."""
    out = []
    stack = [(p, False)]
    while stack:
        node, done = stack.pop()
        k = node[0]
        if k in ("none", "empty"):
            out.append(k)
        elif k == "class":
            out.append("class " + " ".join(f"{lo}-{hi}" for lo, hi in node[1]))
        elif done:
            out.append(f"{k} {len(node[1])}" if k in ("seq", "alt", "both") else k)
        else:
            stack.append((node, True))
            members = node[1] if k in ("seq", "alt", "both") else (node[1],)
            for m in reversed(members):
                stack.append((m, False))
    return out


def text(p):
    return "pattern\n" + "".join(line + "\n" for line in lines(p))


def body(p):
    return "".join(line + "\n" for line in lines(p)).encode("ascii")


def digest(p):
    return hashlib.sha256(text(p).encode("ascii")).hexdigest()


def nodes(p):
    return len(lines(p))


# The normal form, N1 to N4. Each of these takes parts already in normal form; `capped` refuses past MAX_NODES.


def norm_class(ranges):
    merged = []
    for lo, hi in sorted(ranges):
        if merged and lo <= merged[-1][1] + 1:
            merged[-1] = (merged[-1][0], max(merged[-1][1], hi))
        else:
            merged.append((lo, hi))
    return ("class", tuple(merged)) if merged else NONE


def norm_seq(parts):
    flat = []
    for p in parts:
        flat.extend(p[1] if p[0] == "seq" else (p,))
    if NONE in flat:
        return NONE
    flat = [p for p in flat if p != EMPTY]
    if not flat:
        return EMPTY
    return flat[0] if len(flat) == 1 else ("seq", tuple(flat))


def _set(kind, parts, absorbing, unit):
    flat = []
    for p in parts:
        flat.extend(p[1] if p[0] == kind else (p,))
    if absorbing in flat:
        return absorbing
    kept = {}
    for p in flat:
        if p != unit:
            kept[body(p)] = p
    if not kept:
        return unit
    if len(kept) == 1:
        return next(iter(kept.values()))
    return (kind, tuple(kept[b] for b in sorted(kept)))


def norm_alt(parts):
    return _set("alt", parts, ANY, NONE)


def norm_both(parts):
    return _set("both", parts, NONE, ANY)


def norm_not(r):
    return r[1] if r[0] == "not" else ("not", r)


def norm_star(r):
    if r[0] == "star":
        return r
    if r in (EMPTY, NONE):
        return EMPTY
    return ("star", r)


def capped(p):
    if nodes(p) > MAX_NODES:
        raise Refusal("outside")
    return p


def symbols(ranges):
    if len(ranges) > MAX_RANGES or any(lo > hi for lo, hi in ranges):
        raise Refusal("outside")
    return norm_class(ranges)


def build(tree):
    """The value the constructors give for a tree as written, with their caps."""
    k = tree[0]
    if k == "none":
        return NONE
    if k == "empty":
        return EMPTY
    if k == "class":
        return symbols(tree[1])
    if k in ("seq", "alt", "both"):
        made = [build(m) for m in tree[1]]
        return capped({"seq": norm_seq, "alt": norm_alt, "both": norm_both}[k](made))
    inner = build(tree[1])
    return capped(norm_not(inner) if k == "not" else norm_star(inner))


# The meaning on a text: for each node, the set of places each start can end at. No derivative is taken.


def ends(tree, t):
    """ends(tree, t)[i] is the set of j with tree matching t[i:j]."""
    n = len(t)
    k = tree[0]
    if k == "none":
        return [frozenset() for _ in range(n + 1)]
    if k == "empty":
        return [frozenset((i,)) for i in range(n + 1)]
    if k == "class":
        return [
            frozenset((i + 1,)) if i < n and any(lo <= t[i] <= hi for lo, hi in tree[1]) else frozenset()
            for i in range(n + 1)
        ]
    if k == "seq":
        cur = [frozenset((i,)) for i in range(n + 1)]
        for part in tree[1]:
            e = ends(part, t)
            cur = [frozenset(j for m in cur[i] for j in e[m]) for i in range(n + 1)]
        return cur
    if k in ("alt", "both"):
        tables = [ends(part, t) for part in tree[1]]
        if k == "alt":
            return [frozenset().union(*(e[i] for e in tables)) for i in range(n + 1)]
        return [frozenset.intersection(*(e[i] for e in tables)) for i in range(n + 1)]
    e = ends(tree[1], t)
    if k == "not":
        return [frozenset(range(i, n + 1)) - e[i] for i in range(n + 1)]
    out = []
    for i in range(n + 1):
        reach, todo = {i}, [i]
        while todo:
            m = todo.pop()
            for j in e[m]:
                if j > m and j not in reach:
                    reach.add(j)
                    todo.append(j)
        out.append(frozenset(reach))
    return out


def matches(tree, t):
    return len(t) in ends(tree, t)[0]


def longest_from(table, s):
    return max(table[s]) if table[s] else None


def spans_of(table, n):
    """M6, read off the table of places."""
    out, p = [], 0
    while p < n:
        e = longest_from(table, p)
        if e is not None and e > p:
            out.append((p, e))
            p = e
        else:
            p += 1
    return out


def spans_hold(table, n, spans):
    """Whether a list of spans is the one list steps 1 to 3 of the checker accept."""
    last = 0
    for s, e in spans:
        if not (s < e <= n) or s < last:
            return False
        last = e
    inside = set()
    for s, e in spans:
        if e not in table[s] or any(j > e for j in table[s]):
            return False
        inside.update(range(s, e))
    return all(not any(j > g for j in table[g]) for g in range(n + 1) if g not in inside and g < n)


def cells_refused(p, n):
    return nodes(p) * (n + 1) ** 2 > MAX_CELLS


# The derivative, from its rules, every result put through the normal form; the cap only on the whole result.


def nullable(p):
    k = p[0]
    if k == "empty" or k == "star":
        return True
    if k in ("none", "class"):
        return False
    if k in ("seq", "both"):
        return all(nullable(m) for m in p[1])
    if k == "alt":
        return any(nullable(m) for m in p[1])
    return not nullable(p[1])


def _d(p, a):
    k = p[0]
    if k in ("none", "empty"):
        return NONE
    if k == "class":
        return EMPTY if any(lo <= a <= hi for lo, hi in p[1]) else NONE
    if k == "seq":
        parts = p[1]
        terms = []
        for i, r in enumerate(parts):
            terms.append(norm_seq((_d(r, a),) + parts[i + 1 :]))
            if not nullable(r):
                break
        return norm_alt(terms)
    if k == "alt":
        return norm_alt([_d(m, a) for m in p[1]])
    if k == "both":
        return norm_both([_d(m, a) for m in p[1]])
    if k == "not":
        return norm_not(_d(p[1], a))
    return norm_seq((_d(p[1], a), p))


def derivative(p, a):
    return capped(_d(p, a))


# The automaton of the derivatives.


def classes(p):
    out, stack = [], [p]
    while stack:
        q = stack.pop()
        if q[0] == "class":
            out.append(q[1])
        elif q[0] in ("seq", "alt", "both"):
            stack.extend(q[1])
        elif q[0] in ("not", "star"):
            stack.append(q[1])
    return out


def cuts(p):
    found = {0}
    for ranges in classes(p):
        for lo, hi in ranges:
            found.add(lo)
            if hi < TOP:
                found.add(hi + 1)
    return sorted(found)


class Automaton:
    def __init__(self, p, budget):
        if budget > MAX_STATES:
            raise Refusal("outside")
        self.pattern = p
        self.cuts = cuts(p)
        if len(self.cuts) > MAX_LETTERS:
            raise Refusal("outside")
        if budget == 0:
            raise Refusal("budget", budget)
        states, index, table = [p], {text(p): 0}, []
        q = 0
        while q < len(states):
            row = []
            for c in self.cuts:
                d = _d(states[q], c)
                key = text(d)
                if key not in index:
                    if nodes(d) > MAX_NODES:
                        raise Refusal("outside")
                    if len(states) >= budget:
                        raise Refusal("budget", budget)
                    index[key] = len(states)
                    states.append(d)
                row.append(index[key])
            table.append(row)
            q += 1
        self.table = table
        self.accept = [nullable(s) for s in states]
        alive = list(self.accept)
        changed = True
        while changed:
            changed = False
            for q, row in enumerate(table):
                if not alive[q] and any(alive[r] for r in row):
                    alive[q] = changed = True
        self.alive = alive

    @property
    def states(self):
        return len(self.table)

    def letter(self, symbol):
        return bisect.bisect_right(self.cuts, symbol) - 1

    def text(self):
        out = ["pattern-automaton", "pattern " + digest(self.pattern), f"states {self.states}"]
        out.append("cuts " + " ".join(str(c) for c in self.cuts))
        for q, row in enumerate(self.table):
            words = ["accept" if self.accept[q] else "reject", "alive" if self.alive[q] else "dead"]
            out.append(f"state {q} " + " ".join(words + [str(r) for r in row]))
        return "".join(line + "\n" for line in out)

    def end(self, t):
        q = 0
        for x in t:
            q = self.table[q][self.letter(x)]
        return q

    def matches(self, t):
        return self.accept[self.end(t)]

    def dead_at(self, t):
        q = 0
        for k in range(len(t) + 1):
            if not self.alive[q]:
                return k
            if k < len(t):
                q = self.table[q][self.letter(t[k])]
        return None

    def walk(self, t, s):
        """The longest match from s, and the symbols read to find it (M7)."""
        q, best, read = 0, (s if self.accept[0] else None), 0
        p = s
        while self.alive[q] and p < len(t):
            q = self.table[q][self.letter(t[p])]
            read += 1
            p += 1
            if self.accept[q]:
                best = p
        return best, read

    def spans(self, t):
        """The spans of M6 and the steps of M7."""
        out, steps, p = [], 0, 0
        while p < len(t):
            e, read = self.walk(t, p)
            steps += read
            if e is not None and e > p:
                out.append((p, e))
                p = e
            else:
                p += 1
        return out, steps


# The reader: which texts are a value's text, and which lines a refusal names.

_WORDS = {"none", "empty", "not", "star"}


def _number(word):
    if not word or len(word) > 10 or not word.isdigit() or not word.isascii():
        return None
    if len(word) > 1 and word[0] == "0":
        return None
    n = int(word)
    return n if n <= TOP else None


def _node(line):
    """A node line read alone: ("none",) and so on, ("class", ranges), ("seq", n); None where it does not read."""
    if line in _WORDS:
        return (line,)
    words = line.split(" ")
    if words[0] == "class" and len(words) >= 2:
        ranges = []
        for w in words[1:]:
            pair = w.split("-")
            if len(pair) != 2:
                return None
            lo, hi = _number(pair[0]), _number(pair[1])
            if lo is None or hi is None or lo > hi or (ranges and lo < ranges[-1][1] + 2):
                return None
            ranges.append((lo, hi))
        return ("class", tuple(ranges))
    if words[0] in ("seq", "alt", "both") and len(words) == 2:
        n = _number(words[1])
        return (words[0], n) if n is not None and n >= 2 else None
    return None


def read(source):
    """The value a text is the text of; Refusal("grammar", lines=...) or Refusal("outside") where it is none."""
    pieces = source.split("\n")
    whole, last = pieces[:-1], pieces[-1]
    all_lines = whole + ([last] if last else [])
    if len(all_lines) - 1 > MAX_NODES:
        raise Refusal("outside")
    for line in all_lines[1:]:
        if line.startswith("class ") and len(line.split(" ")) - 1 > MAX_RANGES:
            raise Refusal("outside")
    bad = []
    if not all_lines or all_lines[0] != "pattern":
        bad.append(1)
    for i, line in enumerate(all_lines[1:], start=2):
        if _node(line) is None:
            bad.append(i)
    if last or not source:
        bad.append(max(1, len(all_lines)))
    if bad:
        raise Refusal("grammar", lines=sorted(set(bad)))
    stack = []
    for i, line in enumerate(all_lines[1:], start=2):
        node = _node(line)
        k = node[0]
        if k in ("seq", "alt", "both"):
            n = node[1]
            if len(stack) < n:
                raise Refusal("grammar", lines=[i])
            members = stack[len(stack) - n :]
            del stack[len(stack) - n :]
            stack.append({"seq": norm_seq, "alt": norm_alt, "both": norm_both}[k](members))
        elif k in ("not", "star"):
            if not stack:
                raise Refusal("grammar", lines=[i])
            r = stack.pop()
            stack.append(norm_not(r) if k == "not" else norm_star(r))
        elif k == "class":
            stack.append(norm_class(node[1]))
        else:
            stack.append(node)
    if len(stack) != 1:
        raise Refusal("grammar", lines=[len(all_lines)])
    value = stack[0]
    own = text(value).split("\n")[:-1]
    if own != all_lines:
        first = next((i for i, (x, y) in enumerate(zip(own, all_lines), start=1) if x != y), None)
        raise Refusal("grammar", lines=[first if first is not None else min(len(own), len(all_lines)) + 1])
    return value
