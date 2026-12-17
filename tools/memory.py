"""tools/memory.py: the memory run in Python, and the table that sets memory runs side by side (LLD §9.6).

    python tools/memory.py                    each case in a fresh process of its own: one line a case
    python tools/memory.py --case NAME        one case, in this process (what the run above starts for each)
    python tools/memory.py --table FILE...    set the runs in FILE... side by side, as Markdown, and hold Rust's and
                                              JavaScript's lines to tests/memory-budget.txt

The cases are the ones lib/rust/tests/memory.rs and tools/memory.mjs run: `load`, the package imported; `forward`,
the timing run's workload through every exact, float and scaled pass; `stream`, an observed fold over table D5's 512
points added 1,000 times; `stream-block`, the same with the points given as two blocks, the inputs and the classes;
`result`, the first fold's result read, which compiles its lookup into a network; `table-250` and `table-1000`, an
observed table of that many distinct inputs over a 64 x 64 domain. A package that does not have what a case uses, as
a release from before blocks, gives no line for it. A line is

    memory <library> <version> <case> peak <bytes> [held <bytes>]

Each library measures what it can measure exactly:
- rust: the bytes the core allocates, counted by the test's own allocator; `held` is what the result still holds.
- js: the growth of the WebAssembly module's memory over the case, in a fresh Worker. That memory never shrinks.
- python: the growth of the process's peak resident memory over the case, in a fresh process. It depends on the
  machine and on Python's own heap, so it is reported and compared, never held to a limit.

Rust's and JavaScript's figures are the same on every machine, so the table fails a line of either over its limit in
tests/memory-budget.txt. Only the last run of each is held to the limits: a run before it, such as the last release
beside the new build, is set beside it for comparison. Where a later Python run of a case takes more than half as much again as the first, it prints
a GitHub Actions warning, which marks the run without failing it.
"""
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
BUDGET = ROOT / "tests" / "memory-budget.txt"
CASES = ["load", "forward", "stream", "stream-block", "result", "table-250", "table-1000", "tiling", "bm25", "bayes"]
JUDGED = ("rust", "js")
MORE = 1.5


def peak_rss():
    """The process's peak resident memory so far, in bytes."""
    if sys.platform == "win32":
        import ctypes
        from ctypes import wintypes

        class Counters(ctypes.Structure):
            _fields_ = [("cb", wintypes.DWORD), ("PageFaultCount", wintypes.DWORD)] + [
                (name, ctypes.c_size_t) for name in (
                    "PeakWorkingSetSize", "WorkingSetSize", "QuotaPeakPagedPoolUsage", "QuotaPagedPoolUsage",
                    "QuotaPeakNonPagedPoolUsage", "QuotaNonPagedPoolUsage", "PagefileUsage", "PeakPagefileUsage")]

        kernel32, psapi = ctypes.WinDLL("kernel32"), ctypes.WinDLL("psapi")
        kernel32.GetCurrentProcess.restype = wintypes.HANDLE
        psapi.GetProcessMemoryInfo.argtypes = [wintypes.HANDLE, ctypes.POINTER(Counters), wintypes.DWORD]
        psapi.GetProcessMemoryInfo.restype = wintypes.BOOL
        counters = Counters()
        counters.cb = ctypes.sizeof(counters)
        if not psapi.GetProcessMemoryInfo(kernel32.GetCurrentProcess(), ctypes.byref(counters), counters.cb):
            raise SystemExit("memory: GetProcessMemoryInfo failed")
        return counters.PeakWorkingSetSize
    import resource
    peak = resource.getrusage(resource.RUSAGE_SELF).ru_maxrss
    return peak if sys.platform == "darwin" else peak * 1024  # bytes on macOS, KiB elsewhere


