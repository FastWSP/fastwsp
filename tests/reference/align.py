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
