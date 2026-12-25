"""A plain reference for `fastwsp.ground.assign`: the slow, obvious method, standard library only.

Written from the definitions and from the byte forms as the design gives them, apart from the crate: nothing here
is taken from its code, and nothing here is fast. A relation is a list of pairs `(left node, right node)`; a table
is a flat list of `side * side` cells, row by row, each an `int` or `None` for a pair that may not be chosen. What
the crate refuses, this raises as `Refusal`, with the variant and the operation the design names.

    largest(left, right, pairs)        every largest pairing, by trying every pairing
    smallest_covers(left, right, pairs) every smallest cover, by trying every set of left nodes
    fixed_cover(left, right, pairs)     the cover the design fixes: left nodes of some smallest cover, right of all
    matching_bytes(...)                 the bytes of a pairing and its cover
    cheapest(side, costs)               the least of the cheapest assignments, by trying every permutation, with the
                                        greatest prices whose rows are at most 0, and the least order or second
    assignment_bytes(...), short_bytes(...)
    verify_matching(...), verify_cheapest(...)   the checkers' verdicts, as lists of reasons
"""
import hashlib
import itertools

MAX_NODES = 1 << 20
MAX_PAIRS = 1 << 20
MAX_SIDE = 1 << 10
MAX_COST = 1 << 100
MAX_PRICE = 1 << 112

PAIRING = "a pairing"
CHEAPEST = "a cheapest assignment"


class Refusal(Exception):
    """What the crate refuses: the variant's name and the operation."""

    def __init__(self, variant, operation):
        super().__init__(f"{variant}: {operation}")
        self.variant = variant
        self.operation = operation


def digest(data):
    return hashlib.sha256(data).hexdigest()


def u64(n):
    return n.to_bytes(8, "little")


def i128(n):
    return n.to_bytes(16, "little", signed=True)


# --- a largest pairing -----------------------------------------------------------------------------------------


def relation_refusal(left, right, pairs):
    """Refusals 1 to 3, in their order."""
    if left > MAX_NODES or right > MAX_NODES:
        raise Refusal("OutsideDomain", PAIRING)
    if len(pairs) > MAX_PAIRS:
        raise Refusal("OutsideDomain", PAIRING)
    for a, b in pairs:
        if a >= left or b >= right:
            raise Refusal("OutsideDomain", PAIRING)


def pairings(left, right, pairs):
    """Every pairing of the relation (a set of its pairs, no node twice), each as a sorted tuple."""
    near = [sorted({b for a, b in pairs if a == x}) for x in range(left)]
    out = []

    def go(a, used, chosen):
        if a == left:
            out.append(tuple(chosen))
            return
        go(a + 1, used, chosen)
        for b in near[a]:
            if b not in used:
                go(a + 1, used | {b}, chosen + [(a, b)])

    go(0, frozenset(), [])
    return out


def largest(left, right, pairs):
    """Every largest pairing, by trying every pairing."""
    relation_refusal(left, right, pairs)
    every = pairings(left, right, pairs)
    best = max(len(p) for p in every)
    return [p for p in every if len(p) == best]


def smallest_covers(left, right, pairs):
    """Every smallest cover, as (left nodes, right nodes): for each set of left nodes, the right nodes it must add."""
    relation_refusal(left, right, pairs)
    covers = []
    for mask in range(1 << left):
        lefts = tuple(a for a in range(left) if mask >> a & 1)
        rights = tuple(sorted({b for a, b in pairs if not mask >> a & 1}))
        covers.append((lefts, rights))
    least = min(len(l) + len(r) for l, r in covers)
    return [(l, r) for l, r in covers if len(l) + len(r) == least]


def fixed_cover(left, right, pairs):
    """The cover of the design: every left node in at least one smallest cover, every right node in all of them."""
    covers = smallest_covers(left, right, pairs)
    lefts = sorted(set().union(*(set(l) for l, _ in covers)))
    rights = sorted(set(range(right)).intersection(*(set(r) for _, r in covers)))
    return lefts, rights


def matching_bytes(left, right, pairs, cover_left, cover_right):
    out = b"assign-matching 1\n" + u64(left) + u64(right) + u64(len(pairs))
    for a, b in pairs:
        out += u64(a) + u64(b)
    out += u64(len(cover_left)) + b"".join(u64(a) for a in cover_left)
    out += u64(len(cover_right)) + b"".join(u64(b) for b in cover_right)
    return out


