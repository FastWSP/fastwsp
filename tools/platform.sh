#!/usr/bin/env bash
# tools/platform.sh: what every wheel platform must pass, run on that platform (LLD §8, §9.3).
#
#   tools/platform.sh rust <out-dir> [<target>]
#       lib/rust's tests, with the notebook's 125 checks, then the seed sweep, then the identity run, whose one line
#       goes to <out-dir>/identity.txt, then the timing run in a release build, to <out-dir>/timing-rust.txt, and
#       the memory run, to <out-dir>/memory-rust.txt. A
#       <target> such as x86_64-unknown-linux-musl builds for it; its tests must run on this machine.
#
#   tools/platform.sh python <wheel-dir> <previous-version> <out-dir>
#       The wheel in <wheel-dir>, installed into a fresh virtualenv, and the cross-library tests in tests/ against
#       it, and host/python's (tools/host.sh). Then the regression suite (tools/regress.py) against that wheel and against <previous-version> from
#       PyPI, each in its own virtualenv, compared: the new build must give what the last release gave, except where
#       tests/regress-declared.txt says why not, and must carry every name the last release carried, except what a
#       minor release declares removed there. Last, the timing run (tools/timing.py) against both, set side by side
#       with the Rust timing when the rust part ran first: their sums must agree, and the table also goes to the
#       job's summary in GitHub Actions. A last release that cannot run the workload is left out of the table. Then
#       the memory run (tools/memory.py) the same way: against both, beside the Rust memory run, whose figures must
#       be within their limits in tests/memory-budget.txt.
#
# The release and check workflows run both parts on each of the seven wheel platforms. The Python is $PYTHON, or
# python3; it must be 3.11 or later and have venv and pip.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
py=${PYTHON:-python3}
step() { printf '\n== %s\n' "$*"; }
here() { mkdir -p "$1" && (cd "$1" && pwd); }
python_in() { if [ -x "$1/bin/python" ]; then echo "$1/bin/python"; else echo "$1/Scripts/python.exe"; fi; }

case "${1:-}" in
  rust)
    out=$(here "${2:?usage: tools/platform.sh rust <out-dir> [<target>]}")
    target=()
    if [ -n "${3:-}" ]; then target=(--target "$3"); fi
    cd "$root/lib/rust"
    step "lib/rust: tests ${3:-}"
    cargo test --all-features --locked ${target[@]+"${target[@]}"}
    step "lib/rust: the seed sweep ${3:-}"
    cargo test --profile sweep --all-features --locked ${target[@]+"${target[@]}"} --test seeds
    step "the identity run ${3:-}"
    cargo test --all-features --locked ${target[@]+"${target[@]}"} --test identity | grep '^identity ' > "$out/identity.txt"
    grep -qx 'identity [0-9a-f]\{64\}' "$out/identity.txt"
    cat "$out/identity.txt"
    step "the timing run ${3:-}"
    cargo test --release --all-features --locked ${target[@]+"${target[@]}"} --test timing | grep '^timing ' \
      > "$out/timing-rust.txt"
    cat "$out/timing-rust.txt"
    step "the memory run ${3:-}"
    cargo test --release --all-features --locked ${target[@]+"${target[@]}"} --test memory | grep '^memory ' \
      > "$out/memory-rust.txt"
    cat "$out/memory-rust.txt"
    ;;
  python)
    wheels=$(here "${2:?usage: tools/platform.sh python <wheel-dir> <previous-version> <out-dir>}")
    previous=${3:?usage: tools/platform.sh python <wheel-dir> <previous-version> <out-dir>}
    out=$(here "${4:?usage: tools/platform.sh python <wheel-dir> <previous-version> <out-dir>}")
    pip=(-m pip install -q --disable-pip-version-check)

    step "the wheel, in a fresh virtualenv"
    "$py" -m venv "$out/new"
    new=$(python_in "$out/new")
    "$new" "${pip[@]}" --no-index --find-links "$wheels" fastwsp
    # From the repository root, `import fastwsp` finds the installed wheel: the package's source is under lib/python/.
    cd "$root"
    "$new" -c "import fastwsp, pathlib; p = pathlib.Path(fastwsp.__file__).resolve(); assert 'site-packages' in p.parts, p; print('testing fastwsp', fastwsp.__version__, 'at', p)"

    step "tests/, against the wheel"
    "$new" -m unittest discover -s tests

    step "host/python, against the wheel"
    tools/host.sh python "$new"

    step "the regression suite, against fastwsp $previous from PyPI"
    "$py" -m venv "$out/old"
    old=$(python_in "$out/old")
    "$old" "${pip[@]}" --only-binary :all: "fastwsp==$previous"
    "$old" tools/regress.py > "$out/regress-old.txt"
    "$new" tools/regress.py > "$out/regress-new.txt"
    "$new" tools/regress.py --compare "$out/regress-old.txt" "$out/regress-new.txt"

    step "the names, against fastwsp $previous"
    "$old" tools/regress.py --names > "$out/names-old.txt"
    "$new" tools/regress.py --names > "$out/names-new.txt"
    "$new" tools/regress.py --removed "$out/names-old.txt" "$out/names-new.txt"

    step "the timing run, against fastwsp $previous"
    runs=()
    if "$old" tools/timing.py > "$out/timing-old.txt"; then runs+=("$out/timing-old.txt"); else
      echo "timing: fastwsp $previous does not run the workload; it is left out"; fi
    "$new" tools/timing.py > "$out/timing-new.txt"
    runs+=("$out/timing-new.txt")
    if [ -f "$out/timing-rust.txt" ]; then runs+=("$out/timing-rust.txt"); fi
    "$new" tools/timing.py --table "${runs[@]}" | tee "$out/timing.md"
    if [ -n "${GITHUB_STEP_SUMMARY:-}" ] && [ -w "${GITHUB_STEP_SUMMARY:-}" ]; then
      { echo "### Timing, $(uname -sm)"; echo; cat "$out/timing.md"; } >> "$GITHUB_STEP_SUMMARY"
    fi

    step "the memory run, against fastwsp $previous"
    runs=()
    if "$old" tools/memory.py > "$out/memory-old.txt"; then runs+=("$out/memory-old.txt"); else
      echo "memory: fastwsp $previous does not run the cases; it is left out"; fi
    "$new" tools/memory.py > "$out/memory-new.txt"
    runs+=("$out/memory-new.txt")
    if [ -f "$out/memory-rust.txt" ]; then runs+=("$out/memory-rust.txt"); fi
    "$new" tools/memory.py --table "${runs[@]}" | tee "$out/memory.md"
    if [ -n "${GITHUB_STEP_SUMMARY:-}" ] && [ -w "${GITHUB_STEP_SUMMARY:-}" ]; then
      { echo "### Memory, $(uname -sm)"; echo; cat "$out/memory.md"; } >> "$GITHUB_STEP_SUMMARY"
    fi
    ;;
  *)
    echo "usage: tools/platform.sh rust <out-dir> [<target>] | python <wheel-dir> <previous-version> <out-dir>" >&2
    exit 2
    ;;
esac
