"""The Rust crate, the Python package and the JavaScript package keep one shape.

Every module exists in both languages under the same stratum, every crate and the npm package carry one version, every
Rust error is a Python exception of the same name, the registry reads the same from Python as the crate holds it, and
each name the JavaScript package places is a Python name of the same module, in camelCase. The npm package carries every
Python name, each a constructor or function placed in js/api.js or a type declared in js/index.d.ts, and a Node test
names each one. Every Python name is a Rust item of the same name in the same module, and every member of a Python class
a member of the same name of its Rust type, but for the few that Python has to spell otherwise, each named here.
"""
import importlib
import importlib.util
import inspect
import json
import os
import re
import tempfile
import unittest
from pathlib import Path

import fastwsp
from fastwsp import _fastwsp, registry

ROOT = Path(__file__).resolve().parents[1]
RUST = ROOT / "lib" / "rust"
PYTHON = ROOT / "lib" / "python"
PACKAGE = PYTHON / "fastwsp"
JS = ROOT / "lib" / "js"
# A capability code: a module prefix, then capital words joined by dashes (GROW-NET2WIDER).
_PREFIXES = "|".join(sorted({c.module.upper() for c in registry.capabilities()}, key=len, reverse=True))
CODE = re.compile(rf"\b(?:{_PREFIXES})-[A-Z0-9]+(?:-[A-Z0-9]+)*\b")


def crate_version(manifest):
    match = re.search(r'(?m)^\[package\]$(?:\n(?!\[).*)*?\nversion = "([^"]+)"', manifest.read_text(encoding="utf-8"))
    return match.group(1) if match else None


def python_name(name):
    """The Python name of a JavaScript name: a class keeps its name, and a function's camel case is snake case."""
    return name if name[0].isupper() else re.sub(r"(?<=[a-z0-9])([A-Z])", lambda c: "_" + c.group(1).lower(), name)


def type_names(text):
    """The (stratum, module, name, flat name) js/index.d.ts declares as a type only: a `type name = m.flat;` with no
    `const` of that name beside it, a record the module gives, as Rust's struct is."""
    types = js_names(text, r"^  (?:  )?type (\w+) = m\.(\w+);")
    consts = {(s, m, n) for s, m, n, _ in js_names(text, r"const (\w+): typeof m\.(\w+);")}
    return {(s, m, n, f) for s, m, n, f in types if (s, m, n) not in consts}


def camel(name):
    """A Python name in JavaScript's camel case: `max_params` is `maxParams`."""
    head, *rest = name.split("_")
    return head + "".join(w[:1].upper() + w[1:] for w in rest)


def binding_source(src):
    """A binding's Rust source as one text: every *.rs file of its src/ folder, lib.rs first, then the others by name.
    A module's binding may live in a file of its own, <module>.rs, which lib.rs declares."""
    files = sorted(Path(src).glob("*.rs"), key=lambda p: (p.name != "lib.rs", p.name))
    return "\n".join(p.read_text(encoding="utf-8") for p in files)


def js_classes(src=JS / "src"):
    """Each JavaScript class lib/js/src/ exports, by its JavaScript name: its members' JavaScript names, and,
    where its constructor takes a settings object, how many arguments come before it and the object's fields."""
    source = binding_source(src)
    classes = {}
    for block in re.finditer(r"(?ms)^#\[wasm_bindgen\(js_class = (\w+)\)\]\nimpl (\w+) \{\n(.*?)^\}", source):
        name, rust, body = block.groups()
        entry = classes.setdefault(name, {"rust": rust, "members": set(), "settings": None})
        # The attribute runs to its closing parenthesis outside a quoted string: a TypeScript type such as
        # "readonly (readonly WideRational[])[]" holds parentheses of its own.
        for member in re.finditer(r'(?m)^(?:    #\[wasm_bindgen\(((?:[^)"]|"[^"]*")*)\)\]\n)?    pub fn (\w+)', body):
            attrs, fn = member.group(1) or "", member.group(2)
            named = re.search(r'\b(?:js_name|getter) = "?(\w+)', attrs)
            if "constructor" not in attrs:
                entry["members"].add(named.group(1) if named else fn)
        new = re.search(r"(?ms)^    #\[wasm_bindgen\(constructor\)\]\n    pub fn new\((.*?)\) -> [^{]*\{\n(.*?)^    \}", body)
        if new and "options: JsValue" in new.group(1):
            before = [p for p in re.split(r",\s*", new.group(1).strip().rstrip(",")) if p]
            keys = set(re.findall(r'option\(&options, "(\w+)"\)', new.group(2)))
            keys |= {"mode"} if "mode_of(&options)" in new.group(2) else set()
            delegate = re.search(r"\b(Js\w+)::new\([^;()]*\boptions\)", new.group(2))
            entry["settings"] = (before.index("options: JsValue"), keys, delegate and delegate.group(1))
    for entry in classes.values():
        if entry["settings"] and entry["settings"][2]:
            count, keys, rust = entry["settings"]
            keys |= next(e["settings"][1] for e in classes.values() if e["rust"] == rust)
    return classes


