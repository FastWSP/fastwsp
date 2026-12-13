#!/usr/bin/env bash
# tools/npm.sh: build the npm package @fastwsp/fastwsp from lib/js, pack it, check what the tarball holds, test it
# from Node, and time it.
#
#   tools/npm.sh [--quick]
#
# 1. wasm-pack builds lib/js for the web target into lib/js/pkg/: one fastwsp_bg.wasm and its glue, which both
#    entries load, js/web.js in browsers and bundlers and js/node.js in Node.
# 2. npm pack writes lib/js/dist/fastwsp-fastwsp-<version>.tgz, which must hold exactly the files listed below.
# 3. The tarball is unpacked into node_modules/@fastwsp/fastwsp of a fresh folder beside a copy of tests/test_js.mjs,
#    so the test imports the package by its name, through its exports map, as a user's code would.
# 4. tools/timing.mjs runs there too (LLD §9.5), one pass with --quick, and its lines go to lib/js/dist/timing.txt; in
#    GitHub Actions they are also set out as a table in the job's summary.
#
# Needs the wasm32-unknown-unknown target (rustup target add wasm32-unknown-unknown), wasm-pack and Node with npm.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)
js="$root/lib/js"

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
cp "$root/tests/test_js.mjs" "$root/tools/timing.mjs" "$dir/"
node --test "$dir/test_js.mjs"
echo "npm.sh: $(basename "$tgz") ($(wc -c < "$tgz" | tr -d ' ') bytes) holds its files and passes tests/test_js.mjs"

node "$dir/timing.mjs" ${1:+"$1"} | tee "$js/dist/timing.txt"
if [ -n "${GITHUB_STEP_SUMMARY:-}" ]; then
  { echo "### Timing, JavaScript"; echo; python3 "$root/tools/timing.py" --table "$js/dist/timing.txt"; } >> "$GITHUB_STEP_SUMMARY"
fi
