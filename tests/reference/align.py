"""A plain reference for fastwsp.ground.align, written apart from the library's code, from the definitions of the
design alone: the standard library only, and nothing shared with what it is compared with.

Nothing here is fast or frugal. Every table is whole, a least cost is the plain minimum over the last step, the
longest common subsequence has a table of its own, and the least cost is also found with no table at all, by going
through every script. tests/test_align.py compares the built package with it.
"""
import hashlib
import re

TOP = 2**64 - 1
RUN = re.compile(r"(keep|substitute|delete|insert) ([1-9][0-9]*)")


def table(first, second, kind):
    """D[i][j], the least cost of a script of that kind between first[:i] and second[:j], by its last step."""
    m, n = len(first), len(second)
    d = [[0] * (n + 1) for _ in range(m + 1)]
    for i in range(m + 1):
        d[i][0] = i
    for j in range(n + 1):
        d[0][j] = j
    for i in range(1, m + 1):
        for j in range(1, n + 1):
            ways = [d[i - 1][j] + 1, d[i][j - 1] + 1]
            if first[i - 1] == second[j - 1]:
                ways.append(d[i - 1][j - 1])
            elif kind == "edit":
                ways.append(d[i - 1][j - 1] + 1)
            d[i][j] = min(ways)
    return d


def edit_distance(first, second):
    return table(first, second, "edit")[len(first)][len(second)]


def common_length(first, second):
    """The longest common subsequence's length, by its own table and not by the cost of a script."""
    m, n = len(first), len(second)
    longest = [[0] * (n + 1) for _ in range(m + 1)]
    for i in range(1, m + 1):
        for j in range(1, n + 1):
            if first[i - 1] == second[j - 1]:
                longest[i][j] = longest[i - 1][j - 1] + 1
            else:
                longest[i][j] = max(longest[i - 1][j], longest[i][j - 1])
    return longest[m][n]


def joined(steps):
    """A sequence of steps as runs, neighbours of one step joined."""
    runs = []
    for step in steps:
        if runs and runs[-1][0] == step:
            runs[-1] = (step, runs[-1][1] + 1)
        else:
            runs.append((step, 1))
    return runs


def script(first, second, kind):
    """The canonical least script: read back from the end of the table, a kept token before a substitution before a
    deletion before an insertion."""
    d = table(first, second, kind)
    i, j, steps = len(first), len(second), []
    while i or j:
        if i and j and first[i - 1] == second[j - 1]:
            steps.append("keep")
            i, j = i - 1, j - 1
        elif kind == "edit" and i and j and d[i][j] == d[i - 1][j - 1] + 1:
            steps.append("substitute")
            i, j = i - 1, j - 1
        elif i and d[i][j] == d[i - 1][j] + 1:
            steps.append("delete")
            i -= 1
        else:
            steps.append("insert")
            j -= 1
    steps.reverse()
    return joined(steps)


def counts(runs):
    """kept, substituted, deleted, inserted."""
    return tuple(sum(count for step, count in runs if step == word)
                 for word in ("keep", "substitute", "delete", "insert"))


def cost(runs):
    _, substituted, deleted, inserted = counts(runs)
    return substituted + deleted + inserted


def lengths(runs):
    kept, substituted, deleted, inserted = counts(runs)
    return kept + substituted + deleted, kept + substituted + inserted


def text(kind, runs):
    return "alignment\nkind " + kind + "\n" + "".join(f"{step} {count}\n" for step, count in runs)


def digest(kind, runs):
    return hashlib.sha256(text(kind, runs).encode("ascii")).hexdigest()


def new(kind, runs):
    """What a script made from these runs is: ("script", the runs joined), or ("refused", the set of what is wrong
    with them: "domain" for a run of nothing or a substitution in a diff, "overflow" for a count, a length or the
    cost past 64 bits)."""
    wrong, made = set(), []
    for step, count in runs:
        if count == 0 or (kind == "diff" and step == "substitute"):
            wrong.add("domain")
        if made and made[-1][0] == step:
            made[-1] = (step, made[-1][1] + count)
        else:
            made.append((step, count))
    if max([count for _, count in made] + list(lengths(made)) + [cost(made)], default=0) > TOP:
        wrong.add("overflow")
    return ("refused", wrong) if wrong else ("script", made)