def node_tests(tests=ROOT / "tests"):
    """The Node tests of the npm package: tests/test_js.mjs, then each module's own tests/test_js_<module>.mjs, by
    name. tools/npm.sh copies and runs every one."""
    return sorted(Path(tests).glob("test_js*.mjs"), key=lambda p: (p.name != "test_js.mjs", p.name))


# The modules at the package's root, outside every stratum: `fastwsp.registry` in Python, `registry` in JavaScript.
ROOT_MODULES = {"registry"}


def python_module(stratum, module):
    """The Python module of a stratum's module, or of a root module when the stratum is empty."""
    return importlib.import_module(f"fastwsp.{stratum}.{module}" if stratum else f"fastwsp.{module}")


def js_names(text, pattern):
    """The (stratum, module, name, flat name) a JavaScript file places: in js/api.js an entry `name: m.flat` inside
    `module: { ... }` inside `export const stratum`, and in js/index.d.ts a `const name: typeof m.flat;` inside
    `namespace module` inside `export declare namespace stratum`. A root module is `export const module` itself, with
    an empty stratum."""
    found, stratum, module = set(), None, None
    for line in text.splitlines():
        top = re.match(r"export (?:const|declare namespace) (\w+)", line)
        if top:
            stratum, module = (("", top.group(1)) if top.group(1) in ROOT_MODULES else (top.group(1), None))
        inner = re.match(r"  (?:namespace )?(\w+)(?::| \{)", line)
        if stratum and inner:
            module = inner.group(1)
        if stratum is not None and module:
            found |= {(stratum, module, name, flat) for name, flat in re.findall(pattern, line)}
    return found


# The members of a Python class that its Rust type spells otherwise, each with what it is in Rust. A Rust enum's variant
# is reached through a constructor of its name in lower case, and a raw identifier (`r#final`) is the word itself; both
# are matched by rule, so they are not listed.
SPELLED = {
    "ground.net.Address.row": "the row of its `place`, `Place::W` or `Place::B`",
    "ground.net.Address.col": "the col of its `place`, `Place::W`, and None for a bias",
    "ground.num.Rational.parse": "`FromStr`, as `text.parse::<Rational>()`",
    "ground.seed.Seed.value": "the tuple field, `seed.0`",
    "measure.oracle.Budget.calls": "the tuple field, `budget.0`",
    "host.socket.Outcome.form": "`Answer::form` of its `answer`",
    "host.task.Task.problem": "`Kind::problem` of its `kind()`",
    "ground.bits.Bits.copy": "`Clone`, as `bits.clone()`",
    "ground.span.UnitIndex.length": "`UnitIndex::len`, which takes the unit",
    "ground.span.Cover.length": "`Cover::len`",
    "ground.span.Nesting.kind": "which variant it is, `Laminar` or `Crossing`",
    "ground.token.Tokens.length": "`Tokens::len`",
    "measure.score.Confusion.class_": "`Confusion::class`, a word Python keeps for itself",
    "measure.ledger.Claim.kind": "the `kind` of its `record()`",
    "measure.ledger.Claim.fields": "the `fields` of its `record()`, the pairs after `kind`, `prev` and `streams`",
    "measure.ledger.Exposure.kind": "the `kind` of its `record()`",
    "measure.ledger.Exposure.fields": "the `fields` of its `record()`, the pairs after `kind`, `prev` and `streams`",
    "measure.ledger.Succession.kind": "the `kind` of its `record()`",
    "measure.ledger.Succession.fields": "the `fields` of its `record()`, the pairs after `kind`, `prev` and `streams`",
}


def rust_items(text):
    """The names of a Rust file's public items: functions, types, constants and traits."""
    return set(re.findall(r"(?m)^pub (?:const )?(?:fn|struct|enum|const|trait|type) (\w+)", text))