def case(name):
    """Run one case in this process and print its line."""
    before = peak_rss()
    import fastwsp
    if name == "load":
        return report(fastwsp.__version__, name, peak_rss() - before)
    from fastwsp.make import data
    if name == "forward":
        from fastwsp.ground.net import Network, forward, scaled
        widths = [16, 64, 64, 16]
        kinds = [([-1, 1], [1]), ([-1, 0, 1], [1]), ([0] * 12 + [-3, -2, -1, 1, 2, 3], [1]), (None, None),
                 ([-5, -4, -3, -2, -1, 1, 2, 3, 4, 5], [7, 9, 10])]
        xs = [[(7 * p + 3 * i + p * i) % 6 for i in range(widths[0])] for p in range(1000)]
        box = [range(6)] * widths[0]
        before = peak_rss()
        for nums, dens in kinds:
            net = Network.random(widths, 1, nums, dens)
            for mode in ("exact", "float"):
                for x in xs:
                    forward(net, x, mode)
            whole = scaled(net, box)
            for x in xs:
                whole.forward(x)
    elif name in ("stream", "result"):
        table = data.from_rule("D5", 20261204)
        points = table.points
        before = peak_rss()
        fold = data.ObservedFold(table.domain, table.classes)
        for _ in range(1000):
            fold.add_all(points, "aim")
        if name == "result":
            before = peak_rss()
            lookup = fold.result()  # noqa: F841, held while the peak is read
    elif name == "stream-block":
        try:
            from fastwsp.ground.block import Block
        except ImportError:
            return None  # a release from before blocks: no line
        table = data.from_rule("D5", 20261204)
        points = table.points
        xs = Block.from_rationals([len(points), len(table.domain)], [v for x, _ in points for v in x])
        ys = Block.from_i32([len(points)], [y for _, y in points])
        before = peak_rss()
        fold = data.ObservedFold(table.domain, table.classes)
        for _ in range(1000):
            fold.add_block(xs, ys, "aim")
    elif name.startswith("table-"):
        n = int(name.removeprefix("table-"))
        domain = [list(range(64))] * 2
        points = [([i % 64, i // 64], i % 3) for i in range(n)]
        before = peak_rss()
        observed = data.from_points(domain, ["a", "b", "c"], points)  # noqa: F841, held while the peak is read
    elif name == "tiling":
        try:
            from fastwsp.ground.lex import block_scores, tile
        except ImportError:
            return None  # a release from before TextTiling: no line
        tokens = [i * 7919 % 997 if i % 5 else None for i in range(100_000)]
        before = peak_rss()
        tiling = tile(block_scores(tokens, 20, 10, 16), 2, 1, "conservative", 3)  # noqa: F841, held while read
    elif name == "bm25":
        try:
            from fastwsp.measure.rank import Collection
        except ImportError:
            return None  # a release from before BM25: no line
        from fractions import Fraction
        documents = [[(j * 7919 + i * 104729) % 997 for i in range(100)] for j in range(1000)]
        before = peak_rss()
        collection = Collection()
        for d in documents:
            collection.add(d)
        scores = [collection.bm25([1, 17, 300, 512, 996], d, Fraction(6, 5), Fraction(3, 4), 16)  # noqa: F841
                  for d in documents]
    elif name == "bayes":
        try:
            from fastwsp.make.data import NaiveBayesFold
        except ImportError:
            return None  # a release from before naive Bayes: no line
        documents = [[(j * 7919 + i * 104729) % 997 for i in range(100)] for j in range(1000)]
        before = peak_rss()
        fold = NaiveBayesFold(997, 4)
        for j, d in enumerate(documents):
            fold.add(d, j % 4)
        scores = [fold.scores(d, 16) for d in documents]  # noqa: F841
        network = fold.network(16)  # noqa: F841
    else:
        raise SystemExit(f"memory: no case {name}; the cases are {', '.join(CASES)}")
    report(fastwsp.__version__, name, peak_rss() - before)


def report(version, name, peak):
    print(f"memory python {version} {name} peak {peak}", flush=True)


def run():
    """Run every case, each in a fresh process with this interpreter."""
    for name in CASES:
        done = subprocess.run([sys.executable, __file__, "--case", name], capture_output=True, text=True)
        if done.returncode:
            sys.stderr.write(done.stderr)
            raise SystemExit(f"memory: the case {name} failed")
        sys.stdout.write(done.stdout)
        sys.stdout.flush()


def read(path):
    """A run's lines: {case: (library version, peak, held or None)}."""
    runs = {}
    with open(path, encoding="utf-8") as f:
        for line in f:
            w = line.split()
            if len(w) in (6, 8) and w[0] == "memory" and w[4] == "peak" and (len(w) == 6 or w[6] == "held"):
                runs[w[3]] = (f"{w[1]} {w[2]}", int(w[5]), int(w[7]) if len(w) == 8 else None)
    if not runs:
        raise SystemExit(f"{path}: no memory lines")
    return runs


def budget():
    """The limits: {(library, case): bytes}."""
    limits = {}
    for line in BUDGET.read_text(encoding="utf-8").splitlines():
        if line.strip() and not line.startswith("#"):
            library, name, limit = line.split()
            limits[library, name] = int(limit)
    return limits


def mb(n):
    return f"{n / 1048576:.2f}"


def table(paths):
    runs = [read(p) for p in paths]
    limits = budget()
    # The run held to the limits: the last of each library's runs.
    judged = {next(iter(r.values()))[0].split()[0]: k for k, r in enumerate(runs)}
    names = [c for c in CASES if any(c in r for r in runs)] + sorted({c for r in runs for c in r} - set(CASES))
    faults, warnings = [], []
    head = ["case"]
    for r in runs:
        library = next(iter(r.values()))[0]
        head.append(f"{library} peak")
        if any(v[2] is not None for v in r.values()):
            head.append(f"{library} held")
    rows = ["| " + " | ".join(head) + " |", "|---" + "|--:" * (len(head) - 1) + "|"]
    for name in names:
        cells = [name]
        first = {}
        for k, r in enumerate(runs):
            has_held = any(v[2] is not None for v in r.values())
            if name not in r:
                cells += [""] * (2 if has_held else 1)
                continue
            library, peak, held = r[name]
            lib = library.split()[0]
            limit = limits.get((lib, name))
            cell = mb(peak)
            if lib in JUDGED and judged[lib] == k:
                if limit is None:
                    faults.append(f"{library} {name}: tests/memory-budget.txt has no limit for it")
                else:
                    cell += f" ({100 * peak / limit:.0f}%)"
                    if peak > limit:
                        faults.append(f"{library} {name}: {peak} bytes, over its limit of {limit}")
            elif lib not in JUDGED and lib in first and peak > MORE * max(first[lib][1], 1 << 20):
                warnings.append(f"{name}: {library} takes {mb(peak)} MB, {first[lib][0]} {mb(first[lib][1])} MB")
            first.setdefault(lib, (library, peak))
            cells.append(cell)
            if has_held:
                cells.append("" if held is None else mb(held))
        rows.append("| " + " | ".join(cells) + " |")
    print("\n".join(rows))
    print("\nMB (2^20 bytes) above what was held before the case; (k%) is the share of the case's limit in "
          "tests/memory-budget.txt. Rust counts the core's bytes, JavaScript the module memory's growth, Python the "
          "process's peak resident memory.")
    if os.environ.get("GITHUB_ACTIONS"):
        for w in warnings:
            print(f"::warning title=memory::{w}")
    for f in faults:
        print(f"memory: {f}", file=sys.stderr)
    return not faults


def main(argv):
    if argv[:1] == ["--table"] and argv[1:]:
        return 0 if table(argv[1:]) else 1
    if argv[:1] == ["--case"] and len(argv) == 2:
        case(argv[1])
        return 0
    if not argv:
        run()
        return 0
    print(__doc__, file=sys.stderr)
    return 2


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
