"""A plain reference for formulas over linear comparisons (LOGIC-FORMULA), written apart from the crate: the standard
library only.

A value is its declarations `[(kind, name)]` and its claims `[(name, formula)]`. A formula is a tuple:
`("statement", name)`, `("compare", left, relation, right)` with a side a list of `(coefficient, name or None)`,
`("not", f)`, `("and", [parts])`, `("or", [parts])`, `("implies", p, q)` or `("iff", p, q)`. Nothing here is fast, and
nothing here is shared with the crate: there is no reader, a value is built and written; the numbers are `Fraction`s
that never overflow, so this reference says nothing of where the crate refuses a number past 128 bits.

- `render(declarations, claims)`: the canonical text; `digest(declarations, claims)`: its SHA-256.
- `value(declarations, claims, statements, numbers)`: each claim's answer at a full assignment.
- `normal(columns, column, left, relation, right)`: a comparison's row `(a, β)` and the relation it is left with.
- `clauses(declarations, claims)`: `(statements, rows, definitions, clauses, tops)`, step by step.
- `rows_of(statements, rows, literals)`: the rows and the marks of chosen literals.
- `met(a, beta, strict, point)`: whether a point meets a row with its mark.
- `claim_truths(declarations, claims, truth, rows=None)`: each claim read from the truths of the statements and the base rows.
- `sole_extension(first, definitions, clause_list, truth)`: the truths of the definitions taken in order, each the
  one value its own clauses leave; `None` where a definition is left with no value or with two.
- `extensions(first, definitions, clause_list, truth)`: every truth of the definitions that satisfies every clause,
  by trying them all.
"""

import hashlib
import itertools
import math
from fractions import Fraction

TURNED = {"<=": ">=", "<": ">", ">=": "<=", ">": "<", "=": "=", "!=": "!="}
# The base rows a relation uses, in the order they are met: False the row `a · x ≤ β`, True the row `a · x < β`.
USES = {"<=": (False,), "<": (True,), ">": (False,), ">=": (True,), "=": (False, True), "!=": (True, False)}
BARE = {
    "not": ("statement", "compare", "not"),
    "and": ("statement", "compare", "not"),
    "or": ("statement", "compare", "not", "and"),
    "implies-left": ("statement", "compare", "not", "and", "or"),
    "implies-right": ("statement", "compare", "not", "and", "or", "implies"),
    "iff": ("statement", "compare", "not", "and", "or", "implies"),
}


def term_text(coefficient, name):
    """A term's own text."""
    coefficient = Fraction(coefficient)
    if name is None:
        return str(coefficient)
    if coefficient == 1:
        return name
    if coefficient == -1:
        return "-" + name
    return f"{coefficient} {name}"


def side_text(side):
    """One side of a comparison: the first term as it is, a later one after ` + `, or after ` - ` without its sign."""
    out = ""
    for place, (coefficient, name) in enumerate(side):
        text = term_text(coefficient, name)
        if place == 0:
            out = text
        elif text.startswith("-"):
            out += " - " + text[1:]
        else:
            out += " + " + text
    return out


def part_text(f, where):
    """A part, in parentheses unless its kind may stand bare there."""
    text = formula_text(f)
    return text if f[0] in BARE[where] else "(" + text + ")"


def formula_text(f):
    """A formula's canonical text."""
    kind = f[0]
    if kind == "statement":
        return f[1]
    if kind == "compare":
        return f"{side_text(f[1])} {f[2]} {side_text(f[3])}"
    if kind == "not":
        return "not " + part_text(f[1], "not")
    if kind == "and":
        return " and ".join(part_text(p, "and") for p in f[1])
    if kind == "or":
        return " or ".join(part_text(p, "or") for p in f[1])
    if kind == "implies":
        return part_text(f[1], "implies-left") + " implies " + part_text(f[2], "implies-right")
    if kind == "iff":
        return part_text(f[1], "iff") + " iff " + part_text(f[2], "iff")
    raise ValueError(kind)


def render(declarations, claims):
    """The canonical text: one line a declaration, then one line a claim."""
    lines = [f"{kind} {name}\n" for kind, name in declarations]
    lines += [f"{name}: {formula_text(f)}\n" for name, f in claims]
    return "".join(lines)


def digest(declarations, claims):
    """The SHA-256 of the canonical text, in lowercase hex."""
    return hashlib.sha256(render(declarations, claims).encode("utf-8")).hexdigest()


