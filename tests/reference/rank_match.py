"""A plain reference for the best match of `fastwsp.measure.rank`: the slow, obvious method, standard library only.

Written from the laws as the design states them, apart from the crate: nothing here is taken from its code, and
nothing here is fast. A collection is a list of documents, each a list of term indices; a fraction is a
`Fraction`. The part one occurrence of a term adds is taken as the laws define it, from `Collection.bm25` of that
term alone; everything else, the floor at 0, the slack, the decision under the widened rule and the text, is
written again here. `real` gives the real score, with the logarithm in base 2 taken by `decimal` to sixty digits,
for the law that bounds the computed score.

    live(documents, term)                               whether a term is found in fewer than half the documents
    slack(documents, query)                             3 for every place of the query whose term is live
    terms(part, query, document)                        the (term, sum) pairs, from part(term, document)
    decide(scores, above, at_least, margin)             (options, best, tied, gap, verdict), by the definition
    text(slack, rule, decision, carried)                the one canonical text
    real(documents, query, document, k1, b, places)     the real score at 2**places, as a Decimal
"""
import decimal
from fractions import Fraction


def live(documents, term):
    """A term found in fewer than half the documents."""
    return 2 * sum(term in d for d in documents) < len(documents)


def slack(documents, query):
    """3 for every place of the query whose term is live; 0 for no documents."""
    return 3 * sum(live(documents, t) for t in query) if documents else 0


def terms(part, query, document):
    """For each distinct query term the document holds, ascending: the term asked `times` times adds
    `times * max(part, 0)`; a sum of 0 is left out."""
    out = []
    for t in sorted(set(query)):
        if t in document:
            v = query.count(t) * max(part(t, document), 0)
            if v > 0:
                out.append((t, v))
    return out


def decide(scores, above, at_least, margin):
    """The decision over the scores: the best, whether it passes the floor, the options within the margin of it,
    the gap to the best of the rest, and the verdict."""
    n = len(scores)
    if n == 0:
        return n, None, [], None, "nothing"
    best = max(scores)
    passes = (above is None or best > above) and (at_least is None or best >= at_least)
    if not passes:
        return n, best, [], None, "nothing"
    tied = [i for i, s in enumerate(scores) if best - s <= margin]
    rest = [s for i, s in enumerate(scores) if i not in tied]
    gap = best - max(rest) if rest else None
    return n, best, tied, gap, ("chosen" if len(tied) == 1 else "tied")


def show(v):
    if v is None:
        return "none"
    v = Fraction(v)
    return str(v.numerator) if v.denominator == 1 else f"{v.numerator}/{v.denominator}"


def text(slack_, above, at_least, margin, decision, carried):
    """The text of a match: its slack, the nine lines of the decision under the widened rule, and one line a tied
    document, named by its index, with the pairs it carried."""
    options, best, tied, gap, verdict = decision
    lines = ["rank-match", f"slack {slack_}", "pick-decision", f"above {show(above)}", f"at-least {show(at_least)}",
             f"margin {show(margin)}", f"options {options}", f"best {show(best)}", f"verdict {verdict}",
             "tied " + (" ".join(map(str, tied)) if tied else "none"), f"gap {show(gap)}"]
    for j, pairs in zip(tied, carried):
        lines.append(f"carried {j} " + (" ".join(f"{t}:{v}" for t, v in pairs) if pairs else "none"))
    return "".join(line + "\n" for line in lines)


def real(documents, query, document, k1, b, places):
    """The real score at 2**places: for each place of the query whose term the document holds, the weight
    max(log2((N - n + 1/2)/(n + 1/2)), 0) times tf/(k1*B + tf), B = (1 - b) + b*dl*N/L, as a Decimal."""
    with decimal.localcontext() as ctx:
        ctx.prec = 60
        N = len(documents)
        L = sum(len(d) for d in documents)
        dl = len(document)
        if k1 == 0:
            kb = Fraction(0)
        elif b == 0:
            kb = Fraction(k1)
        elif L == 0:
            return decimal.Decimal(0)  # no document holds a term
        else:
            kb = Fraction(k1) * ((1 - Fraction(b)) + Fraction(b) * Fraction(dl * N, L))
        total = decimal.Decimal(0)
        for t in query:
            tf = document.count(t)
            if tf == 0:
                continue
            n = sum(t in d for d in documents)
            ratio = Fraction(2 * N - 2 * n + 1, 2 * n + 1)
            if ratio <= 1:
                continue
            w = (decimal.Decimal(ratio.numerator).ln() - decimal.Decimal(ratio.denominator).ln()) / decimal.Decimal(2).ln()
            factor = Fraction(tf) / (kb + tf)
            total += w * decimal.Decimal(factor.numerator) / decimal.Decimal(factor.denominator)
        return total * (decimal.Decimal(2) ** places)
