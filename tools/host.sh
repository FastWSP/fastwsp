#!/usr/bin/env bash
# tools/host.sh: the host packages of host/, each tested against the core of the same commit.
#
#   tools/host.sh python <python>    host/python (fastwsp-host): its tests, from its sources, against the fastwsp that
#                                    Python has installed (the gate's build, or a platform's wheel)
#   tools/host.sh js                 host/js (@fastwsp/host): packed, its tarball checked to hold exactly the files
#                                    listed below, then unpacked beside the npm package tools/npm.sh packed into
#                                    lib/js/dist and a copy of its test, which imports both by name: node --test
#
# The host packages are released on their own line (host-v* tags) and never with the core; this runs in the gate and
# in check.yml, so a change to the core that breaks a host is seen at once.
set -euo pipefail

root=$(cd "$(dirname "$0")/.." && pwd)

case "${1:-}" in
  python)
    py=${2:?usage: tools/host.sh python <python>}
    # Relative paths, so a Windows Python reads them too; from host/python, `import fastwsp` finds the installed one.
    (cd "$root/host/python" && PYTHONPATH=src "$py" -m unittest discover -s tests)
    echo "host.sh: fastwsp-host passes host/python/tests"
    ;;
  js)
    version=$(node -p "require('$root/lib/js/package.json').version")
    core="$root/lib/js/dist/fastwsp-fastwsp-$version.tgz"
    [ -f "$core" ] || { echo "host.sh: $core is missing; tools/npm.sh packs it" >&2; exit 1; }
    dir=$(mktemp -d)
    trap 'rm -rf "$dir"' EXIT
    (cd "$root/host/js" && npm pack --silent --pack-destination "$dir" >/dev/null)
    hostversion=$(node -p "require('$root/host/js/package.json').version")
    tgz="$dir/fastwsp-host-$hostversion.tgz"
    [ -f "$tgz" ] || { echo "host.sh: npm pack did not write $tgz" >&2; exit 1; }
    want="LICENSE
NOTICE
README.md
index.d.ts
index.js
package.json"
    got=$(tar -tzf "$tgz" | sed 's|^package/||' | LC_ALL=C sort)
    if [ "$got" != "$want" ]; then
      echo "host.sh: the tarball holds other files than it should:" >&2
      diff <(echo "$want") <(echo "$got") >&2 || true
      exit 1
    fi
    mkdir -p "$dir/node_modules/@fastwsp/fastwsp" "$dir/node_modules/@fastwsp/host"
    tar -xzf "$core" -C "$dir/node_modules/@fastwsp/fastwsp" --strip-components 1
    tar -xzf "$tgz" -C "$dir/node_modules/@fastwsp/host" --strip-components 1
    cp "$root/host/js/test/run.test.mjs" "$dir/"
    node --test "$dir/run.test.mjs"
    echo "host.sh: $(basename "$tgz") ($(wc -c < "$tgz" | tr -d ' ') bytes) holds its files and passes host/js/test"
    ;;
  *)
    echo "usage: tools/host.sh python <python> | tools/host.sh js" >&2
    exit 2
    ;;
esac
