"""A plain reference for the closed sets of a table and its canonical base, `fastwsp.make.concept`: the slow,
obvious method, standard library only.

Written from the laws as the design states them, apart from the crate: nothing here is taken from its code, and
nothing here is fast. A table is a count of attributes `m` and a list of rows, each a set of attributes. A set is a
tuple of its members, increasing; a refusal is the name of its kind, returned in place of a value.

The closed sets are found by trying every set of attributes for being its own closure, and the pseudo-closed sets
by trying every set against the definition, smallest first; both then put in the order by sorting. Only one
shortcut is taken, and it is proved from the definitions: every closed set holds the closure of the empty set (a
closure grows with its set), and so does every pseudo-closed set but the empty set (the empty set is inside it, and
is pseudo-closed when it is not closed). So the sets tried are the empty set and every set that holds that closure,
which is every set of attributes when the closure of the empty set is empty.

    extent(rows, b) / intent(m, rows, a) / closure(m, rows, b)   the group, what it shares, and the closure
    later(m, b, c)                    whether `c` comes after `b` in the order
    closed_sets(m, rows)              every closed set, in the order
    pseudo_closed(m, rows)            every pseudo-closed set, in the order
    base(m, rows) / walked(m, rows)   the canonical base, and the closed and pseudo-closed sets in the order
    next_intent(m, rows, after)       the first closed set after `after`, or None
    concepts(m, rows, after, limit)   the first `limit` closed sets after `after`
    implications(m, rows, budget)     the base, or "OutsideDomain", or ("BudgetSpent", budget)
    rule_closure(m, rules, x)         the least set that holds `x` and keeps every rule
    context_text / listing_text / basis_text, digest   the canonical texts and their SHA-256
    new_context / new_listing / new_basis              the name of the first refusal, or None
    listing_holds / basis_holds       the checkers' verdicts, from the definitions
    pre_saturated / saturated / minimal_nodes   the minimal nodes of Guigues and Duquenne (1986), by their own
                                      definitions, for the family of every informative implication of the table

The last three follow Guigues and Duquenne (1986), read on the pages of the copy Numdam digitised: the
pre-saturation of a set `A`, its formula (4) on p. 12, is `A` with the closure of every set `B` inside `A` and not
equal to it whose closure is not that of `A`, `B` taken from a family of gaps (sets that are not closed; a closed `B`
adds nothing, being inside `A`); the saturation, (10) on p. 13, repeats it until nothing is added; a node of
non-redundancy, (12) on p. 13, is a set that is its own saturation and not closed; and a node is minimal, (14) on
p. 14, when no set inside it and not equal to it is its own saturation with the same closure. Every set is tried.
"""
import hashlib
from itertools import combinations

MAX_OBJECTS = 1 << 16
MAX_ATTRIBUTES = 1 << 10
MAX_CELLS = 1 << 22
MAX_LISTED = 1 << 16
MAX_RULES = 1 << 16
U32_MAX = 2**32 - 1


def tup(s):
    return tuple(sorted(set(s)))


def later(m, b, c):
    """Whether `c` comes after `b`: the smallest attribute in exactly one of them is in `c`."""
    diff = set(b) ^ set(c)
    return bool(diff) and min(diff) in set(c)


def order_key(m, s):
    """A number that rises with the order: attribute 0 the first binary digit, attribute m - 1 the last."""
    return sum(1 << (m - 1 - i) for i in s)


def ordered(m, sets):
    return sorted((tup(s) for s in sets), key=lambda s: order_key(m, s))


def extent(rows, b):
    b = set(b)
    return tuple(g for g, r in enumerate(rows) if b <= set(r))


def intent(m, rows, a):
    shared = set(range(m))
    for g in a:
        shared &= set(rows[g])
    return tup(shared)


def closure(m, rows, b):
    return intent(m, rows, extent(rows, b))


def subsets(items):
    items = list(items)
    for k in range(len(items) + 1):
        for c in combinations(items, k):
            yield c


def tried(m, rows):
    """The empty set and every set that holds the closure of the empty set (see the header)."""
    c0 = closure(m, rows, ())
    free = [a for a in range(m) if a not in c0]
    out = {tup(c0 + s) for s in subsets(free)}
    out.add(())
    return out


def closed_sets(m, rows):
    return ordered(m, [s for s in tried(m, rows) if closure(m, rows, s) == s])


def pseudo_closed(m, rows):
    """The definition, smallest first: not closed, and holding the closure of every smaller pseudo-closed set inside it."""
    found = []
    for s in sorted(tried(m, rows), key=len):
        ss, shut = set(s), closure(m, rows, s)
        if shut == s:
            continue
        if all(qc <= ss for q, qc in found if q < ss):
            found.append((ss, set(shut)))
    return ordered(m, [q for q, _ in found])


def base(m, rows):
    return [(p, tup(set(closure(m, rows, p)) - set(p))) for p in pseudo_closed(m, rows)]


def walked(m, rows):
    """The closed and the pseudo-closed sets in the order: the sets the walk meets, `t` of them."""
    return ordered(m, set(closed_sets(m, rows)) | set(pseudo_closed(m, rows)))


def next_intent(m, rows, after):
    cs = closed_sets(m, rows)
    if after is None:
        return cs[0]
    for c in cs:
        if later(m, after, c):
            return c
    return None


def concepts(m, rows, after, limit):
    """The first `limit` closed sets after `after`, from the first when `after` is None."""
    if limit > MAX_LISTED:
        return "OutsideDomain"
    cs = closed_sets(m, rows)
    if after is not None:
        cs = [c for c in cs if later(m, after, c)]
    return cs[:limit]