def nodes(f):
    """The nodes of a formula."""
    kind = f[0]
    if kind in ("statement", "compare"):
        return 1
    if kind == "not":
        return 1 + nodes(f[1])
    if kind in ("and", "or"):
        return 1 + sum(nodes(p) for p in f[1])
    return 1 + nodes(f[1]) + nodes(f[2])


def names_of(declarations):
    """The statements and the numbers, each in declaration order."""
    statements = [name for kind, name in declarations if kind == "statement"]
    numbers = [name for kind, name in declarations if kind != "statement"]
    return statements, numbers


def compared(left, relation, right):
    """A relation read on two sums."""
    return {"<=": left <= right, "<": left < right, ">=": left >= right, ">": left > right, "=": left == right,
            "!=": left != right}[relation]


def value(declarations, claims, statements, numbers):
    """Each claim's answer at a full assignment."""
    names, columns = names_of(declarations)
    truth = dict(zip(names, statements))
    number = dict(zip(columns, (Fraction(x) for x in numbers)))

    def side(terms):
        return sum((Fraction(c) * (1 if name is None else number[name]) for c, name in terms), Fraction(0))

    def at(f):
        kind = f[0]
        if kind == "statement":
            return truth[f[1]]
        if kind == "compare":
            return compared(side(f[1]), f[2], side(f[3]))
        if kind == "not":
            return not at(f[1])
        if kind == "and":
            return all([at(p) for p in f[1]])
        if kind == "or":
            return any([at(p) for p in f[1]])
        if kind == "implies":
            return (not at(f[1])) or at(f[2])
        return at(f[1]) == at(f[2])

    return [at(f) for _, f in claims]


def normal(columns, column, left, relation, right):
    """The row `(a, β)` of a comparison and the relation it is left with: the coefficients gathered on the left and
    the constants on the right, made whole with no common divisor by one positive factor (a row with no number left
    keeps only the sign of its right side), and turned round where its first coefficient is below zero."""
    a = [Fraction(0)] * columns
    beta = Fraction(0)
    for coefficient, name in left:
        if name is None:
            beta -= Fraction(coefficient)
        else:
            a[column[name]] += Fraction(coefficient)
    for coefficient, name in right:
        if name is None:
            beta += Fraction(coefficient)
        else:
            a[column[name]] -= Fraction(coefficient)
    if any(x != 0 for x in a):
        whole = math.lcm(*(x.denominator for x in a))
        common = math.gcd(*(int(x * whole) for x in a))
        factor = Fraction(whole, common)
        a = [x * factor for x in a]
        beta *= factor
    else:
        beta = Fraction((beta > 0) - (beta < 0))
    lead = next((x for x in a if x != 0), Fraction(0))
    if lead < 0:
        a = [-x for x in a]
        beta = -beta
        relation = TURNED[relation]
    return tuple(a), beta, relation


def clauses(declarations, claims):
    """`(statements, rows, definitions, clauses, tops)`: the statements are variables 1 to s; the base rows, each
    `(a, β, strict)` kept once in the order they are first met, are the variables after them; every joined part and
    every `=` and `!=` takes the next variable once its parts' literals are made."""
    names, columns = names_of(declarations)
    variable = {name: place + 1 for place, name in enumerate(names)}
    column = {name: place for place, name in enumerate(columns)}
    s = len(names)
    rows = []

    def first(f):
        kind = f[0]
        if kind == "compare":
            a, beta, relation = normal(len(columns), column, f[1], f[2], f[3])
            for strict in USES[relation]:
                if (a, beta, strict) not in rows:
                    rows.append((a, beta, strict))
        elif kind == "not":
            first(f[1])
        elif kind in ("and", "or"):
            for p in f[1]:
                first(p)
        elif kind in ("implies", "iff"):
            first(f[1])
            first(f[2])

    for _, f in claims:
        first(f)

    out = []
    made = [0]

    def fresh():
        made[0] += 1
        return s + len(rows) + made[0]

    def literal(f):
        kind = f[0]
        if kind == "statement":
            return variable[f[1]]
        if kind == "not":
            return -literal(f[1])
        if kind == "compare":
            a, beta, relation = normal(len(columns), column, f[1], f[2], f[3])

            def row(strict):
                return s + 1 + rows.index((a, beta, strict))

            if relation == "<=":
                return row(False)
            if relation == "<":
                return row(True)
            if relation == ">":
                return -row(False)
            if relation == ">=":
                return -row(True)
            le, lt = row(False), row(True)
            d = fresh()
            if relation == "=":
                out.extend([[-d, le], [-d, -lt], [d, -le, lt]])
            else:
                out.extend([[-d, lt, -le], [d, -lt], [d, le]])
            return d
        if kind in ("and", "or"):
            parts = [literal(p) for p in f[1]]
            d = fresh()
            if kind == "and":
                out.extend([-d, p] for p in parts)
                out.append([d] + [-p for p in parts])
            else:
                out.append([-d] + parts)
                out.extend([d, -p] for p in parts)
            return d
        p, q = literal(f[1]), literal(f[2])
        d = fresh()
        if kind == "implies":
            out.extend([[-d, -p, q], [d, p], [d, -q]])
        else:
            out.extend([[-d, -p, q], [-d, p, -q], [d, p, q], [d, -p, -q]])
        return d

    tops = [literal(f) for _, f in claims]
    return s, rows, made[0], out, tops


