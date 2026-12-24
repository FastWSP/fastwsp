#!/usr/bin/env bash
# tools/npm.sh: build the npm package @fastwsp/fastwsp from lib/js, pack it, check what the tarball holds, test it
# from Node, and time it.
#
#   tools/npm.sh [--quick] [--only <file>]
#
# 1. wasm-pack builds lib/js for the web target into lib/js/pkg/: one fastwsp_bg.wasm and its glue, which both
#    entries load, js/web.js in browsers and bundlers and js/node.js in Node.
# 2. npm pack writes lib/js/dist/fastwsp-fastwsp-<version>.tgz, which must hold exactly the files listed below.
# 3. The tarball is unpacked into node_modules/@fastwsp/fastwsp of a fresh folder beside a copy of every Node test,
#    tests/test_js.mjs and each module's own tests/test_js_<module>.mjs, and the text values they read
#    (tests/lex-*.txt, tests/stat-*.txt), so a test imports the package by its name, through its exports map, as a
#    user's code would. Every one is run. With --only <file>, a name or a pattern such as test_js_<module>.mjs,
#    only those are run, and the script stops here: nothing is timed or measured.
# 4. tools/timing.mjs runs there too (LLD §9.5), one pass with --quick, and its lines go to lib/js/dist/timing.txt.
# 5. tools/memory.mjs runs there too (LLD §9.6), and its lines go to lib/js/dist/memory.txt; tools/memory.py holds them
#    to their limits in tests/memory-budget.txt.
# 6. In GitHub Actions the last release on npm, when it is not this version, runs both from a folder of its own, and
#    the two tables, which set it beside this package, go to the job's summary.
#
# Needs the wasm32-unknown-unknown target (rustup target add wasm32-unknown-unknown), wasm-pack and Node with npm.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
js="$root/lib/js"
quick=""
only=""
while [ $# -gt 0 ]; do
  case "$1" in
    --quick) quick=--quick ;;
    --only) only=${2:?usage: tools/npm.sh [--quick] [--only <file>]}; shift ;;
    *) echo "usage: tools/npm.sh [--quick] [--only <file>]" >&2; exit 2 ;;
  esac
  shift
done

for tool in wasm-pack node npm; do
  command -v "$tool" >/dev/null || { echo "npm.sh: $tool is missing" >&2; exit 1; }
done

(cd "$js" && wasm-pack --quiet build --release --target web --out-dir pkg --out-name fastwsp \
  --no-pack --no-gitignore --weak-refs)

rm -rf "$js/dist"
mkdir -p "$js/dist"
(cd "$js" && npm pack --silent --pack-destination dist >/dev/null)
version=$(node -p "require('$js/package.json').version")
tgz="$js/dist/fastwsp-fastwsp-$version.tgz"
[ -f "$tgz" ] || { echo "npm.sh: npm pack did not write $tgz" >&2; exit 1; }

want="LICENSE
NOTICE
README.md
js/api.js
js/index.d.ts
js/node.js
js/web.js
package.json
pkg/fastwsp.d.ts
pkg/fastwsp.js
pkg/fastwsp_bg.wasm"
got=$(tar -tzf "$tgz" | sed 's|^package/||' | LC_ALL=C sort)
if [ "$got" != "$want" ]; then
  echo "npm.sh: the tarball holds other files than it should:" >&2
  diff <(echo "$want") <(echo "$got") >&2 || true
  exit 1
fi

dir=$(mktemp -d)
trap 'rm -rf "$dir"' EXIT
mkdir -p "$dir/node_modules/@fastwsp/fastwsp"
tar -xzf "$tgz" -C "$dir/node_modules/@fastwsp/fastwsp" --strip-components 1
cp "$root/tests/"test_js*.mjs "$root/tests/"lex-*.txt "$root/tests/"stat-*.txt "$root/tools/timing.mjs" "$root/tools/memory.mjs" "$dir/"
if [ -n "$only" ]; then
  # shellcheck disable=SC2086  # the pattern is meant to be expanded
  ls "$dir/"$only >/dev/null 2>&1 || { echo "npm.sh: tests/$only is missing" >&2; exit 1; }
  # shellcheck disable=SC2086
  node --test "$dir/"$only
  echo "npm.sh: $(basename "$tgz") holds its files and passes tests/$only"
  exit 0
fi
node --test "$dir/"test_js*.mjs
echo "npm.sh: $(basename "$tgz") ($(wc -c < "$tgz" | tr -d ' ') bytes) holds its files and passes tests/test_js*.mjs"

node "$dir/timing.mjs" ${quick:+"$quick"} | tee "$js/dist/timing.txt"
node "$dir/memory.mjs" | tee "$js/dist/memory.txt"
timings=("$js/dist/timing.txt")
memories=("$js/dist/memory.txt")
last=""
if [ -n "${GITHUB_ACTIONS:-}" ]; then last=$(npm view @fastwsp/fastwsp version 2>/dev/null || true); fi
if [ -n "$last" ] && [ "$last" != "$version" ]; then
  old="$dir/last"
  mkdir -p "$old/node_modules/@fastwsp/fastwsp"
  (cd "$old" && npm pack --silent "@fastwsp/fastwsp@$last" >/dev/null)
  tar -xzf "$old/fastwsp-fastwsp-$last.tgz" -C "$old/node_modules/@fastwsp/fastwsp" --strip-components 1
  cp "$root/tools/timing.mjs" "$root/tools/memory.mjs" "$root/tests/"lex-*.txt "$old/"
  if node "$old/timing.mjs" ${quick:+"$quick"} > "$old/timing.txt"; then timings=("$old/timing.txt" "${timings[@]}"); else
    echo "npm.sh: @fastwsp/fastwsp $last does not run the timing workload; it is left out"; fi
  if node "$old/memory.mjs" > "$old/memory.txt"; then memories=("$old/memory.txt" "${memories[@]}"); else
    echo "npm.sh: @fastwsp/fastwsp $last does not run the memory cases; it is left out"; fi
fi
python3 "$root/tools/memory.py" --table "${memories[@]}" > "$dir/memory.md"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  { echo "### Timing, JavaScript"; echo; python3 "$root/tools/timing.py" --table "${timings[@]}"; echo;
    echo "### Memory, JavaScript"; echo; cat "$dir/memory.md"; } >> "$GITHUB_STEP_SUMMARY"
fi
