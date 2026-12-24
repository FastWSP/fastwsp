#!/usr/bin/env bash
# tools/lane.sh: the quick lane of one module, in any checkout or worktree of the repository.
#
#   tools/lane.sh <module> [--rust] [--no-js] [--all]
#
# It answers in minutes whether one module holds, on the three surfaces: the module's own tests, and the tests every
# release is held to. What it builds stays inside this tree: the wheel in .lane/wheels, its virtualenv in .lane/venv,
# the npm package in lib/js/pkg and lib/js/dist. It never builds into the Python environment tools/gate.sh uses, so
# two trees of one clone do not disturb each other. tools/gate.sh remains the whole gate.
#
#   a. lib/rust: fmt, clippy (warnings denied), the module's tests (it must have one), the registry test, the module's
#      doc tests
#   b. the dependency laws (tools/deps.py check)
#   c. lib/python: fmt, clippy (warnings denied); a release wheel built from this tree (maturin build) and installed
#      into .lane/venv; then, with that Python: the README's generated index (tools/cds.py), tests/test_<module>.py,
#      and the tests that hold the registry, the layout, the stubs, the index, the documents, the notebooks and
#      the regression suite's names
#   d. lib/js: fmt, clippy for wasm32 (warnings denied); the npm package built and packed from this tree, and
#      tests/test_js_<module>.mjs against it (tools/npm.sh --only)
#
#   --rust    a and b only
#   --no-js   leave d out
#   --all     every test: the core's whole suite, its documentation with warnings denied and its memory run, every file of
#             tests/ and every Node test, not only the module's
#
# Each step is timed. The last line is "lane: green", or names the step that failed.
# What a change makes stale is rewritten with the lane's own Python, which reads this tree's build:
# .lane/venv/bin/python with tools/cds.py, tools/stubs.py and tools/notebook.py. The first run of a new module
# builds that Python, then says what is stale.
# The Python is the gate's: the one pyenv selects in the clone's main checkout, or $PYTHON. It must have maturin.
set -uo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
usage="usage: tools/lane.sh <module> [--rust] [--no-js] [--all]"
module="" rust_only="" js=1 all=""
for arg in "$@"; do
  case "$arg" in
    --rust) rust_only=1 ;;
    --no-js) js="" ;;
    --all) all=1 ;;
    -*) echo "$usage" >&2; exit 2 ;;
    *) module=$arg ;;
  esac
done
[ -n "$module" ] || { echo "$usage" >&2; exit 2; }
source=$(ls lib/rust/src/*/"$module".rs lib/rust/src/*/"$module"/mod.rs 2>/dev/null | head -1)
[ -n "$source" ] || { echo "lane: lib/rust/src/ holds no module $module" >&2; exit 2; }
stratum=$(echo "$source" | cut -d/ -f4)
path="$stratum::$module::"
main=$(git worktree list --porcelain 2>/dev/null | sed -n '1s/^worktree //p')
py=${PYTHON:-$(cd "${main:-$root}" && pyenv which python 2>/dev/null || command -v python3)}
lane="$root/.lane"
lpy="$lane/venv/bin/python"
# The tests of tests/ every release is held to, beside the module's own.
held="test_layout.py test_stubs.py test_index.py test_deps.py test_docs.py test_spec.py test_readme.py test_rustdoc.py test_notebook.py test_regress.py"

times=()
finish() {  # finish [<failed step>]: the time of each step, then the verdict
  printf '\n'
  printf '%s\n' "${times[@]}"
  if [ -n "${1:-}" ]; then printf '\nlane: %s failed\n' "$1"; exit 1; fi
  printf '\nlane: green\n'
  exit 0
}
step() {  # step <name> <command> [<argument>...]: run it and time it; the first failure ends the lane
  local name=$1 start=$SECONDS
  shift
  printf '\n== %s\n' "$name"
  if "$@"; then
    times+=("$(printf '%5ss  %s' $((SECONDS - start)) "$name")")
  else
    times+=("$(printf '%5ss  %s  FAILED' $((SECONDS - start)) "$name")")
    finish "$name"
  fi
}

rust_lints() { (cd lib/rust && cargo fmt --check && cargo clippy --all-targets --all-features --locked -q -- -D warnings); }
rust_tests() {
  if [ -n "$all" ]; then
    (cd lib/rust && cargo clippy --test seeds --test identity --test timing --test memory --all-features --locked -q -- -D warnings \
      && cargo test --all-features --locked -q \
      && RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --all-features --locked -q \
      && cargo test --release --all-features --locked -q --test memory)
    return
  fi
  (cd lib/rust && cargo test --all-features --locked -q --lib "$path" \
    && cargo test --all-features --locked -q --test registry \
    && cargo test --all-features --locked -q --doc "$path") || return 1
  # A filter that names no test passes: the module has at least one test of its own.
  local named
  named=$(cd lib/rust && cargo test --all-features --locked -q --lib "$path" -- --list 2>/dev/null | grep -c ': test$')
  [ "${named:-0}" -gt 0 ] || { echo "lane: lib/rust has no test named $path" >&2; return 1; }
}
python_lints() { (cd lib/python && cargo fmt --check && cargo clippy --all-targets --locked -q -- -D warnings); }
wheel() {
  rm -rf "$lane/wheels" && mkdir -p "$lane/wheels" \
    && (cd lib/python && "$py" -m maturin build --release --locked -q -i "$py" --out "$lane/wheels") \
    && { [ -x "$lpy" ] || "$py" -m venv "$lane/venv"; } \
    && "$lpy" -m pip install -q --disable-pip-version-check --no-index --force-reinstall --find-links "$lane/wheels" fastwsp \
    && "$lpy" -c "import fastwsp, pathlib; p = pathlib.Path(fastwsp.__file__).resolve(); assert pathlib.Path('$lane').resolve() in p.parents, p; print('testing fastwsp', fastwsp.__version__, 'at', p)"
}
python_tests() {
  if [ -n "$all" ]; then "$lpy" -m unittest discover -s tests; return; fi
  [ -f "tests/test_$module.py" ] || { echo "lane: tests/test_$module.py is missing (--all runs every file of tests/)" >&2; return 1; }
  local t
  for t in "test_$module.py" $held; do
    "$lpy" -m unittest discover -s tests -p "$t" || return 1
  done
}
js_lints() { (cd lib/js && cargo fmt --check && cargo clippy --target wasm32-unknown-unknown --all-targets --locked -q -- -D warnings); }
npm_tests() { if [ -n "$all" ]; then tools/npm.sh --only 'test_js*.mjs'; else tools/npm.sh --only "test_js_$module.mjs"; fi; }

step "lib/rust: fmt, clippy" rust_lints
if [ -n "$all" ]; then step "lib/rust: every test" rust_tests; else
  step "lib/rust: the tests of $path, the registry test, the doc tests" rust_tests
fi
step "the dependency laws" "$py" tools/deps.py check
[ -z "$rust_only" ] || finish
if ! "$py" -m maturin --version >/dev/null 2>&1; then
  echo "lane: $py has no maturin (maturin>=1.16,<2); the wheel cannot be built" >&2
  finish "maturin"
fi
step "lib/python: fmt, clippy" python_lints
step "the wheel, built from this tree and installed into .lane/venv" wheel
step "README index" "$lpy" tools/cds.py --readme-check README.md lib/rust/README.md lib/python/README.md lib/js/README.md
step "tests/, against that wheel${all:+: every file}" python_tests
[ -n "$js" ] || finish
step "lib/js: fmt, clippy" js_lints
step "the npm package, built from this tree, and ${all:+all }its Node tests" npm_tests
finish