def rows_of(statements, rows, literals):
    """The rows and the marks of chosen literals: a base row as it is, or its opposite with the other mark."""
    out, marks = [], []
    for l in literals:
        place = abs(l) - statements - 1
        if l == 0 or not 0 <= place < len(rows):
            raise ValueError(f"{l} is not a base row")
        a, beta, strict = rows[place]
        if l > 0:
            out.append((list(a), beta))
            marks.append(strict)
        else:
            out.append(([-x for x in a], -beta))
            marks.append(not strict)
    return out, marks


def met(a, beta, strict, point):
    """Whether a point meets the row `a · x ≤ β`, or `a · x < β` where the mark is true."""
    reach = sum((Fraction(c) * Fraction(x) for c, x in zip(a, point)), Fraction(0))
    return reach < beta if strict else reach <= beta


def claim_truths(declarations, claims, truth, rows=None):
    """Each claim read from the truths of the statements and of the base rows, `truth[v - 1]` for variable `v`: a
    comparison is its row's truth, the opposite of it, or the two rows' truths joined, as its relation says. The
    base rows are this reference's own, made here unless they are handed in."""
    names, columns = names_of(declarations)
    variable = {name: place + 1 for place, name in enumerate(names)}
    column = {name: place for place, name in enumerate(columns)}
    s = len(names)
    if rows is None:
        rows = clauses(declarations, claims)[1]

    def at(f):
        kind = f[0]
        if kind == "statement":
            return truth[variable[f[1]] - 1]
        if kind == "compare":
            a, beta, relation = normal(len(columns), column, f[1], f[2], f[3])

            def row(strict):
                return truth[s + rows.index((a, beta, strict))]

            if relation == "<=":
                return row(False)
            if relation == "<":
                return row(True)
            if relation == ">":
                return not row(False)
            if relation == ">=":
                return not row(True)
            if relation == "=":
                return row(False) and not row(True)
            return row(True) or not row(False)
        if kind == "not":
            return not at(f[1])
        if kind == "and":
            return all([at(p) for p in f[1]])
        if kind == "or":
            return any([at(p) for p in f[1]])
        if kind == "implies":
            return (not at(f[1])) or at(f[2])
        return at(f[1]) == at(f[2])

    return [at(f) for _, f in claims]


def satisfied(clause, truth):
    """Whether a clause holds: `truth[v - 1]` is variable `v`'s."""
    return any(truth[abs(l) - 1] == (l > 0) for l in clause)


def sole_extension(first, definitions, clause_list, truth):
    """The truths of all variables, the definitions taken in order after the `first` given ones: each definition
    must be left exactly one value by the clauses whose last variable it is, so any truth that satisfies every
    clause is this one. `None` where a clause names no variable or one out of range, where a clause over the given
    variables alone fails, or where a definition is left with no value or with two."""
    last = first + definitions
    by_last = {}
    for clause in clause_list:
        if not clause or any(l == 0 or abs(l) > last for l in clause):
            return None
        by_last.setdefault(max(abs(l) for l in clause), []).append(clause)
    full = list(truth)
    if len(full) != first:
        return None
    for v, mine in by_last.items():
        if v <= first and not all(satisfied(c, full) for c in mine):
            return None
    for d in range(first + 1, last + 1):
        fits = [t for t in (False, True) if all(satisfied(c, full + [t]) for c in by_last.get(d, []))]
        if len(fits) != 1:
            return None
        full.append(fits[0])
    return full


def extensions(first, definitions, clause_list, truth):
    """Every truth of the definitions that, after the given truths, satisfies every clause: all of them tried."""
    found = []
    for tail in itertools.product((False, True), repeat=definitions):
        full = list(truth) + list(tail)
        if all(satisfied(c, full) for c in clause_list):
            found.append(full)
    return found