def read(written):
    """(kind, runs) where the text is the canonical text of a script, and None where it is anything else."""
    if not written.endswith("\n"):
        return None
    lines = written[:-1].split("\n")
    if len(lines) < 2 or lines[0] != "alignment" or lines[1] not in ("kind edit", "kind diff"):
        return None
    kind, runs = lines[1][5:], []
    for line in lines[2:]:
        found = RUN.fullmatch(line)
        if found is None:
            return None
        step, count = found.group(1), int(found.group(2))
        if (runs and runs[-1][0] == step) or (kind == "diff" and step == "substitute"):
            return None
        runs.append((step, count))
    if new(kind, runs) != ("script", runs) or text(kind, runs) != written:
        return None
    return kind, runs


def holds(kind, runs, first, second):
    """Whether the script, read left to right, turns the first sequence into the second: every kept pair equal,
    every substituted pair different, and both sequences read to their ends and no further."""
    i = j = 0
    for step, count in runs:
        for _ in range(count):
            if step in ("keep", "substitute"):
                if kind == "diff" and step == "substitute":
                    return False
                if i >= len(first) or j >= len(second) or (first[i] == second[j]) != (step == "keep"):
                    return False
                i, j = i + 1, j + 1
            elif step == "delete":
                if i >= len(first):
                    return False
                i += 1
            else:
                if j >= len(second):
                    return False
                j += 1
    return i == len(first) and j == len(second)


def every_script(m, n, kind):
    """Every script of that kind over a first sequence of m tokens and a second of n, true or not, as runs."""
    def after(i, j):
        if i == m and j == n:
            yield ()
            return
        if i < m and j < n:
            for rest in after(i + 1, j + 1):
                yield ("keep",) + rest
                if kind == "edit":
                    yield ("substitute",) + rest
        if i < m:
            for rest in after(i + 1, j):
                yield ("delete",) + rest
        if j < n:
            for rest in after(i, j + 1):
                yield ("insert",) + rest
    return [joined(steps) for steps in after(0, 0)]


def least_of_every_script(first, second, kind):
    """The least cost over every script that holds, with no table: the lower side that no script can witness."""
    return min(cost(runs) for runs in every_script(len(first), len(second), kind) if holds(kind, runs, first, second))


# Shared runs and the overlap of windows, from their definitions alone. tests/test_align_reference.py compares the
# built package with what follows. A run is (i, j, l): the first sequence from i and the second from j hold the same
# l tokens. Every function below takes the slow and obvious way: every pair of positions tried, every window held
# as a tuple in a set, every ratio a Fraction.

from fractions import Fraction  # noqa: E402

MAX_RUNS = 1 << 20
MAX_WINDOWS = 1 << 22
COUNT = r"(0|[1-9][0-9]{0,19})"


def maximal_runs(first, second, least):
    """Every maximal shared run of at least `least` tokens, found by trying every pair of positions: where the two
    tokens are equal, the run through them is walked back to its start and on to its end, so every pair inside a run
    finds that same run, and the set keeps it once."""
    found = set()
    for i in range(len(first)):
        for j in range(len(second)):
            if first[i] != second[j]:
                continue
            a, b = i, j
            while a > 0 and b > 0 and first[a - 1] == second[b - 1]:
                a, b = a - 1, b - 1
            length = 0
            while a + length < len(first) and b + length < len(second) and first[a + length] == second[b + length]:
                length += 1
            if length >= least:
                found.add((a, b, length))
    return sorted(found)