def verify_matching(left, right, pairs, answer):
    """The checker's reasons. `answer` is (left, right, pairs, cover_left, cover_right)."""
    relation_refusal(left, right, pairs)
    a_left, a_right, a_pairs, c_left, c_right = answer
    if (a_left, a_right) != (left, right):
        return ["the sides are not the input's"]
    reasons = []
    relation = set(pairs)
    for p in a_pairs:
        if tuple(p) not in relation:
            reasons.append(f"{p} is not a pair of the relation")
    rights = [b for _, b in a_pairs]
    if len(set(rights)) != len(rights):
        reasons.append("a right node is in two pairs")
    cl, cr = set(c_left), set(c_right)
    for a, b in pairs:
        if a not in cl and b not in cr:
            reasons.append(f"({a}, {b}) has no end in the cover")
    if len(a_pairs) != len(c_left) + len(c_right):
        reasons.append("the pairing and the cover differ in size")
    return reasons


# --- a cheapest assignment -------------------------------------------------------------------------------------


def table_refusal(side, costs):
    """Refusals 5 to 7, in their order."""
    if side > MAX_SIDE:
        raise Refusal("OutsideDomain", CHEAPEST)
    if len(costs) != side * side:
        raise Refusal("OutsideDomain", CHEAPEST)
    for c in costs:
        if c is not None and not -MAX_COST <= c <= MAX_COST:
            raise Refusal("Overflow", CHEAPEST)


def allowed_pairs(side, costs):
    return [(i, j) for i in range(side) for j in range(side) if costs[i * side + j] is not None]


def cheapest_of(side, costs):
    """The cheapest total and every cheapest assignment in order, by trying every permutation; None if none."""
    best, found = None, []
    for perm in itertools.permutations(range(side)):
        cells = [costs[i * side + perm[i]] for i in range(side)]
        if any(c is None for c in cells):
            continue
        total = sum(cells)
        if best is None or total < best:
            best, found = total, [perm]
        elif total == best:
            found.append(perm)
    return best, found


def prices_hold(side, costs, columns, rows, cols):
    """C2: on every allowed cell the prices sum to at most the cost, and to the cost on a chosen cell."""
    for i in range(side):
        for j in range(side):
            c = costs[i * side + j]
            if c is None:
                continue
            if rows[i] + cols[j] > c or (j == columns[i] and rows[i] + cols[j] != c):
                return False
    return True


def greatest_prices(side, costs, columns):
    """The greatest prices of C2 whose rows are at most 0: start every row at 0 and lower a row only as far as one
    of the inequalities forces it, until none does; then check by trying to raise every set of rows by one."""
    holder = {columns[k]: k for k in range(side)}
    rows = [0] * side
    for _ in range(side + 1):
        moved = False
        for i in range(side):
            for j in range(side):
                c = costs[i * side + j]
                k = holder[j]
                if c is None or k == i:
                    continue
                # row i's price less row k's is at most cost(i, j) - cost(k, j), j being row k's column
                bound = rows[k] + c - costs[k * side + j]
                if rows[i] > bound:
                    rows[i], moved = bound, True
        if not moved:
            break
    cols = [0] * side
    for i in range(side):
        cols[columns[i]] = costs[i * side + columns[i]] - rows[i]
    assert prices_hold(side, costs, columns, rows, cols)
    if side <= 5:
        # The greatest: no set of rows can be raised by one (a lattice of whole numbers: if a greater one existed,
        # raising the rows furthest below it by one would hold).
        for mask in range(1, 1 << side):
            up = [rows[i] + (mask >> i & 1) for i in range(side)]
            if max(up, default=0) > 0:
                continue
            ucols = [0] * side
            for i in range(side):
                ucols[columns[i]] = costs[i * side + columns[i]] - up[i]
            assert not prices_hold(side, costs, columns, up, ucols), (side, costs, mask)
    return rows, cols


def tight_arcs(side, costs, columns, rows, cols):
    """(k, i): the allowed cell of row i and row k's column, off the assignment, whose prices sum to its cost."""
    holder = {columns[k]: k for k in range(side)}
    arcs = []
    for i in range(side):
        for j in range(side):
            c = costs[i * side + j]
            if c is not None and j != columns[i] and rows[i] + cols[j] == c:
                arcs.append((holder[j], i))
    return arcs


def least_order(side, arcs):
    """The least list of the rows in which each arc's first row stands before its second; None if there is none."""
    for order in itertools.permutations(range(side)):
        at = {r: n for n, r in enumerate(order)}
        if all(at[k] < at[i] for k, i in arcs):
            return list(order)
    return None