def rust_members(text, name):
    """The members of the Rust type `name` in a file: the functions of its `impl` blocks, its public fields, and its
    variants in lower case. A raw identifier is the word itself."""
    members = set()
    for block in re.finditer(rf"(?m)^impl(?:<[^>]*>)?\s+(?:[\w:<>, ]+\s+for\s+)?{name}\b[^{{;]*\{{", text):
        depth, end = 0, block.end() - 1
        for end in range(block.end() - 1, len(text)):
            depth += {"{": 1, "}": -1}.get(text[end], 0)
            if depth == 0:
                break
        members |= set(re.findall(r"(?m)^    (?:pub )?(?:const )?fn (\w+)", text[block.end():end]))
    body = re.search(rf"(?ms)^pub (struct|enum) {name}\b[^{{;]*\{{(.*?)^\}}", text)
    if body and body.group(1) == "struct":
        members |= set(re.findall(r"(?m)^    pub (?:r#)?(\w+):", body.group(2)))
    elif body:
        members |= {v.lower() for v in re.findall(r"(?m)^    ([A-Z]\w*)", body.group(2))}
    return members


def python_modules():
    """Each Python module of the package, as `(stratum, module, the module)`."""
    for s in registry.strata():
        for m in s.modules:
            yield s.name, m, importlib.import_module(f"fastwsp.{s.name}.{m}")