def is_maximal_run(first, second, i, j, length):
    """Whether (i, j, length) is a maximal shared run by the definition: length at least 1, every pair inside equal,
    neither end extendable."""
    m, n = len(first), len(second)
    if length < 1 or i + length > m or j + length > n:
        return False
    if any(first[i + k] != second[j + k] for k in range(length)):
        return False
    if i > 0 and j > 0 and first[i - 1] == second[j - 1]:
        return False
    if i + length < m and j + length < n and first[i + length] == second[j + length]:
        return False
    return True


def runs_text(least, m, n, runs):
    return f"shared-runs\nleast {least}\nfirst {m}\nsecond {n}\n" + "".join(f"run {i} {j} {l}\n" for i, j, l in runs)


def runs_digest(least, m, n, runs):
    return hashlib.sha256(runs_text(least, m, n, runs).encode("ascii")).hexdigest()


def runs_new(least, m, n, runs):
    """What SharedRuns(least, m, n, runs) is: ("value", runs) or ("refused", the set of the variants it is refused
    with: "domain", "overflow")."""
    wrong = set()
    if least == 0 or len(runs) > MAX_RUNS:
        wrong.add("domain")
    for number, (i, j, length) in enumerate(runs):
        if i + length > TOP or j + length > TOP:
            wrong.add("overflow")
        elif length < least or i + length > m or j + length > n:
            wrong.add("domain")
        if number and runs[number - 1][:2] >= (i, j):
            wrong.add("domain")
    return ("refused", wrong) if wrong else ("value", list(runs))


def runs_read(written):
    """(least, m, n, runs) where the text is the canonical text of a SharedRuns, and None where it is not."""
    if not written.endswith("\n"):
        return None
    lines = written[:-1].split("\n")
    heads = [re.fullmatch(word + " " + COUNT, line) for word, line in zip(("least", "first", "second"), lines[1:4])]
    if len(lines) < 4 or lines[0] != "shared-runs" or not all(heads):
        return None
    least, m, n = (int(found.group(1)) for found in heads)
    runs = []
    for line in lines[4:]:
        found = re.fullmatch("run " + COUNT + " " + COUNT + " " + COUNT, line)
        if found is None:
            return None
        runs.append(tuple(int(found.group(k)) for k in (1, 2, 3)))
    if max([least, m, n] + [x for run in runs for x in run]) > TOP:
        return None
    if runs_new(least, m, n, runs) != ("value", runs) or runs_text(least, m, n, runs) != written:
        return None
    return least, m, n, runs


def runs_window_pairs(least, runs, width):
    """("value", the sum of l - width + 1 over the runs with l >= width), or ("refused", "domain") where width is 0
    or under least, ("refused", "overflow") where the sum passes 64 bits."""
    if width == 0 or width < least:
        return ("refused", "domain")
    total = sum(length - width + 1 for _, _, length in runs if length >= width)
    return ("refused", "overflow") if total > TOP else ("value", total)


def runs_check(least, m, n, runs, first, second):
    """The checker's verdict: True where both lengths are the sequences' and every run listed is a maximal shared run
    (it is at least `least` long by the value's form); False otherwise."""
    if m != len(first) or n != len(second):
        return False
    return all(is_maximal_run(first, second, i, j, length) for i, j, length in runs)


def windows(sequence, width):
    """The list of the windows of `width` tokens, each a tuple, in order of position."""
    return [tuple(sequence[k:k + width]) for k in range(len(sequence) - width + 1)] if width <= len(sequence) else []


def window_count(length, width):
    return length - width + 1 if length >= width else 0


def overlap(first, second, width):
    """(width, m, n, first_distinct, second_distinct, shared, pairs) by sets of tuples and a count of every position
    pair. Width 0 is not asked of it."""
    a, b = windows(first, width), windows(second, width)
    pairs = sum(1 for x in a for y in b if x == y)
    return (width, len(first), len(second), len(set(a)), len(set(b)), len(set(a) & set(b)), pairs)