def cheapest(side, costs):
    """('found', columns, total, rows, cols, only, order_or_second) or ('short', size, cover_left, cover_right)."""
    table_refusal(side, costs)
    total, every = cheapest_of(side, costs)
    if total is None:
        allowed = allowed_pairs(side, costs)
        size = len(largest(side, side, allowed)[0])
        cl, cr = fixed_cover(side, side, allowed)
        return ("short", size, cl, cr)
    columns = list(every[0])
    rows, cols = greatest_prices(side, costs, columns)
    # C4: the same prices from every cheapest assignment.
    for other in every[1:]:
        assert greatest_prices(side, costs, list(other)) == (rows, cols)
    arcs = tight_arcs(side, costs, columns, rows, cols)
    order = least_order(side, arcs)
    if len(every) == 1:
        assert order is not None  # no cycle where there is one cheapest
        return ("found", columns, total, rows, cols, True, order)
    assert order is None  # a cycle where there are two
    return ("found", columns, total, rows, cols, False, list(every[1]))


def assignment_bytes(columns, total, rows, cols, only, entries):
    n = len(columns)
    out = b"assign-cheapest 1\n" + u64(n) + b"".join(u64(c) for c in columns) + i128(total)
    out += b"".join(i128(p) for p in rows) + b"".join(i128(p) for p in cols)
    out += (b"\x01" if only else b"\x00") + b"".join(u64(e) for e in entries)
    return out


def short_bytes(matching):
    return b"assign-short 1\n" + matching


def verify_cheapest(side, costs, answer):
    """The checker's reasons. `answer` is ('found', columns, total, rows, cols, order, second), exactly one of the
    last two a list, or ('short', left, right, pairs, cover_left, cover_right)."""
    table_refusal(side, costs)

    def cost(i, j):
        return costs[i * side + j]

    if answer[0] == "short":
        _, left, right, pairs, cl, cr = answer
        if (left, right) != (side, side):
            return ["the sides are not the side of the table"]
        reasons = []
        for i, j in pairs:
            if cost(i, j) is None:
                reasons.append(f"({i}, {j}) is not allowed")
        if len({j for _, j in pairs}) != len(pairs):
            reasons.append("a column is in two pairs")
        for i, j in allowed_pairs(side, costs):
            if i not in cl and j not in cr:
                reasons.append(f"({i}, {j}) has no end in the cover")
        if len(pairs) != len(cl) + len(cr):
            reasons.append("the pairing and the cover differ in size")
        if len(pairs) >= side:
            reasons.append("the cover is not smaller than the side")
        return reasons
    _, columns, total, rows, cols, order, second = answer
    if len(columns) != side:
        return ["the assignment is not of the side of the table"]
    reasons = []
    for i, j in enumerate(columns):
        if cost(i, j) is None:
            reasons.append(f"({i}, {j}) is not allowed")
    if len(set(columns)) != side:
        return reasons + ["a column is chosen twice"]
    if reasons:
        return reasons
    holder = {j: i for i, j in enumerate(columns)}
    for i in range(side):
        for j in range(side):
            c = cost(i, j)
            if c is None:
                continue
            s = rows[i] + cols[j]
            if s > c:
                reasons.append(f"({i}, {j}): the prices exceed the cost")
            if j == columns[i] and s != c:
                reasons.append(f"({i}, {j}): a chosen cell is not tight")
    if sum(cost(i, columns[i]) for i in range(side)) != total:
        reasons.append("the total is not the chosen costs added")
    if order is not None:
        if sorted(order) != list(range(side)):
            reasons.append("the order does not hold each row once")
        else:
            at = {r: n for n, r in enumerate(order)}
            for i in range(side):
                for j in range(side):
                    c = cost(i, j)
                    if c is not None and j != columns[i] and rows[i] + cols[j] == c and at[holder[j]] > at[i]:
                        reasons.append(f"({i}, {j}) is tight and its column's row stands after it")
    else:
        if sorted(second) != list(range(side)):
            reasons.append("the second does not hold each column once")
        elif list(second) == list(columns):
            reasons.append("the second is the assignment itself")
        else:
            for i, j in enumerate(second):
                c = cost(i, j)
                if c is None:
                    reasons.append(f"the second's ({i}, {j}) is not allowed")
                elif rows[i] + cols[j] != c:
                    reasons.append(f"the second's ({i}, {j}) is not tight")
    return reasons
