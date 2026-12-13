"""tools/timing.py: the timing run in Python, and the table that sets timing runs side by side (LLD §9.5).

    python tools/timing.py [--quick]          time the workload with the installed fastwsp: one line a kind
    python tools/timing.py --table FILE...    set the runs in FILE... side by side, as Markdown; their sums must agree

The workload is the one lib/rust/tests/timing.rs and tools/timing.mjs run. Each kind of weight is a
Network.random of widths 16-64-64-16 under seed 1: binary (±1), ternary (-1, 0, 1), sparse-whole (two in three zero,
the rest ±1 … ±3), dyadic (the defaults) and fractions (±1 … ±5 over 7, 9 and 10). The points are 1,000, input i of
point p being (7p + 3i + pi) mod 6. A line is

    timing <library> <version> <kind> exact <µs> float <µs> sum <text>

each time the best of five passes over the points (one with --quick), in microseconds a point, through forward as a
caller calls it, and the sum that of every exact output at every point, which says the work was the same.

The table gives each kind a row and each run a pair of columns, every time after the first run's followed by its
multiple of the first run's. It fails only when two runs of one kind give different sums: how fast is fast enough
depends on the machine, so nothing judges the times. Where a later run of the first run's library is more than half
as slow again as the first, it prints a GitHub Actions warning, which marks the run without failing it.
"""
import os
import sys
import time
from fractions import Fraction

WIDTHS = [16, 64, 64, 16]
SEED = 1
POINTS = 1000
KINDS = [
    ("binary", [-1, 1], [1]),
    ("ternary", [-1, 0, 1], [1]),
    ("sparse-whole", [0] * 12 + [-3, -2, -1, 1, 2, 3], [1]),
    ("dyadic", None, None),
    ("fractions", [-5, -4, -3, -2, -1, 1, 2, 3, 4, 5], [7, 9, 10]),
]
SLOWER = 1.5


def points():
    return [[(7 * p + 3 * i + p * i) % 6 for i in range(WIDTHS[0])] for p in range(POINTS)]


def per_point(passes, run):
    best = float("inf")
    for _ in range(passes):
        start = time.perf_counter()
        run()
        best = min(best, (time.perf_counter() - start) * 1e6 / POINTS)
    return best


def timing(quick):
    import fastwsp
    from fastwsp.ground.net import Network, forward

    passes = 1 if quick else 5
    xs = points()
    for kind, nums, dens in KINDS:
        net = Network.random(WIDTHS, SEED, nums, dens)
        total = sum((sum(forward(net, x), Fraction(0)) for x in xs), Fraction(0))

        def run(mode):
            return lambda: [forward(net, x, mode) for x in xs]

        exact, flt = per_point(passes, run("exact")), per_point(passes, run("float"))
        print(f"timing python {fastwsp.__version__} {kind} exact {exact:.2f} float {flt:.2f} sum {total}", flush=True)


def read(path):
    runs = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            w = line.split()
            if len(w) != 10 or w[0] != "timing" or (w[4], w[6], w[8]) != ("exact", "float", "sum"):
                continue
            runs[w[3]] = (f"{w[1]} {w[2]}", float(w[5]), float(w[7]), w[9])
    if not runs:
        raise SystemExit(f"{path}: no timing lines")
    return runs


def table(paths):
    runs = [read(p) for p in paths]
    kinds = list(runs[0])
    faults, warnings = [], []
    head = ["kind"] + [f"{r[k][0]} {m}" for r in runs for k in [next(iter(r))] for m in ("exact", "float")]
    rows = ["| " + " | ".join(head) + " |", "|---" + "|--:" * (len(head) - 1) + "|"]
    for kind in kinds:
        cells = [kind]
        first = runs[0][kind]
        for r in runs:
            if kind not in r:
                faults.append(f"{kind}: {r[next(iter(r))][0]} did not run it")
                cells += ["", ""]
                continue
            name, exact, flt, total = r[kind]
            if total != first[3]:
                faults.append(f"{kind}: {name} gives the sum {total}, {first[0]} {first[3]}")
            for t, t0, mode in ((exact, first[1], "exact"), (flt, first[2], "float")):
                cells.append(f"{t:.2f}" if r is runs[0] else f"{t:.2f} (×{t / t0:.2f})")
                same_library = name.split()[0] == first[0].split()[0]
                if r is not runs[0] and same_library and t > SLOWER * t0:
                    warnings.append(f"{kind} {mode}: {name} takes {t:.2f} µs a point, {first[0]} {t0:.2f}")
        rows.append("| " + " | ".join(cells) + " |")
    print("\n".join(rows))
    print("\nMicroseconds a point, the best of the passes; (×k) is the multiple of the first run's time.")
    if os.environ.get("GITHUB_ACTIONS"):
        for w in warnings:
            print(f"::warning title=timing::{w}")
    for f in faults:
        print(f"timing: {f}", file=sys.stderr)
    return not faults


def main(argv):
    if argv[:1] == ["--table"] and len(argv) > 1:
        return 0 if table(argv[1:]) else 1
    if argv in ([], ["--quick"]):
        timing(quick=bool(argv))
        return 0
    print(__doc__.split("\n\n")[1], file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