def overlap_new(width, m, n, first_distinct, second_distinct, shared, pairs):
    """What Overlap(...) of these seven counts is: ("value", the counts) or ("refused", "domain") or
    ("refused", "overflow") where only the windows of either pass 64 bits."""
    wa, wb = (window_count(m, width), window_count(n, width)) if width else (0, 0)
    form = (width >= 1 and first_distinct <= wa and (first_distinct == 0) == (wa == 0)
            and second_distinct <= wb and (second_distinct == 0) == (wb == 0)
            and shared <= min(first_distinct, second_distinct) and shared <= pairs
            and (shared == 0) == (pairs == 0) and pairs <= wa * wb)
    if not form:
        return ("refused", "domain")
    if first_distinct + second_distinct - shared > TOP:
        return ("refused", "overflow")
    return ("value", (width, m, n, first_distinct, second_distinct, shared, pairs))


def overlap_text(width, m, n, first_distinct, second_distinct, shared, pairs):
    return (f"overlap\nwidth {width}\nfirst {m}\nsecond {n}\nfirst-distinct {first_distinct}\n"
            f"second-distinct {second_distinct}\nshared {shared}\npairs {pairs}\n")


def overlap_digest(*counts):
    return hashlib.sha256(overlap_text(*counts).encode("ascii")).hexdigest()


OVERLAP_LINES = ("width", "first", "second", "first-distinct", "second-distinct", "shared", "pairs")


def overlap_read(written):
    """The seven counts where the text is the canonical text of an Overlap, and None where it is not."""
    if not written.endswith("\n"):
        return None
    lines = written[:-1].split("\n")
    if len(lines) != 8 or lines[0] != "overlap":
        return None
    counts = []
    for word, line in zip(OVERLAP_LINES, lines[1:]):
        found = re.fullmatch(word + " " + COUNT, line)
        if found is None or int(found.group(1)) > TOP:
            return None
        counts.append(int(found.group(1)))
    if overlap_new(*counts) != ("value", tuple(counts)) or overlap_text(*counts) != written:
        return None
    return tuple(counts)


def ratios(width, m, n, first_distinct, second_distinct, shared, pairs):
    """The resemblance and the two containments, each a Fraction, or None where its denominator is 0."""
    either = first_distinct + second_distinct - shared
    return tuple(Fraction(shared, below) if below else None for below in (either, first_distinct, second_distinct))


def overlap_check(counts, first, second, cells):
    """The verdict of the recount: "lengths" where a length is not the sequence's, "cells" where (Wa + Wb)^2 x width
    passes the limit, "counts" where a count differs from the recount, None where the value is true."""
    width, m, n = counts[:3]
    if m != len(first) or n != len(second):
        return "lengths"
    if (window_count(m, width) + window_count(n, width)) ** 2 * width > cells:
        return "cells"
    return None if overlap(first, second, width) == tuple(counts) else "counts"


def overlap_check_runs(counts, least, m, n, runs):
    """The verdict of the tie to the runs: "membership" where a length differs or least passes the width, "pairs"
    where the count of pairs is not the runs' window pairs (or that sum is refused), None where they agree."""
    width = counts[0]
    if counts[1] != m or counts[2] != n or least > width:
        return "membership"
    found = runs_window_pairs(least, runs, width)
    return None if found == ("value", counts[6]) else "pairs"


def runs_refusal(first, second, least, cells):
    """Why common_runs refuses, in its order, or None: "least", "cells", "runs"."""
    if least == 0:
        return "least"
    if (len(first) + 1) * (len(second) + 1) > cells:
        return "cells"
    if len(maximal_runs(first, second, least)) > MAX_RUNS:
        return "runs"
    return None


def overlap_refusal(first, second, width, cells):
    """Why overlap refuses, in its order, or None: "width", "cells", "windows"."""
    if width == 0:
        return "width"
    total = window_count(len(first), width) + window_count(len(second), width)
    if total * width > cells:
        return "cells"
    if total > MAX_WINDOWS:
        return "windows"
    return None
