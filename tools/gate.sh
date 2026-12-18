#!/usr/bin/env bash
# tools/gate.sh: the whole local gate, from outside the libraries.
#
#   1. lib/rust, on its own: fmt, clippy (warnings denied), tests,       the same steps check.yml runs
#      docs (warnings denied), then the seed sweep (tests/seeds.rs under the sweep profile)
#   1b. the identity run (tests/identity.rs), here and as WebAssembly    the two must print the same digest
#   2. lib/python, on its own: fmt, clippy (warnings denied), tests      linked against the Python below
#   3. lib/js, on its own: fmt, clippy for wasm32 (warnings denied)
#   4. build lib/python into the local virtualenv (maturin develop --release), as CI builds every wheel
#   5. the cross-library tests in tests/, against that build
#   6. the npm package: built, packed, checked, tested, timed and measured from Node (tools/npm.sh --quick)
#   6b. the host packages of host/, against that build, that npm package and lib/rust (tools/host.sh)
#   7. the README's generated index section is current (tools/cds.py)
#   8. the timing run in Rust, Python and JavaScript, set side by side (tools/timing.py)  their sums must agree
#   9. the memory run in Rust, Python and JavaScript, set side by side (tools/memory.py)  Rust's and JavaScript's
#      figures within their limits in tests/memory-budget.txt
#
# The Python is the one pyenv selects here (.python-version), or $PYTHON. It must be a virtualenv with maturin.
# lib/js needs the wasm32-unknown-unknown target, wasm-pack and Node with npm; the identity run, wasm32-wasip1 and Node.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
py=${PYTHON:-$(pyenv which python 2>/dev/null || command -v python3)}
venv=$("$py" -c 'import sys; print(sys.prefix if sys.prefix != sys.base_prefix else "")')
if [ -z "$venv" ]; then
  echo "gate: $py is not in a virtualenv; create one (pyenv virtualenv <python> fastwsp && pyenv local fastwsp)" >&2
  exit 1
fi
if ! "$py" -m maturin --version >/dev/null 2>&1; then
  echo "gate: maturin is missing; install it with: $py -m pip install 'maturin>=1.16,<2'" >&2
  exit 1
fi

step() { printf '\n== %s\n' "$*"; }

step "lib/rust"
(cd lib/rust && cargo fmt --check && cargo clippy --all-targets --all-features --locked -q -- -D warnings \
  && cargo clippy --test seeds --test identity --test timing --test memory --all-features --locked -q -- -D warnings \
  && cargo test --all-features --locked -q \
  && RUSTDOCFLAGS='-D warnings' cargo doc --no-deps --all-features --locked -q \
  && cargo test --profile sweep --all-features --locked -q --test seeds)

step "the identity run, here and as WebAssembly"
native=$(cd lib/rust && cargo test --all-features --locked -q --test identity | grep '^identity ')
wasm=$(cd lib/rust && CARGO_TARGET_WASM32_WASIP1_RUNNER="node $root/tools/wasi.mjs" \
  cargo test --all-features --locked -q --target wasm32-wasip1 --test identity 2>/dev/null | grep '^identity ')
echo "$native"
if [ "$native" != "$wasm" ]; then
  echo "gate: as WebAssembly the identity run printed '$wasm'" >&2
  exit 1
fi

step "lib/python"
(cd lib/python && cargo fmt --check && cargo clippy --all-targets --locked -q -- -D warnings \
  && PYO3_PYTHON="$py" cargo test --locked -q)

step "lib/js"
(cd lib/js && cargo fmt --check \
  && cargo clippy --target wasm32-unknown-unknown --all-targets --locked -q -- -D warnings)

step "build lib/python into $venv"
(cd lib/python && VIRTUAL_ENV="$venv" "$py" -m maturin develop --release --locked -q)

step "tests/"
"$py" -m unittest discover -s tests

step "the npm package"
tools/npm.sh --quick

step "the host packages, against this build"
tools/host.sh python "$py"
tools/host.sh js
tools/host.sh rust

step "README index"
"$py" tools/cds.py --readme-check README.md lib/rust/README.md lib/python/README.md lib/js/README.md

step "the timing run, in Rust, Python and JavaScript, one pass each"
times=$(mktemp -d)
trap 'rm -rf "$times"' EXIT
(cd lib/rust && cargo test --release --all-features --locked -q --test timing -- --quick | grep '^timing ') > "$times/rust.txt"
"$py" tools/timing.py --quick > "$times/python.txt"
"$py" tools/timing.py --table "$times/rust.txt" "$times/python.txt" lib/js/dist/timing.txt

step "the memory run, in Rust, Python and JavaScript, each case on its own"
(cd lib/rust && cargo test --release --all-features --locked -q --test memory | grep '^memory ') > "$times/memory-rust.txt"
"$py" tools/memory.py > "$times/memory-python.txt"
"$py" tools/memory.py --table "$times/memory-rust.txt" "$times/memory-python.txt" lib/js/dist/memory.txt

printf '\ngate: green\n'