class Layout(unittest.TestCase):
    def test_every_crate_and_the_npm_package_carry_one_version(self):
        self.assertEqual(crate_version(RUST / "Cargo.toml"), fastwsp.__version__)
        self.assertEqual(crate_version(PYTHON / "Cargo.toml"), fastwsp.__version__)
        self.assertEqual(crate_version(JS / "Cargo.toml"), fastwsp.__version__)
        self.assertEqual(json.loads((JS / "package.json").read_text(encoding="utf-8"))["version"], fastwsp.__version__)

    def test_the_python_floor_is_one_version_everywhere(self):
        """The stable ABI the binding targets, the version pip requires, and the version the documents name are one:
        CPython 3.11, the first whose stable ABI holds the buffer protocol."""
        floors = {
            "lib/python/Cargo.toml": re.findall(r'"abi3-py3(\d+)"', (PYTHON / "Cargo.toml").read_text(encoding="utf-8")),
            "lib/python/pyproject.toml": re.findall(r'requires-python = ">=3\.(\d+)"',
                                                    (PYTHON / "pyproject.toml").read_text(encoding="utf-8")),
            "FASTWSP-SPEC-LLD.md": re.findall(r"CPython 3\.(\d+)", (ROOT / "FASTWSP-SPEC-LLD.md").read_text(encoding="utf-8")),
        }
        for readme in ["README.md", "lib/rust/README.md", "lib/python/README.md", "lib/js/README.md"]:
            floors[readme] = re.findall(r"CPython 3\.(\d+)", (ROOT / readme).read_text(encoding="utf-8"))
        for where, found in floors.items():
            with self.subTest(where=where):
                self.assertTrue(found, "it names the floor")
                self.assertEqual(set(found), {"11"})

    def test_the_binary_module_is_a_release_build(self):
        """The module these tests run against is built with the release profile, as every wheel CI tests and publishes
        is. A debug build gives the same results several times slower, so a wheel built without it never ships."""
        self.assertEqual(_fastwsp.__profile__, "release")

    def test_each_javascript_name_is_a_python_name_of_the_same_module_in_camel_case(self):
        placed = js_names((JS / "js" / "api.js").read_text(encoding="utf-8"), r"(\w+): m\.(\w+)")
        typed = js_names((JS / "js" / "index.d.ts").read_text(encoding="utf-8"), r"const (\w+): typeof m\.(\w+);")
        self.assertEqual(placed, typed, "js/api.js and js/index.d.ts place different names")
        self.assertTrue(placed)
        for stratum, module, name, flat in sorted(placed | type_names((JS / "js" / "index.d.ts").read_text(encoding="utf-8"))):
            with self.subTest(name=f"{stratum}.{module}.{name}"):
                snake = python_name(name)
                self.assertIn(snake, python_module(stratum, module).__all__)
                # A class keeps its name, or takes its module's prefix where another module's class has the name.
                classes = [name, f"{module}_{name}"] if name[0].isupper() else [f"{module}_{snake}"]
                self.assertIn(flat, classes)

    def test_the_npm_package_carries_every_python_name(self):
        placed = js_names((JS / "js" / "api.js").read_text(encoding="utf-8"), r"(\w+): m\.(\w+)")
        placed |= type_names((JS / "js" / "index.d.ts").read_text(encoding="utf-8"))
        carried = {f"{stratum}.{module}.{python_name(name)}" for stratum, module, name, _ in placed}
        python = {
            f"{s.name}.{m}.{name}"
            for s in registry.strata()
            for m in s.modules
            for name in importlib.import_module(f"fastwsp.{s.name}.{m}").__all__
        } | {f".{m}.{name}" for m in ROOT_MODULES for name in python_module("", m).__all__}
        self.assertEqual(sorted(python - carried), [], "a name new to Python lands in npm in the same change")
        self.assertEqual(len(carried), len(python))

    def test_each_javascript_class_has_every_attribute_of_its_python_class(self):
        """A class the npm package places has each public attribute of the Python class of the same name, in camelCase:
        a property, a method or a static one, as lib/js/src/ exports it."""
        classes = js_classes()
        placed = js_names((JS / "js" / "api.js").read_text(encoding="utf-8"), r"(\w+): m\.(\w+)")
        missing, seen = [], 0
        for stratum, module, name, flat in sorted(placed):
            if not name[0].isupper():
                continue
            cls = getattr(importlib.import_module(f"fastwsp.{stratum}.{module}"), name)
            if issubclass(cls, BaseException):
                continue
            seen += 1
            members = classes[flat]["members"]
            missing += [f"{stratum}.{module}.{name}.{camel(a)}" for a in dir(cls)
                        if not a.startswith("_") and camel(a) not in members]
        self.assertGreater(seen, 30)
        self.assertEqual(missing, [])

    def test_each_javascript_settings_object_holds_the_python_keyword_settings(self):
        """Where Python takes a class's settings by keyword, its JavaScript constructor takes the same arguments before
        one settings object, whose fields are those keywords in camelCase."""
        classes = js_classes()
        placed = js_names((JS / "js" / "api.js").read_text(encoding="utf-8"), r"(\w+): m\.(\w+)")
        found = []
        for stratum, module, name, flat in sorted(placed):
            settings = classes.get(flat, {}).get("settings")
            if not name[0].isupper() or not settings:
                continue
            params = inspect.signature(getattr(importlib.import_module(f"fastwsp.{stratum}.{module}"), name)).parameters
            given = [p for p in params.values() if p.default is inspect.Parameter.empty]
            keywords = {camel(p.name) for p in params.values() if p.default is not inspect.Parameter.empty}
            found.append(f"{stratum}.{module}.{name}")
            self.assertEqual((settings[0], settings[1]), (len(given), keywords), f"{stratum}.{module}.{name}")
        self.assertEqual(found, ["host.socket.Session", "measure.ledger.Session", "measure.oracle.Host"])

    def test_every_name_the_npm_package_places_is_named_by_a_node_test(self):
        # Named: a Node test (tests/test_js.mjs, or a module's own tests/test_js_<module>.mjs) calls it, checks that
        # a result is an instance of it, or holds a type to its record.
        placed = js_names((JS / "js" / "api.js").read_text(encoding="utf-8"), r"(\w+): m\.(\w+)")
        placed |= type_names((JS / "js" / "index.d.ts").read_text(encoding="utf-8"))
        tests = "\n".join(p.read_text(encoding="utf-8") for p in node_tests())
        unnamed = sorted(f"{s}.{m}.{n}" for s, m, n, _ in placed if not re.search(rf"\b{n}\b", tests))
        self.assertEqual(unnamed, [], "each name npm places is named by a test in tests/test_js*.mjs")

    def test_every_python_name_is_named_by_a_python_test(self):
        # Named: a test in tests/ imports it from its module, or reaches it as `<module>.<name>`. The tests that walk
        # every name the package carries (this file, test_carrier.py and test_regress.py) name none of them.
        texts = [p.read_text(encoding="utf-8") for p in sorted((ROOT / "tests").glob("test_*.py"))
                 if p.name not in ("test_layout.py", "test_carrier.py", "test_regress.py")]
        imported = set()
        for text in texts:
            for s, m, names in re.findall(r"from fastwsp\.(\w+)\.(\w+) import (\([^)]*\)|[^\n]*)", text):
                imported |= {(s, m, n) for n in re.findall(r"\w+", names)}
        unnamed = sorted(
            f"{s.name}.{m}.{name}"
            for s in registry.strata()
            for m in s.modules
            for name in importlib.import_module(f"fastwsp.{s.name}.{m}").__all__
            if (s.name, m, name) not in imported and not any(re.search(rf"\b{m}\.{name}\b", t) for t in texts)
        )
        self.assertEqual(unnamed, [], "each Python name is named by a test in tests/")

    def test_each_python_name_is_a_rust_item_of_the_same_name_in_its_module(self):
        differ = []
        for stratum, module, mod in python_modules():
            items = rust_items((RUST / "src" / stratum / f"{module}.rs").read_text(encoding="utf-8"))
            differ += [f"{stratum}.{module}.{n}" for n in mod.__all__ if n not in items]
        self.assertEqual(differ, [], "a Python name the crate's module does not hold under that name")

    def test_each_member_of_a_python_class_is_a_member_of_its_rust_type(self):
        differ, spelled = [], set()
        for stratum, module, mod in python_modules():
            text = (RUST / "src" / stratum / f"{module}.rs").read_text(encoding="utf-8")
            for n in mod.__all__:
                cls = getattr(mod, n)
                if not inspect.isclass(cls) or issubclass(cls, BaseException):
                    continue
                rust = rust_members(text, n)
                for a in sorted(a for a in dir(cls) if not a.startswith("_")):
                    label = f"{stratum}.{module}.{n}.{a}"
                    if a in rust:
                        self.assertNotIn(label, SPELLED, "spelled otherwise, but Rust has the name")
                    elif label in SPELLED:
                        spelled.add(label)
                    else:
                        differ.append(label)
        self.assertEqual(differ, [], "a member of a Python class its Rust type has under no name")
        self.assertEqual(spelled, set(SPELLED), "a member listed as spelled otherwise that no class has")

    def test_each_stratum_holds_the_same_modules_in_both_languages(self):
        for s in registry.strata():
            with self.subTest(stratum=s.name):
                rust = {p.name for p in (RUST / "src" / s.name).glob("*.rs")}
                python = {p.name for p in (PACKAGE / s.name).glob("*.py")}
                self.assertEqual(rust, {f"{m}.rs" for m in s.modules} | {"mod.rs"})
                self.assertEqual(python, {f"{m}.py" for m in s.modules} | {"__init__.py"})
                for m in s.modules:
                    importlib.import_module(f"fastwsp.{s.name}.{m}")

    def test_the_package_root_holds_only_its_strata_two_modules_their_stubs_and_the_marker(self):
        found = {p.name for p in PACKAGE.iterdir()
                 if p.name != "__pycache__" and not p.name.startswith("_fastwsp.")}
        want = {"__init__.py", "__init__.pyi", "registry.py", "registry.pyi", "py.typed"} | {s.name for s in registry.strata()}
        self.assertEqual(found, want)

    def test_a_release_builds_nothing_and_publishes_the_check_runs_verified_files(self):
        # check.yml builds a version once, on its push to main, and attests each file from the job that built it;
        # release.yml takes that run's files, verifies each against its attestation, and publishes those bytes.
        flows = ROOT / ".github" / "workflows"
        release = (flows / "release.yml").read_text(encoding="utf-8")
        check = (flows / "check.yml").read_text(encoding="utf-8")
        platforms = (flows / "platforms.yml").read_text(encoding="utf-8")
        for build in ("uses: ./.github/workflows/", "maturin", "wasm-pack", "npm.sh", "npm pack", "cargo build",
                      "cargo test"):
            self.assertNotIn(build, release)
        self.assertEqual(release.count("run-id: ${{ needs.gate.outputs.run }}"), 2)
        self.assertIn("gh attestation verify", release)
        self.assertIn("--source-digest \"$GITHUB_SHA\" --source-ref refs/heads/main", release)
        self.assertNotIn("actions/attest-build-provenance", release.split("  crates-io:")[0])
        self.assertIn("attest: ${{ github.event_name == 'push' }}", check)
        self.assertEqual(check.count("actions/attest-build-provenance"), 2)  # the sdist and the npm tarball
        self.assertIn("if: inputs.attest", platforms)  # and each wheel

    def test_a_release_has_its_changelog_entry(self):
        # tools/bump.py names CHANGELOG.md's Unreleased section after the version it sets, and refuses when there is no
        # such section at the top or the version has an entry already; the release refuses a version without its entry.
        spec = importlib.util.spec_from_file_location("bump", ROOT / "tools" / "bump.py")
        bump = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(bump)
        text = "# Changelog\n\nWhat each release changes.\n\n## Unreleased\n\n### Fixed\n\n- a fix\n\n## 0.5.2\n\n- an addition\n"
        self.assertEqual(bump.changelog(text, "0.5.3"), text.replace("## Unreleased", "## 0.5.3"))
        for version, without in [("0.5.3", "## Unreleased\n\n### Fixed\n\n- a fix\n\n"), ("0.5.2", "")]:
            with self.subTest(version=version), self.assertRaises(ValueError):
                bump.changelog(text.replace(without, ""), version)
        with self.assertRaises(ValueError):
            bump.changelog(text.replace("## Unreleased", "## 0.6.0", 1).replace("## 0.5.2", "## Unreleased"), "0.6.1")
        release = (ROOT / ".github" / "workflows" / "release.yml").read_text(encoding="utf-8")
        self.assertIn('grep -qxF "## $VERSION" CHANGELOG.md', release)
        self.assertIn('grep -qxF "## Unreleased" CHANGELOG.md', release)

    def test_a_release_candidate_is_a_prerelease_on_every_registry(self):
        # A version X.Y.Z-rc.N is a release candidate. cargo and pip take one only when asked for it; npm takes it under
        # the dist-tag next, so that latest stays the last release; its GitHub Release is a prerelease. Its wheels and
        # sdist carry the PEP 440 form X.Y.ZrcN, as maturin writes it, and the previous release of a version is found
        # with a candidate sorted before its release.
        spec = importlib.util.spec_from_file_location("bump", ROOT / "tools" / "bump.py")
        bump = importlib.util.module_from_spec(spec)
        spec.loader.exec_module(bump)
        for version, valid in [("1.0.0", True), ("1.0.0-rc.1", True), ("1.0.0-rc.12", True), ("1.0.0rc1", False),
                               ("1.0", False), ("1.0.0-beta.1", False), ("1.0.0-rc.1.2", False)]:
            self.assertEqual(bump.VERSION.fullmatch(version) is not None, valid, version)
        self.assertEqual(bump.forms("1.0.0-rc.1"), {"python": "1.0.0rc1", "npm_tag": "next", "prerelease": "true"})
        self.assertEqual(bump.forms("0.5.0"), {"python": "0.5.0", "npm_tag": "latest", "prerelease": "false"})
        flows = ROOT / ".github" / "workflows"
        release = (flows / "release.yml").read_text(encoding="utf-8")
        self.assertIn('python3 tools/bump.py --forms "$want" >> "$GITHUB_OUTPUT"', release)
        self.assertIn('"fastwsp-$PYTHON_VERSION-"*.whl', release)
        self.assertIn('"fastwsp-$PYTHON_VERSION.tar.gz"', release)
        self.assertIn('npm publish "./dist/fastwsp-fastwsp-$VERSION.tgz" --tag "$NPM_TAG"', release)
        self.assertIn('--prerelease="$PRERELEASE"', release)
        self.assertIn("https://pypi.org/project/fastwsp/$PYTHON_VERSION/", release)
        platforms = (flows / "platforms.yml").read_text(encoding="utf-8")
        self.assertIn("git -c versionsort.suffix=- tag --merged", platforms)

    def test_the_core_calls_no_caller_and_starts_no_thread(self):
        # The core takes values and gives values: no public signature (a `pub fn`, a `pub type` or a public field)
        # takes a closure or a trait object through which it would call the caller, and nothing starts a thread.
        # Network::map's closure is the one exception: a pure function over the network's own values. A file's tests
        # come last, in its one `#[cfg(test)]` module.
        allowed = {("ground/net.rs", "pub fn map<T: Clone>(&self, f: impl Fn(&S) -> T) -> Network<T> {")}
        reach = re.compile(r"\bdyn\b|\bFn(?:Mut|Once)?\s*\(")
        public = re.compile(r"pub(?:\s+const)?\s+fn\b|pub\s+type\b|pub\s+[a-z_]\w*\s*:")
        for path in sorted((RUST / "src").rglob("*.rs")):
            name = path.relative_to(RUST / "src").as_posix()
            text = path.read_text(encoding="utf-8")
            self.assertNotRegex(text, r"\bthread::|std::thread", name)
            body, _, tests = text.partition("#[cfg(test)]")
            if tests:
                self.assertRegex(tests, r"^\nmod tests \{", name)
                self.assertNotRegex(tests, r"\n(?:pub |fn |impl|struct |enum |trait |const |static |use )", name)
            signature, ends = None, ()
            for line in body.splitlines():
                code = line.split("//", 1)[0].strip()
                if signature is None and public.match(code):
                    # A function or a type runs to its body or its semicolon; a field ends at its comma.
                    signature, ends = "", ((";",) if re.match(r"pub(?:\s+const)?\s+fn|pub\s+type", code) else (",", ";"))
                if signature is not None:
                    signature += (" " if signature else "") + code
                    if "{" in code or code.endswith(ends):
                        if reach.search(signature) and (name, signature) not in allowed:
                            self.fail(f"{name}: {signature}")
                        signature = None

    def test_every_public_rust_function_is_called_by_a_rust_test(self):
        # Called: its name, then `(`, or a path to it passed as a value (`map(Place::supported)`), in lib/rust/tests or
        # in a file's own test module, which comes last in the file (above). Clippy denies an unused import in a test,
        # so a path that is only imported is used. A name is matched as it is written, so a public function shares its
        # test with any of the same name.
        tests = [p.read_text(encoding="utf-8") for p in sorted((RUST / "tests").glob("*.rs"))]
        public = []
        for path in sorted((RUST / "src").rglob("*.rs")):
            body, _, inline = path.read_text(encoding="utf-8").partition("#[cfg(test)]")
            tests.append(inline)
            name = path.relative_to(RUST / "src").as_posix()
            public += [(name, f) for f in re.findall(r"(?m)^\s*pub(?:\s+const)?\s+fn\s+(\w+)", body)]
        self.assertGreater(len(public), 400)
        called = "\n".join(tests)
        uncalled = sorted({f"{name}: {f}" for name, f in public if not re.search(rf"\b{f}\s*(?:::<[^>]*>)?\s*\(|::{f}\b", called)})
        self.assertEqual(uncalled, [], "each public function of the crate is called by a Rust test")

    def test_each_python_module_names_exactly_its_capabilities(self):
        for s in registry.strata():
            for m in s.modules:
                doc = importlib.import_module(f"fastwsp.{s.name}.{m}").__doc__
                own = {c.code for c in registry.capabilities() if c.module == m}
                self.assertEqual(set(CODE.findall(doc)), own, f"fastwsp.{s.name}.{m}")

    def test_every_rust_error_is_a_python_exception_of_the_same_name(self):
        names = _fastwsp.error_names()
        self.assertTrue(issubclass(fastwsp.Refused, Exception))
        self.assertEqual(sorted(e.__name__ for e in fastwsp.Refused.__subclasses__()), sorted(names))
        for name in names:
            self.assertTrue(issubclass(getattr(fastwsp, name), fastwsp.Refused), name)

    def test_the_registry_reads_the_same_from_python(self):
        caps = registry.capabilities()
        self.assertEqual([c.code for c in fastwsp.capabilities()], [c.code for c in caps])
        self.assertEqual(len({c.code for c in caps}), len(caps))
        for c in caps:
            self.assertEqual(c.cds, c.g + c.k + c.c + c.s, c.code)
            self.assertEqual(c.module, c.code.split("-")[0].lower(), c.code)
            self.assertIn(c.module, next(s for s in registry.strata() if s.name == c.stratum).modules, c.code)
        self.assertEqual(sum(g.total for g in registry.conformance()), 165)

    def test_a_binding_is_read_from_every_source_file_lib_rs_first(self):
        # A module's binding may live in a file of its own beside lib.rs, so what reads a binding reads every *.rs file
        # of its src/ folder: lib.rs first, then the others by name.
        with tempfile.TemporaryDirectory() as tmp:
            src = Path(tmp)
            (src / "zeta.rs").write_text("// zeta\n", encoding="utf-8")
            (src / "alpha.rs").write_text(
                "#[wasm_bindgen(js_class = Alpha)]\nimpl JsAlpha {\n    pub fn total(&self) -> u32 {\n        0\n    }\n}\n",
                encoding="utf-8")
            (src / "lib.rs").write_text("mod alpha;\nmod zeta;\n", encoding="utf-8")
            (src / "notes.txt").write_text("no source\n", encoding="utf-8")
            text = binding_source(src)
            self.assertTrue(text.startswith("mod alpha;\nmod zeta;\n"))
            self.assertLess(text.index("impl JsAlpha"), text.index("// zeta"))
            self.assertNotIn("no source", text)
            self.assertEqual(js_classes(src)["Alpha"]["members"], {"total"})
        self.assertIn("JsRational", {c["rust"] for c in js_classes().values()})

    def test_a_binding_file_of_a_module_is_declared_in_lib_rs_and_registered(self):
        # lib/python/src/<module>.rs holds `pub(crate) fn register`, which lib.rs declares (`mod <module>;`) and calls
        # (`<module>::register(m)?;`), one line each; lib/js/src/<module>.rs is declared by one line of lib.rs.
        for crate in (PYTHON, JS):
            lib = (crate / "src" / "lib.rs").read_text(encoding="utf-8")
            files = {p.stem: p.read_text(encoding="utf-8") for p in (crate / "src").glob("*.rs") if p.name != "lib.rs"}
            self.assertEqual(set(re.findall(r"(?m)^mod (\w+);$", lib)), set(files), crate.name)
            for name, text in files.items() if crate == PYTHON else ():
                self.assertIn("pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {", text, name)
                self.assertEqual(len(re.findall(rf"(?m)^    {name}::register\(m\)\?;$", lib)), 1, name)

    def test_every_node_test_file_is_run_against_the_npm_package(self):
        # A module's Node tests may live in a file of its own, tests/test_js_<module>.mjs: tools/npm.sh copies and
        # runs every tests/test_js*.mjs, and the test that each name is named reads every one.
        npm = (ROOT / "tools" / "npm.sh").read_text(encoding="utf-8")
        self.assertIn('cp "$root/tests/"test_js*.mjs ', npm)
        self.assertIn('\nnode --test "$dir/"test_js*.mjs\n', npm)
        self.assertNotIn("test_js.mjs\"", npm)
        self.assertEqual(node_tests()[0].name, "test_js.mjs")
        with tempfile.TemporaryDirectory() as tmp:
            for name in ("test_js_zeta.mjs", "test_js.mjs", "test_js_alpha.mjs", "test_other.mjs", "test_js.py"):
                (Path(tmp) / name).write_text("", encoding="utf-8")
            self.assertEqual([p.name for p in node_tests(tmp)], ["test_js.mjs", "test_js_alpha.mjs", "test_js_zeta.mjs"])

    def test_check_runs_of_main_never_cancel_one_another(self):
        # A push to main is a version, and every version's check run must finish, so its group is the commit. A pull
        # request's runs share its ref, and a new push to it cancels the run before.
        check = (ROOT / ".github" / "workflows" / "check.yml").read_text(encoding="utf-8")
        self.assertIn("  group: check-${{ github.event_name == 'push' && github.sha || github.ref }}\n", check)
        self.assertIn("  cancel-in-progress: ${{ github.event_name == 'pull_request' }}\n", check)
        self.assertNotIn("cancel-in-progress: true", check)

    def test_the_quick_lane_builds_only_into_its_own_tree(self):
        # tools/lane.sh never builds into the gate's Python environment: it builds a wheel (never `maturin develop`)
        # and installs it only with the Python of .lane/venv, a folder git ignores.
        lane = ROOT / "tools" / "lane.sh"
        self.assertTrue(os.access(lane, os.X_OK))
        code = "\n".join(line for line in lane.read_text(encoding="utf-8").splitlines() if not line.lstrip().startswith("#"))
        self.assertNotIn("develop", code)
        self.assertIn('"$py" -m maturin build --release --locked -q -i "$py" --out "$lane/wheels"', code)
        self.assertIn('lane="$root/.lane"\nlpy="$lane/venv/bin/python"\n', code)
        self.assertEqual(re.findall(r"(\S+) -m pip\b", code), ['"$lpy"'], "pip runs only inside .lane/venv")
        self.assertNotIn("gate.sh", code)
        self.assertIn(".lane/", (ROOT / ".gitignore").read_text(encoding="utf-8").splitlines())
        self.assertTrue(code.rstrip().endswith("finish"))
        self.assertIn("printf '\\nlane: green\\n'", code)
        self.assertIn("-- --list 2>/dev/null | grep -c ': test$'", code)


if __name__ == "__main__":
    unittest.main()
