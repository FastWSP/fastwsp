#!/usr/bin/env python3
"""Run fastwsp's notebook and keep its stored output current, with the standard library only.

usage:
  python tools/notebook.py --run NOTEBOOK.ipynb     run the code cells in order, store what each prints, rewrite the file
  python tools/notebook.py --check NOTEBOOK.ipynb   confirm the stored output is what a fresh run prints

The cells run in one namespace, in order, as a Jupyter kernel would run them from the top, against the fastwsp that
is installed. A cell that raises stops the run: the notebook's checks fail loudly. The file is written the way Jupyter
writes it (nbformat 4.5, one space of indent), so that opening and saving it in Jupyter changes nothing but outputs.
"""
import contextlib
import io
import json
import sys


def load(path):
    with open(path, encoding="utf-8") as f:
        return json.load(f)


def source(cell):
    text = cell["source"]
    return text if isinstance(text, str) else "".join(text)


def lines(text):
    """Jupyter's on-disk form of a text: a list of lines, each keeping its newline."""
    return text.splitlines(keepends=True)


def execute(nb, name="notebook"):
    """Run every code cell; return the namespace and, per code cell, what it printed."""
    namespace = {"__name__": "__main__"}
    printed = []
    for index, cell in enumerate(nb["cells"]):
        if cell["cell_type"] != "code":
            continue
        out = io.StringIO()
        with contextlib.redirect_stdout(out):
            exec(compile(source(cell), f"{name}, cell {index + 1}", "exec"), namespace)
        printed.append(out.getvalue())
    return namespace, printed


def stored(nb):
    """What each code cell's stored output says it printed."""
    return ["".join("".join(o["text"]) if isinstance(o["text"], list) else o["text"]
                    for o in cell.get("outputs", []) if o.get("output_type") == "stream")
            for cell in nb["cells"] if cell["cell_type"] == "code"]


def store(nb, printed):
    count = 0
    for index, cell in enumerate(nb["cells"]):
        cell.setdefault("id", f"cell-{index + 1:03d}")
        cell.setdefault("metadata", {})
        cell["source"] = lines(source(cell))
        if cell["cell_type"] == "code":
            text = printed[count]
            count += 1
            cell["execution_count"] = count
            cell["outputs"] = [{"name": "stdout", "output_type": "stream", "text": lines(text)}] if text else []
    nb["nbformat"], nb["nbformat_minor"] = 4, 5
    return json.dumps(nb, indent=1, ensure_ascii=False) + "\n"


def main(argv):
    if len(argv) != 3 or argv[1] not in ("--run", "--check"):
        print(__doc__.split("\n\n")[1], file=sys.stderr)
        return 2
    path = argv[2]
    nb = load(path)
    _, printed = execute(nb, path)
    if argv[1] == "--run":
        with open(path, "w", encoding="utf-8", newline="\n") as f:
            f.write(store(nb, printed))
        print(f"ran {len(printed)} code cells of {path}; output stored")
        return 0
    stale = [i + 1 for i, (old, new) in enumerate(zip(stored(nb), printed)) if old != new]
    if stale or len(stored(nb)) != len(printed):
        print(f"{path}: stored output is stale in code cells {stale}; run python tools/notebook.py --run {path}")
        return 1
    print(f"{path}: {len(printed)} code cells, stored output current")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