def implications(m, rows, budget, max_rules=MAX_RULES):
    """Law I5: each set the walk meets costs one unit before it is looked at; the (max_rules + 1)-th pseudo-closed
    set met within the budget is a refusal, as is a budget short of the walk."""
    pseudo = set(pseudo_closed(m, rows))
    met = 0
    for k, s in enumerate(walked(m, rows), start=1):
        if k > budget:
            return ("BudgetSpent", budget)
        if s in pseudo:
            met += 1
            if met > max_rules:
                return "OutsideDomain"
    return base(m, rows)


def rule_closure(m, rules, x):
    """The least set that holds `x` and keeps every rule: add each conclusion whose premise is held, until none adds."""
    s = set(x)
    grew = True
    while grew:
        grew = False
        for p, q in rules:
            if set(p) <= s and not set(q) <= s:
                s |= set(q)
                grew = True
    return tup(s)


def show(s):
    return " ".join(str(a) for a in sorted(s)) if s else "none"


def context_text(m, rows):
    lines = ["concept-context", f"objects {len(rows)}", f"attributes {m}"] + [f"row {show(r)}" for r in rows]
    return "".join(line + "\n" for line in lines)


def listing_text(m, after, intents):
    lines = ["concept-listing", f"attributes {m}", "after start" if after is None else f"after {show(after)}"]
    lines += [f"intent {show(s)}" for s in intents]
    return "".join(line + "\n" for line in lines)


def basis_text(m, rules):
    lines = ["concept-basis", f"attributes {m}"]
    for p, q in rules:
        lines += [f"premise {show(p)}", f"gives {show(q)}"]
    return "".join(line + "\n" for line in lines)


def digest(text):
    return hashlib.sha256(text.encode("utf-8")).hexdigest()


def last(after, intents):
    return intents[-1] if intents else after


def ended(m, after, intents):
    tail = last(after, intents)
    return tail is not None and tup(tail) == tuple(range(m))


def whole(m, after, intents):
    return after is None and ended(m, after, intents)


def new_context(m, rows):
    """The first refusal of the table's constructor, rows given as members (so a row's width is `m`)."""
    if any(a < 0 or a >= m for r in rows for a in r):
        return "OutsideDomain"  # the set's own refusal, met as the rows are made
    if m > MAX_ATTRIBUTES or len(rows) > MAX_OBJECTS or len(rows) * m > MAX_CELLS:
        return "OutsideDomain"
    return None


def new_listing(m, after, intents):
    sets = ([after] if after is not None else []) + list(intents)
    if any(a < 0 or a >= m for s in sets for a in s):
        return "OutsideDomain"
    if m > MAX_ATTRIBUTES or len(intents) > MAX_LISTED:
        return "OutsideDomain"
    if any(not later(m, b, c) for b, c in zip(intents, intents[1:])):
        return "OutsideDomain"
    if after is not None and intents and not later(m, after, intents[0]):
        return "OutsideDomain"
    return None


def new_basis(m, rules):
    if any(a < 0 or a >= m for p, q in rules for a in tuple(p) + tuple(q)):
        return "OutsideDomain"
    if m > MAX_ATTRIBUTES or len(rules) > MAX_RULES:
        return "OutsideDomain"
    for p, q in rules:
        if not q or set(p) & set(q):
            return "OutsideDomain"
    if any(not later(m, a[0], b[0]) for a, b in zip(rules, rules[1:])):
        return "OutsideDomain"
    return None


def listing_holds(m, rows, attributes, after, intents):
    """A listing holds when it is what `concepts` gives for its own start and length: the closed sets that follow
    `after` (or from the first), one after another, none left out and none put in."""
    if attributes != m:
        return False
    return [tup(s) for s in intents] == concepts(m, rows, after, len(intents))


def basis_holds(m, rows, listing, basis_attributes, rules):
    """A base holds when the listing is the whole listing of the table and the rules are its canonical base."""
    attributes, after, intents = listing
    if attributes != m or basis_attributes != m:
        return False
    if not whole(m, after, intents) or not listing_holds(m, rows, attributes, after, intents):
        return False
    return [(tup(p), tup(q)) for p, q in rules] == base(m, rows)


def every_set(m):
    return [tuple(a for a in range(m) if mask >> a & 1) for mask in range(1 << m)]


def pre_saturated(m, rows, a):
    """(4), with the family of every gap of the table."""
    a_set, a_closure = set(a), set(closure(m, rows, a))
    out = set(a)
    for b in every_set(m):
        if set(b) < a_set:
            b_closure = set(closure(m, rows, b))
            if b_closure != set(b) and b_closure != a_closure:
                out |= b_closure
    return tup(out)


def saturated(m, rows, a):
    """(10): the pre-saturation repeated until nothing is added."""
    a = tup(a)
    while True:
        b = pre_saturated(m, rows, a)
        if b == a:
            return a
        a = b


def nodes(m, rows):
    """(12): the sets that are their own saturation and are not closed, in the order."""
    return ordered(m, [a for a in every_set(m) if saturated(m, rows, a) == a and closure(m, rows, a) != a])


def minimal_nodes(m, rows):
    """(14): the nodes inside which no other set is its own saturation with the same closure."""
    found = []
    for a in nodes(m, rows):
        same = closure(m, rows, a)
        if all(c == a for c in every_set(m)
               if set(c) <= set(a) and closure(m, rows, c) == same and saturated(m, rows, c) == c):
            found.append(a)
    return ordered(m, found)
