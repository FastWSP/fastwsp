# FASTWSP-SPEC-LLD: the low-level design of fastwsp

**Author.** [Peter Styk](https://styk.tv), under the Apache License 2.0 ([LICENSE](LICENSE), [NOTICE](NOTICE)).

**Status.** This is fastwsp's design authority. It describes the repository at the commit that holds it, and each release's tag keeps the copy that release was built from. The structure it describes exists, and **every capability in its index is implemented**. The registry's status field says so, and so does the status column of [CAPABILITIES.csv](CAPABILITIES.csv).

**Source.** One source, [FASTWSP-NOTEBOOK.ipynb](FASTWSP-NOTEBOOK.ipynb), fastwsp's notebook.
- It is cited as **NB §n**; **P1–P6** are its six problem statements (NB §5).
- The work the notebook builds on is credited in [ATTRIBUTIONS.md](ATTRIBUTIONS.md).

**Generated blocks.** The figures and tables this document quotes from the index (§0, §3, §4, §5, §7.4, §8 and §9.1) are computed from the crate's registry, [lib/rust/src/registry.rs](lib/rust/src/registry.rs), by [tools/cds.py](tools/cds.py).
- `python tools/cds.py` prints them, section by section.
- `python tools/cds.py --check FASTWSP-SPEC-LLD.md` confirms that this document quotes each one verbatim and names every capability. The test `tests/test_spec.py` runs that check, so this document cannot drift from the crate without a test failing.
- `python tools/cds.py --csv CAPABILITIES.csv` writes the whole index, with each capability's credit, published method, what it rests on, carries and is checked by, and its level, as data, followed by the second scoring's columns (§4.5), which it carries from the file: [CAPABILITIES.csv](CAPABILITIES.csv). The test `tests/test_index.py` confirms that the index's columns are what the crate renders and that the second scoring's hold against it.
- `python tools/cds.py --rustdoc` writes the crate's two generated pages for docs.rs: `lib/rust/doc/index.md`, the capability index on the front page, each code linked to its entry item, and `lib/rust/doc/levels.md`, the levels and the tree on the registry's page (§5.9). The test `tests/test_rustdoc.py` confirms that both are what the crate renders.

**The documents.** Each has one job (§11): [README.md](README.md) is the public page, this document is the design, the notebook is the mathematics, and [ATTRIBUTIONS.md](ATTRIBUTIONS.md) credits the sources.

---

## 0. In brief

- **What fastwsp is.** It is the notebook's mathematics and harness, implemented as a library.
  - It is one Rust crate, `fastwsp`, published to crates.io. Its source is `lib/rust/`.
  - The Python package `fastwsp`, published to PyPI, does no work of its own: it only carries calls into that crate. Its source is `lib/python/`.
  - The npm package `@fastwsp/fastwsp` carries calls into that crate the same way, as one WebAssembly module for browsers and Node. It carries every name of the Python package, in the same strata and modules, the sessions the caller drives with a run's plan and judgement included (§6.10). Its source is `lib/js/`.
  - fastwsp hosts a programmer. It never is one: it contains no client for a language model.
- **Seven strata.** Each stratum is named by one word, and each may use only the strata before it:

  **ground → law → make → know → measure → search → host**

  The 35 modules have unique one-word names. A Rust path such as `fastwsp::make::build::compile_rules` has the Python twin `fastwsp.make.build.compile_rules`.
- **148 capabilities.** Each has a stable code of the form MODULE-NAME, and a credit to the work it rests on (§3.2).
  - By guarantee: 106 are exact, 23 certified, 7 bounded, 6 seeded and 6 open.
  - By origin: 76 trace to a section of the notebook, and 72 are extensions derived from one (§7.2).
  - By method: 10 compute a published method as published, 59 extend one with the departure named, and 79 are fastwsp's own (§7.4).
- **CDS (Core Determinism Score).** It scores each capability from 0 to 100 (§4).
  - The mean is **87.6**.
  - The bands are **Law 81 · Proof 43 · Bound 12 · Trial 6 · Frontier 6**.
  - The undetermined part of fastwsp is small and sits where it belongs: the search stratum averages 74.6 and the host stratum 48.8. Every other stratum averages 87 or more.
- **A second scoring.** Every capability was scored a second time, independently of the first, and each disagreement is published with how it was settled (§4.5).
- **Conformance.** The notebook's **165 checks** are cells that run through fastwsp: 165 of 165 are green. Each is ported one for one as a Rust test, and every seeded claim is swept under seeds 0 … 99 (§9.1).
- **Where it stands.** Every capability is implemented, in Rust and in Python, with its tests (§9). The npm package carries every name of the Python package (§6.10). What remains before 1.0.0 is set out in §8.
- **Build pipeline.** A tag `v<version>` on `main` releases all three packages. The gate runs inside each crate; seven wheel platforms are built, and each runs the cross-library tests against its installed wheel; the npm package is built once and tested from Node. All three registries are published by trusted publishing, with attestations while the repository is public (§9.3).

---

## 1. What fastwsp is, and what it refuses to be

### 1.1 What it is

The notebook has two halves.
- **The mathematics (NB §1–§9).** Laws, symmetries, a constructive vocabulary, datasets defined by rule, problem statements, growth, edits and gates, measurement, and cost.
- **The harness (NB §10–§13).** One text grammar, an oracle with a budget, model-free arms, and a grader for readings.

fastwsp makes both halves into an API. The general rule is to keep each part's shape and give it a typed home.

| Notebook part | Becomes in fastwsp |
|---|---|
| A law | a function, plus a test that the law holds |
| A construction | a compiler that refuses inputs outside its domain |
| A problem statement (NB §5) | a typed value. The programmer sees its "Given"; its "Scored by" is never shown to the programmer |
| The oracle (NB §11) | a state machine whose separations are enforced by the type system |
| The protocol (NB §14) | a plan and a judgement: every refusal and the order before any call, then the calls the caller makes, judged in one report pass. It records every call and judgement, writes the record as ledger fields that read back in any process, and replays it |

The repository has this shape (§3.3):

- **Three standalone crates under `lib/`**, and no Cargo workspace. Each has its own `Cargo.toml`, `Cargo.lock` and `target/`, and an empty `[workspace]` table, so that no manifest above it can adopt it.
  - `lib/rust/` is the crate `fastwsp`, published to crates.io.
  - `lib/python/` is the crate `fastwsp-py`. It is never published to crates.io; maturin builds it into the PyPI wheel `fastwsp`, whose binary module is `fastwsp._fastwsp`. It depends on the core by path (`../rust`).
  - `lib/js/` is the crate `fastwsp-js`. It is never published to crates.io; wasm-pack builds it into the npm package `@fastwsp/fastwsp`: one WebAssembly module, with one entry file for browsers and one for Node. It depends on the core by path (`../rust`).
- **Bindings by module.** A binding's source is every `*.rs` file of its `src/`: `lib.rs`, and a file of its own for each module that has one. A module's Python binding may live in `lib/python/src/<module>.rs`, which holds `pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()>`; `lib.rs` declares it (`mod <module>;`) and calls it (`<module>::register(m)?;`), one line each. A module's JavaScript binding may live in `lib/js/src/<module>.rs`, declared by `mod <module>;` in `lib.rs`. Whatever reads a binding (`tools/stubs.py`, `tests/test_layout.py`) reads every file, `lib.rs` first, then the others by name. A type alias, a class and a flat function are each written once across the files of a binding: `tools/stubs.py` reads them as one text and refuses a name written twice. A module's Node tests may live in `tests/test_js_<module>.mjs`, beside `tests/test_js.mjs`. So the bindings and Node tests of two modules added at the same time meet only where `lib.rs` lists them; the registry, its figures and the generated indexes are still shared. The code already in `lib.rs` stays where it is.
- **`tests/` and `tools/` at the root**, outside the libraries: the tests that span the languages, and the tools that build, check and render them (§9).
- **A check workflow:** every pull request and every push to `main`, unless the change is only under `host/`. It publishes nothing. The check runs of `main` never cancel one another: each is grouped by its commit, so every version is checked to the end, while a new push to a pull request cancels that request's run before. A push to `main` is a version, and this is where it is built, once:
  - the gate, inside each crate: for `lib/rust`, `cargo fmt --check`, clippy with warnings denied and `cargo test`, both with every feature (clippy also on the seed sweep and the identity run, which `--all-targets` leaves out), the documentation with warnings denied, the seed sweep and a publish dry run; for `lib/python`, fmt and clippy; for `lib/js`, fmt and clippy for `wasm32-unknown-unknown`; for `host/rust`, against `lib/rust` by path, fmt, clippy, its tests and its documentation (`tools/host.sh rust`);
  - wheels for seven platforms and an sdist. Each wheel is installed on its own platform, and runs the cross-library tests and the regression suite against the last release;
  - the npm package, built once. Its tarball must hold exactly its files, and every Node test (`tests/test_js*.mjs`) runs against the package installed from it;
  - on a push to `main`, each of the nine files attested with build provenance by the job that built it.
- **A release workflow:**
  - It runs only on a `v*` tag of a commit on `main`, and builds nothing.
  - Every crate version, and the npm package's, must equal the tag, and the commit's check run must have passed.
  - It takes that run's nine files, verifies each against its attestation, and publishes exactly those bytes to crates.io, PyPI and npm by trusted publishing, with provenance attestations while the repository is public. A release candidate, `X.Y.Z-rc.N`, is a prerelease on each.
  - Once all three have published, it makes the tag's GitHub Release: the changes since the previous tag, the three registries' pages, and the wheels, sdist and npm tarball they received.

The structure is in place, and so is every capability of the index (§5).

### 1.2 What it refuses

NB §14.5 lists what the notebook did not take on, as "a decision to stop and think about before anything is added". fastwsp makes each of those decisions, explicitly.

| NB §14.5 leaves open | fastwsp decides |
|---|---|
| an array library | **No dependency.** The core is the standard library only. A network is a list of layers of exact scalars. An array backend, if one ever comes, is an optional feature outside the core. |
| automatic differentiation | **Not in the core.** One optional arm, ARM-TRAINED (the trained control of NB §14.1), sits behind the cargo feature `trained`. It is a few dozen lines of in-crate gradient code for networks of a hundred weights or so (NB §14.5 says as much), and it is off by default. |
| a plotting library | **No.** fastwsp's output is tables, typed values and ledger bytes. |
| a client for a language model | **Never.** fastwsp hosts a programmer (SOCKET-PROGRAMMER) and never is one. Whoever plugs a programmer in brings their own. |
| a call to the programmer, a thread, or an async runtime | **None in the core.** fastwsp is synchronous: values in, values out. It never calls the programmer: the caller drives each session, step by step, and awaits whatever it likes between the steps (§6.10). Whatever embeds fastwsp decides the concurrency. |
| a tokenizer | **Only as data that flows through.** fastwsp contains no vocabulary, word list or language. A vocabulary, a stop list, an abbreviation list or a table of suffix rules is a value the caller hands in, as a network or a table is: read in a closed form the crate interprets, refused whole when one line is wrong, and named by its digest (§6.22). Lengths are counted in characters (TEXT-LENGTH), as in NB §10, takeaway 7. |
| a boundary for code that a model writes | **Not needed.** fastwsp never runs code it is handed. A reading is data the grader interprets, never run (NB §13.2). fastwsp extends that rule to every recipe (BUILD-RECIPE), edit and rule list: closed forms, interpreted by the crate. |

One more exclusion follows from scope. The core class is the feed-forward network of NB §1.1. NB §1.2 also gives the parameter count of one convolutional network; that count, and every other layer kind, is outside version 1 (§10, question 4).

---

## 2. Laws of the crate

These are fourteen rules. Each is checked by the test suite (§9) or the compiler, except L9, which is held by review.

| # | Law | Anchor | How it is checked |
|---|---|---|---|
| L1 | **Rust is the implementation; Python carries calls.** Every Python name re-exports exactly one Rust function or type. The Python package contains no `def`, no branch and no loop. | the carrier contract (§6.10) | test: `tests/test_carrier.py` |
| L2 | **Standard library only.** The core crate's `[dependencies]` table is empty. Each binding crate keeps its one binding library: PyO3 for Python, and wasm-bindgen with its `js-sys` for JavaScript. | NB §15.2 | test: `lib/rust/tests/architecture.rs`, no dependency table |
| L3 | **Exact first.** Functions and scores are compared as exact rationals. Floating point is a declared mode, never an implicit conversion, and a float result that decides anything is re-scored exactly. Exact mode *refuses* what it cannot compute exactly, a tanh layer for example; it never approximates in silence. | NB §11.3, §15.2, "What changed", C3 | the unit tests of NUM-RATIONAL, NUM-INTERVAL and NUM-FLOAT |
| L4 | **Determinism.** One seed fixes every random choice. Each consumer draws from its own named substream, so adding a consumer never moves another's draws. Maps are ordered. There is no clock and no environment read, and the result never depends on thread scheduling. | NB §15.2 | the unit tests of SEED-STREAMS, and the sweep of every seeded claim under seeds 0 … 99; cross-platform ledger identity (§9.3) |
| L5 | **Total gates, no panics.** Every gate gives a verdict on anything it is handed. More generally, no public function panics, and every refusal is a typed error with a reason. | NB §7.2 | tests on malformed inputs, and a refusal for every error variant, held to `Error::NAMES` |
| L6 | **One strict grammar** for networks and edits: <ul><li>one unreadable line refuses the whole program;</li><li>a number is an integer, a decimal or a fraction;</li><li>`nan`, `inf` and exponent notation are not numbers;</li><li>a wrong shape is a wrong count, refused while reading.</li></ul> | NB §10.2–§10.3 | the grammar's unit tests, the notebook's `nb10_text` checks and their Rust port |
| L7 | **Addresses by name.** A weight is addressed by (layer name, row, column), never by its position in a flat list. Growth never renumbers. | NB §2.4 | growth and text tests |
| L8 | **A capability is a law, a gate and a check.** Nothing ships without the equation or rule it implements, refusals for inputs outside its domain, and at least one conformance test. | NB, "How to read this notebook" | the capability registry (§9.4): every capability carries its status; its tests ship with it |
| L9 | **Host, never programmer.** fastwsp poses problems, enforces budgets, scores and records. Any arm that "reasons" is plugged in from outside. | NB §14.1: those arms are "not run" | review; no client crate can be added (L2) |
| L10 | **Data, not code.** Recipes, readings, edits and rule lists are values in closed forms, which the crate interprets. Text is never executed. | NB §13.2, §14.5 | grammar tests refuse everything outside the form |
| L11 | **No unsafe code.** The crate root carries `#![forbid(unsafe_code)]`. | (none) | the compiler, and `lib/rust/tests/architecture.rs` |
| L12 | **One numeric trait.** `Scalar` is implemented by `Rational`, `Float` and `Interval`, and every network algorithm is written once, over `Scalar`. | NB §11.3, the two modes | the type system |
| L13 | **Errors cross intact.** There is one Rust `Error` enum, and each variant maps to one Python exception with the same name and fields. | (none) | tests: the names match in `tests/test_layout.py`, and every variant crosses with its fields in `tests/test_refusals.py` |
| L14 | **The programmer stays outside; the budget stays in.** The caller drives a session and shows its programmer the view; fastwsp never calls the programmer. The budget, the select part and the report part live in Rust, in the session's host, where the programmer cannot reach them. | NB §11.1 | type-level: a `Session` holds its host, is never read as a value, and ends with its answer; no public signature calls out (guard 5, `tests/test_layout.py`); the Python sessions (§6.10), in `tests/test_host.py` |

---

## 3. Naming

### 3.1 Seven strata

Each stratum answers one question, and **may use only the strata above it in this table**. A test enforces this (§9).

| # | Stratum | The question it answers | Modules | Caps | Mean CDS |
|--:|---|---|---|--:|--:|
| 1 | **ground** | What is a number, a network, a text and an edit, and is a given value admissible? | `num` `seed` `net` `text` `edit` `gate` `block` `lex` `vec` `lp` `graph` `bits` `align` `span` `scan` | 41 | 92.6 |
| 2 | **law** | What holds for every network: its size, its symmetries, its values on a domain? | `count` `sym` `table` | 15 | 92.2 |
| 3 | **make** | How is a network, a table or a broken network produced from a specification? | `build` `grow` `data` `fault` | 25 | 91.6 |
| 4 | **know** | What does a given network compute, provably, and how small can it be made? | `bound` `read` `shrink` | 15 | 87.3 |
| 5 | **measure** | What does a score say under a budget, and how is it recorded? | `oracle` `stat` `rank` `ledger` | 32 | 90.8 |
| 6 | **search** | What can be done to a network with nobody reasoning? | `arm` `repair` `choose` | 12 | 74.6 |
| 7 | **host** | How is a problem posed to a programmer, and how is the answer judged? | `task` `protocol` `socket` | 8 | 48.8 |

**Why this order.**
- **It follows the notebook's verbs.** NB §1.3 names three verbs, read, fix and write, and adds two of its own, grow and choose.
  - *write* and *grow* live in make;
  - *read* lives in know;
  - *fix* and *choose* live in search.
- **It follows the dependencies.** Each stratum needs the strata before it:
  - a dataset needs the compiler (make after ground and law);
  - a reader needs the canonical form (know after law);
  - the oracle needs the datasets' three parts (measure after make);
  - an arm needs the oracle (search after measure);
  - a protocol needs arms (host last).
- **It concentrates what is undetermined.** All 24 capabilities scoring below 80 are in ground (2), law (1), make (3), know (2), measure (4), search (6) and host (6). Everything a programmer would have to decide sits in the last stratum.

**Why `table` is in law.** "The same function on a domain" and "the score on a table" are the definitions every later stratum is judged by (P1, P3; NB §14.3). They need nothing but a forward pass.

**Why `data` and `fault` are in make.** A dataset is a rule turned into a table and a reference network (NB §4.1). A fault is an edit applied to a healthy network (NB §5, P2). Both produce something from a specification, and nearly every check in the notebook runs on them. This choice decides the release ladder (§8).

### 3.2 Rules for names

| Kind | Rule | Examples |
|---|---|---|
| Stratum | one lowercase word; the order is fixed | `ground` … `host` |
| Module | one lowercase noun, **unique across all strata**, so `<module>_<name>` is a unique flat name inside the binary module | `num`, `sym`, `oracle`, `socket` |
| Operation | verb_object | `compile_rules`, `add_silent_unit`, `drop_dead`, `project_out` |
| Law, a closed-form quantity | a noun | `params`, `edit_size`, `selection_gain`, `rounding_shift` |
| Predicate | `is_`, `same_` or `check` | `is_invisible`, `same_function`, `gate::check` |
| Type | an UpperCamel noun | `Network`, `Architecture`, `Address`, `Edit`, `Rational`, `Interval`, `RuleList`, `Certificate`, `Budget`, `Ledger`, `Task`, `Session` |
| Capability code | `MODULE-NAME`: the module in capitals, a dash, then the method's name in capital words joined by dashes; at most 24 characters; stable and never reused. The name is the method's established name where the field has one, a person's or a duo's name where the field names the method after them, and a plain description otherwise. The people whose work a capability rests on are named in its **credit**, and in full in [ATTRIBUTIONS.md](ATTRIBUTIONS.md) | `GROW-NET2WIDER`, `BUILD-DECISION-LIST` |
| Python path | `fastwsp.<stratum>.<module>.<name>`, mirroring Rust's `fastwsp::<stratum>::<module>::<name>` | `fastwsp.know.read.by_structure` |
| Error | a noun phrase naming what was refused | `GrammarError`, `BudgetSpent`, `ReportRead`, `InexactRefused`, `Overflow`, `OutsideDomain` |
| **Forbidden** | **any Python keyword, and any builtin but a method's name** | hence `conj`, `disj` and `neg` (not `and`, `or`, `not`); `text::render` (not `print`); stratum `host` (not `open`). A method is reached through its type, so `Table::bytes` shadows nothing |

Two module names, `stat` and `socket`, coincide with Python standard-library modules. They are reached only as `fastwsp.measure.stat` and `fastwsp.host.socket` and are never star-exported, so nothing is shadowed.

### 3.3 The tree

```
fastwsp/                               the repository; no Cargo workspace
├── README.md                          the public page; its index section is generated (tools/cds.py)
├── FASTWSP-SPEC-LLD.md              this document
├── FASTWSP-NOTEBOOK.ipynb        the mathematics, proven through fastwsp: its 165 checks are cells
├── FASTWSP-SCAFFOLD.ipynb        how the capabilities rest on one another: laws, each held by a test
├── ATTRIBUTIONS.md                    the sources
├── CAPABILITIES.csv                   the index as data, generated (tools/cds.py --csv), and the second scoring
├── .github/workflows/check.yml        every pull request and push to main: the gate, and a version built once
├── .github/workflows/platforms.yml    check.yml runs it: each wheel built and proven on its own platform, one identity
├── .github/workflows/release.yml      a tag on main publishes the check run's files to crates.io, PyPI and npm
├── lib/
│   ├── rust/                          crate `fastwsp`, published to crates.io
│   │   ├── Cargo.toml  Cargo.lock     standalone; no dependency table
│   │   ├── doc/      index.md  levels.md   generated (tools/cds.py --rustdoc): the front page's index, the levels
│   │   ├── src/
│   │   │   ├── lib.rs                 #![forbid(unsafe_code)]; pub mod error, registry and the seven strata
│   │   │   ├── error.rs               one enum, one variant per kind of refusal
│   │   │   ├── registry.rs            CAPABILITIES, CONFORMANCE; Stratum, Guarantee, Check, Cost, Scope, Band, Status
│   │   │   ├── ground/   mod.rs  num.rs  seed.rs  net.rs  text.rs  edit.rs  gate.rs  block.rs  lex.rs  vec.rs
│   │   │   ├── law/      mod.rs  count.rs  sym.rs  table.rs
│   │   │   ├── make/     mod.rs  build.rs  grow.rs  data.rs  fault.rs
│   │   │   ├── know/     mod.rs  bound.rs  read.rs  shrink.rs
│   │   │   ├── measure/  mod.rs  oracle.rs  stat.rs  rank.rs  ledger.rs
│   │   │   ├── search/   mod.rs  arm.rs  repair.rs  choose.rs
│   │   │   └── host/     mod.rs  task.rs  protocol.rs  socket.rs
│   │   └── tests/
│   │       ├── registry.rs            the index is consistent and reproduces this document's figures
│   │       ├── architecture.rs        files, strata order, module docs, no unsafe code, no dependencies
│   │       ├── nb01_count.rs …        the notebook's 165 checks, added as each group's modules ship (§9.1)
│   │       ├── seeds.rs               every seeded check under seeds 0 … 99
│   │       ├── refusals.rs            every variant of Error, returned by a public function
│   │       ├── scaled.rs              the scaled network at every point of every table and of the workload
│   │       ├── identity.rs            one fixed run, whose digest every platform must print alike
│   │       ├── timing.rs              one fixed workload, timed as in every library (§9.5)
│   │       ├── memory.rs              fixed cases, their bytes counted, as in every library (§9.6)
│   │       └── workload/mod.rs        that workload, shared by timing.rs and scaled.rs
│   ├── python/                        crate `fastwsp-py` (publish = false), built into the PyPI wheel `fastwsp`
│   │   ├── Cargo.toml  Cargo.lock  pyproject.toml
│   │   ├── src/lib.rs                 #[pymodule] _fastwsp: the carrier, and nothing else (§6.10)
│   │   ├── src/<module>.rs            a module's binding in a file of its own, declared and registered by lib.rs
│   │   └── fastwsp/
│   │       ├── __init__.py            __version__, capabilities, Refused and one subclass per Error variant
│   │       ├── registry.py            capabilities, strata, bands, conformance, and their records' classes
│   │       ├── __init__.pyi  registry.pyi  …  a stub beside every module, and py.typed (tools/stubs.py)
│   │       ├── ground/__init__.py  ground/num.py … ground/lex.py  ground/vec.py
│   │       ├── …
│   │       └── host/socket.py         re-export lines only (L1)
│   └── js/                            crate `fastwsp-js` (publish = false), built into the npm package `@fastwsp/fastwsp`
│       ├── Cargo.toml  Cargo.lock  package.json
│       ├── src/lib.rs                 #[wasm_bindgen] exports: the carrier, and nothing else (§6.10)
│       ├── src/<module>.rs            a module's binding in a file of its own, declared by lib.rs
│       └── js/
│           ├── api.js  index.d.ts     the names, placed in their strata and modules, and their types
│           └── web.js  node.js        the entries: each loads the one WebAssembly module
├── host/                              the host packages: the part that waits, released on their own line (host-v*)
│   ├── python/                        `fastwsp-host` for PyPI: `run`, and `worker.start_worker`, a job in a process that stays
│   │   └── src/fastwsp_host/  tests/
│   ├── rust/                          `fastwsp-host` for crates.io: `worker::start_worker`, a job on a thread that stays
│   │   └── src/  tests/               its own Cargo.lock; the core by path, so tools/bump.py moves its lockfile
│   └── js/                            `@fastwsp/host` for npm, the same `run`, and `./worker` (§6.30); @fastwsp/fastwsp is its peer
│       ├── index.js  index.d.ts  version.js
│       ├── worker/                    runInWorker, startWorker and openStore: a page's entry, Node's, each one's Worker
│       └── test/  examples/worker/    the Node tests, and a page to run in a browser by hand; neither is packed
├── examples/                          one folder an example, each standing alone; never published
│   └── live/                          fastwsp in a browser Worker, its time and memory drawn as it runs
├── tests/                             across the libraries, run against the built package (§9.2)
│   ├── test_carrier.py  test_refusals.py  test_layout.py  test_ground.py  test_law.py  test_measure.py  test_readme.py  test_spec.py  test_docs.py  test_index.py  test_notebook.py  test_ledger.py  test_know.py  test_search.py  test_host.py  test_make.py  test_abstain.py  test_observed.py  test_lean.py  test_regress.py  test_timing.py  test_memory.py  test_stubs.py  test_lex.py  test_rustdoc.py  test_js.mjs
│   ├── regress-declared.txt           the differences from the last release a change makes on purpose
│   └── memory-budget.txt              the most memory each case of the memory run may take (§9.6)
└── tools/
    ├── cds.py                         renders the index and its CDS from the crate; writes the CSV; checks the README,
    │                                  this document and the CSV
    ├── notebook.py                    runs the notebook's cells and stores their output; checks it is current
    ├── gate.sh                        the whole local gate
    ├── lane.sh                        the quick lane of one module, built inside its own tree (§9.2)
    ├── npm.sh                         builds, packs, checks, tests, times and measures the npm package
    ├── host.sh                        tests the host packages against the core of the same commit
    ├── platform.sh                    what each wheel platform must pass (§9.3)
    ├── regress.py                     the regression suite, and its comparison with the last release
    ├── stubs.py                       writes the Python package's typing stubs from the binding; checks they are current
    ├── timing.py  timing.mjs          the timing run in Python and in JavaScript, and its table (§9.5)
    ├── memory.py  memory.mjs          the memory run in Python and in JavaScript, and its table (§9.6)
    ├── wasi.mjs                       runs a wasm32-wasip1 build under Node's WASI
    └── bump.py                        one version for every crate, lockfile and the npm package
```

---

## 4. The Core Determinism Score (CDS)

**The question CDS asks of each capability:** how much of its result is fixed by mathematics inside the crate, and how much is decided by something outside it?

$$\text{CDS} = G + K + C + S \qquad (0 \ldots 100)$$

### 4.1 Four components

**G, the guarantee: what the output promises.**

| Class | G | Meaning |
|:-:|--:|---|
| **E** exact | 40 | The output is the mathematical answer: an equality, with no tolerance. |
| **C** certified | 32 | The output is a sound enclosure or a proof. It is never wrong, but it may be loose, or answer "unknown". |
| **B** bounded | 24 | Right within a stated error, or complete only within a declared class. |
| **S** seeded | 12 | A random procedure, reproducible from the seed. Its meaning is a distribution. |
| **O** open | 0 | Decided by a programmer outside the crate. fastwsp hosts it, measures it and records it. |

**K, checkability: how a second party confirms one output.**

| K | Meaning |
|--:|---|
| 25 | **An independent check**: cheaper than producing the output, and trusting nothing of the producer. Examples: recount, re-evaluate, verify a certificate. |
| 18 | **Exhaustive**: only by enumerating a finite domain or a finite class. |
| 10 | **Statistical**: only across repeats or seeds, with a standard error. |
| 0 | No check. |

**C, the cost law.**

| C | Meaning |
|--:|---|
| 20 | Linear in the size of the input: weights, characters or table points. |
| 15 | Polynomial. |
| 8 | Exponential in one declared small parameter (input bits, unstable units, a size cap), and polynomial otherwise. |
| 0 | No law: the cost is whatever a programmer spends within the budget. |

**S, the scope.**

| S | Meaning |
|--:|---|
| 15 | The whole core class: every feed-forward network of NB §1.1, both activations, every architecture. |
| 10 | A declared subclass: ReLU only, tanh only, integer inputs, or a finite domain. |
| 5 | One construction family: the networks the compiler writes, or the four planted faults. |
| 0 | One convention: it relies on a layout that the symmetries destroy. |

### 4.2 Five bands

| Band | CDS | What it means for fastwsp | Count |
|---|---|---|--:|
| **Law** | ≥ 95 | Ships as a law: exact, cheap and general. A failure is a bug. | 81 |
| **Proof** | 80–94 | Exact or certified, but costlier or narrower. A failure is a bug in its domain. | 43 |
| **Bound** | 60–79 | Guaranteed within a declared error or class. The declaration is part of the API. | 12 |
| **Trial** | 40–59 | Judged across seeds and repeats. Its result is a distribution with a spread. | 6 |
| **Frontier** | < 40 | An interface. The content belongs to whoever plugs in. | 6 |

### 4.3 Worked examples

| Capability | G | K | C | S | CDS | Reading |
|---|--:|--:|--:|--:|--:|---|
| COUNT-PARAMS, the parameter-count law | 40 | 25 | 20 | 15 | **100** | Exact. Anyone can recount it. Linear. Holds for every network. |
| BOUND-BRANCH-AND-BOUND, the complete bound | 40 | 25 | 8 | 10 | **83** | Exact, with an independently checkable certificate. Exponential in the number of unstable units. ReLU only. |
| READ-POSITION, the position reader | 40 | 25 | 20 | 0 | **85** | Exact on what it reads, but it relies on the compiler's unit order: it reads none of the symmetric copies (NB §13, takeaway 4). **It exists as the control the structure reader must beat.** |
| READ-GENERAL, the general reader | 24 | 18 | 8 | 10 | **60** | Bounded: its rule list is the least within a declared cap, not globally. A second party confirms it only at every point of the table. Exponential in the cap. ReLU on a finite integer domain. |
| ARM-RANDOM-SEARCH, random search under a budget | 12 | 10 | 15 | 10 | **47** | Seeded: what it gains is a distribution, known only across seeds. The budget times an edit and a scoring. A tanh layer is refused on a curve. |
| SOCKET-PROGRAMMER, the programmer interface | 0 | 25 | 0 | 10 | **35** | Open. The host's verdict on the answer is recounted exactly. Its cost is whatever the programmer spends. Scored exactly, on class tables. |

**CDS scores determinism, not usefulness.** READ-POSITION scores 85 and fails on every symmetric copy; SOCKET-PROGRAMMER scores 35 and is the reason fastwsp exists. CDS shows where proofs end and experiments begin, so that each capability is tested by the right kind of check: an equality for Law and Proof, a declared error for Bound, a spread across seeds for Trial, a protocol for Frontier.

### 4.4 Scores the code decides

A capability is scored on the code its entry names, not on the method it credits. Where the two could be read apart, the code decides: what the entry's functions accept, refuse, compute and return. The readings below settle how code is read where the tables of §4.1 leave it open. Each has a name, which the second scoring cites wherever it applies one (§4.5).

- **G, the guarantee.**
  - **entry.** The guarantee is that of the entry's own output: what its functions return, not what a caller makes of it.
  - **seeded.** A procedure driven by a seed is seeded (S) when its output is a sample whose meaning is a distribution, and exact (E) when the seed only chooses among outputs that each keep the exact promise.
  - **proved.** An output that is right whenever it answers, but may answer none or leave what it cannot prove, is certified (C).
- **K, checkability.**
  - **recompute.** K is 25 when a second party computes the output again without the producer: a count, a closed form, a construction written again, a certificate.
  - **every.** K is 18 when the output is a claim about every point of a finite domain or every member of a finite class, which no construction gives.
  - **sample.** K is 10 when the output is a sample.
  - **verdict.** An open output's K is that of the host's verdict on it, which a second party recounts exactly (25).
- **C, the cost law.**
  - **pass.** Linear counts one pass over each input, and a pass of the network for each point or statement is one pass.
  - **depth.** Depth is part of the shape: a copy or a lookup once for each layer adds nothing.
  - **sort.** A sort counts as linear.
  - **repeat.** A pass repeated for each unit, pair, candidate or removed unit, a product of declared counts, or a matrix product is polynomial (15).
  - **grid.** Visiting every point of the product of the inputs' value lists is exponential in the number of inputs (8).
  - **open-cost.** An open capability's cost is the programmer's: no law (0).
- **S, the scope.**
  - **refusal.** The scope follows the refusals: a capability that refuses a tanh layer in any case is scoped to a subclass (10), whatever its method covers.
  - **mode.** A tanh layer taken only in float mode, where no exact guarantee holds, does not widen the scope.
  - **finite.** Whole-number inputs, finite tables and a closed set the crate names are a declared subclass (10).
  - **family.** The networks one construction writes, or named families the crate compiles, are one family (5).
  - **no-refusal.** A capability that refuses no network of the core class covers it (15).

Where the crate compares with standard errors, it compares the exact variances and takes no square root, so a closed form stays exact (K 25).

### 4.5 The second scoring

Every capability was scored a second time, independently of the first, before 1.0.0. The first scores are those 0.5.0 published, or, for a capability added since, those it was added with. The last columns of [CAPABILITIES.csv](CAPABILITIES.csv) hold both scorings and how each disagreement was settled (until 0.8.9 they were a file of their own); `tools/cds.py` checks them against the crate and renders the tables of this section from them.

**The second scorer** was seven AI agents, Claude Sonnet 5.5, one for each stratum, run in parallel. Each was given three things and told to read nothing else:
- the rubric: the question of §4, the tables of §4.1, the core class, and the rule of §4.4 that the code decides;
- its stratum's capabilities, each with its code and its entry;
- the Rust crate's source and tests as they stood at 0.5.0, without `src/registry.rs` and `tests/registry.rs`, the only files that hold the scores or their figures.

It was not given this document, the notebook, the index, the READMEs or the bindings, and it was told to run nothing. It gave each component one value and a reason citing the code; the data file carries each reason.

**A capability added later** is scored a second time when it is added, the same way: by one agent of the same model, given the same three things for that capability alone, with the readings of §4.4 as they stand. It is also asked for any place where the code does not keep its own promise. BLOCK-VALUE, added in 0.6.3, was scored so, and every capability added since (LEX-SPLIT, LEX-PORTER and LEX-HASHING in 0.6.4, NUM-LOG2-FIXED and NUM-COS-FIXED in 0.6.5, VEC-INT8 in 0.6.6, LEX-TEXTTILING and LEX-TEXTTILING-DEPTH in 0.6.7, RANK-BM25 in 0.6.8, DATA-NAIVE-BAYES in 0.6.9, REPAIR-PERCEPTRON and REPAIR-WINNOW in 0.6.10, STAT-TWO-WAY-ANOVA and STAT-PERMUTATION-TEST in 0.6.11, LP-SIMPLEX in 0.8.4) was scored so by an agent of its own. GRAPH-ROWS, GRAPH-PROPAGATE and RANK-PAGERANK, added in 0.8.11, were scored so by one agent for the three, which agreed with the first scores on every component. It found five places where the new code did not keep its promise, each fixed before the release: a row's least common multiple in `Rows::from_weights` could pass 128 bits unchecked; `pagerank` with `k = usize::MAX` overflowed `k + 1`; the docs said the last group takes the nodes not separated from the `k`-th, where it takes a run of neighbours, which is what proves the nodes left out below; they said the residual is computed once, where it can be twice; and the build's memory left out repeated edges. It also found that `Rational::to_f64`, released, can be 2.19 units in the last place away, where its documentation said two; the documentation now says three, and `enclose`, which widens by two only where the numerator or the denominator is exact, holds. BITS-SET and STAT-INFORMATION-GAIN, added in 0.8.12, were scored so by one agent for the two. It agreed with the first scores on every component of BITS-SET, and on K, C and S of STAT-INFORMATION-GAIN; it gave the gain's G exact where the first gave certified, and the first stands, since the values in bits are enclosures and `order` refuses what it cannot separate within its limit rather than answer. It found no place in the bitset where the code did not keep its promise, and two in the gain, neither giving a wrong answer, each put right before the release: the 2²⁰-bit limit was said to bound each whole number's size, where the code bounds a count of it that can be twice as large, and the documentation now says what is counted; and two gains over counts that differ near 2⁶⁴ were refused however far apart, a coefficient at their common count passing `i128`, so `order` and `ChoiceFold` now compare the intervals in bits first. RANK-PRECISION-AT-K, RANK-AVERAGE-PRECISION, RANK-DCG and RANK-NDCG, added in 0.8.14, were scored so by one agent for the four, which agreed with the first scores on every component. It found no interval that fails to hold the real value, no wrong exact value and no overflow past a documented refusal, and four places where the documentation promised more than the code kept, each put right before the release: average precision's bounds were said to be a few units in the last place wide, where precisions floored at a fixed 2⁶² left a small value, one relevant document in a million, about a thousand units wide, so the scale now grows as the relevant documents are fewer; its exact value was said always to fit below about 100 documents, where 24 relevant documents at ranks 11 to 89 already pass `i128`, and the documentation now says so; the discounted cumulated gain was said to be widened only by its logarithms, where a scale set from the whole ranking's total let huge late gains widen every early value, so the scale now falls only at the rank whose sum needs it; and the normalized cumulated gain was said to lie in [0, 1] for a ranking whose gains come from the recall base, which holds only where each of its relevant documents is one of the recall base's, once, and the documentation now says that nothing can check it. STAT-MCNEMAR and STAT-MCNEMAR-MID-P, added in 0.8.16, were scored so by one agent for the two, which agreed with the first scores on every component. It checked the walk's rounding count, that every value on the way stays positive and normal, and each branch of the scaling into doubles, and found no interval that fails to hold the value, no wrong exact value and no overflow past a documented refusal. It noted two places where the documentation was less exact than the code, each put right before the release: the exact p of equal counts is 1, and given, at any size, which the documentation had left out; and past `n = 2^53` the walk counted `x + 1` as rounded, which it never is below its step limit, so the bound now counts three roundings a step there, not four. LEX-PUNKT, added in 0.8.17, was scored so by one agent, which agreed with the first scores on every component. It checked the logarithm's bound, the ends of every product, the powers, the order of each refusal and the token rule, and found no score or ratio whose interval fails to hold its value. It found three places where a promise was not kept, each put right before the release. `Rational::enclose`, released, did not hold every value: below about 2⁻⁷³, where a neighbouring double can have no exact reading in 128 bits, its walk could stop one double short and give a pair the value lay just outside, as 0.8.16 does for `1/((2⁵³ + 3)·2²²)`. It now finds the two doubles by long division in whole numbers at every size (§6.1), so what the scoring of 0.8.11 said of it above no longer applies; and a fold's threshold, refused until then where its neighbouring doubles could not be read, is taken whatever its size, so the refusal the scorer's reason for S names is gone. A ratio that is exactly 0, where `p0 = pA`, had a negative low end, where a comment said a score that is not negative never shows one: a logarithm of a power of two is exact and now adds no width, so that ratio is `[0, 0]`. And the documentation said a token's core is bounded by letters and digits, where the code takes every character Unicode classes as alphanumeric; the documentation now says so. LEX-DUNNING, added in 0.8.18, was scored so by one agent, which agreed with the first scores on every component. It checked that no logarithm of 0 is ever asked for, the logarithm's bound for every quotient the ratio hands it, the slack of a sum whose terms differ in sign, both ends through the division and the product, the three answers of `reaches`, the ordering, and each refusal of `pair_likelihood` with the equivalence of its ordering to Kiss & Strunk's condition. It found no interval that fails to hold its value, no overflow left unrefused and no refusal missing. It noted two places where the documentation was less exact than the code, each put right before the release: the overflow is of `i128`, a sign and 127 bits, where the documentation said 128 bits; and `pair_likelihood` refuses where the two words, the pair counted once, are more than the tokens, where the documentation said only the words. LEX-PUNKT-TOKEN, added in 0.8.19, was scored so by one agent, which agreed with the first scores on every component. It checked the tokens and their offsets, each count's overflow and that a refused `add` or `merge` counts nothing, the two ties and the reading of each threshold, the four facts, each rule of the marks with the ellipsis standing alone, and both documentation examples by hand. It found no mark the rules do not give, and four places where the code did not keep its promise, each put right before the release. The token stage asked an abbreviation to start and end with a letter or numeral, where the type stage learns a type whose lower case ends with a mark that is no letter (`İ`), so `punkt_marks` refused such a text; an abbreviation is now whatever the type stage takes as a type, refused in the same words. A numeral that is also a cased letter (`Ⅷ`) gave the number type a fact of case, where the documentation said a number has none; and standing alone it was counted as a number and read as a single letter. A number now has no case, and a single numeral is a number. A question mark or an exclamation mark set apart by a space was left out as no token, so the word after it was counted as upper-case clearly inside a sentence; a terminator standing alone now puts what follows in doubt, as the same mark written against its word does. Putting these right showed a fifth: a single letter was told by its type, so `İ.`, whose type has two characters, was read as an abbreviation and never as an initial; a single letter is now told by the token as written. It also noted that the treatment of numbers changes the marks alone, and that `punkt_marks` gives no count of the ties left undecided; the documentation now says both. ALIGN-EDIT and ALIGN-DIFF, added in 0.9.1, were scored a second time by one agent for the two, of another model (Fable 5.2), which had been shown the first scores, so both are marked `exposed`; it agreed with them on every component. Before it read the code it wrote a plain reference from the definitions alone, and it held the built package to that: both values and both scripts, run for run, over the 14,641 pairs of sequences of length 0 to 4 over three letters; every script of two sequences of length 0 to 3, true or not, 186,035 in all, of which `check` passed exactly the true ones and none cost less than the script returned; each least script forged at every run; every short list of runs at the counts next to 2⁶⁴; and each text one byte away from a script's. It found no wrong value, no script that is not the one the rule gives, no overflow left unrefused and no forged script accepted in Rust or in Python, and four places where a promise was not kept, each put right before the release. In JavaScript a token that holds a lone surrogate, which has no UTF-8 form, was carried as U+FFFD, so two different tokens were one: their distance was 0 and `check` passed a kept token over them; such a token is now refused. The registry said that Wagner and Fischer take a general cost, where only their abstract has been read and it speaks of the least cost of a sequence of edits; the entry and the credit now say that. The documentation gave a script's runs 16 bytes each, where their list doubles as it grows and up to twice that is reserved; and it named a reservation that fails as a refusal of a script's table only, where the two rows of the three functions that return a value are reserved and refused the same way. The documentation now says both. It also added two tests of laws that none could break: that no script `check` passes costs less than the one returned, and that in JavaScript a count of 2³² or more, which WebAssembly's word cannot hold, is refused by `check` and never cut to fit. SPAN-UNITS, SPAN-COVER and SPAN-NEST, added in 0.9.2, were scored a second time by one agent for the three, which had been shown the first scores, so the three are marked `exposed`. It agreed with the first scores on every component of SPAN-UNITS and SPAN-COVER, and on G, K and S of SPAN-NEST; it gave the nesting's cost as linear where the first gave polynomial, and the second is taken: `nest` is one sort and one pass against a stack, each interval pushed once and popped at most once, and a sort counts as linear (§4.4). Before it read the code it wrote a plain reference apart (`tests/reference/span.py`) and held the built package to it: every text of up to five characters at five strides, every list of up to three intervals over five positions and of up to four over six boundaries, with the bytes of each answer; each checker given every answer but the true one on the small inputs, and answers forged as bytes a field at a time. The package and the reference agreed everywhere, no forged answer was accepted, and no value read from forged bytes failed. It found no wrong answer and no overflow left unrefused, and seven places where the code or its words did not keep their promise, each put right before the release. `check_nesting` confirmed a forest's parents and took its depths and its canonical order from the code that wrote them, so a forest with a false depth passed; it now confirms both. `cover` compared the whole set of open labels with the last run's at every end, so many short intervals under many open labels cost their product; it now reads the open labels only where a run is written. `check_cover` sorted a copy of any number of intervals, where `cover` refuses more than 2^22, and its documentation gave no figure for its memory; it now answers false past that size, takes at most 56 bytes an interval, and says so. The documentation gave a forest 56 bytes an interval held, where it holds 48 and the stack of the building was the other 8; an index `24 · marks + 64` bytes, where the value itself is 56; and a cover `16 · (runs + 1)` bytes beside its labels, where it holds `16 · runs + 8`: each now says what the memory run measures. And the design called the method of the nesting the crate's own, where it is a sort and a stack, common means written here from the definition, for which no work was read; it now says that. LP-STRICT, added in 0.9.2, was scored a second time by the agent that checked it, of another model, which had seen its first scores before it scored, so it is marked `exposed`. It agreed with the first scores on G, K and C. It gave the scope a subclass where the first gave the whole class, and the second is taken: `feasible` refuses every system of more than 1,048,576 numbers, whatever `maximize` would decide of it. It checked the decision and the largest gap against Fourier–Motzkin elimination written apart, on every system of one or two variables and up to three rows with numbers in −1, 0, 1 and every marking, 166,608 in all; the checker's reasons, word for word, against a reference written apart, over grids of answers and over answers forged one field at a time; both ends of `i128`, in the debug build and the release build; the bytes, read as the reference reads them; and the memory bound at the two corners of the limit. It found no wrong answer, no system with passing answers of both kinds, no overflow left unrefused, no panic and no refusal missing. It found three places where a sentence said more than the code or the source, each put right before the release: the checker was said to refuse with `Overflow` when a sum of its own needs more than 128 bits, where it also refuses a sum that fits when its two fractions, added over their common denominator, do not, as `M/2 − M` with `M` the largest `i128`, and the documentation now says so; the one system of the pages read was quoted in words that are not the book's and called worked, where the book states it for the reader to show, and the design now quotes the page; and Theorem 6 of Dantzig (1963) was given as the statement that rows with no point have multipliers that say so, where the page gives it as an inequality that holds wherever a system of inequalities holds being a non-negative combination of them, and the credit now says that. LEX-FOLD-BYTES, GRAPH-ROWS-BYTES and RANK-COLLECTION-BYTES, added in 0.9.3, were scored a second time by one agent for the three, of another model (Fable 5.2), which had been shown the first scores, so the three are marked `exposed`; it agreed with them on every component. Before it read the code it wrote a plain reference from the description of the bytes alone, and it held the built package to that: every run of at most three small documents (65,641), every graph of at most three nodes with weights up to 2 (19,768) and every run of at most three counts of a Punkt fold (9,724) written byte for byte as the reference writes them; every run of at most four one-token texts (1,555) read back and gone on with at every cut; and every one-byte change and truncation of ten examples and 33,600 records forged one step from a true one read exactly where the reference says they are a value's. It found no record read or refused wrongly. It found four places where the new code or its design did not keep its promise, each put right before the release: a forged `pair` or `number` field of a context fold held sixteen bytes for every space in it before it was refused (18.8 times the record's length), and a full stop written as a long list was handed whole to a splitter (12.5 times), both now refused under six times the record's length; the design said `read` takes at most twice the record's length and six string headers a field beside the value, where a fold of one long type takes five times the record's length and a long list of terminators nearly ten, so the design now gives only the figures the memory run holds; and it said every field's place is tested before any number and every number before any relation, where the readers judge each field as it is read, which the design and the doc comments now say. It also found that the digest's method, SHA-256, has no entry among the attributions, which was so before these capabilities and is left to the owner. SCAN-TRIE and SCAN-AHO-CORASICK, added in 0.9.3, were scored a second time by one agent for the two, of another model (Fable 5.2), which had been shown the first scores, so both are marked `exposed`; it agreed with them on every component. Before it read the code it wrote a plain reference from the definitions alone, with no tree and no link, and it held the built package to that: the 470 tables of at most three names of one to three bytes over two letters, with every text of up to seven bytes; each table under each of the four classes over the two letters with every text of up to eight bytes, 960,680 scans, whole and in every cut in two with the state handed over as bytes, once, and with every text of up to five bytes in the tests kept; each push under every budget from 0; the bytes of a table and of a state with one byte changed; and forged lists of hits, which `verify` passed exactly where they were the true list. It found no wrong hit, no hit missing, no state that differs from the reference's, no overflow left unrefused and no forged list accepted, and three places where a promise was not kept, each put right before the release. SCAN-TRIE was recorded with no credit and as the crate's own, where the table is a trie; it is now credited to the earliest record of the trie that has been read, a dictionary entry (Black, 2019) that lists de la Briandais (1959) and Fredkin (1960), neither yet read, and recorded as extended. The documentation said `read_state` reads only what `state_bytes` writes, where it holds a stated list of refusals and reads some bytes no scan writes, as the root at position 1 with that one byte marked inside the class when the only name is that byte; the documentation now says what is held. And the cost was given as fewer than two moves a byte however many names there are, which left out one step, taken twice, for each name that ends where a byte settles: with a class these are paid for names that do not stand, so a text can cost its length times `most_at_once()` and give few hits; the documentation now says so.

**What it could see besides.** Each agent's context held the five most recent commit subjects of the repository. One of them, the subject of the 0.5.0 change that re-scored fourteen capabilities, says in words how that change read them. Those fourteen are marked `exposed` in the data file, and so are ALIGN-EDIT, ALIGN-DIFF, LP-STRICT, SPAN-UNITS, SPAN-COVER, SPAN-NEST, LEX-FOLD-BYTES, GRAPH-ROWS-BYTES, RANK-COLLECTION-BYTES, SCAN-TRIE and SCAN-AHO-CORASICK, whose second scorers had been shown the first scores; the agreement below is given with and without the marked ones.

| | G | K | C | S | All four |
|---|--:|--:|--:|--:|--:|
| The second agrees with the first | 135 | 124 | 116 | 113 | 83 |
| The final score agrees with the first | 142 | 131 | 121 | 109 | 90 |
| The final score agrees with the second | 141 | 139 | 135 | 134 | 110 |

The mean CDS is 89.2 by the first scoring, 86.5 by the second and 87.6 as settled. Of the 25 capabilities marked exposed, the second scoring agrees with the first on all four components for 17; of the other 123, for 66.

**How a disagreement was settled.** Each component on which the first, the second and the final score do not all agree carries one ruling, with the fact in the code that decides it and the readings of §4.4 it applies. A reading settled for one disagreement applies wherever it fits, so a score both scorers gave can move too. The rulings were made on the first scorer's side, after re-reading the code each disagreement names; the second scorer took no part in them.

| Ruling | What it means | Components |
|---|---|--:|
| **first** | The first score stands against the second, for the reason given. | 26 |
| **second** | The second score is taken: the code, read by the reading cited, decides it. | 74 |
| **reading** | A reading gives a score that neither scorer gave. | 14 |
| **code** | The code changed: the second scoring found a defect, and the changed code decides. | 3 |

**The defect it found.** SYM-CANONICAL gave a network and a symmetric copy of it different forms when two units of a layer have one incoming row, or a unit's incoming row is zero: neither has one canonical place or scale. The canonical form now refuses both (§6.3), so it is exact on every network it takes, and its scope is a subclass.

| Capability | First | Second | Final | How it was settled |
|---|---|---|---|---|
| NUM-RATIONAL | E/25/15/15 = 95 | E/25/20/10 = 95 | E/25/20/10 = 95 | **C** second: i128 bounds every gcd, so each operation is constant (pass) · **S** second: Rational refuses tanh (refusal) |
| NUM-INTERVAL | C/25/20/15 = 92 | C/25/20/10 = 87 | C/25/20/10 = 87 | **S** second: Interval refuses tanh (refusal) |
| NUM-FLOAT | B/25/20/10 = 79 | C/18/8/10 = 68 | C/18/8/10 = 68 | **G** second: float_error returns a sound bound, rounded up, which may be loose (entry) · **K** second: a bound over every point of the grid (every) · **C** second: it visits the product of the input lists (grid) |
| SEED-STREAMS | E/25/20/15 = 100 | S/25/20/15 = 72 | E/25/20/15 = 100 | **G** first: each draw is a fixed function of seed, name and position, given by published constants (seeded) |
| TEXT-GRAMMAR | E/25/20/15 = 100 | E/25/15/15 = 95 | E/25/20/15 = 100 | **C** first: one pass over each statement's places (pass, depth) |
| EDIT-PROGRAM | E/25/20/15 = 100 | E/25/15/15 = 95 | E/25/20/15 = 100 | **C** first: one pass over each statement's places (pass, depth) |
| EDIT-PROJECT | E/25/15/15 = 95 | E/25/20/15 = 100 | E/25/20/15 = 100 | **C** second: one dot product and one update for each column (pass) |
| GATE-SPOT-CHECK | E/25/20/10 = 95 | E/25/15/10 = 90 | E/25/20/10 = 95 | **C** first: one forward pass for each case (pass) |
| LEX-SPLIT | E/25/20/15 = 100 | E/25/15/10 = 90 | E/25/20/15 = 100 | **C** code: holds_back read the whole run before each full stop it held open; it now reads only the word before the stop, so a run is one pass (pass) · **S** first: split and words refuse no text; the lists are values the caller hands in, as a network's weights are (no-refusal) |
| LEX-PORTER | E/25/20/10 = 95 | E/25/15/10 = 90 | E/25/15/10 = 90 | **C** second: each condition tested reads the stem again, so a stem costs the rules times the word (repeat) |
| LEX-HASHING | E/25/20/10 = 95 | E/25/20/15 = 100 | E/25/20/15 = 100 | **S** second: it refuses no token list, only slots = 0, where no slot exists (no-refusal) |
| LEX-TEXTTILING-DEPTH | E/25/20/10 = 95 | E/25/15/15 = 95 | E/25/15/15 = 95 | **C** second: smoothing repeats a pass over the gaps for each round, a product of declared counts (repeat) · **S** second: it takes any exact scores and refuses only an odd width, min_apart 0 and a result past i128 (no-refusal) |
| LP-STRICT | E/25/8/15 = 88 | E/25/8/10 = 83 | E/25/8/10 = 83 | **S** second: feasible refuses every system of more than 1,048,576 numbers (STRICT_CELLS), whatever maximize would decide of it (refusal, finite) |
| SPAN-NEST | E/25/15/10 = 90 | E/25/20/10 = 95 | E/25/20/10 = 95 | **C** second: nest sorts the intervals once (canonical) and passes them once against a stack, each pushed once and popped at most once; check_nesting and Nesting::read are a sort and a pass (sort, pass) |
| COUNT-COMPILED | E/25/20/15 = 100 | E/25/20/5 = 90 | E/25/20/5 = 90 | **S** second: a law of the networks the compiler writes (family) |
| SYM-CANONICAL | E/25/15/15 = 95 | B/25/15/15 = 79 | E/25/20/10 = 95 | **G** code: two units of a layer with one incoming row, or a unit whose incoming row is zero, gave a symmetric copy another form; both are now refused, and the form is exact on what it takes · **C** reading: a pass, a sort and a copy for each layer (pass, sort, depth) · **S** code: it now refuses those networks (refusal) |
| SYM-COPY | E/25/20/15 = 100 | S/25/15/15 = 67 | E/25/15/15 = 95 | **G** first: every draw computes the same function and has the same canonical form (seeded) · **C** second: each move copies the whole network (repeat) |
| TABLE-SAME-FUNCTION | E/25/8/10 = 83 | E/18/8/10 = 76 | E/18/8/10 = 76 | **K** second: a true answer is a claim about every point (every) |
| TABLE-AGREEMENT | E/25/8/10 = 83 | E/25/20/10 = 95 | E/25/20/10 = 95 | **C** second: its entries take points, one forward pass each (pass) |
| BUILD-STEP | E/25/20/15 = 100 | E/25/20/10 = 95 | E/25/20/10 = 95 | **S** second: whole-number forms and relu (finite) |
| BUILD-MCCULLOCH-PITTS | E/25/20/15 = 100 | E/18/20/10 = 88 | E/25/20/10 = 95 | **K** first: the gates' weights are a published construction, written again (recompute) · **S** second: 0/1 inputs and relu layers (finite) |
| BUILD-PARITY | E/25/20/15 = 100 | E/18/20/10 = 88 | E/25/20/10 = 95 | **K** first: a published construction, written again (recompute) · **S** second: 0/1 inputs and relu layers (finite) |
| BUILD-PRIORITY | E/25/20/15 = 100 | E/18/20/10 = 88 | E/25/20/10 = 95 | **K** first: a closed-form layer, written again (recompute) · **S** second: 0/1 inputs and relu layers (finite) |
| BUILD-DECISION-LIST | E/25/20/15 = 100 | E/18/15/10 = 83 | E/25/15/10 = 90 | **K** first: the compiler's construction, written again (recompute) · **C** second: each step is found by a linear search of the steps (repeat) · **S** second: whole-number coefficients and relu (finite) |
| BUILD-PIECEWISE | E/25/20/15 = 100 | E/25/20/10 = 95 | E/25/20/10 = 95 | **S** second: one input, one relu layer (refusal) |
| BUILD-SOFT-STEP | B/18/20/10 = 72 | B/25/20/10 = 79 | B/25/20/10 = 79 | **K** second: the miss is a closed form, recomputed (recompute) |
| BUILD-SYMMETRIC | E/25/20/10 = 95 | E/18/20/10 = 88 | E/25/20/10 = 95 | **K** first: a closed-form hinge in the sum, written again (recompute) |
| BUILD-TRUTH-TABLE | E/18/8/15 = 81 | E/18/8/10 = 76 | E/25/8/10 = 83 | **K** reading: one rule for each entry, compiled again (recompute) · **S** second: 0/1 inputs and relu layers (finite) |
| BUILD-RECIPE | E/25/20/15 = 100 | E/18/15/10 = 83 | E/25/15/10 = 90 | **K** first: the recipe realized again (recompute) · **C** second: a composition multiplies weight matrices (repeat) · **S** second: eleven leaves and three compositions, relu (finite) |
| GROW-DEEPER-TANH | B/18/20/15 = 77 | B/25/20/15 = 84 | B/25/20/15 = 84 | **K** second: the inserted weights and the cube-law miss are closed forms (recompute) |
| DATA-RULE-TABLE | E/25/15/10 = 90 | E/25/15/10 = 90 | E/25/8/10 = 83 | **C** reading: from_rules visits the product of the domain's lists (grid) |
| DATA-EVERY-DRAW | E/25/8/10 = 83 | E/18/15/5 = 78 | E/18/8/5 = 71 | **K** second: a claim about every draw and every point (every) · **C** first: every table each range allows, each a product of lists (grid) · **S** second: three named families the crate compiles (family) |
| DATA-TWINS | E/25/20/15 = 100 | E/25/20/10 = 95 | E/25/20/10 = 95 | **S** second: tables of a finite domain (finite) |
| DATA-SPLIT | E/25/20/15 = 100 | S/25/20/10 = 67 | E/25/20/10 = 95 | **G** first: every split is a partition into parts of the stated sizes (seeded) · **S** second: tables of a finite domain (finite) |
| DATA-TABLE-BYTES | E/25/20/15 = 100 | E/25/15/10 = 90 | E/25/15/10 = 90 | **C** second: reading an observed table compiles it again (repeat) · **S** second: tables of a finite domain (finite) |
| DATA-NAIVE-BAYES | B/25/20/10 = 79 | B/25/20/5 = 74 | B/25/20/10 = 79 | **S** first: it takes any documents of whole-number term indices over a vocabulary of |V| and every fold of them, and its scores hold for each, not only for the networks one construction writes; DATA-COUNT-THEN-COMPILE, which compiles its counts into a network the same way, is scored so (finite) |
| FAULT-VARAM | E/25/20/15 = 100 | E/25/20/5 = 90 | E/25/20/15 = 100 | **S** first: plant puts each of the four faults into any network; the repairs are what holds only for them (no-refusal) |
| FAULT-INVISIBLE | E/25/15/15 = 95 | E/25/20/15 = 100 | E/25/20/15 = 100 | **C** second: one sort of each layer's values (sort) |
| READ-DECISION-LIST | E/25/20/15 = 100 | E/25/20/10 = 95 | E/25/20/10 = 95 | **S** second: whole-number features (finite) |
| READ-GRADE | E/25/8/10 = 83 | E/25/20/10 = 95 | E/25/8/10 = 83 | **C** first: it visits the product of the domain's lists (grid) |
| READ-STRUCTURE | E/25/15/5 = 85 | E/18/8/5 = 71 | E/25/8/5 = 78 | **K** first: the reading compiled again and compared up to the symmetries (recompute) · **C** second: a search of unit pairings up to a declared cap (grid) |
| READ-POSITION | E/25/20/0 = 85 | E/18/20/0 = 78 | E/25/20/0 = 85 | **K** first: the reading compiled again and compared weight by weight (recompute) |
| READ-GENERAL | B/25/8/10 = 67 | B/18/8/10 = 60 | B/18/8/10 = 60 | **K** second: agreement everywhere and the least size are claims about every point and every list (every) |
| SHRINK-DEAD | C/25/15/10 = 82 | E/25/20/10 = 95 | C/25/20/10 = 87 | **G** first: it removes only units the intervals prove dead (proved) · **C** second: one interval pass and a copy for each layer (depth) |
| SHRINK-IDENTITY | E/25/20/15 = 100 | E/25/15/10 = 90 | E/25/20/15 = 100 | **C** first: at most one rescan for each layer it removes (depth) · **S** first: it refuses no network and keeps every function (no-refusal) |
| ORACLE-HOST | E/25/20/15 = 100 | E/25/20/15 = 100 | E/25/20/10 = 95 | **S** reading: it takes a tanh layer only in float mode, and a curve only in exact mode (mode) |
| ORACLE-BATCH | E/25/20/15 = 100 | S/10/20/15 = 57 | S/10/20/15 = 57 | **G** second: a batch score is a sample of the aim part's score (seeded) · **K** second: a sample (sample) |
| STAT-OPTIMIZERS-CURSE | S/10/20/15 = 57 | S/10/15/15 = 52 | S/10/15/15 = 52 | **C** second: trials times k times m draws (repeat) |
| STAT-PREREGISTERED | E/25/20/15 = 100 | E/25/20/10 = 95 | E/25/20/10 = 95 | **S** second: six problem rules, a closed set (finite) |
| STAT-SELECTIVE-LEAN | E/25/20/15 = 100 | E/25/20/15 = 100 | E/25/20/10 = 95 | **S** reading: its reply takes a tanh layer only in float mode (mode) |
| STAT-PERMUTATION-TEST | S/25/15/15 = 67 | S/10/20/15 = 57 | S/10/15/15 = 52 | **K** second: a second party deals each drawn arrangement again from its seed and recounts, but what that confirms is one sample of the arrangements, not the exact p-value; ARM-RANDOM-SEARCH is scored so (sample) · **C** first: the test is the caller's loop over m arrangements, each dealt in a pass over the units and its statistic computed by the caller, so its cost is m passes, m a declared count (repeat) |
| STAT-INFORMATION-GAIN | C/25/15/10 = 82 | E/25/15/10 = 90 | C/25/15/10 = 82 | **G** first: its values in bits are enclosures, and order refuses two gains it cannot separate within its whole-number limit rather than answer (proved, entry) |
| LEDGER-REPLAY | E/25/20/15 = 100 | E/25/20/10 = 95 | E/25/20/10 = 95 | **S** second: sessions run only on the eight catalogue tables (finite) |
| ARM-NO-EDIT | E/25/20/15 = 100 | E/25/20/15 = 100 | E/25/20/10 = 95 | **S** reading: it takes a tanh layer only in float mode, and a curve only in exact mode (mode) |
| ARM-REFERENCE | E/25/20/15 = 100 | E/25/20/15 = 100 | E/25/20/10 = 95 | **S** reading: it takes a tanh layer only in float mode, and a curve only in exact mode (mode) |
| ARM-PLACEBO | S/10/20/15 = 57 | S/10/15/15 = 52 | S/10/15/10 = 47 | **C** second: the distinct values filtered for each of k edits (repeat) · **S** reading: a tanh layer refused on a curve (refusal) |
| ARM-RANDOM-SEARCH | S/10/20/15 = 57 | S/10/15/15 = 52 | S/10/15/10 = 47 | **C** second: the budget times an edit and a scoring (repeat) · **S** reading: a tanh layer refused on a curve (refusal) |
| ARM-MAJORITY | E/25/20/15 = 100 | E/25/20/15 = 100 | E/25/20/10 = 95 | **S** reading: it takes a tanh layer only in float mode, and refuses a curve (mode) |
| ARM-TRAINED | S/10/15/10 = 47 | S/10/15/15 = 52 | S/10/15/10 = 47 | **S** first: a tanh layer refused on a curve (refusal) |
| REPAIR-VISIBLE | B/18/15/5 = 62 | C/18/20/5 = 75 | C/18/8/5 = 63 | **G** second: a repair is returned only once it agrees at every point, and none means only that this method found none (proved) · **C** reading: it grades over the product of the domain's lists (grid) |
| REPAIR-INVISIBLE | E/18/15/5 = 78 | C/18/15/10 = 75 | C/18/8/10 = 68 | **G** second: sound, and complete only for one transposition (proved) · **C** reading: it grades over the product of the domain's lists (grid) · **S** second: any relu or linear network, no layout assumed (refusal) |
| REPAIR-BY-READING | B/18/15/5 = 62 | C/18/8/5 = 63 | C/18/8/5 = 63 | **G** second: sound; none when unreadable or no renaming works (proved) · **C** second: renamings up to a declared cap, over the product of the lists (grid) |
| CHOOSE-BEST-OF-K | B/10/20/15 = 69 | E/25/20/15 = 100 | E/25/20/10 = 95 | **G** second: pick returns the exact arg max of exact scores; what choosing is worth is statistical, the output is not (entry) · **K** second: each candidate's score computed again (recompute) · **S** reading: it takes a tanh layer only in float mode (mode) |
| TASK-PROBLEMS | E/25/20/15 = 100 | E/25/20/10 = 95 | E/25/20/10 = 95 | **S** second: exact scoring refuses tanh, and class tables only (refusal) |
| PROTOCOL-RUN | E/10/20/15 = 85 | O/25/0/10 = 35 | E/25/15/10 = 90 | **G** first: plan and judge are exact functions of the record; the arms run outside the entry (entry) · **K** second: the judgement computed again from the record (recompute) · **C** reading: for a read task the plan makes a symmetric copy of the whole network for each repeat (repeat) · **S** second: every kind is scored exactly (refusal) |
| SOCKET-PROGRAMMER | O/10/0/15 = 25 | O/25/0/10 = 35 | O/25/0/10 = 35 | **K** second: the verdict recounted exactly (verdict) · **S** second: exact scoring on class tables (refusal) |
| SOCKET-ZERO-FEEDBACK | O/18/20/15 = 53 | O/25/0/10 = 35 | O/25/0/10 = 35 | **K** second: the verdict recounted exactly (verdict) · **C** second: the programmer's search, however long it runs (open-cost) · **S** second: exact scoring on class tables (refusal) |
| SOCKET-BUDGETED | O/10/0/15 = 25 | O/25/0/10 = 35 | O/25/0/10 = 35 | **K** second: the verdict recounted exactly (verdict) · **S** second: exact scoring on class tables (refusal) |
| SOCKET-RECIPE | O/18/20/15 = 53 | O/25/0/5 = 30 | O/25/0/5 = 30 | **K** second: the verdict recounted exactly (verdict) · **C** second: the programmer's search, however long it runs (open-cost) · **S** second: only networks the compiler's realize writes (family) |
| SOCKET-READER | O/18/8/15 = 41 | O/25/0/10 = 35 | O/25/0/10 = 35 | **K** second: the verdict recounted exactly (verdict) · **C** second: the programmer's reading, however long it runs (open-cost) · **S** second: exact scoring on class tables (refusal) |
| SOCKET-HEALTHY | O/18/20/15 = 53 | O/25/0/10 = 35 | O/25/0/10 = 35 | **K** second: the verdict recounted exactly (verdict) · **C** second: the programmer's search, however long it runs (open-cost) · **S** second: exact scoring on class tables (refusal) |

---

## 5. Capability index

The columns are:
- **G·K·C·S**: the four CDS components (§4).
- **NB**: the anchor in the notebook. "ext of" marks an extension derived from that anchor (§7.2).
- **Rust entry**: the paths, relative to the stratum, of the public items that implement the capability, each `module::name`, `module::Type::method` or `module::Enum::Variant`, all in the capability's own module. `lib/rust/tests/architecture.rs` resolves every path against the module's public items, so an entry cannot name what does not exist. Each Python path mirrors it, and Python's `Capability.entry` is the tuple of these paths.
- **Credit**: the work the capability rests on, as authors and year; empty where the method has no attributable origin. Every name and year in it is credited in full in [ATTRIBUTIONS.md](ATTRIBUTIONS.md), and the notebook cites it where the method is used.

The published method each capability computes, and how it relates to it, is §7.4.

**Every public item has an owner.** Each module's documentation opens with one line for each of its capabilities: its
code, what it does, and a link to each public item that implements it. Every public function, type and constant of the
crate is named by one of those lines or by an entry, or is a method of a type so named (T0). A method stays with its
type unless another capability's line names it, as a table's `digest` is named with its `bytes` under DATA-TABLE-BYTES.
An item named by two capabilities is shared, as `inter_coder` gives both STAT-COHEN-KAPPA and STAT-SCOTT-PI. The
`registry` and `error` modules are outside the capabilities: the index itself, and the refusal every capability
carries.

**What each capability's code reaches** is measured from the source by `tools/deps.py`, through those owners: A reaches
B when code A owns calls a function B owns, or names a type, variant or constant B owns, directly or through private
helpers. It tells a call from a type only. No capability reaches one of a later stratum (T1), as no module does
(§9.1). `tests/test_deps.py` holds T0 and T1. The measured edges hold one loop: NUM-FLOAT with NET-VALUE and
NET-FORWARD, since the network computes in float mode's number, `Float`, and float mode's bound, `float_error`, runs
the network over a domain. Each measured edge is declared, as one the capability rests on or one it only carries
(§5.9); the network carries `Float`, so resting on has no loop.

The same index, with every column, is [CAPABILITIES.csv](CAPABILITIES.csv).

### 5.1 ground: 41 capabilities, mean CDS 92.6

| Code | Capability | Rust entry (`fastwsp::ground::`…) | Class | G·K·C·S | CDS | NB | Credit |
|---|---|---|:-:|:-:|--:|---|---|
| NUM-RATIONAL | exact rationals | `num::Rational` | E | 40·25·20·10 | **95** | §11.3, §15.2 |  |
| NUM-INTERVAL | outward-rounded intervals | `num::Interval` | C | 32·25·20·10 | **87** | ext of §9.4 | Young 1931; Sunaga 1958; Moore 1966 |
| NUM-FLOAT | float mode with an error bound | `num::float_error` | C | 32·18·8·10 | **68** | §9.4, §11.3 |  |
| NUM-LOG2-FIXED | binary logarithm in fixed point, by squaring | `num::log2_fixed` | B | 24·25·20·10 | **79** | ext of §11.3 | Majithia & Levan 1973 |
| NUM-COS-FIXED | cosine in fixed point, exact | `num::cos_fixed` | E | 40·25·20·10 | **95** | ext of §11.3 |  |
| SEED-STREAMS | one seed, named substreams | `seed::Seed::stream` | E | 40·25·20·15 | **100** | §15.2 | Fowler, Noll & Vo 1991; Stafford 2011; Steele, Lea & Flood 2014 |
| NET-VALUE | network value, architecture, addresses | `net::Network`, `net::Address` | E | 40·25·20·15 | **100** | §1.1, §2.4 |  |
| NET-FORWARD | forward pass and decision | `net::forward`, `net::decide` | E | 40·25·20·10 | **95** | §1.1 |  |
| NET-REJECT-OPTION | decide, or abstain within a margin | `net::decide_or_abstain`, `net::decide_or_abstain_among` | E | 40·25·20·10 | **95** | ext of §1.1 | Chow 1957; LeCun et al. 1990 |
| NET-SCALED | exact fractions at integer speed | `net::scaled`, `net::Scaled` | E | 40·25·20·10 | **95** | ext of §2.2 | Jacob et al. 2018; Neyshabur, Salakhutdinov & Srebro 2015 |
| TEXT-GRAMMAR | one strict grammar: parse and render | `text::parse`, `text::render` | E | 40·25·20·15 | **100** | §10.2, §10.3 | Reini 2026 |
| TEXT-LENGTH | text-length law | `text::length` | E | 40·25·20·15 | **100** | §9.1, §10 | Reini 2026; Farnschläder 2026 |
| EDIT-PROGRAM | edits as short programs | `edit::Edit`, `edit::apply` | E | 40·25·20·15 | **100** | §7.1, §10.2 | Reini 2026 |
| EDIT-DIFF | difference of two networks | `edit::diff` | E | 40·25·20·15 | **100** | §10.4, §1.4 |  |
| EDIT-PROJECT | projection edit | `edit::project_out` | E | 40·25·20·15 | **100** | §7.1 | Takehi, Teoh, Zhang & Khattab 2026 |
| GATE-VALIDITY | four validity gates, total | `gate::check` | E | 40·25·20·15 | **100** | §7.2 | Gross 2026; Reini 2026 |
| GATE-SPOT-CHECK | stated-output spot check | `gate::spot_check` | E | 40·25·20·10 | **95** | §7.2 | Gross 2026 |
| BLOCK-VALUE | stacked exact numbers in one canonical array | `block::Block`, `block::Kind` | E | 40·25·20·10 | **95** | ext of §4.1 |  |
| LEX-SPLIT | sentences and words by fixed rules over delivered lists | `lex::Splitter`, `lex::Pieces` | E | 40·25·20·15 | **100** | ext of §4.1 |  |
| LEX-PORTER | suffix stripping by rules in Porter's notation | `lex::SuffixRules`, `lex::TermMap` | E | 40·25·15·10 | **90** | ext of §4.1 | Lovins 1968; Porter 1980 |
| LEX-HASHING | the hashing trick, on FNV-1a | `lex::hashed_counts`, `lex::fnv1a64`, `lex::Vocabulary` | E | 40·25·20·15 | **100** | ext of §4.1 | Fowler, Noll & Vo 1991; Weinberger et al. 2009 |
| LEX-TEXTTILING | TextTiling's block comparison: gap scores in fixed point | `lex::block_scores` | E | 40·25·20·10 | **95** | ext of §4.1 | Hearst 1997 |
| LEX-TEXTTILING-DEPTH | TextTiling's depths and boundaries, on any exact gap scores | `lex::tile`, `lex::Tiling`, `lex::Cutoff` | E | 40·25·15·15 | **95** | ext of §4.1 | Hearst 1997 |
| LEX-PUNKT | Punkt's type stage: abbreviation types learnt from a text's counts | `lex::PunktFold`, `lex::PunktTypes`, `lex::PunktType`, `lex::PunktVerdict`, `lex::punkt_types` | C | 32·25·20·10 | **87** | ext of §4.1 | Kiss & Strunk 2006 |
| LEX-DUNNING | Dunning's log-likelihood ratio of two binomials, enclosed | `lex::log_likelihood`, `lex::pair_likelihood`, `lex::LogLikelihood` | C | 32·25·20·10 | **87** | ext of §4.1 | Dunning 1993; Kiss & Strunk 2006 |
| LEX-PUNKT-TOKEN | Punkt's token stage: each full stop decided from the token after it | `lex::PunktContextFold`, `lex::PunktContext`, `lex::PunktMark`, `lex::PunktTag`, `lex::PunktReason`, `lex::punkt_marks` | C | 32·25·20·10 | **87** | ext of §4.1 | Kiss & Strunk 2006 |
| VEC-INT8 | int8 codes of vectors, with an exact similarity and a certified bound | `vec::Int8Vectors` | C | 32·25·20·10 | **87** | ext of §4.1 | Dettmers et al. 2022 |
| LP-SIMPLEX | linear programs, exact and certified | `lp::maximize`, `lp::verify` | E | 40·25·8·15 | **88** | ext of §9.4 | Dantzig 1951; Dantzig 1963; Bland 1977 |
| LP-STRICT | rows, strict ones included: a point, or multipliers that refute them | `lp::feasible`, `lp::verify_feasible`, `lp::Feasible` | E | 40·25·8·10 | **83** | ext of §9.4 | Dantzig 1963 |
| GRAPH-ROWS | weighted rows, held exactly and compactly | `graph::Rows` | E | 40·25·20·10 | **95** | ext of §1.1 |  |
| GRAPH-PROPAGATE | a fixed number of propagation steps in integers, every floor counted | `graph::propagate`, `graph::Propagated` | C | 32·25·15·10 | **82** | ext of §9.4 | Page, Brin, Motwani & Winograd 1998; Haveliwala 2002 |
| BITS-SET | sets as bitsets, counted exactly | `bits::Bits` | E | 40·25·20·10 | **95** | ext of §4.3 |  |
| ALIGN-EDIT | the fewest substitutions, deletions and insertions between two token sequences, with the script | `align::edit_distance`, `align::edit_script`, `align::error_rate`, `align::Script`, `align::Step`, `align::Kind`, `align::MAX_CELLS` | E | 40·18·15·10 | **83** | ext of §4.1 | Wagner & Fischer 1974 |
| ALIGN-DIFF | the longest common subsequence's length and a shortest script of deletions and insertions only | `align::common_length`, `align::diff_script` | E | 40·18·15·10 | **83** | ext of §4.1 | Wagner & Fischer 1974 |
| SPAN-UNITS | an offset converted among bytes, scalar values and UTF-16 units, exactly | `span::Unit`, `span::UnitIndex`, `span::check_index` | E | 40·25·20·10 | **95** | ext of §4.1 | Hoffman & Yergeau 2000; Yergeau 2003 |
| SPAN-COVER | labelled intervals as the ordered partition into maximal runs, gaps included | `span::Span`, `span::Run`, `span::Cover`, `span::cover`, `span::check_cover` | E | 40·25·15·10 | **90** | ext of §4.1 |  |
| SPAN-NEST | whether intervals nest, with the forest or a crossing pair | `span::Nesting`, `span::Forest`, `span::nest`, `span::check_nesting` | E | 40·25·20·10 | **95** | ext of §4.1 |  |
| LEX-FOLD-BYTES | the two Punkt folds as ledger fields | `lex::PunktFold::bytes`, `lex::PunktFold::read`, `lex::PunktContextFold::bytes`, `lex::PunktContextFold::read` | E | 40·25·20·10 | **95** | ext of §4.1 |  |
| GRAPH-ROWS-BYTES | weighted rows as ledger fields | `graph::Rows::record`, `graph::Rows::read` | E | 40·25·20·10 | **95** | ext of §1.1 |  |
| SCAN-TRIE | a static table of names with shared prefixes: both lookups and the longest prefix | `scan::Names`, `scan::MAX_NODES` | E | 40·25·20·10 | **95** | ext of §4.3 | Black 2019 |
| SCAN-AHO-CORASICK | every occurrence of every name of a table in a text, in one pass, across chunks | `scan::Matcher`, `scan::ScanState`, `scan::Hit`, `scan::hits_bytes`, `scan::hits_digest`, `scan::verify` | E | 40·25·20·10 | **95** | ext of §4.3 | Aho & Corasick 1975 |

### 5.2 law: 15 capabilities, mean CDS 92.2

| Code | Capability | Rust entry (`fastwsp::law::`…) | Class | G·K·C·S | CDS | NB | Credit |
|---|---|---|:-:|:-:|--:|---|---|
| COUNT-PARAMS | parameter-count law | `count::params` | E | 40·25·20·15 | **100** | §1.2 |  |
| COUNT-EDIT | edit size and share | `count::edit_size`, `count::edit_share` | E | 40·25·20·15 | **100** | §1.4 |  |
| COUNT-COMPILED | compiled-size law | `count::compiled_size` | E | 40·25·20·5 | **90** | §3.5 |  |
| COUNT-SIGNATURE | written-network signature | `count::signature` | E | 40·25·20·15 | **100** | §9.3 | Lindholz et al. 2026 |
| COUNT-ROUNDING | rounding law | `count::rounding_shift` | C | 32·25·20·15 | **92** | §9.4 |  |
| SYM-PERMUTE | unit permutation | `sym::permute` | E | 40·25·20·15 | **100** | §2.1 | Hecht-Nielsen 1990; Chen, Lu & Hecht-Nielsen 1993 |
| SYM-RESCALE | positive rescaling (ReLU) | `sym::rescale` | E | 40·25·20·10 | **95** | §2.2 | Neyshabur, Salakhutdinov & Srebro 2015; Dinh, Pascanu, Bengio & Bengio 2017 |
| SYM-SIGN-FLIP | sign flip (tanh) | `sym::flip` | E | 40·25·20·10 | **95** | §2.3 | Sussmann 1992; Chen, Lu & Hecht-Nielsen 1993 |
| SYM-CANONICAL | canonical form under the symmetries | `sym::canonical` | E | 40·25·20·10 | **95** | §2, §13.4 | Chen, Lu & Hecht-Nielsen 1993; Rüger & Ossen 1997 |
| SYM-COPY | symmetric copy | `sym::symmetric_copy` | E | 40·25·15·15 | **95** | §2.4, §14.2 |  |
| TABLE-EXHAUSTIVE | exhaustive table | `table::tabulate` | E | 40·25·8·10 | **83** | §4.1 |  |
| TABLE-SAME-FUNCTION | functional equality on a domain | `table::same_function` | E | 40·18·8·10 | **76** | P3, §14.3 |  |
| TABLE-AGREEMENT | agreement, score, majority floor | `table::agreement`, `table::AgreementFold`, `table::score`, `table::majority_floor` | E | 40·25·20·10 | **95** | P1, §14.1 |  |
| TABLE-SUPPORT | support: where the points lie | `table::support`, `table::SupportFold` | E | 40·25·8·10 | **83** | ext of §4.1 |  |
| TABLE-KEEP | what a fold keeps, declared | `table::Keep`, `table::Filter`, `table::Role`, `table::Form`, `table::Outcome` | B | 24·25·20·15 | **84** | ext of §4.3 | Misra & Gries 1982; Agarwal et al. 2012 |

=== §5.3 make

### 5.3 make: 25 capabilities, mean CDS 91.6

| Code | Capability | Rust entry (`fastwsp::make::`…) | Class | G·K·C·S | CDS | NB | Credit |
|---|---|---|:-:|:-:|--:|---|---|
| BUILD-STEP | step on an integer form | `build::step` | E | 40·25·20·10 | **95** | §3.1 | Gross 2026 |
| BUILD-MCCULLOCH-PITTS | AND, OR, NOT, XOR | `build::conj`, `build::disj`, `build::neg`, `build::xor` | E | 40·25·20·10 | **95** | §3.2 | McCulloch & Pitts 1943; Minsky & Papert 1969 |
| BUILD-PARITY | parity with n units | `build::parity` | E | 40·25·20·10 | **95** | §3.3 | Rumelhart, Hinton & Williams 1986 |
| BUILD-PRIORITY | priority weights and priority layer | `build::priority`, `build::priority_layer` | E | 40·25·20·10 | **95** | §3.4 |  |
| BUILD-DECISION-LIST | rule-list compiler | `build::compile_rules` | E | 40·25·15·10 | **90** | §3.5 | Rivest 1987 |
| BUILD-PIECEWISE | piecewise-linear curves | `build::curve` | E | 40·25·20·10 | **95** | §3.6 | Wang & Sun 2005; Arora, Basu, Mianjy & Mukherjee 2018 |
| BUILD-SOFT-STEP | saturating soft steps | `build::soft_step` | B | 24·25·20·10 | **79** | §3.7 |  |
| BUILD-SYMMETRIC | symmetric-function compiler | `build::compile_symmetric` | E | 40·25·20·10 | **95** | ext of §3.3, §3.6 |  |
| BUILD-TRUTH-TABLE | truth-table compiler | `build::compile_truth_table` | E | 40·25·8·10 | **83** | ext of §3.2, §13.3 |  |
| BUILD-RECIPE | recipes: networks written by code | `build::Recipe`, `build::realize` | E | 40·25·15·10 | **90** | §9.2 | Takehi, Teoh, Zhang & Khattab 2026 |
| GROW-SILENT-UNIT | wider: a unit nobody listens to | `grow::add_silent_unit` | E | 40·25·20·15 | **100** | §6.1 |  |
| GROW-NET2WIDER | wider: a unit split in two | `grow::split_unit` | E | 40·25·20·15 | **100** | §6.2 | Chen, Goodfellow & Shlens 2015 |
| GROW-NET2DEEPER | deeper with ReLU | `grow::add_identity_layer` | E | 40·25·20·15 | **100** | §6.3 | Chen, Goodfellow & Shlens 2015 |
| GROW-DEEPER-TANH | deeper with tanh | `grow::add_near_identity_layer` | B | 24·25·20·15 | **84** | §6.4 |  |
| GROW-SILENT-INPUT | an input nobody listens to | `grow::add_silent_input` | E | 40·25·20·15 | **100** | ext of §6.1 |  |
| DATA-RULE-TABLE | rule tables with reference networks | `data::from_rule`, `data::from_rules` | E | 40·25·8·10 | **83** | §4.1 |  |
| DATA-OBSERVED-TABLE | observed tables with their ceiling and conflicts | `data::from_points`, `data::Observed`, `data::split_given`, `data::SplitGiven` | E | 40·25·15·10 | **90** | ext of §4.1 |  |
| DATA-COUNT-THEN-COMPILE | teaching by counting, then compiling | `data::ObservedFold`, `data::Lookup` | E | 40·25·15·10 | **90** | ext of §4.1 |  |
| DATA-EVERY-DRAW | every allowed parameter checked | `data::check_every_draw` | E | 40·18·8·5 | **71** | §4.1 |  |
| DATA-TWINS | relabelled and feature twins | `data::relabel_twin`, `data::feature_twin` | E | 40·25·20·10 | **95** | §4.2 | Ahmed 2026 |
| DATA-SPLIT | aim, select, report split | `data::split` | E | 40·25·20·10 | **95** | §4.3 |  |
| DATA-TABLE-BYTES | a table and its parts as ledger fields | `data::Table::bytes`, `data::Table::read`, `data::Split::bytes`, `data::Split::read`, `data::Observed::bytes`, `data::Observed::read`, `data::SplitGiven::bytes`, `data::SplitGiven::read` | E | 40·25·15·10 | **90** | ext of §4.1 |  |
| DATA-NAIVE-BAYES | multinomial naive Bayes, counted, then compiled to a network | `data::NaiveBayesFold` | B | 24·25·20·10 | **79** | ext of §4.1 | McCallum & Nigam 1998 |
| FAULT-VARAM | the four planted faults | `fault::plant` | E | 40·25·20·15 | **100** | P2 | Varam, Aminosharieh Najafi & Atienza 2026 |
| FAULT-INVISIBLE | invisibility check | `fault::is_invisible` | E | 40·25·20·15 | **100** | §15.1 |  |

=== §5.4 know

### 5.4 know: 15 capabilities, mean CDS 87.3

| Code | Capability | Rust entry (`fastwsp::know::`…) | Class | G·K·C·S | CDS | NB | Credit |
|---|---|---|:-:|:-:|--:|---|---|
| BOUND-INTERVAL | interval propagation | `bound::interval` | C | 32·25·20·10 | **87** | ext of §9.4 | Moore 1966; Gowal et al. 2018 |
| BOUND-LINEAR-RELAXATION | linear relaxation, back-substituted | `bound::linear` | C | 32·25·15·10 | **82** | ext of §9.4 | Weng et al. 2018; Wong & Kolter 2018; Zhang et al. 2018; Singh et al. 2019 |
| BOUND-BRANCH-AND-BOUND | complete bound by branch and bound | `bound::complete`, `bound::query`, `bound::verify` | E | 40·25·8·10 | **83** | ext of §4.1 | Land & Doig 1960; Bunel et al. 2018 |
| BOUND-SAFE-DECISION | decision safety under rounding | `bound::decision_safe` | C | 32·25·20·10 | **87** | §9.4 | Ahmed 2026 |
| BOUND-UNIT-STATUS | unit status: dead, active, unstable | `bound::unit_status` | C | 32·25·20·10 | **87** | ext of §6.1 | Katz et al. 2017; Tjeng, Xiao & Tedrake 2019 |
| READ-DECISION-LIST | the form of a reading | `read::RuleList` | E | 40·25·20·10 | **95** | §13.2 | Rivest 1987 |
| READ-GRADE | grader: agreement and size | `read::grade` | E | 40·25·8·10 | **83** | §13.3 |  |
| READ-STRUCTURE | structure reader | `read::by_structure` | E | 40·25·8·5 | **78** | §13.4 |  |
| READ-POSITION | position reader (the control) | `read::by_position` | E | 40·25·20·0 | **85** | §13.4 |  |
| READ-GENERAL | general reader | `read::general`, `read::smallest` | B | 24·18·8·10 | **60** | ext of P4 |  |
| SHRINK-DEAD | remove dead units | `shrink::drop_dead` | C | 32·25·20·10 | **87** | ext of §6.1 |  |
| SHRINK-MERGE | merge proportional duplicates | `shrink::merge_duplicates` | E | 40·25·15·15 | **95** | ext of §6.2, §2.2 | Chen, Goodfellow & Shlens 2015, run backwards |
| SHRINK-SILENT | remove units nobody listens to | `shrink::drop_unheard` | E | 40·25·20·15 | **100** | ext of §6.1 |  |
| SHRINK-IDENTITY | remove identity layers | `shrink::drop_identity_layers` | E | 40·25·20·15 | **100** | ext of §6.3 | Chen, Goodfellow & Shlens 2015, run backwards |
| SHRINK-UNHEARD-INPUT | remove an input nobody listens to | `shrink::drop_unheard_input` | E | 40·25·20·15 | **100** | ext of §6.1 |  |

=== §5.5 measure
### 5.5 measure: 32 capabilities, mean CDS 90.8

| Code | Capability | Rust entry (`fastwsp::measure::`…) | Class | G·K·C·S | CDS | NB | Credit |
|---|---|---|:-:|:-:|--:|---|---|
| ORACLE-BUDGET | budget | `oracle::Budget` | E | 40·25·20·15 | **100** | §11.1 |  |
| ORACLE-FREE-GATES | free gates | `oracle::Aim::evaluate` | E | 40·25·20·15 | **100** | §11.1, §7.3 | Gross 2026 |
| ORACLE-HOST | evaluate, keeps, report | `oracle::Aim::evaluate`, `oracle::Host::offer`, `oracle::Host::score`, `oracle::Host::keeps`, `oracle::Host::report`, `oracle::Host::record` | E | 40·25·20·10 | **95** | §11.2 |  |
| ORACLE-BATCH | fresh batches with replacement | `oracle::Batch`, `oracle::Batch::draw` | S | 12·10·20·15 | **57** | §11.1, §11.2 | Varam, Aminosharieh Najafi & Atienza 2026 |
| ORACLE-RESCORE | two modes, exact re-score | `oracle::rescore_exact` | E | 40·25·20·10 | **95** | §11.3 |  |
| ORACLE-RUN-BYTES | an arm's run as ledger fields | `oracle::Run::bytes`, `oracle::Run::read` | E | 40·25·20·15 | **100** | ext of §12.2 |  |
| STAT-STANDARD-ERROR | standard error and paired SE | `stat::se`, `stat::se_paired`, `stat::se_variance`, `stat::se_paired_variance` | E | 40·25·20·15 | **100** | §8.1 |  |
| STAT-OPTIMIZERS-CURSE | false gain from choosing | `stat::selection_gain` | S | 12·10·15·15 | **52** | §8.2 | Smith & Winkler 2006 |
| STAT-OFFER | offer and choice | `stat::offer`, `stat::random_pick`, `stat::random_pick_cases` | E | 40·25·20·15 | **100** | §8.3 |  |
| STAT-WIDTH-DEPTH | width against depth | `stat::width`, `stat::depth` | E | 40·25·20·15 | **100** | §8.4 |  |
| STAT-GAINS | four gains | `stat::gains`, `stat::Gains` | E | 40·25·20·15 | **100** | §12.2 |  |
| STAT-PREREGISTERED | success rules fixed before a run | `stat::SuccessRule`, `stat::judge` | E | 40·25·20·10 | **95** | §14.3 | Varam, Aminosharieh Najafi & Atienza 2026 |
| STAT-SELECTIVE | coverage and risk of a classifier that may abstain | `stat::selective`, `stat::Selective`, `stat::SelectiveFold`, `stat::selective_paired`, `stat::SelectivePairedFold` | E | 40·25·20·15 | **100** | ext of §8.1 | Chow 1970; El-Yaniv & Wiener 2010 |
| STAT-SELECTIVE-LEAN | the lean of a classifier that may abstain, and answers that never came | `stat::selective_lean`, `stat::SelectiveLean`, `stat::SelectiveLeanFold`, `stat::selective_lean_paired`, `stat::SelectiveLeanPaired`, `stat::Reply`, `stat::reply` | E | 40·25·20·10 | **95** | ext of §8.1 | Chow 1957; Chow 1970; LeCun et al. 1990; El-Yaniv & Wiener 2010 |
| STAT-TWO-WAY-ANOVA | the two-way analysis of variance, one value a cell | `stat::two_way`, `stat::TwoWay`, `stat::TwoWayFold` | E | 40·25·20·15 | **100** | ext of §8.1 | Fisher 1925 |
| STAT-PERMUTATION-TEST | the permutation test within blocks, dealt and judged without a call | `stat::Permutations`, `stat::PValue` | S | 12·10·15·15 | **52** | ext of §8.1 | Phipson & Smyth 2010 |
| STAT-COHEN-KAPPA | two coders' agreement beyond chance, each coder's own distribution | `stat::inter_coder`, `stat::InterCoder`, `stat::InterCoderFold` | E | 40·25·20·15 | **100** | ext of §8.1 | Cohen 1960; Artstein & Poesio 2008 |
| STAT-SCOTT-PI | two coders' agreement beyond chance, one distribution for both | `stat::inter_coder`, `stat::InterCoder`, `stat::InterCoderFold` | E | 40·25·20·15 | **100** | ext of §8.1 | Scott 1955; Artstein & Poesio 2008 |
| STAT-PK | Pk: a segmentation against a reference, by a probe of k units | `stat::segment_probes`, `stat::SegmentProbes` | E | 40·25·20·15 | **100** | ext of §8.1 | Pevzner & Hearst 2002 |
| STAT-WINDOWDIFF | WindowDiff: boundaries counted against a reference's in a probe of k units | `stat::segment_probes`, `stat::SegmentProbes` | E | 40·25·20·15 | **100** | ext of §8.1 | Pevzner & Hearst 2002 |
| STAT-INFORMATION-GAIN | information gain, chosen exactly, a tie given whole | `stat::information_gain`, `stat::split_gain`, `stat::InformationGain`, `stat::choose`, `stat::Choice`, `stat::ChoiceFold` | C | 32·25·15·10 | **82** | ext of §8.1 | Shannon 1948; Quinlan 1986 |
| STAT-MCNEMAR | the exact McNemar test, exact where it fits and always enclosed | `stat::mcnemar`, `stat::McNemar` | C | 32·25·20·10 | **87** | ext of §8.1 | Fagerland, Lydersen & Laake 2013 |
| STAT-MCNEMAR-MID-P | the McNemar test's mid-p, exact where it fits and always enclosed | `stat::mcnemar`, `stat::McNemar` | C | 32·25·20·10 | **87** | ext of §8.1 | Fagerland, Lydersen & Laake 2013 |
| RANK-BM25 | BM25 relevance in fixed point, from a collection folded by its counts | `rank::Collection` | B | 24·25·20·10 | **79** | ext of §4.1 | Robertson & Zaragoza 2009 |
| RANK-PAGERANK | personalised PageRank's top k, its order proved or given as groups | `rank::pagerank`, `rank::PageRank` | C | 32·25·15·10 | **82** | ext of §9.4 | Page, Brin, Motwani & Winograd 1998; Brin & Page 1998; Haveliwala 2002 |
| RANK-PRECISION-AT-K | the share of a ranking's first k places that hold a relevant document | `rank::precision_at_k` | E | 40·25·20·10 | **95** | ext of §8.1 | Harman 1994; NIST 2007 |
| RANK-AVERAGE-PRECISION | average precision, exact where it fits and always enclosed | `rank::average_precision`, `rank::AveragePrecision` | C | 32·25·20·10 | **87** | ext of §8.1 | Harman 1994; NIST 2007 |
| RANK-DCG | cumulated gain, and discounted cumulated gain enclosed | `rank::cumulated_gain`, `rank::discounted_cumulated_gain` | C | 32·25·20·10 | **87** | ext of §8.1 | Järvelin & Kekäläinen 2000; Järvelin & Kekäläinen 2002 |
| RANK-NDCG | cumulated gains over the ideal's, from a recall base | `rank::normalized_cumulated_gain`, `rank::normalized_discounted_cumulated_gain` | C | 32·25·20·10 | **87** | ext of §8.1 | Järvelin & Kekäläinen 2002 |
| LEDGER-HASH-CHAIN | append-only chained record | `ledger::Ledger::append`, `ledger::Chain`, `ledger::Record`, `ledger::sha256`, `ledger::first_break` | E | 40·25·20·15 | **100** | §15.2 | Haber & Stornetta 1991 |
| LEDGER-REPLAY | replay to identical bytes | `ledger::replay`, `ledger::Session` | E | 40·25·20·10 | **95** | §15.2 |  |
| RANK-COLLECTION-BYTES | a collection's counts as ledger fields | `rank::Collection::bytes`, `rank::Collection::read` | E | 40·25·20·10 | **95** | ext of §4.1 |  |

=== §5.6 search
### 5.6 search: 12 capabilities, mean CDS 74.6

| Code | Capability | Rust entry (`fastwsp::search::`…) | Class | G·K·C·S | CDS | NB | Credit |
|---|---|---|:-:|:-:|--:|---|---|
| ARM-NO-EDIT | no edit | `arm::no_edit` | E | 40·25·20·10 | **95** | §12.1 |  |
| ARM-REFERENCE | reference repair | `arm::reference` | E | 40·25·20·10 | **95** | §12.1 |  |
| ARM-PLACEBO | placebo | `arm::placebo` | S | 12·10·15·10 | **47** | §12.1, §8.5 | Varam, Aminosharieh Najafi & Atienza 2026 |
| ARM-RANDOM-SEARCH | random search under a budget | `arm::random_search` | S | 12·10·15·10 | **47** | §12.1, §8.5 | Anderson 1953; Brooks 1958 |
| ARM-MAJORITY | majority floor | `arm::majority` | E | 40·25·20·10 | **95** | §14.1 |  |
| ARM-TRAINED | trained arm (optional) | `arm::trained` | S | 12·10·15·10 | **47** | §14.1, §14.5 |  |
| REPAIR-VISIBLE | visible faults by structure | `repair::visible` | C | 32·18·8·5 | **63** | ext of P2 |  |
| REPAIR-INVISIBLE | invisible faults by class enumeration | `repair::invisible`, `repair::invisible_candidates` | C | 32·18·8·10 | **68** | ext of P2, §12 |  |
| REPAIR-BY-READING | repair guided by a reading | `repair::from_reading` | C | 32·18·8·5 | **63** | ext of §15.1 |  |
| REPAIR-PERCEPTRON | the perceptron, as edits from any one-layer linear network | `repair::perceptron`, `repair::Learned`, `repair::Mistake`, `repair::averaged_perceptron` | E | 40·25·15·10 | **90** | ext of §12 | Collins 2002 |
| REPAIR-WINNOW | Winnow, its weights exact, as a two-output network | `repair::winnow`, `repair::Winnow` | E | 40·25·15·10 | **90** | ext of §12 | Littlestone 1988 |
| CHOOSE-BEST-OF-K | choose among k candidates | `choose::pick` | E | 40·25·20·10 | **95** | P6, §8.3 |  |

=== §5.7 host
### 5.7 host: 8 capabilities, mean CDS 48.8

| Code | Capability | Rust entry (`fastwsp::host::`…) | Class | G·K·C·S | CDS | NB | Credit |
|---|---|---|:-:|:-:|--:|---|---|
| TASK-PROBLEMS | problems P1-P6 as typed values | `task::Task` | E | 40·25·20·10 | **95** | §5 |  |
| PROTOCOL-RUN | arms x controls x repeats | `protocol::plan`, `protocol::judge` | E | 40·25·15·10 | **90** | §14.1, §14.2 | Gross 2026 |
| SOCKET-PROGRAMMER | the programmer interface | `socket::Session`, `socket::Setting` | O | 0·25·0·10 | **35** | §1.3 | Takehi, Teoh, Zhang & Khattab 2026 |
| SOCKET-ZERO-FEEDBACK | zero-feedback programmer (B = 0) | `socket::Setting::Once` | O | 0·25·0·10 | **35** | §1.5, §14.1 | Takehi, Teoh, Zhang & Khattab 2026 |
| SOCKET-BUDGETED | budgeted programmer (B > 0) | `socket::Setting::Budgeted` | O | 0·25·0·10 | **35** | §14.1 |  |
| SOCKET-RECIPE | recipe programmer | `socket::Setting::Recipe` | O | 0·25·0·5 | **30** | §9.2, §14.5 | Takehi, Teoh, Zhang & Khattab 2026 |
| SOCKET-READER | reader programmer with controls | `socket::Reader` | O | 0·25·0·10 | **35** | P4, §13 | Ahmed 2026 |
| SOCKET-HEALTHY | healthy-network control | `socket::Setting::Healthy` | O | 0·25·0·10 | **35** | P5, §12.3 | Varam, Aminosharieh Najafi & Atienza 2026; Takehi, Teoh, Zhang & Khattab 2026 |

### 5.8 From deterministic to open

These are the same 148 capabilities, ordered by CDS.

- **Law (81)**
  - **100:** SEED-STREAMS, NET-VALUE, TEXT-GRAMMAR, TEXT-LENGTH, EDIT-PROGRAM, EDIT-DIFF, EDIT-PROJECT, GATE-VALIDITY, LEX-SPLIT, LEX-HASHING, COUNT-PARAMS, COUNT-EDIT, COUNT-SIGNATURE, SYM-PERMUTE, GROW-SILENT-UNIT, GROW-NET2WIDER, GROW-NET2DEEPER, GROW-SILENT-INPUT, FAULT-VARAM, FAULT-INVISIBLE, SHRINK-SILENT, SHRINK-IDENTITY, SHRINK-UNHEARD-INPUT, ORACLE-BUDGET, ORACLE-FREE-GATES, ORACLE-RUN-BYTES, STAT-STANDARD-ERROR, STAT-OFFER, STAT-WIDTH-DEPTH, STAT-GAINS, STAT-SELECTIVE, STAT-TWO-WAY-ANOVA, STAT-COHEN-KAPPA, STAT-SCOTT-PI, STAT-PK, STAT-WINDOWDIFF, LEDGER-HASH-CHAIN
  - **95:** NUM-RATIONAL, NUM-COS-FIXED, NET-FORWARD, NET-REJECT-OPTION, NET-SCALED, GATE-SPOT-CHECK, BLOCK-VALUE, LEX-TEXTTILING, LEX-TEXTTILING-DEPTH, GRAPH-ROWS, BITS-SET, SPAN-UNITS, SPAN-NEST, LEX-FOLD-BYTES, GRAPH-ROWS-BYTES, SCAN-TRIE, SCAN-AHO-CORASICK, SYM-RESCALE, SYM-SIGN-FLIP, SYM-CANONICAL, SYM-COPY, TABLE-AGREEMENT, BUILD-STEP, BUILD-MCCULLOCH-PITTS, BUILD-PARITY, BUILD-PRIORITY, BUILD-PIECEWISE, BUILD-SYMMETRIC, DATA-TWINS, DATA-SPLIT, READ-DECISION-LIST, SHRINK-MERGE, ORACLE-HOST, ORACLE-RESCORE, STAT-PREREGISTERED, STAT-SELECTIVE-LEAN, RANK-PRECISION-AT-K, LEDGER-REPLAY, RANK-COLLECTION-BYTES, ARM-NO-EDIT, ARM-REFERENCE, ARM-MAJORITY, CHOOSE-BEST-OF-K, TASK-PROBLEMS
- **Proof (43)**
  - **92:** COUNT-ROUNDING
  - **90:** LEX-PORTER, SPAN-COVER, COUNT-COMPILED, BUILD-DECISION-LIST, BUILD-RECIPE, DATA-OBSERVED-TABLE, DATA-COUNT-THEN-COMPILE, DATA-TABLE-BYTES, REPAIR-PERCEPTRON, REPAIR-WINNOW, PROTOCOL-RUN
  - **88:** LP-SIMPLEX
  - **87:** NUM-INTERVAL, LEX-PUNKT, LEX-DUNNING, LEX-PUNKT-TOKEN, VEC-INT8, BOUND-INTERVAL, BOUND-SAFE-DECISION, BOUND-UNIT-STATUS, SHRINK-DEAD, STAT-MCNEMAR, STAT-MCNEMAR-MID-P, RANK-AVERAGE-PRECISION, RANK-DCG, RANK-NDCG
  - **85:** READ-POSITION
  - **84:** TABLE-KEEP, GROW-DEEPER-TANH
  - **83:** LP-STRICT, ALIGN-EDIT, ALIGN-DIFF, TABLE-EXHAUSTIVE, TABLE-SUPPORT, BUILD-TRUTH-TABLE, DATA-RULE-TABLE, BOUND-BRANCH-AND-BOUND, READ-GRADE
  - **82:** GRAPH-PROPAGATE, BOUND-LINEAR-RELAXATION, STAT-INFORMATION-GAIN, RANK-PAGERANK
- **Bound (12)**
  - **79:** NUM-LOG2-FIXED, BUILD-SOFT-STEP, DATA-NAIVE-BAYES, RANK-BM25
  - **78:** READ-STRUCTURE
  - **76:** TABLE-SAME-FUNCTION
  - **71:** DATA-EVERY-DRAW
  - **68:** NUM-FLOAT, REPAIR-INVISIBLE
  - **63:** REPAIR-VISIBLE, REPAIR-BY-READING
  - **60:** READ-GENERAL
- **Trial (6)**
  - **57:** ORACLE-BATCH
  - **52:** STAT-OPTIMIZERS-CURSE, STAT-PERMUTATION-TEST
  - **47:** ARM-PLACEBO, ARM-RANDOM-SEARCH, ARM-TRAINED
- **Frontier (6)**
  - **35:** SOCKET-PROGRAMMER, SOCKET-ZERO-FEEDBACK, SOCKET-BUDGETED, SOCKET-READER, SOCKET-HEALTHY
  - **30:** SOCKET-RECIPE

The tanh capabilities (BUILD-SOFT-STEP, GROW-DEEPER-TANH) are the only ones in make that fall below Proof. That is the notebook's own finding: a tanh rule holds "up to such a margin, not exactly" (NB §3.7), and a tanh network "can be deepened only approximately" (NB §6.4).

### 5.9 How the capabilities rest on one another

Four relations join the capabilities, and they are kept apart. Parnas separates the first from a call: D. L. Parnas,
"Designing software for ease of extension and contraction", Proc. 3rd ICSE (1978), p. 268.
- **Rests on.** A rests on B when A's law cites B's, so a wrong B could make A wrong. This is what Parnas calls
  *uses*, and a call need not be it: the protocol calls an arm and records what it returns, and is right whatever
  the arm does.
- **Carries.** A carries B when A's code holds or passes on B's types, values or calls without relying on B's law: a
  rational held, a seed passed on, a size read, a record kept as it came.
- **Checked by.** A is checked by B when a second party confirms one of A's outputs by running B, as A's check (K,
  §4.1) says: a grown network by TABLE-SAME-FUNCTION, a canonical form by the three symmetries. It is not in A's code
  at all.
- **Reaches.** What A's code reaches, measured by `tools/deps.py` (§5): rests-on and carries together.

Each capability declares the first three in the registry, as the codes of the others in index order: Rust's
`rests_on`, `carries` and `checked_by`, Python's attributes of the same names, and JavaScript's `restsOn`, `carries`
and `checkedBy`. The CSV has them as columns, with the level. They keep these laws, each held by a test:
- **T1, layers.** Nothing rests on or carries a capability of a later stratum (`lib/rust/tests/registry.rs`), and no
  capability's code reaches one (`tests/test_deps.py`).
- **T2, no loop.** Rests-on has no loop. What the code reaches has one, NUM-FLOAT with NET-VALUE and NET-FORWARD
  (§5); the network carries float mode's number, `Float`, and NUM-FLOAT's bound rests on the network, so rests-on has
  none.
- **T3, guarantees compose.** A guarantee is no stronger than one it rests on, except along edges the test names,
  each with the reason it holds: five folds rest only on TABLE-KEEP's exact keeps; the host's score on ORACLE-BATCH's
  batch is exact, though the seed picks the batch; replay needs the batches reproducible from the seed, not exact;
  and the information gain's order is certified on NUM-LOG2-FIXED's logarithms, whose stated error it encloses, an
  order read only where the ends are apart.
- **T4, costs compose.** A cost law is no cheaper than one it rests on, except along edges the test names, each with
  its reason: most call the costlier capability on a table, domain or recipe they already hold, at one pass a point.
- **T5, scope composes.** A scope is no wider than one it rests on, except over NUM-RATIONAL, whose refusal of tanh
  no capability meets because none computes a tanh in rationals, and along edges the test names: SYM-COPY rescales
  ReLU units only and flips tanh units only, and READ-GENERAL synthesizes a reading where the structure reader reads
  nothing.
- **T6, every reach declared.** Each capability that A's code reaches is one A rests on or carries, and each one A
  carries is one its code reaches (`tests/test_deps.py`).
- **T7, no checker trusts what it checks.** No capability rests on one it checks, directly or through others.

Without a loop, rests-on gives each capability a level, as Parnas defines levels (p. 269): level 0 rests on nothing,
and level i on something of level i − 1 and nothing higher. The tree is rests-on less every edge that a longer path
implies. For a relation without loops it is unique, the transitive reduction: A. V. Aho, M. R. Garey and J. D.
Ullman, "The transitive reduction of a directed graph", SIAM J. Comput. 1(2) (1972), Theorem 1, p. 132.
`tools/cds.py` computes both from the registry, for this section and for the `registry` module's page on docs.rs.

[FASTWSP-SCAFFOLD.ipynb](FASTWSP-SCAFFOLD.ipynb) runs these laws through the installed package (0.8.8). It covers T1,
T2, T7, the tree, and T3 to T5 with each named exception and its reading, read from the registry. It also runs five
chains of the mathematics, each a law that holds two capabilities together and, where one exists, a broken part that
breaks it:
- a reduced rational, then the canonical form unchanged by each move alone, while a relu unit rescaled by −2 is
  refused;
- interval enclosure, then the dead units dropped with the function kept on the box, while the unstable unit dropped
  by hand changes it;
- the four grow moves, each undone by its shrink move, text for text;
- XOR as parity of two bits, and parity as the symmetric function s mod 2;
- the fold law on two folds.

Each law names the test that holds it in the gate, and `tests/test_notebook.py` holds that each named test exists.

The 148 capabilities declare 339 edges they rest on, 201 of them in the tree; 117 they carry; and 48 to a capability that checks them. They fall into 8 levels.

- **Level 0 (21):** NUM-RATIONAL, NUM-LOG2-FIXED, NUM-COS-FIXED, SEED-STREAMS, LEX-SPLIT, LEX-PORTER, LEX-HASHING, BITS-SET, SPAN-UNITS, SPAN-COVER, SPAN-NEST, SCAN-TRIE, COUNT-PARAMS, TABLE-KEEP, ORACLE-BUDGET, LEDGER-HASH-CHAIN, RANK-COLLECTION-BYTES, SOCKET-ZERO-FEEDBACK, SOCKET-BUDGETED, SOCKET-RECIPE, SOCKET-HEALTHY
- **Level 1 (29):** NUM-INTERVAL, NET-VALUE, BLOCK-VALUE, LEX-TEXTTILING, LEX-TEXTTILING-DEPTH, VEC-INT8, LP-SIMPLEX, GRAPH-ROWS, ALIGN-EDIT, LEX-FOLD-BYTES, SCAN-AHO-CORASICK, COUNT-COMPILED, COUNT-ROUNDING, DATA-SPLIT, READ-DECISION-LIST, ORACLE-BATCH, STAT-STANDARD-ERROR, STAT-OFFER, STAT-GAINS, STAT-PREREGISTERED, STAT-SELECTIVE, STAT-TWO-WAY-ANOVA, STAT-PERMUTATION-TEST, STAT-COHEN-KAPPA, STAT-SCOTT-PI, STAT-PK, STAT-WINDOWDIFF, RANK-BM25, RANK-PRECISION-AT-K
- **Level 2 (48):** NET-FORWARD, TEXT-GRAMMAR, LEX-PUNKT, LEX-DUNNING, LP-STRICT, GRAPH-PROPAGATE, ALIGN-DIFF, GRAPH-ROWS-BYTES, COUNT-EDIT, COUNT-SIGNATURE, SYM-PERMUTE, SYM-RESCALE, SYM-SIGN-FLIP, SYM-CANONICAL, BUILD-STEP, BUILD-MCCULLOCH-PITTS, BUILD-PARITY, BUILD-PRIORITY, BUILD-PIECEWISE, BUILD-SOFT-STEP, BUILD-SYMMETRIC, GROW-SILENT-UNIT, GROW-NET2WIDER, GROW-NET2DEEPER, GROW-DEEPER-TANH, GROW-SILENT-INPUT, DATA-OBSERVED-TABLE, DATA-COUNT-THEN-COMPILE, DATA-NAIVE-BAYES, FAULT-VARAM, FAULT-INVISIBLE, BOUND-INTERVAL, BOUND-LINEAR-RELAXATION, READ-STRUCTURE, READ-POSITION, SHRINK-MERGE, SHRINK-SILENT, SHRINK-IDENTITY, SHRINK-UNHEARD-INPUT, STAT-OPTIMIZERS-CURSE, STAT-WIDTH-DEPTH, STAT-INFORMATION-GAIN, STAT-MCNEMAR, STAT-MCNEMAR-MID-P, RANK-PAGERANK, RANK-AVERAGE-PRECISION, RANK-DCG, RANK-NDCG
- **Level 3 (20):** NUM-FLOAT, NET-REJECT-OPTION, NET-SCALED, TEXT-LENGTH, EDIT-PROGRAM, GATE-VALIDITY, GATE-SPOT-CHECK, LEX-PUNKT-TOKEN, SYM-COPY, TABLE-EXHAUSTIVE, TABLE-SAME-FUNCTION, TABLE-AGREEMENT, TABLE-SUPPORT, BUILD-DECISION-LIST, DATA-TABLE-BYTES, BOUND-BRANCH-AND-BOUND, BOUND-SAFE-DECISION, BOUND-UNIT-STATUS, READ-GRADE, ORACLE-RUN-BYTES
- **Level 4 (13):** EDIT-DIFF, EDIT-PROJECT, BUILD-TRUTH-TABLE, DATA-RULE-TABLE, DATA-EVERY-DRAW, SHRINK-DEAD, ORACLE-FREE-GATES, ORACLE-HOST, ORACLE-RESCORE, STAT-SELECTIVE-LEAN, REPAIR-VISIBLE, REPAIR-INVISIBLE, TASK-PROBLEMS
- **Level 5 (14):** BUILD-RECIPE, DATA-TWINS, READ-GENERAL, LEDGER-REPLAY, ARM-NO-EDIT, ARM-REFERENCE, ARM-PLACEBO, ARM-RANDOM-SEARCH, ARM-MAJORITY, ARM-TRAINED, REPAIR-BY-READING, REPAIR-PERCEPTRON, REPAIR-WINNOW, CHOOSE-BEST-OF-K
- **Level 6 (2):** PROTOCOL-RUN, SOCKET-PROGRAMMER
- **Level 7 (1):** SOCKET-READER

| Code | Level | Rests on: the tree | and through it | Carries | Checked by |
|---|--:|---|---|---|---|
| NUM-RATIONAL | 0 |  |  |  |  |
| NUM-INTERVAL | 1 | NUM-RATIONAL |  |  |  |
| NUM-FLOAT | 3 | NET-FORWARD | NUM-RATIONAL, NET-VALUE |  | NET-FORWARD |
| NUM-LOG2-FIXED | 0 |  |  | NUM-RATIONAL |  |
| NUM-COS-FIXED | 0 |  |  |  |  |
| SEED-STREAMS | 0 |  |  |  |  |
| NET-VALUE | 1 | NUM-RATIONAL, SEED-STREAMS |  | NUM-FLOAT |  |
| NET-FORWARD | 2 | NET-VALUE | NUM-RATIONAL | NUM-INTERVAL, NUM-FLOAT |  |
| NET-REJECT-OPTION | 3 | NET-FORWARD | NUM-RATIONAL, NET-VALUE | NUM-INTERVAL, NUM-FLOAT |  |
| NET-SCALED | 3 | NET-FORWARD | NUM-RATIONAL, NET-VALUE | NUM-FLOAT |  |
| TEXT-GRAMMAR | 2 | NET-VALUE | NUM-RATIONAL |  |  |
| TEXT-LENGTH | 3 | TEXT-GRAMMAR |  | NUM-RATIONAL, NET-VALUE | TEXT-GRAMMAR |
| EDIT-PROGRAM | 3 | TEXT-GRAMMAR | NET-VALUE | NUM-RATIONAL |  |
| EDIT-DIFF | 4 | EDIT-PROGRAM | NET-VALUE, TEXT-GRAMMAR | NUM-RATIONAL | EDIT-PROGRAM |
| EDIT-PROJECT | 4 | EDIT-PROGRAM | NUM-RATIONAL, NET-VALUE | TEXT-GRAMMAR | EDIT-PROGRAM |
| GATE-VALIDITY | 3 | TEXT-GRAMMAR | NUM-RATIONAL, NET-VALUE |  |  |
| GATE-SPOT-CHECK | 3 | NET-FORWARD | NET-VALUE | NUM-RATIONAL |  |
| BLOCK-VALUE | 1 | NUM-RATIONAL |  |  |  |
| LEX-SPLIT | 0 |  |  |  |  |
| LEX-PORTER | 0 |  |  |  |  |
| LEX-HASHING | 0 |  |  |  |  |
| LEX-TEXTTILING | 1 | NUM-COS-FIXED |  |  |  |
| LEX-TEXTTILING-DEPTH | 1 | NUM-RATIONAL |  |  |  |
| LEX-PUNKT | 2 | NUM-INTERVAL, NUM-LOG2-FIXED, LEX-SPLIT | NUM-RATIONAL |  |  |
| LEX-DUNNING | 2 | NUM-INTERVAL, NUM-LOG2-FIXED | NUM-RATIONAL |  |  |
| LEX-PUNKT-TOKEN | 3 | LEX-PUNKT, LEX-DUNNING | NUM-RATIONAL, LEX-SPLIT |  |  |
| VEC-INT8 | 1 | NUM-RATIONAL, NUM-COS-FIXED |  |  |  |
| LP-SIMPLEX | 1 | NUM-RATIONAL |  |  |  |
| LP-STRICT | 2 | LP-SIMPLEX | NUM-RATIONAL |  |  |
| GRAPH-ROWS | 1 | NUM-RATIONAL |  |  |  |
| GRAPH-PROPAGATE | 2 | GRAPH-ROWS | NUM-RATIONAL |  |  |
| BITS-SET | 0 |  |  |  |  |
| ALIGN-EDIT | 1 | NUM-RATIONAL |  |  |  |
| ALIGN-DIFF | 2 | ALIGN-EDIT |  |  |  |
| SPAN-UNITS | 0 |  |  |  |  |
| SPAN-COVER | 0 |  |  |  |  |
| SPAN-NEST | 0 |  |  | SPAN-COVER |  |
| LEX-FOLD-BYTES | 1 | NUM-RATIONAL, LEX-SPLIT |  | LEX-PUNKT, LEX-PUNKT-TOKEN |  |
| GRAPH-ROWS-BYTES | 2 | GRAPH-ROWS |  |  |  |
| SCAN-TRIE | 0 |  |  |  |  |
| SCAN-AHO-CORASICK | 1 | SCAN-TRIE |  |  |  |
| COUNT-PARAMS | 0 |  |  |  |  |
| COUNT-EDIT | 2 | NET-VALUE | NUM-RATIONAL |  |  |
| COUNT-COMPILED | 1 | COUNT-PARAMS |  |  |  |
| COUNT-SIGNATURE | 2 | NET-VALUE | NUM-RATIONAL |  |  |
| COUNT-ROUNDING | 1 | NUM-RATIONAL |  |  |  |
| SYM-PERMUTE | 2 | NET-VALUE |  | NUM-RATIONAL | TABLE-SAME-FUNCTION |
| SYM-RESCALE | 2 | NET-VALUE | NUM-RATIONAL |  | TABLE-SAME-FUNCTION |
| SYM-SIGN-FLIP | 2 | NET-VALUE | NUM-RATIONAL |  | TABLE-SAME-FUNCTION |
| SYM-CANONICAL | 2 | NET-VALUE | NUM-RATIONAL |  | SYM-PERMUTE, SYM-RESCALE, SYM-SIGN-FLIP |
| SYM-COPY | 3 | SYM-PERMUTE, SYM-RESCALE, SYM-SIGN-FLIP | NUM-RATIONAL, SEED-STREAMS, NET-VALUE |  | TABLE-SAME-FUNCTION |
| TABLE-EXHAUSTIVE | 3 | NET-FORWARD | NET-VALUE | NUM-RATIONAL |  |
| TABLE-SAME-FUNCTION | 3 | NET-FORWARD | NET-VALUE | NUM-RATIONAL | TABLE-EXHAUSTIVE |
| TABLE-AGREEMENT | 3 | NET-FORWARD, TEXT-GRAMMAR, BLOCK-VALUE, TABLE-KEEP | NUM-RATIONAL, NET-VALUE | NUM-FLOAT, TABLE-EXHAUSTIVE |  |
| TABLE-SUPPORT | 3 | NET-FORWARD, TEXT-GRAMMAR, TABLE-KEEP | NUM-RATIONAL, NET-VALUE |  |  |
| TABLE-KEEP | 0 |  |  |  |  |
| BUILD-STEP | 2 | NET-VALUE | NUM-RATIONAL |  | NET-FORWARD |
| BUILD-MCCULLOCH-PITTS | 2 | NET-VALUE | NUM-RATIONAL |  | TABLE-EXHAUSTIVE |
| BUILD-PARITY | 2 | NET-VALUE | NUM-RATIONAL |  | TABLE-EXHAUSTIVE |
| BUILD-PRIORITY | 2 | NET-VALUE | NUM-RATIONAL |  |  |
| BUILD-DECISION-LIST | 3 | BUILD-PRIORITY | NUM-RATIONAL, NET-VALUE | COUNT-COMPILED | TABLE-EXHAUSTIVE |
| BUILD-PIECEWISE | 2 | NET-VALUE | NUM-RATIONAL |  | NET-FORWARD |
| BUILD-SOFT-STEP | 2 | NET-VALUE | NUM-RATIONAL |  |  |
| BUILD-SYMMETRIC | 2 | NET-VALUE | NUM-RATIONAL |  | TABLE-EXHAUSTIVE |
| BUILD-TRUTH-TABLE | 4 | BUILD-DECISION-LIST | NUM-RATIONAL, NET-VALUE | COUNT-COMPILED | TABLE-EXHAUSTIVE |
| BUILD-RECIPE | 5 | BUILD-STEP, BUILD-MCCULLOCH-PITTS, BUILD-PARITY, BUILD-PIECEWISE, BUILD-SYMMETRIC, BUILD-TRUTH-TABLE | NUM-RATIONAL, NET-VALUE, BUILD-DECISION-LIST | COUNT-COMPILED |  |
| GROW-SILENT-UNIT | 2 | NET-VALUE |  | NUM-RATIONAL | TABLE-SAME-FUNCTION |
| GROW-NET2WIDER | 2 | NET-VALUE | NUM-RATIONAL |  | TABLE-SAME-FUNCTION |
| GROW-NET2DEEPER | 2 | NET-VALUE | NUM-RATIONAL |  | TABLE-SAME-FUNCTION |
| GROW-DEEPER-TANH | 2 | NET-VALUE | NUM-RATIONAL |  |  |
| GROW-SILENT-INPUT | 2 | NET-VALUE |  | NUM-RATIONAL | TABLE-SAME-FUNCTION |
| DATA-RULE-TABLE | 4 | NET-FORWARD, BUILD-PARITY, BUILD-DECISION-LIST, BUILD-PIECEWISE | NUM-RATIONAL, SEED-STREAMS, NET-VALUE | COUNT-COMPILED | TABLE-AGREEMENT |
| DATA-OBSERVED-TABLE | 2 | NET-VALUE | NUM-RATIONAL, SEED-STREAMS | TABLE-AGREEMENT, BUILD-DECISION-LIST, DATA-RULE-TABLE, DATA-SPLIT | TABLE-AGREEMENT |
| DATA-COUNT-THEN-COMPILE | 2 | NET-VALUE, BLOCK-VALUE, TABLE-KEEP | NUM-RATIONAL | TABLE-AGREEMENT, BUILD-DECISION-LIST |  |
| DATA-EVERY-DRAW | 4 | TABLE-AGREEMENT, BUILD-DECISION-LIST | NUM-RATIONAL, NET-FORWARD | COUNT-COMPILED, DATA-RULE-TABLE |  |
| DATA-TWINS | 5 | DATA-RULE-TABLE | NET-VALUE, NET-FORWARD | NUM-RATIONAL, BUILD-DECISION-LIST |  |
| DATA-SPLIT | 1 | SEED-STREAMS |  | NUM-RATIONAL, DATA-RULE-TABLE |  |
| DATA-TABLE-BYTES | 3 | TEXT-GRAMMAR, DATA-OBSERVED-TABLE | NUM-RATIONAL | NET-VALUE, TABLE-AGREEMENT, BUILD-DECISION-LIST, DATA-RULE-TABLE, DATA-SPLIT |  |
| DATA-NAIVE-BAYES | 2 | NUM-LOG2-FIXED, NET-VALUE | NUM-RATIONAL |  |  |
| FAULT-VARAM | 2 | NET-VALUE | NUM-RATIONAL |  |  |
| FAULT-INVISIBLE | 2 | NET-VALUE |  | NUM-RATIONAL, FAULT-VARAM |  |
| BOUND-INTERVAL | 2 | NUM-INTERVAL, NET-VALUE | NUM-RATIONAL |  |  |
| BOUND-LINEAR-RELAXATION | 2 | NUM-INTERVAL, NET-VALUE | NUM-RATIONAL | BOUND-INTERVAL |  |
| BOUND-BRANCH-AND-BOUND | 3 | NET-FORWARD, LP-SIMPLEX | NUM-RATIONAL, NET-VALUE | BOUND-INTERVAL |  |
| BOUND-SAFE-DECISION | 3 | NUM-INTERVAL, NET-FORWARD | NUM-RATIONAL, NET-VALUE | BOUND-INTERVAL |  |
| BOUND-UNIT-STATUS | 3 | BOUND-INTERVAL | NET-VALUE | NUM-RATIONAL |  |
| READ-DECISION-LIST | 1 | NUM-RATIONAL |  | TABLE-AGREEMENT, BUILD-DECISION-LIST |  |
| READ-GRADE | 3 | NET-FORWARD, READ-DECISION-LIST | NUM-RATIONAL, NET-VALUE |  |  |
| READ-STRUCTURE | 2 | NET-VALUE, READ-DECISION-LIST | NUM-RATIONAL | BUILD-DECISION-LIST | READ-GRADE |
| READ-POSITION | 2 | NET-VALUE, READ-DECISION-LIST | NUM-RATIONAL | BUILD-DECISION-LIST | READ-GRADE |
| READ-GENERAL | 5 | NET-FORWARD, READ-STRUCTURE, SHRINK-DEAD, SHRINK-MERGE, SHRINK-SILENT, SHRINK-IDENTITY | NUM-RATIONAL, NET-VALUE, READ-DECISION-LIST | BUILD-DECISION-LIST | READ-GRADE |
| SHRINK-DEAD | 4 | BOUND-UNIT-STATUS | NET-VALUE | NUM-RATIONAL, BOUND-INTERVAL | TABLE-SAME-FUNCTION |
| SHRINK-MERGE | 2 | NET-VALUE | NUM-RATIONAL |  | TABLE-SAME-FUNCTION |
| SHRINK-SILENT | 2 | NET-VALUE |  | NUM-RATIONAL | TABLE-SAME-FUNCTION |
| SHRINK-IDENTITY | 2 | NET-VALUE | NUM-RATIONAL |  | TABLE-SAME-FUNCTION |
| SHRINK-UNHEARD-INPUT | 2 | NET-VALUE |  | NUM-RATIONAL | TABLE-SAME-FUNCTION |
| ORACLE-BUDGET | 0 |  |  |  |  |
| ORACLE-FREE-GATES | 4 | GATE-VALIDITY |  | NUM-RATIONAL, ORACLE-HOST |  |
| ORACLE-HOST | 4 | GATE-VALIDITY, COUNT-PARAMS, TABLE-AGREEMENT, ORACLE-BATCH | SEED-STREAMS, NET-VALUE | NUM-RATIONAL, NET-FORWARD, TABLE-EXHAUSTIVE, DATA-RULE-TABLE, DATA-SPLIT, ORACLE-BUDGET |  |
| ORACLE-BATCH | 1 | SEED-STREAMS |  |  | STAT-STANDARD-ERROR |
| ORACLE-RESCORE | 4 | TABLE-AGREEMENT |  | NUM-RATIONAL, NET-VALUE, NET-FORWARD |  |
| ORACLE-RUN-BYTES | 3 | TEXT-GRAMMAR |  | NUM-RATIONAL, NET-VALUE, ORACLE-HOST |  |
| STAT-STANDARD-ERROR | 1 | NUM-RATIONAL |  |  |  |
| STAT-OPTIMIZERS-CURSE | 2 | SEED-STREAMS, STAT-STANDARD-ERROR | NUM-RATIONAL |  | STAT-STANDARD-ERROR |
| STAT-OFFER | 1 | NUM-RATIONAL |  |  |  |
| STAT-WIDTH-DEPTH | 2 | STAT-OFFER | NUM-RATIONAL |  |  |
| STAT-GAINS | 1 | NUM-RATIONAL |  | ORACLE-HOST |  |
| STAT-PREREGISTERED | 1 | NUM-RATIONAL, LEDGER-HASH-CHAIN |  |  |  |
| STAT-SELECTIVE | 1 | NUM-RATIONAL, TABLE-KEEP |  |  |  |
| STAT-SELECTIVE-LEAN | 4 | NET-REJECT-OPTION, TABLE-KEEP | NUM-RATIONAL, NET-FORWARD | NET-VALUE |  |
| STAT-TWO-WAY-ANOVA | 1 | NUM-RATIONAL |  |  |  |
| STAT-PERMUTATION-TEST | 1 | NUM-RATIONAL, SEED-STREAMS |  |  | STAT-STANDARD-ERROR |
| STAT-COHEN-KAPPA | 1 | NUM-RATIONAL |  |  |  |
| STAT-SCOTT-PI | 1 | NUM-RATIONAL |  |  |  |
| STAT-PK | 1 | NUM-RATIONAL |  |  |  |
| STAT-WINDOWDIFF | 1 | NUM-RATIONAL |  |  |  |
| STAT-INFORMATION-GAIN | 2 | NUM-INTERVAL, NUM-LOG2-FIXED | NUM-RATIONAL |  |  |
| STAT-MCNEMAR | 2 | NUM-INTERVAL | NUM-RATIONAL |  |  |
| STAT-MCNEMAR-MID-P | 2 | NUM-INTERVAL | NUM-RATIONAL |  |  |
| RANK-BM25 | 1 | NUM-RATIONAL, NUM-LOG2-FIXED |  |  |  |
| RANK-PAGERANK | 2 | NUM-INTERVAL, GRAPH-ROWS | NUM-RATIONAL |  |  |
| RANK-PRECISION-AT-K | 1 | NUM-RATIONAL |  |  |  |
| RANK-AVERAGE-PRECISION | 2 | NUM-INTERVAL | NUM-RATIONAL |  |  |
| RANK-DCG | 2 | NUM-INTERVAL, NUM-LOG2-FIXED | NUM-RATIONAL |  |  |
| RANK-NDCG | 2 | NUM-INTERVAL, NUM-LOG2-FIXED | NUM-RATIONAL |  |  |
| LEDGER-HASH-CHAIN | 0 |  |  |  |  |
| LEDGER-REPLAY | 5 | DATA-RULE-TABLE, DATA-SPLIT, ORACLE-HOST, STAT-PREREGISTERED | GATE-VALIDITY, ORACLE-BATCH, LEDGER-HASH-CHAIN | NUM-RATIONAL, SEED-STREAMS, NET-FORWARD, ORACLE-BUDGET |  |
| RANK-COLLECTION-BYTES | 0 |  |  | RANK-BM25 |  |
| ARM-NO-EDIT | 5 | ORACLE-HOST |  | NUM-RATIONAL, NET-VALUE |  |
| ARM-REFERENCE | 5 | ORACLE-HOST | NET-VALUE | NUM-RATIONAL |  |
| ARM-PLACEBO | 5 | ORACLE-HOST | SEED-STREAMS, NET-VALUE | NUM-RATIONAL | STAT-STANDARD-ERROR |
| ARM-RANDOM-SEARCH | 5 | ORACLE-HOST | SEED-STREAMS, NET-VALUE, GATE-VALIDITY | NUM-RATIONAL | STAT-STANDARD-ERROR |
| ARM-MAJORITY | 5 | ORACLE-HOST | NET-VALUE | NUM-RATIONAL |  |
| ARM-TRAINED | 5 | NUM-FLOAT, ORACLE-HOST | NUM-RATIONAL, SEED-STREAMS, NET-VALUE | DATA-RULE-TABLE | STAT-STANDARD-ERROR |
| REPAIR-VISIBLE | 4 | READ-GRADE | NUM-RATIONAL, NET-VALUE | READ-DECISION-LIST | TABLE-EXHAUSTIVE |
| REPAIR-INVISIBLE | 4 | READ-GRADE | NET-VALUE | NUM-RATIONAL, READ-DECISION-LIST, REPAIR-VISIBLE | TABLE-EXHAUSTIVE |
| REPAIR-BY-READING | 5 | READ-STRUCTURE, REPAIR-INVISIBLE | NET-VALUE, READ-DECISION-LIST, READ-GRADE | NUM-RATIONAL, BUILD-DECISION-LIST, REPAIR-VISIBLE | TABLE-EXHAUSTIVE |
| REPAIR-PERCEPTRON | 5 | EDIT-DIFF | NUM-RATIONAL, NET-VALUE | TABLE-AGREEMENT |  |
| REPAIR-WINNOW | 5 | EDIT-DIFF | NUM-RATIONAL, NET-VALUE | TABLE-AGREEMENT, REPAIR-PERCEPTRON |  |
| CHOOSE-BEST-OF-K | 5 | ORACLE-HOST |  | NUM-RATIONAL, GATE-VALIDITY |  |
| TASK-PROBLEMS | 4 | EDIT-PROGRAM, COUNT-PARAMS, COUNT-EDIT, TABLE-SAME-FUNCTION, TABLE-AGREEMENT, READ-GRADE, LEDGER-HASH-CHAIN | NUM-RATIONAL, NET-VALUE, TEXT-GRAMMAR, READ-DECISION-LIST | NET-FORWARD, DATA-RULE-TABLE, DATA-SPLIT |  |
| PROTOCOL-RUN | 6 | SYM-COPY, TABLE-EXHAUSTIVE, DATA-TWINS, DATA-SPLIT, ORACLE-HOST, STAT-PREREGISTERED, TASK-PROBLEMS | NUM-RATIONAL, SEED-STREAMS, NET-VALUE, NET-FORWARD, TEXT-GRAMMAR, EDIT-PROGRAM, COUNT-PARAMS, COUNT-EDIT, READ-DECISION-LIST, LEDGER-HASH-CHAIN | TABLE-AGREEMENT, BUILD-DECISION-LIST, DATA-RULE-TABLE, ORACLE-BUDGET, ARM-PLACEBO, ARM-RANDOM-SEARCH, SOCKET-PROGRAMMER |  |
| SOCKET-PROGRAMMER | 6 | BUILD-RECIPE, ORACLE-HOST, TASK-PROBLEMS | TEXT-GRAMMAR | NUM-RATIONAL, NET-VALUE, GATE-VALIDITY, SOCKET-ZERO-FEEDBACK, SOCKET-BUDGETED, SOCKET-RECIPE, SOCKET-HEALTHY | TASK-PROBLEMS |
| SOCKET-ZERO-FEEDBACK | 0 |  |  |  | TASK-PROBLEMS |
| SOCKET-BUDGETED | 0 |  |  |  | TASK-PROBLEMS |
| SOCKET-RECIPE | 0 |  |  |  | TASK-PROBLEMS |
| SOCKET-READER | 7 | SYM-COPY, DATA-TWINS, READ-GENERAL, SOCKET-PROGRAMMER | SEED-STREAMS, NET-VALUE, READ-DECISION-LIST, TASK-PROBLEMS | NUM-RATIONAL | TASK-PROBLEMS |
| SOCKET-HEALTHY | 0 |  |  |  | TASK-PROBLEMS |

---

## 6. Low-level design of the hard parts

The Law-band capabilities are close to their equations, and the notebook already states them. This section designs the parts where the equation alone does not settle the implementation.

### 6.1 Numbers: `Rational`, `Float`, `Interval`, and the `Scalar` trait (NUM-RATIONAL, NUM-INTERVAL, NUM-FLOAT)

```rust
pub trait Scalar: Clone + PartialOrd {
    fn zero() -> Self;
    fn one() -> Self;
    fn add(&self, o: &Self) -> Result<Self, Error>;  // Rational: checked, Overflow is refused
    fn mul(&self, o: &Self) -> Result<Self, Error>;
    fn relu(&self) -> Self;
    fn tanh(&self) -> Result<Self, Error>;           // Rational: Err(InexactRefused)
}
```

**`Rational`.**
- A numerator and a non-zero denominator, both `i128`, always reduced, with a positive denominator.
- Arithmetic is checked: an overflow is refused, never wrapped. That is L3 applied to integer width.
- Multiplication cross-reduces before it multiplies, so it refuses with `Overflow` only when the reduced result leaves the 128-bit range: $(2^{126}/3)\cdot(3/2^{126}) = 1$. Division is multiplication by the reciprocal. Addition divides out the common factor of the denominators first. It can still refuse when an intermediate leaves the range although the reduced sum would fit.
- Where one number is zero or both are whole, addition and multiplication take a short path without a gcd. It gives the reduced value and the overflow the general path gives, and a test holds the two paths to each other over zeros, whole numbers and fractions out to the ends of `i128`. A network whose weights and inputs are all whole numbers runs its whole exact forward pass on that path, since its sums, products and relus stay whole.
- Its text is `-?\d+(/\d+|\.\d+)?`, read exactly: `-1/2`, `2.50` (= 5/2), `007` (= 7). `+3`, `.5`, `3.`, `1/-2`, `1e9`, `nan` and `inf` are `GrammarError`. A zero denominator is `OutsideDomain`, and a number past the range is `Overflow`. Both ends of the range read as they are written: the sign goes on before the numerator becomes an `i128`, so $-2^{127}$, written `-170141183460469231731687303715884105728`, reads back as itself, and a magnitude past either end is refused, never wrapped (until 0.8.6 the reader refused $-2^{127}$, the one `i128` whose magnitude is no `i128`).
- `round(digits)` rounds to `digits` decimal places with a tie to the even neighbour, as Python's `round` does: `round(5/2) = 2`, `round(7/2) = 4`, `round(-5/2) = -2`, `round(1/4, 1) = 1/5`, `round(256/15625, 3) = 2/125`. Negative `digits` round to tens, hundreds and so on. In Python, `round(r)` gives an `int` and `round(r, n)` a `Rational`. The text's decimals (§6.2) round a half away from zero instead; the rounding law (COUNT-ROUNDING) holds under either rule.
- Networks of the notebook's size stay far inside `i128`, and the type stays `i128`: a big integer would lift a limit no network of the core class reaches, at a cost every exact operation would pay (§10).

**`Float`.**
- An `f64` newtype.
- **tanh is implemented in the crate** from `+ − × ÷`. The standard tanh calls the platform's maths library, whose last bit differs between the seven wheel targets; the in-crate one gives identical bits everywhere. The cross-platform ledger identity (§9) depends on this.

**`Interval`.**
- A pair `[lo, hi]` of finite `f64` with `lo ≤ hi`. `Interval::new` refuses anything else with `OutsideDomain`.
- After every `+` and `×` the ends move outward by one unit in the last place (`next_down(lo)`, `next_up(hi)`), so the true value stays inside. An end that leaves the finite doubles is `Overflow`.
- `Interval::of(r)` is the tightest pair of doubles around an exact `r`: one point when `r` is a double, otherwise its two neighbours. `Interval::around(r, ρ)` encloses `[r − ρ, r + ρ]`.
- `Rational::enclose` finds those two doubles by division in whole numbers, so no double is rounded to or read back on the way.
  - Where `|r|` lies in `[2⁻⁶⁰, 2⁶⁰)` and the numerator, shifted to put 53 bits above the point, fits in 128 bits once the denominator's factors of two are taken out, one division gives the 53 bits, and its remainder says whether `r` is a double (0.8.13).
  - Everywhere else a long division gives them a bit at a time: each step doubles the remainder and takes the denominator from it where it fits, and nothing is formed larger than the denominator but the quotient's 54 bits. A rational that is not 0 lies between `2⁻¹²⁷` and `2¹²⁷` in size, where every double is normal, so no value is too large or too small for it.
  - The two agree, bit for bit, on every pair a seeded test draws, in lowest terms or not. A second test takes 40,000 seeded fractions between `2⁻¹²⁷` and `2⁻²¹`, the smallest rational there is and doubles near `2⁻¹²⁶`, of both signs: each lies between its two ends, the ends are next to each other, and they are one double only where the value is that double, every comparison made by a long division written again apart from the code.
  - Until 0.8.17 the values outside the first range were reached by a walk from `to_f64` that read doubles back as fractions. It gave a pair four units wide where a neighbour could not be read, and below about `2⁻⁷³` it could stop one double short, so the value lay just outside the pair. The second scoring of LEX-PUNKT found it (§4.5). Such values now have the tightest pair, which is a change in what `Interval::of` and `enclose` give for them.
- A unit's sum **starts at `[0, 0]`**: the first product is added to it, and that addition widens once more, like every other. A second implementation matches the bits only with this start.
- `relu` maps ends to ends exactly and **never widens**: it is a maximum with 0, and that rounds nothing. `[1, 1] + [2, 2]` widens to `[3 − 2^{-51}, 3 + 2^{-51}]`; `relu([−1, 2])` stays `[0, 2]`.
- **One arithmetic, two kinds of end.** The sum, the product, a point times an interval added to another, and relu are written once, over the kind of end: a double, rounded to the nearest and then stepped outward, or an exact rational, which is never stepped. `Interval` is the double kind. The bounds of §6.5 are the rational kind, so their interval step is this arithmetic, and BOUND-INTERVAL, BOUND-LINEAR-RELAXATION and BOUND-SAFE-DECISION rest on NUM-INTERVAL. The end type and the four operations are crate-private, so neither the public API nor `Interval`'s bits changed (0.8.5).
- `tanh` is **refused** with `OutsideDomain`: the in-crate tanh has no proven error bound yet, and an interval must not claim to hold a value it may miss.
- Two intervals are ordered only when they do not overlap, or are one and the same point.

**Float error bound (NUM-FLOAT).**
- **The pass it bounds.** Float mode converts each weight, bias and input to its nearest double, sums each unit's products left to right, adds the bias last, and fuses nothing. The bound is a theorem about that order only.
- **One unit.** For a layer with fan-in n, with $\hat h$ the computed inputs and $\mathrm{fl}(\cdot)$ a weight as a double, unit i errs by at most

  $$e_i = \gamma_{n+1}\Bigl(\sum_j \lvert \mathrm{fl}(W_{ij})\rvert \lvert \hat h_j\rvert + \lvert \mathrm{fl}(b_i)\rvert\Bigr) + \sum_j \lvert W_{ij} - \mathrm{fl}(W_{ij})\rvert \lvert \hat h_j\rvert + \lvert b_i - \mathrm{fl}(b_i)\rvert + \sum_j \lvert W_{ij}\rvert\, e_j^{(\ell-1)}$$

  with $\gamma_k = k u / (1 - k u)$ and $u = 2^{-53}$. The first term is the rounding of the sums, the next two are the rounding of the weights, and the last carries the error of the layer before.
- relu is 1-Lipschitz and exact, so an error passes through it unchanged.
- `num::float_error(net, domain)` is the largest $e_i$ of the output layer over every point of the domain. It is computed with every operation rounded up, so it is itself an upper bound.
- **Exactness.** At a point where every weight, input, product and partial sum is exactly a double, the pass rounds nothing and the bound there is 0. A network of small integers, such as the notebook's N0, has bound 0 on its whole domain. This is the law behind NB §11.3's remark that float mode gives the same scores on such networks.
- A decision is float-safe when the margin between the best output and the second exceeds twice the bound.
- A tanh layer is refused with `OutsideDomain`, for the reason given under `Interval`.

### 6.2 Network, address, text (NET-VALUE, NET-FORWARD, NET-REJECT-OPTION, TEXT-GRAMMAR, TEXT-LENGTH, EDIT-PROGRAM, EDIT-DIFF, EDIT-PROJECT)

```rust
pub enum Act { Relu, Tanh, Linear }
pub struct Layer<S> { name: LayerName, rows: usize, cols: usize, w: Vec<S>, b: Vec<S>, act: Act }
pub struct Network<S> { layers: Vec<Layer<S>> }   // chained shapes are checked when a network is built
pub struct Address { layer: LayerName, place: Place }  // Place::W { row, col } | Place::B { row }
```

**Decision.** `decide` is the arg max, and **a tie goes to the lowest index**. This is the notebook's convention: its engine's `predict` carries that comment (NB §1.1). It is stated as a law and tested.

**Deciding or abstaining (NET-REJECT-OPTION).** `decide_or_abstain(net, x, m, mode)` gives `decide`'s answer when the largest output leads every other by more than the exact margin $m \ge 0$, and `None` otherwise, so a tie always abstains, at $m = 0$ too. Raising $m$ never turns an abstention into an answer. It takes exact and float mode; interval mode, a negative margin and a network with one output are refused with `OutsideDomain`. It sits beside `decide` and never changes it. The decision to reject is Chow's (1957), and the test on the gap between the two largest outputs is one of the three conditions of LeCun et al. (1990).

`decide_or_abstain_among(net, x, legal, m, mode)` takes the same decision over the outputs `legal`, the indices of the outputs allowed at the point (NB §1.1).
- With none legal it abstains, and with one it gives that one, whatever the margin.
- With more, it gives the largest legal output when it leads every other legal output by more than $m$, and `None` otherwise, so a tie among them abstains and the outputs that are not legal count for nothing. With every output legal it is `decide_or_abstain`.
- The network is run whatever is legal, so a wrong input is refused even with none legal. A negative margin, interval mode, an index past the outputs and an index given twice are refused with `OutsideDomain`; a network with one output is not, since one legal output needs no second.

**Exact fractions at integer speed (NET-SCALED).** `scaled(net, domain)` gives a `Scaled`: the network with whole weights, the inputs' scale $D$ and the outputs' scale $C$, and a bound over the domain's box. relu$(cz) = c\,$relu$(z)$ for $c > 0$, and a linear layer passes $c$ through likewise (NB §2.2), so layer $\ell$ is multiplied by $d_\ell$, the lcm of the denominators of its $W$ and of $c_{\ell-1} b$, with $c_0 = D$, the lcm of the domain's denominators, and $c_\ell = c_{\ell-1} d_\ell$. Every weight is then whole, and $N'(D x) = C\, N(x)$ with $C = c_L$.
- **The bound** is the largest magnitude any input, weight, product or partial sum of a unit reaches over the box, $|h_\ell| \le \sum |W'_\ell|\,|h_{\ell-1}| + |b'_\ell|$ unit by unit, in whole units; past `u128` it is kept as `u128::MAX`. `exact` says it is below $2^{53}$ (`EXACT_IN_F64`), where a double holds every whole number and a sum or product of them is never rounded.
- **`Scaled::forward(x)`** runs the whole network in `f64`, converted once when the network is scaled, and gives $N'(Dx)/C$, which is then $N(x)$ exactly. It is refused with `InexactRefused` when the bound reaches $2^{53}$, and with `OutsideDomain` for a point of another length or with a value that $D$ does not make whole or that lies past the box's magnitude.
- **Refused when scaling:** a tanh layer, since tanh$(cz) \ne c\,$tanh$(z)$, and a domain that does not give each input a non-empty list, with `OutsideDomain`; a scale or a weight past `i128` with `Overflow`.
- Python has `fastwsp.ground.net.scaled` and `Scaled`, with `network`, `scale`, `input_scale`, `bound`, `exact` and `forward`; JavaScript has `ground.net.scaled` and `Scaled`, whose `scale` and `inputScale` are exact texts and whose `bound` is decimal text.
- **Held** at every point of D1 to D8 under seeds 0 … 99 and of the timing run's five networks, in Rust (`lib/rust/tests/scaled.rs`) and in Python (`tests/test_ground.py`), and on every platform by the identity run, which requires the `f64` path to give D5's exact outputs (§9.1).
- [Jacob et al. (2018)](https://arxiv.org/abs/1712.05877) run networks in integer-only arithmetic by a scale for each tensor, quantizing to get there. Here nothing is quantized: the scale is chosen so that the whole numbers carry the rational network itself, and they run in floats only where the bound proves that nothing is rounded.

**Text.** The grammar is the notebook's, character for character. The D1 reference network, as the notebook prints it (NB §10), reads unchanged:

```
arch 1-2-1-2 relu relu linear
L1.W[:, :] = [1, 1]
L1.b[:] = [-10, -11]
L2.W[:, :] = [1, -1]
L2.b[:] = [0]
L3.W[:, :] = [0, 2]
L3.b[:] = [1, 0]
```

- **One operation.** `parse` returns a `Program`: an optional `arch` line and a list of statements.
  - A network is a program with an `arch` line, applied to zeros.
  - An edit is a program without one, applied to a given network.

  So "reading a network and applying an edit are one operation" (NB §10.2).
- **Rendering.** `render(net, Layout::{Dense, Sparse}, Digits::{Exact, Fixed(d)})`.
- **Round-trip law.** `parse(render(θ, _, Exact))` gives back θ for every θ, a weight at either end of `i128` included (§6.1); so does an edit read from its text, `apply(a, diff(a, b)) = b`. Rust, Python and JavaScript test both over networks drawn at the ends.
- **Lengths.** `text::length` counts characters, which gives the cost tables of NB §10.
- **Layouts.** `Dense` writes the `arch` line, then two statements a layer, `L<k>.W[:, :] = [...]` and `L<k>.b[:] = [...]`, including a list of zeros. `Sparse` writes the `arch` line, then one statement for each non-zero weight, in the one order (layer by layer, `W` row by row, then `b`). Lines are joined by a newline, with none after the last. The D1 network is 142 characters dense and 145 sparse.
- **Decimals.** `Digits::Fixed(d)` rounds each weight to the nearest multiple of $10^{-d}$, a half away from zero, and drops trailing zeros. A weight that rounds to zero is written `0`, never `-0`.
- **Reading.** Spaces between tokens and blank lines are read. Every line is read and every statement is checked against the network it applies to, before any is applied. A `GrammarError` lists each unreadable line as `(line, reason)`, in line order, and nothing is applied. The reasons are NB §10.3's (`there is no layer L9`, `index 7 is outside 0..2`, `3 values for 2 places`, `W takes a row and a column`, `not a number`, `a fraction with denominator 0`, `not a statement`, `range 2:2 is empty`), and also:
  - `a network text begins with its arch line`;
  - `an edit has no arch line`;
  - `b takes a row`;
  - `range a:b is outside 0..n−1`;
  - for the `arch` line: `a width of 0 has no units`, `arch needs at least two widths`, `k activations for m layers`, `there is no activation x`, `k names for m layers`, `x is not a layer name: …` and `two layers are named x`.
- **Edits.** `edit::Edit::parse(text)` reads an edit alone, and its places are checked when it is applied. `edit::apply(net, edit)` takes a text or an `Edit` (`edit::Source`). The statements apply in order, each to the result of the one before, and the edit applies whole or not at all. An arithmetic overflow while applying is `Overflow`.
- **Difference.** `edit::diff(a, b)` needs one architecture: the same widths, activations and layer names. Otherwise it refuses with `OutsideDomain`. It writes one `=` statement for each weight that differs, in the one order, so `apply(a, diff(a, b)) == b` and its length is $\lVert \Delta \rVert_0$.
- **Modes.** `net::evaluate(net, x, mode)` evaluates an exact network in one of three modes. `Mode::Exact` is exact. `Mode::Float` uses `f64` on the nearest doubles of the weights and the input. `Mode::Interval(ρ)` widens every weight and bias to `Interval::around(w, ρ)` and carries intervals through. `Mode::named(name, radius)` reads `"exact"`, `"float"` or `"interval"`. Only interval mode takes a radius, 0 when none is given; a negative radius is refused. Agreement and decisions refuse interval mode, since an interval does not pick one output.

**Layer names.**
- A layer's name is `L`, a whole number from 1 without leading zeros, then lowercase letters: `L[1-9][0-9]*[a-z]*`. `Network::new` refuses any other name, so every network prints and reads back.
- A new network names its layers `L1 … Lk`, so the notebook's texts read unchanged.
- **Growth renames nothing (L7).** The k layers a move inserts after layer N take, in order, the first k free names N + suffix, the suffixes in shortlex order `a … z, aa, ab, …`. After `L2` the first is `L2a`. A second insertion after `L2` gives `L2b`, placed directly after `L2`, so the layers read `L1 L2 L2b L2a L3`: the network's order is the only order, never the names' order. A block of two after `L1` is `L1a L1b`, and the next block after `L1` is `L1c L1d`.
- **The text names them.** The `arch` line ends with an optional clause naming the layers, in order: `arch 3-4-4-4-2 relu relu tanh linear layers L1 L2 L2a L3`. Without the clause the names are `L1 … Lk`. The clause is written only when the names are not `L1 … Lk`; a clause equal to them reads. A clause with the wrong count, a repeated name or a name outside the grammar is a `GrammarError`. So `parse(render(θ))` gives back θ, names included, for every grown network, and an address written against a grown network's text means the same layer in memory.
- A shrink that removes a grown layer removes its name with it, so `shrink(grow(θ)) = θ`, names included. A shrink that removes an original layer leaves a gap, `L1 L2 L4`, which is not renumbered.
- The evidence for this rule is measured: programmers address a layer by its name, never by its position, so a renumbered text would be the one place where `L3` meant two layers.

**The projection edit (EDIT-PROJECT).** `project_out(layer, d, J)` applies

$$W'_{:,j} = (I - d d^{\top})\,W_{:,j}, \quad j \in J$$

with ‖d‖ = 1 (NB §7.1).
- In exact mode, d is given as a rational vector, and the operation computes $d d^{\top} / (d^{\top} d)$, so no square root is needed.
- Its size is bounded by rows × |J| (COUNT-EDIT).
- `project_out(net, layer, d, J)` returns an `Edit`: one statement `L<k>.W[:, j] = [...]` for each column it changes, in column order. A column already orthogonal to d gets no statement, and a repeated column counts once.
- It refuses with `OutsideDomain`:
  - a zero d, which names no direction;
  - a d whose length is not the layer's number of rows;
  - a column or a layer that does not exist.

**Edit size and share (COUNT-EDIT).**
- `edit_size(a, b)` counts the weights that differ between two networks of one architecture, and refuses two architectures with `OutsideDomain`.
- `edit_share(changed, total)` is the exact `changed / total`. It needs `total ≥ 1` and `changed ≤ total`. In Python, `params` takes a list of widths or a network, whose widths it reads.

**The rounding law (COUNT-ROUNDING).** NB §9.4: rounded to `decimals` places, each weight and the bias of a unit moves by at most $\delta = \tfrac12 10^{-\text{decimals}}$, so "a unit with inputs x then moves by at most δ(‖x‖₁ + 1)".
- `rounding_shift(x, decimals)` is that bound, exact: `([1, −2, 3], 3)` gives 7/2000, `([], 3)` gives 1/2000, `([7], 0)` gives 4.
- The bound is reached. Weights `[1/2000, 1/2000]` and bias `1/2000`, rounded to 3 places, move the unit at `x = [3, 4]` by exactly 1/250.
- Below it: weights `[1/3, −2/7, 5/11]` and bias `1/6` round to `[333/1000, −143/500, 91/200]` and `167/1000`, and over $(-3..3)^3$ the largest shift is 28/33 of the bound.
- A negative `decimals` is refused, and past 38 decimals δ leaves the 128-bit range and is `Overflow`.

**Agreement (TABLE-AGREEMENT).** A point is `(x, label)`, with the label a class index.
- `agreement(net, points, mode)` is the exact share of points where `decide(net, x)` equals the label. In `Mode::Float` the decisions are taken in `f64`.
- `majority_floor(points)` is the share of the commonest label.
- Both refuse an empty list of points with `OutsideDomain`.

**Compiled size and signature (COUNT-COMPILED, COUNT-SIGNATURE).**
- `compiled_size(d, λ, r, a, layout)` is `params([d, 2λ, r, a])` for `Weighted` and `params([d, 2λ, r, r, a])` for `Layered`, the law of §6.4.
- `signature(net)` is the exact share of weights and biases that are zero, and the number of distinct values among them. For D1 it is (3/11, 6).

**Tables (TABLE-EXHAUSTIVE, TABLE-SAME-FUNCTION).**
- A domain gives each input a finite, non-empty list of exact values.
- `tabulate(net, domain)` evaluates every point exactly, first input slowest, as `itertools.product` orders them. It returns `(point, outputs)` pairs. In Python a point's integers cross as `int` and its other values as `Fraction`, so a point reads as the domain gave it.
- `same_function(a, b, domain)` is true when the outputs are equal at every point. It decides equality on that domain only, and says nothing beyond it. Two networks with different numbers of outputs are different functions; two with different numbers of inputs are refused.

**Support (TABLE-SUPPORT).** An extension of NB §4.1. A table built from a rule holds every point of its domain, so its answer is known everywhere. Support says where that holds for the points actually given.
- `support(net, domain, parts)` gives every point of the domain, first input slowest, with the network's exact outputs there, as `tabulate` gives them, and the number of each part's points equal to it. It also gives `reached`, the exact share of the domain's points that the first part reaches.
- The parts come in the order a split gives them, the part aimed at first. In Rust a part is a list of inputs. In Python and JavaScript it is a list of `(point, label)` pairs, as `split` returns it, and the labels are not read.
- A place that no point of the first part reaches is unsupported: whatever the network answers there, it answers from no data.
- **Law.** For each part, the counts over all places add up to its number of points. On D5 split three ways, each of the 512 places holds exactly one point, and `reached` is the aim part's share of them.
- **Refused:** what `tabulate` refuses; no parts; a domain that lists a value twice for one input; and a point that does not lie on the domain, for its number of values or for a value its input does not list.
- The cost is exponential in the number of inputs, as for `tabulate`, and linear in the points.

**The gates (GATE-VALIDITY, GATE-SPOT-CHECK).** NB §7.2: a candidate is scored only if $G_{\text{shape}} \cdot G_{\text{finite}} \cdot G_{\text{bound}} \cdot G_{\text{size}} = 1$.
- `gate::check(candidate, inputs, outputs, max_params)` returns the gates the candidate fails, in the order shape, finite, bound, size, and is empty when it passes them all. A verdict is a value, never an error.
- **The gates are total.** A candidate is a `Network`, or layers written as plain lists `[(W, b, activation), …]` with `W` a list of rows (`gate::Candidate::Layers`). Anything that does not read as such layers is `Candidate::Unreadable`. Reading a candidate in Python never raises.
- **shape** holds when there is at least one layer, every `W` has at least one row, its rows have one length of at least 1 (a row of no weights fails the shape even when `inputs` is 0), `b` has one value per row, the activation is `relu`, `tanh` or `linear`, the first layer reads `inputs` values, each next layer reads as many as the one before has units, the last gives `outputs`, and every value is a number. A `bool`, a `str` or `None` in place of a number is a shape failure. When the shape fails, the other gates cannot be read, and `["shape"]` is the whole answer.
- **finite** fails on a double that is infinite or not a number. An exact network cannot fail it; only a plain-list or float candidate can.
- **bound** fails on a finite value with $|v| > 10^6$; $10^6$ itself passes. A whole number past 128 bits is read as the largest double of its sign, so it fails the bound, not the shape.
- **size** fails when $P = \sum_\ell n_\ell (n_{\ell-1} + 1) > P_{\max}$.
- `Network.layers()` gives a network as those plain lists, every weight a `Fraction`, so a candidate can be built from a network by list operations (NB, "Using fastwsp").
- **The spot check.** `gate::spot_check(net, cases)`: the programmer states the intended output for a few inputs and tests the written network on them first (Gross 2026). A case is `(x, Stated::Decision(d))` or `(x, Stated::Outputs(y))`; in Python the stated value is an `int` or a list. The answer is the indices of the cases the network gets wrong, empty when it gets them all right. The network is evaluated exactly. A tanh layer is `InexactRefused`. A stated decision outside the outputs, stated outputs of the wrong length and an input of the wrong length are `OutsideDomain`.

### 6.3 Canonical form under the symmetries (SYM-CANONICAL)

**Purpose.**
- Decide exactly whether two networks are "the same up to the three symmetry families" of NB §2.
- Give every reader one representative to read. NB §13.4's structure reader takes this as its first step, but only for scale; this capability generalizes it.

**Algorithm.** For layers ℓ = 1 … L−1, front to back. **Each hidden layer's activation decides which steps apply**, because a step that is no symmetry of the activation changes the function: relu admits only a positive scale, and tanh only a sign.

1. **Scale (relu).**
   - For each unit i, with incoming row $(w_i, b_i)$, choose $c_i > 0$ that makes $c_i (w_i, b_i)$ whole numbers with no common factor: $c_i$ is the least common multiple of the denominators divided by the greatest common divisor of the numerators.
   - Multiply column i of $W_{\ell+1}$ by $1/c_i$.
   - There is no sign step: the first entry may stay negative.
2. **Sign (tanh).**
   - Multiply $(w_i, b_i)$ and column i of $W_{\ell+1}$ by −1 when the first non-zero entry of $(w_i, b_i)$ is negative.
   - There is no scale step.
3. **Both (linear).** Make the row coprime whole numbers whose first non-zero entry is positive, so $c_i$ may be negative.
4. **Order.**
   - Sort the units by $(w_i, b_i)$, compared lexicographically as exact rationals.
   - Apply the same permutation to the columns of $W_{\ell+1}$.
5. **Next layer.** Layer ℓ+1's rows now carry the pushed scales, and the procedure repeats.

An earlier wording applied both the scale and the sign step to every hidden layer. A measured counterexample showed it changes the function: on N0, a 3-4-4-2 relu network, the output at $(-2,-2,-2)$ moved from $(-9/8, 15/8)$ to $(-35/16, 97/32)$. The rule above holds the laws on 150 random group elements each for a relu and a tanh network, in two independent implementations.

**What it refuses.** Two kinds of hidden unit have no place of their own, and `canonical` refuses a network with either, with `OutsideDomain` naming the unit:
- **A zero row.** A unit whose incoming row, weights and bias, is zero outputs 0 whatever its scale, so no scale of it is canonical. Shrinking removes it (§6.6).
- **Two units with one row.** Two units of a layer whose rows are equal once normalized are one unit twice. Only their outgoing columns would order them, and those follow the next layer's order, so a symmetric copy would get another form. SHRINK-MERGE merges them, which leaves the function, and the merged network has a canonical form.

A third refusal is of size, with `Overflow` naming the canonical form: a row whose normalizing factor is beyond 128 bits. The factor is the least common multiple of the row's denominators over the greatest common divisor of its numerators, and that divisor is 2^127 for a row whose every numerator is 0 or −2^127. The divisor is taken on magnitudes, never by negating an `i128`, so no row panics; before 0.6.23 a row such as (−2^127, −1) panicked, in a release build too.

The general reader takes the same steps without the refusals as its first step (§6.7), and shrinks what they would refuse.

**The moves and their refusals.** `permute(net, layer, order)`, where new unit r is old unit `order[r]`, `rescale(net, layer, unit, c)` and `flip(net, layer, unit)` act on one hidden layer. A move that is no symmetry of the layer's activation is refused with `OutsideDomain`, never applied quietly:

| activation | `rescale` by c | `flip` |
|---|---|---|
| relu | c > 0 | refused |
| tanh | refused | allowed |
| linear | c ≠ 0 | allowed |

Moving an output unit, or giving an order that is not a permutation, is also refused.

**The symmetric copy (SYM-COPY).** `symmetric_copy(net, seed)` draws a copy from the moves above. It is the control a reader of weights must pass (NB §13.4). For each hidden layer, front to back, it draws from the stream `sym.copy`:
1. a permutation of the units, by Fisher–Yates from the top, as the split draws (§6.11);
2. then for each unit, in its new place, one move the activation admits:
   - relu: a scale from `[1/3, 1/2, 2, 3]`, drawn with `below(4)`; never 1, so every unit with a non-zero row moves;
   - linear: a scale from `[−2, −1/2, 1/2, 2]`, drawn with `below(4)`;
   - tanh: a sign flip when `below(2)` is 1.

The copy is made of `permute`, `rescale` and `flip`. So it computes the same function and, where the canonical form takes the network, has the same canonical form, and the same seed gives the same copy. Two cases are refused with `OutsideDomain`: a network of one layer, and a draw that moves nothing, which happens only when no hidden unit has a non-zero row. The laws are tested on 20 seeds, as properties, not bit for bit.

**Laws tested.**
- `canonical(g·θ) = canonical(θ)` for every g generated by NB §2.1–§2.3.
- `canonical(θ)` computes the same function as θ, on every input.
- A zero row and two units with one row are refused for relu, tanh and linear layers, on the network and on a symmetric copy of it alike; the merged network of a split unit has the canonical form of the network it was split from.
- A row holding −2^127 is reduced exactly when its divisor fits 128 bits, and refused with `Overflow` when it is 2^127; never a panic (Rust, Python and JavaScript).

**Cost.** O(P log n).

**Not claimed.** That two networks computing the same function have the same canonical form. A split unit or a dead unit gives other weights for one function. That question is TABLE-SAME-FUNCTION on a finite domain, after shrinking (§6.6).

### 6.4 Compilers and the one `RuleList` (BUILD-DECISION-LIST, BUILD-SYMMETRIC, BUILD-TRUTH-TABLE; READ-DECISION-LIST)

**One type for both directions.** `RuleList` is both the **input of the compiler** and the **output of every reader**. Its form is NB §13.2's:
- a comparison is a whole-number combination of inputs;
- the operator is one of `>=`, `<`, `<=`, `>`, `==`;
- the right-hand side is a whole number;
- there is no `or`, no product of inputs and no call.

```
if x0 < 2: 1
elif x1 >= 1 and x0 - x2 >= 1: 2
elif x1 >= 1: 1
else: 0
```

**`compile_rules(rules, default, actions, domain, layout = Weighted)`** builds the network of NB §3.5. A rule is a `Rule { comparisons, action }` and a comparison a `Comparison { coefficients, relation, rhs }`; `RuleList` will carry the same rules with their default. `actions` is explicit: an action that no rule names still needs its output row. `domain` lists every value of each input, so `[0, 7]` is two values; a recipe's `compile_rules` takes `[low, high]` ranges instead. In Python a rule is `(comparisons, action)` and a comparison `(coefficients, op, rhs)`, as the notebook writes them, and `layout` is `"weighted"` or `"layered"`.

1. **Normalize** every comparison to $a \cdot x \ge c$, negated or not:

   | written | becomes |
   |---|---|
   | `a·x >= c` | $(a, c)$ |
   | `a·x < c` | not $(a, c)$ |
   | `a·x > c` | $(a, c+1)$ |
   | `a·x <= c` | not $(a, c+1)$ |
   | `a·x == c` | $(a, c)$ and not $(a, c+1)$ |

   Two comparisons are the same only when their exact $(a, c)$ are; nothing is divided out.
2. **Layer 1:** the two units of a step for each distinct comparison (NB §3.1), in the order first seen: rule by rule, left to right, `==` giving its two in the order above. Comparison k gives units 2k and 2k+1, with rows a and a and biases 1 − c and −c.
3. **Layer 2:** one AND unit for each rule, over its distinct literals; a literal written twice counts once. A literal adds +1 at unit 2k and −1 at unit 2k+1, the signs swapped when it is negated, so a negated comparison enters as one minus its step (NB §3.2). The bias is the number negated minus (m − 1), for m literals. `x0 >= 3 and x0 < 3` is two literals of one comparison, and that rule never fires.
4. **Output.** The output depends on the layout:

   | Layout | Output | Activations | Source |
   |---|---|---|---|
   | `Weighted` | row j weighs rule i, counted from 1, by $2^{r-i+1}$ when its action is j; bias 1 on the default | relu, relu, linear | NB §3.4 |
   | `Layered` | the priority layer of r units, then row j weighs rule i by $[a_i = j] - [j = \text{default}]$; bias 1 on the default | relu, relu, relu, linear | NB §3.4 |

   With `Layered`, exactly one output is 1 at every point and the others are 0.

   **How it is held.** Every weight after the first layer is a small whole number: −1, 0 or 1 in the AND layer, the
   priority layer and a `Layered` output. The compiler builds those layers as one byte a weight naming one of the few
   values the layer uses, where a layer otherwise holds a whole exact number a weight, two 128-bit integers. The
   network is the same either way: its weights, its text, its digest and every result. The priority layer has a place
   for every pair of rules, r² bytes rather than 32 r². Setting a weight keeps the bytes while the layer names fewer than 256 values, and holds
   the layer whole after that. In Rust, `Layer::w_all` returns `W` as one slice, so for a layer held as bytes its
   first call makes that slice and keeps it with the layer; `w`, `entries`, `get`, `weights`, the forward pass and
   the bindings' `layers()` read the bytes.

   **Rules that never overlap.** An observed table (§6.11's `from_points`, and a fold's result, §6.20) is a decision list
   of one rule a distinct input seen, each rule fixing every input to its value there, so no two rules hold at one point.
   The priority layer is there only to let the first rule that holds win over later ones; with no two holding, the AND
   layer is already the one-hot it would give. From 0.8.0 such a list is compiled as `Layered` without its priority
   layer: three layers, relu, relu, linear, the output reading the AND layer with the same weights $[a_i = j] -
   [j = \text{default}]$ and the default's bias 1, held as bytes. It grows with the inputs seen, r rows of AND units and
   a row a class over them, never with r² (§9.6). The compiler that does this is the crate's own (`compile_disjoint`),
   used only where the rules are known not to overlap; `compile_rules` is unchanged. A test checks, on a domain of
   64 points with 44 rules, that the network has no layer of r × r places and decides as the rule list, and as the
   `Layered` compile of the same list, at every point. The network differs from 0.6.x's, so its digest does once.

**Ties.** A decision's tie goes to the lower index (NB §3.4). With the exponent one lower, $2^{r-i}$, the last rule only ties with the default, and the tie goes to whichever of the two has the lower index. In the notebook's example that is the default.

**The priority weights and layer (BUILD-PRIORITY).** `priority(r)` is $[2^{r}, \ldots, 4, 2]$, empty for r = 0. Each weight exceeds all later weights together plus the default's 1 by exactly 1, so a weighted network decides with a margin of at least 1, and the margin is exactly 1 for some lists. `priority_layer(r)` is a network of one relu layer, $W_{ij} = 1$ for $j = i$, $-1$ for $j < i$ and 0 otherwise, with bias 0. On $\{0, 1\}^r$ it gives the one-hot of the first 1, or zeros.

**The smaller builders.**
- `step(a, c)` is $\operatorname{relu}(a \cdot x - c + 1) - \operatorname{relu}(a \cdot x - c)$, widths `[d, 2, 1]`. It equals $[a \cdot x \ge c]$ when $a \cdot x$ is a whole number, so a coefficient or a threshold that is not whole is refused. Halfway between two whole numbers it gives 1/2.
- `conj(m)` is $\operatorname{relu}(\sum z - (m-1))$ and `disj(m)` is $1 - \operatorname{relu}(1 - \sum z)$, widths `[m, 1, 1]`. `neg()` is $\operatorname{relu}(1 - z)$ followed by the identity, in the same shape; NOT has no one-unit form of its own, so this is a choice. `xor()` is $\operatorname{relu}(a+b) - 2\operatorname{relu}(a+b-1)$.
- `parity(n)`: hidden unit k is $\operatorname{relu}(s - k)$ for $k = 0..n-1$, and the output weights are $1, -2, 2, -2, \ldots$ with bias 0.
- `curve(knots)` through $(x_0, y_0) \ldots (x_k, y_k)$, x strictly increasing (NB §3.6): hidden unit i is $\operatorname{relu}(x - x_i)$ for $i = 0..k-1$, the output weights are $s_0, s_1 - s_0, \ldots, s_{k-1} - s_{k-2}$ for the slopes $s_i$, and the bias is $y_0$. It passes through every knot, is constant before the first and keeps the last slope after the last. A zero weight keeps its unit, so there is always one unit for each segment. Four segments through $x^2$ on [0, 1] err by exactly $h^2/4 = 1/64$ at worst, at the four midpoints.
- `soft_step(c, g)` is one tanh unit, $W = [g]$, $b = [-gc]$ (NB §3.7). At $t = g m \ge 0$ past the threshold, $1 - \tanh t = 2/(e^{2t} + 1)$, so $e^{-2t} \le 1 - \tanh t \le 2 e^{-2t}$. The gain is positive. Exact mode refuses it; float mode evaluates it with the in-crate tanh, which is computed on |t| with the sign applied last, so $\tanh(-t) = -\tanh(t)$ bit for bit, zero's sign included, $\tanh(0) = 0$ and $|\tanh| \le 1$.
- Zero inputs, zero units, a missing coefficient and fewer than two knots are refused.

**Size law (COUNT-COMPILED).** The size is computed *before* compiling and asserted after:

$$P = (d+1)\,2\lambda + (2\lambda+1)\,r + (r+1)\,a$$

`Layered` adds $(r+1)\,r$.

**Refusals.** No rules; a rule with no comparison (the rule with none is the default); an action or a default outside `0..actions`; a coefficient count that is not the number of inputs; a coefficient or right-hand side that is not whole; an operator other than the five; an unknown layout; a domain with no inputs, an input with no values or a value that is not whole. All are `OutsideDomain`. `Weighted` with more than 126 rules is `Overflow`: $2^r$ leaves the 128-bit range.

**The compiler does not apply the gate's bound.** A weighted list of 20 rules is built and is right, and its first weight $2^{20}$ = 1,048,576 is past the bound $10^6$, so the gate refuses it (NB §7.2). Building it is what lets the notebook show a network that is right and still refused. `Layered` keeps every weight after the first layer in {−1, 0, 1}, and 20 rules give widths `[1, 40, 20, 20, 2]`.

**Laws tested.**
- `decide(compile(R), x) = R(x)` for every x of the declared integer domain.
- `by_structure(compile(R)) = normal_form(R)`: the read–compile round trip (NB §13, takeaway 3). It holds for every R the compiler accepts, a comparison with a common factor such as `2*x0 >= 4` included, because the structure reader takes each step's scale from its threshold gap (§6.12).

**Symmetric functions (BUILD-SYMMETRIC).** Any $f:\{0,1\}^n \to \mathbb{Z}$ that depends only on $s = \sum z_i$ is a hinge curve through the integers. Write $\Delta_k = f(k+1) - f(k)$ and $\Delta_{-1} = 0$:

$$\hat f(s) = f(0) + \sum_{k=0}^{n-1} (\Delta_k - \Delta_{k-1})\,\operatorname{relu}(s - k)$$

- `compile_symmetric(values)` takes $f(0), \ldots, f(n)$, whole numbers, $n \ge 1$. It always has n units, hidden unit k being $\operatorname{relu}(s - k)$ as in parity, and a zero coefficient keeps its unit: the shape depends on n alone, and removing a silent unit is shrink's work. The bias is $f(0)$. It is exact on every integer s.
- It joins NB §3.6's hinges with NB §3.3's parity. Parity is the case $f(s) = s \bmod 2$, and `compile_symmetric` then equals `parity(n)` exactly, NB §3.3's coefficients $1, -2, 2, -2, \ldots$ included.

**Truth tables (BUILD-TRUTH-TABLE).**
- `compile_truth_table(table, default, actions, layout = Weighted, cap = 16)`. The table gives an action for each of the $2^n$ inputs in product order, $x_0$ the most significant bit.
- It is `compile_rules` of one rule per entry that is not the default, in table order. A rule is the AND of its bits in input order: `x_i >= 1` where the bit is 1 and `x_i < 1` where it is 0. Both normalize to the one comparison $(e_i, 1)$, so λ = n, and the size is COUNT-COMPILED's $(n, n, r, a)$.
- Its size is exponential in n, so n is capped. A length that is not $2^n$ with $n \ge 1$, an n past the cap, an entry outside `0..actions` and a table that is all default are refused.
- This is the compiler of last resort. Its size is **the lookup table of NB §13.3**: the length every reading has to beat.

### 6.5 Bounds on a box (BOUND-INTERVAL, BOUND-LINEAR-RELAXATION, BOUND-BRANCH-AND-BOUND, BOUND-SAFE-DECISION, BOUND-UNIT-STATUS)

The domain is a box of reals, or a finite integer grid inside one.

| Capability | Method | Guarantee | Cost |
|---|---|---|---|
| BOUND-INTERVAL interval | exact rational endpoints through the network: $W$'s positive part takes the upper end, its negative part the lower | sound, loose | linear |
| BOUND-UNIT-STATUS unit status | from the pre-activation bounds $[l, u]$: **dead** if $u \le 0$, **active** if $l \ge 0$, **unstable** otherwise | sound: "dead" and "active" are proofs; "unstable" may be a false alarm | linear |
| BOUND-LINEAR-RELAXATION linear relaxation | for an unstable unit, $\alpha z \le \operatorname{relu}(z) \le \frac{u}{u - l}(z - l)$, with $\alpha = 1$ when $u > -l$ and $\alpha = 0$ otherwise, a tie going to 0 (Singh et al. 2019). Substituting these back, layer by layer, makes each output's bounds linear functions of the input, maximized over the box in closed form (each coefficient's sign picks a corner) | sound; much tighter than intervals | polynomial |
| BOUND-BRANCH-AND-BOUND complete | decide every relu unit in a fixed order: fixed when an exact LP shows it inactive or active on the node, split otherwise (each side adds one row). A leaf is linear; its exact maximum over the leaf's polyhedron is **an exact rational linear program solved in the crate** (LP-SIMPLEX, §6.32) | exact. The answer is a `Certificate { bound, x, tree }`: the maximum, a point attaining it, and the multipliers that prove it | exponential in the number of unstable units, with a declared cap; beyond it the call is refused |
| BOUND-SAFE-DECISION decision safety | NB §9.4: rounding each weight by at most δ moves a unit by at most $\delta(\lVert x\rVert_1 + 1)$. This is carried as an interval through the remaining layers; the decision is safe when the best output's lower bound exceeds every other output's upper bound | sound | linear |

**Intervals and unit status, as built.** `interval(net, box)` gives each output's exact $[lo, hi]$ over the box, one `(lo, hi)` per input; `interval_layers(net, box)` (in Python, `interval(net, box, layers=True)`) gives every layer's pre-activation interval, the last after its activation. The endpoints are exact rationals, never rounded, so a unit whose upper bound is exactly 0 is dead and not a false alarm. A box of the wrong length or with $lo > hi$ is refused as `OutsideDomain`. A tanh network is refused: its bounds are not exact. `unit_status(net, box)` gives each relu layer's units as dead, active or unstable, and nothing for a layer that is not relu.
- N0 on $[-2, 2]^3$: outputs $[-133/8, 243/16]$ and $[-235/32, 193/8]$; every hidden unit is unstable. At the single point 0 no unit is unstable.
- The compiled list of §6.4 on $[0, 7]^3$: outputs $[1, 1]$, $[0, 62]$ and $[0, 52]$; the third first-layer unit is active and the rest are unstable.

**The interval step.** A unit's range from its inputs' ranges is NUM-INTERVAL's arithmetic at exact ends (§6.1): it starts at the bias, and for each input adds the weight times the end of that input's range the weight's sign picks. It is one step, used by `interval`, by `linear`'s intersection, and by `decision_safe`. The low end is computed before the high one, each by its product and then its sum, so an overflow is refused by the first operation that overflows.
- $2x + (2^{126} - 1)$ on $[2^{125} + 1, 2^{126}]$: the low end's sum overflows before the high end's product would, so `interval` and `unit_status` are refused by "rational addition". At $x = 2^{125}$ the bound is exactly $2^{127} - 1$, `i128::MAX`.

**Linear relaxation and decision safety, as built.** `linear(net, box)` and `linear_layers(net, box)` (in Python, `linear(net, box, layers=True)`) have the shapes of `interval` and `interval_layers`. Each layer's bounds are back-substituted to the input and then intersected with the interval step from the layer before, so they are never looser than the intervals and equal them on the first layer.
- N0 on $[-2, 2]^3$: outputs $[-133/8, 1297/112]$ and $[-1241/224, 193/8]$.
- The compiled list of §6.4 on $[0, 7]^3$: outputs $[1, 1]$, $[0, 18]$ and $[0, 28]$; output 0 is the constant 1 on the whole box.
- The tie: $2\operatorname{relu}(x) - \operatorname{relu}(x)$ on $[-1, 1]$ has $u = -l$, so $\alpha = 0$ and the bound is $[-1, 2]$; with $\alpha = 1$ at the tie it would be $[-1, 1]$.

`decision_safe(net, x, δ)` widens each unit by $\delta(\lVert h\rVert_1 + 1)$, where $h$ is the unit's input as intervals and $\lVert h\rVert_1 = \sum \max(|lo|, |hi|)$, and carries the intervals through the layers with relu applied to the ends. The decision is the exact one at $x$, a tie going to the lowest index. It is safe when that output's lower bound is **strictly** above every other output's upper bound, so an exact tie is never safe, not even at δ = 0. A point of the wrong length, a negative δ, or a tanh layer is refused as `OutsideDomain`.
- The outputs $[x, 1]$ at $x = 2$ move by $3\delta$ each: safe at δ = 1/7, not at 1/6, which is the exact tie.
- The compiled list of §6.4 is safe at all 512 points for δ = 0, 5/10000 and 17/10000. At 18/10000 it is not; the first point to fail, in grid order, is (7, 7, 4).

**Branch and bound, as built.** `complete(net, box, (g, g0), cap = 4096)` gives the exact maximum of $g \cdot y + g_0$ over the box, where $y$ is the network's output.
- **The order.** Every relu unit is decided in a fixed order, layer by layer and unit by unit; a linear layer is never split. At a node, P is the box and the rows added above it. A unit is fixed inactive when the exact LP maximum of its pre-activation over P is at most 0. Otherwise it is fixed active when its minimum is at least 0. Otherwise it is split: the active side adds the row $z \ge 0$, then the inactive side adds $z \le 0$. Each side holds the point where z reaches its maximum or its minimum, so no node is empty, and no proof of infeasibility is ever needed.
- **The LP.** $\max g \cdot x$ subject to $a_r \cdot x \le \beta_r$ is LP-SIMPLEX's `lp::maximize` (§6.32): solved on its dual, $\min \sum_r \beta_r u_r$ subject to $\sum_r u_r a_r = g$, $u \ge 0$, by two-phase simplex with Bland's rule, in exact rationals. The box rows give the rows full column rank, so the tight rows fix a point, and that point attains the maximum.
- **The certificate.** A leaf, and each fixed unit, carries multipliers $u \ge 0$, one per row. The rows are the box's uppers $x_i \le hi_i$, then its lowers $-x_i \le -lo_i$, then the split rows in path order. A node does not name its unit, because the order does.
- **The answer.** `bound` is the largest leaf maximum, and `x` is the point attaining it at the first such leaf. `query(net, box, objective, c)` gives `Proven(bound)` when the bound is at most c, the boundary included, and otherwise `Counterexample(x)`. Past `cap` leaves the call is refused, never answered in part.

**Checking a certificate.** `verify(net, box, objective, certificate)` is independent of the search:
- it rebuilds every row from the network and the path alone;
- each fixed unit's multipliers must be one per row, none negative, combine exactly to its pre-activation (or its negation), and bound it by 0;
- each leaf's multipliers must do the same for the objective, bounded by `bound`;
- `x` must lie in the box and give exactly `bound`, so the bound is attained as well as proven.

It runs in time linear in the certificate, and it gives the reasons it fails, none when it holds. Multipliers are not unique, so they are verified, never compared with a stored answer.

**Vectors.**
- **The LP.** With $x, y \ge 0$: $\max x + y$ subject to $x + 2y \le 4$ and $3x + y \le 6$ is 14/5 at (8/5, 6/5). $\max -x - 2y$ subject to $x + y \ge 2$ and $x \le 3$ needs phase 1, and is −2 at (2, 0). $x \le -1$ with $x \ge 0$ is infeasible; $\max x$ with $x \ge 0$ is unbounded. $\max 2x - y$ on $[0, 1]^2$ with $x + y \le 1$ is 2 at (1, 0): both [2, 0, 0, 1, 0] and [1, 0, 0, 2, 1] certify it. [1, 0, −1, 1, 0] combines exactly to (2, −1) but claims a false 1, and only the sign check refuses it.
- **N0 on $[-2, 2]^3$.** $\max y_0 = 9$ at (2, −2, 2); $\min y_0 = -583/64$ at (−2, 2, −2); $\max y_1 = 219/16$ at (−2, 2, −2); $\min y_1 = -17/4$ at (2, −2, 2); $\max y_0 - y_1 = 53/4$ at (2, −2, 2). The tree has 71 leaves, 70 splits and 74 fixed units for every objective: it depends only on the network and the box. For $\max y_0$ the linear relaxation gives 1297/112 and the intervals 243/16.
- **The compiled list of §6.4 on $[0, 7]^3$.** The maxima of the three outputs are 1, 10 and 4, where the linear relaxation gives 1, 18 and 28. The tree has 19 leaves, 18 splits and 60 fixed units.
- **Queries.** $y_0 \le 8$ gives a counterexample where $y_0 = 9$; $y_0 \le 9$ gives `Proven(9)`. With a cap of 2 leaves on N0 the call is refused.
- **Forgeries the checker refuses.**
  - The bound lowered by 1/1000.
  - One leaf multiplier's sign flipped.
  - A cancelling pair: at every leaf, 1 taken from the upper and the lower box row of input 0, with the bound lowered by 4, to 5. The combination is unchanged, and only the sign check catches it.
  - The first split unit declared fixed inactive, with the bound set to 647/192. Only verifying the fixed claim catches it.
  - The same unit declared fixed active, with the bound left at 9.
  - In Python, a split missing a child.

**What BOUND-SAFE-DECISION adds.** The notebook's own test moves every weight of D5 "by up to 0.0005, 25 times over" and sees no decision change (NB §9). BOUND-SAFE-DECISION turns that sampled test into a proof for every rounding at once.

**Growth that keeps the function (GROW-SILENT-UNIT, GROW-NET2WIDER, GROW-NET2DEEPER, GROW-DEEPER-TANH).** NB §6. A widened layer's new unit is appended **last**, so every existing unit keeps its row and every address survives (L7, NB §2.4). Only a hidden layer is widened: a unit in the output layer would be a new output, and is refused.
- `add_silent_unit(net, layer, incoming, bias)`: the new unit has the given incoming weights and bias, and every unit of the next layer gives it weight 0. The outputs cannot see it, for every activation. A layer reading n inputs, followed by k units, gains n + 1 + k weights: N0's L1 gives 46 → 54, and the compiled list of §6.4 widened at L2 gives 57 → 67. An `incoming` that is not one weight for each input is refused.
- `split_unit(net, layer, unit)`: the unit is copied, the copy last, and the next layer's column for it is halved and repeated for the copy (Chen, Goodfellow & Shlens 2015). The copy computes the same value, so $W h$ is unchanged for every activation, and with relu and linear the outputs are equal exactly. A unit the layer does not have is refused.
- `add_identity_layer(net, after, paired = false)` (NB §6.3). **Plain**: a relu layer with $W = I$, $b = 0$. It is exact only where its inputs are never negative, so `after` must be a relu layer; after a linear or tanh layer it would clip negative values and is refused. A relu output layer accepts it. **Paired**: a relu layer $[I; -I]$, $b = 0$, of twice the width, using $x = \operatorname{relu}(x) - \operatorname{relu}(-x)$, exact after any layer. When a layer follows, its $W$ becomes $[W, -W]$ with the same bias, and one layer is added; after the last layer a linear $[I, -I]$ with bias 0 is added too, so the outputs keep their width. On the compiled list of §6.4 the plain identity gives 57 → 99 after L1 and 57 → 69 after L2; on the line `arch 1-1 linear` the paired one gives `arch 1-1-2-1 linear relu linear layers L1 L1a L1b`.
- `add_near_identity_layer(net, after, ε)` (NB §6.4): a tanh layer $\varepsilon I$, $b = 0$, with $1/\varepsilon$ folded exactly into the next layer's $W$, or, after the last layer, a linear $(1/\varepsilon) I$ added. tanh has no exact identity: $|\tanh(\varepsilon h)/\varepsilon - h| \le \varepsilon^2 |h|^3 / 3$, and the next layer carries that error through its weights, $\sum_j |W_{ij}|\, \varepsilon^2 |h_j|^3 / 3$ for output i. After N0's L2 with ε = 1/100 the worst error over the 125 points is 0.024894. ε must be positive.

**An input nobody listens to (GROW-SILENT-INPUT).** An extension of NB §6.1, moved to the input side.
- `add_silent_input(net)` gives the first layer one more column, last, all zero: the network reads one more input, and no unit hears it.
- On the old inputs, with any value of the new one, the outputs do not change, for every activation.
- The column goes last, so every address survives (L7). Inputs carry no names in the text, so nothing is renamed and nothing can clash, and every network accepts a silent input.
- A first layer of m units gains m weights: N0 gives 46 → 50.

### 6.6 Shrink: the growth laws run backwards (SHRINK-DEAD, SHRINK-MERGE, SHRINK-SILENT, SHRINK-IDENTITY, SHRINK-UNHEARD-INPUT)

NB §6 gives four ways to grow a network without changing its function, and GROW-SILENT-INPUT adds a fifth on the input side. Each has an inverse that removes what growth, or carelessness, added.

| Capability | Removes | Inverse of | Guarantee |
|---|---|---|---|
| SHRINK-SILENT | a unit whose outgoing column is all zero | NB §6.1 | exact, everywhere |
| SHRINK-MERGE | a unit whose row, weights and bias, is c times an earlier unit's; the earlier unit's outgoing column gains c times the later one's | NB §6.2, with §2.2 | exact, everywhere |
| SHRINK-IDENTITY | a ReLU layer with W = I and b = 0 after a ReLU layer, and the pair form relu(x) − relu(−x) | NB §6.3 | exact, everywhere |
| SHRINK-DEAD | units that are dead on the declared domain (BOUND-UNIT-STATUS) | NB §6.1, the dual: a unit that never fires | certified on that domain only |
| SHRINK-UNHEARD-INPUT | an input whose column in the first layer is all zero | GROW-SILENT-INPUT | exact, on the remaining inputs |

**Shrinking keeps the lower index.** Growth appends last, so removing the later unit gives back the network growth started from, weight for weight and name for name. Only hidden units are removed. A layer whose every unit would go keeps its lowest one, so no layer reaches width 0.
- `drop_unheard(net)` sweeps from the last hidden layer to the first, so a unit heard only by units it removed goes too. N0 with every output weight 0 shrinks to 3-4-1-2.
- `merge_duplicates(net)` takes c from the first nonzero entry of the earlier row; two all-zero rows merge with c = 1. The activation decides which c is allowed: relu needs c > 0, since $\operatorname{relu}(cz) = c\operatorname{relu}(z)$ only then; tanh needs c = ±1, since tanh is odd; linear allows any c ≠ 0. N0 with an L1 unit $[-3, 2, 1/2]$, bias −2 and column $[1, -2, 1/2, 3]$ merges into unit 1, whose L2 column becomes $[1, -5/2, 5/4, 13/2]$. The same unit at −2 times under relu is kept.
- `drop_identity_layers(net)` removes, until none is left, a plain identity directly after a relu layer, and the paired form: the relu $[I; -I]$ with the next layer's $[V, -V]$ folded back to $V$, or at the end the linear $[I, -I]$ removed with it. An identity relu after a linear layer clips, so `arch 1-1-1 linear relu` with both weights 1 is kept. A near identity is not exact and is kept: N0 with one after L2 stays 3-4-4-4-2.
- `drop_dead(net, box)` removes the relu units BOUND-UNIT-STATUS proves dead on the box. An L1 unit $\operatorname{relu}(x_0 + x_1 + x_2 - 7)$ added to N0 is dead on $[-2, 2]^3$ and goes, giving N0 back; on $[-2, 3]^3$ it is unstable and stays. With −6 its upper bound is exactly 0, and it is dead.
- `drop_unheard_input(net, input)` removes the named input when no unit of the first layer hears it. The inputs after it move down one, so a table read by the network must drop the same column: it is the one shrink that changes what the network reads. Refused: an input the network does not read; an input some unit hears, naming the first such unit (N0's input 1 is heard by unit 0 of L1); and the network's only input.

**Laws tested.**
- The function is unchanged everywhere, and for SHRINK-DEAD on the box.
- P never grows.
- `shrink(grow(θ))` equals θ exactly, for every growth move: a silent unit, a split unit, a plain and a paired identity layer, and a silent input.

### 6.7 The general reader (READ-GENERAL)

The notebook's two readers "read only networks that the compiler wrote" (NB §15.2). The general reader takes **any ReLU network on a finite integer domain**:

1. **Normalize.** Take the canonical form's steps without its refusals (SYM-CANONICAL, §6.3), then shrink (SHRINK-*). This removes what symmetry and growth added.
2. **Read by structure.** Try `by_structure`. If it returns a `RuleList` whose grade (READ-GRADE) is full agreement, stop.
3. **Synthesize.** Otherwise, search for a rule list:
   - The candidate comparisons are the steps the network itself draws: each first-layer unit's canonical whole-number form $a \cdot x \ge c$, together with its neighbour $a \cdot x \ge c + 1$.
   - Rule lists are tried in order of increasing size, up to a declared cap.
   - The first one in full agreement on the whole table wins.
4. **Answer "no rule"** if nothing within the cap agrees. NB §13, takeaway 7 shows that this is the right answer for random weights.

**Guarantee (B).**
- Every answer agrees with the network on the whole table, and READ-GRADE checks this independently.
- The size is minimal within the candidate set and the cap, not globally.
- The cost is exponential in the cap.

**As built.** `general(net, domain, cap) -> Result<Option<RuleList>>`, with `GENERAL_CAP = 6`; in Python `general(net, domain, cap=6)`.
- **The labels** are the network's decisions at every point of the domain's grid. A tanh network is refused (`InexactRefused`), as an exact forward pass refuses it, and a domain holding a value that is not whole is refused (`OutsideDomain`), since a reading has no answer there (§6.12).
- **Normalizing** is the canonical form, then the shrinks in this order: identity layers, unheard units, proportional duplicates, units dead on the domain's box, and unheard units again. None changes a decision on the domain.
- **A reading by structure** of the normalized network is returned when it agrees at every point. The cap does not bound it.
- **The candidates.** Each first-layer unit fires when $d \cdot x > t$, with $d$ its whole direction. It gives $d \cdot x \ge \lfloor t \rfloor + 1$ and $d \cdot x \ge \lfloor t \rfloor + 2$, each with its negation $<$. A comparison true at every point or at none is dropped, and so is one true at the same points as an earlier one. They are taken by unit, then threshold, then $\ge$ before $<$.
- **The search** tries total sizes $0, 1, \dots,$ cap. A list is built rule by rule over the points no earlier rule took. Each rule is a conjunction of $k$ candidates, $k$ ascending and in lexicographic order. It must take at least one remaining point, all with one decision, and every comparison in it must matter. The default is the one decision left. A remaining set that failed within a size is not tried again within it.

**Vectors** (D5 on its 512 points):
- **D5** and its symmetric copies read as D5's rule, by structure.
- **The hot unit (unit 3):** `if x0 < 2: 1`, `elif x1 >= 2: 0`, `elif x1 < 1: 0`, `elif x0 - x2 >= 1: 2`, `else: 1`. Its size is 4, and at cap 3 there is no rule.
- **The output bias (row 0):** `if x0 >= 2: 0`, `else: 1`, size 1.
- **D5 with rule 1's comparison written twice:** after merging, the merged unit carries weight $-2$ into its AND, which the structure reader does not read. The search finds `if x0 < 2: 1`, `elif x1 < 1: 0`, `elif x0 - x2 >= 1: 2`, `else: 1`. Its size is 3, one less than D5's own rule, and it agrees at all 512 points.
- **A network no compiler wrote,** `arch 1-1-2 relu linear` with relu$(x_0 - 2)$ against an output bias of $1/2$ on $\{0, \dots, 4\}$, reads `if x0 >= 3: 1`, `else: 0`.
- **The zero network** reads `else: 0` at size 0.
- **Random 3-6-3-3 networks, seeds 0–5, at cap 4:** `else: 1`, no rule, `else: 1`, `else: 0`, no rule, no rule.

**The smallest reading in a class.** `general`'s size is least among the network's own steps, not over all lists. `smallest(net, domain, weight, cap) -> Result<Smallest>` runs the same search over a declared class and returns what it proved. In Python it is `smallest(net, domain, weight=1, cap=6)`, which returns `(lower, best, exact)`.
- **The class** $\mathcal{L}_w$: first-match lists whose comparisons are $a \cdot x \ge c$ or $a \cdot x < c$, with $a \in \{-w, \dots, w\}^n \setminus \{0\}$ and $c$ any value $a \cdot x$ takes on the grid. A direction is taken with its first nonzero entry positive and its entries coprime. This loses no set of points: $-a$ gives the complements, and a common factor gives the same sets.
- **The order.** Directions go by $\sum_i |a_i|$, then in decreasing lexicographic order. Within one direction the values go ascending, $\ge$ before $<$. A comparison true everywhere or nowhere is dropped, and so is one true at the same points as an earlier one.
- **The search** is `general`'s, by total size $0, 1, \dots,$ cap, with two cuts, which both searches share:
  - a branch whose remaining points carry $d$ decisions with fewer than $d - 1$ comparisons left is stopped, since each rule takes one decision and the default one more;
  - a conjunction whose points are already of one decision is not grown, since the shorter rule takes a superset of its points with that decision, so a list with the longer rule is never the least.
  - Both drop only lists that are not the least, so `general`'s answers are unchanged.
- **What it returns.** With $s^\ast = \min\{\,|L| : L \in \mathcal{L}_w,\ L(x) = \operatorname{decide}(\theta, x)\ \forall x\,\}$:
  - **Found at size $s \le$ cap:** `lower` $= s = s^\ast$, `best` that list, `exact` true. Every size below was searched in full.
  - **Nothing within the cap:** `lower` $=$ cap $+ 1 \le s^\ast$, and `exact` false. `best` is `general`'s reading at the same cap when every comparison in it lies in $\mathcal{L}_w$, so it is larger than the cap; otherwise there is none.
- **Never a size it has not proved.** The bound holds for $\mathcal{L}_w$ only: a list with a larger weight may be smaller.
- **Refused** (`OutsideDomain`): a weight of 0, and more than `DIRECTIONS` $= 4096$ directions, $((2w + 1)^n - 1)/2$. On three inputs, weight 9 is taken and weight 10 is refused. Whatever `general` refuses is refused too. In Python a `cap` or `weight` that is not a count, such as −1, `True` or `1.0`, is `OutsideDomain`, as for `general` and the socket's `Reader`.

**Vectors of the smallest reading** (seed 20261204, cap 4):
- **D1**, weight 1: exact at 1, `if x0 >= 10: 1`, `else: 0`. **D2**: exact at 2, `if x0 < 4: 0`, `elif x0 >= 8: 0`, `else: 1`.
- **D3**, weight 1: exact at 2, `if x0 + x1 < 1: 0`, `elif x0 + x1 >= 2: 0`, `else: 1`. **D7**, weight 2: exact at 2, `if x0 - x1 < 0: 1`, `elif x0 - x1 >= 1: 2`, `else: 0`.
- **D5**, weight 1: exact at 3, `if x0 < 2: 1`, `elif x1 < 1: 0`, `elif x0 - x2 >= 1: 2`, `else: 1`. That is one less than D5's own rule, and it is the list `general` finds for D5 with rule 1's comparison written twice. At cap 2 it is unresolved: `lower` 3, and `best` is D5's own rule, size 4, read by structure.
- **The output bias (row 0)**, weight 1: exact at 1, `if x0 >= 2: 0`, `else: 1`.
- **Compiled lists**, weight 1. `if x0 >= 3 and x1 >= 2: 1`, `else: 0` on $\{0..7\}^2$ is exact at 2, its own size. `if x0 + x1 == 3: 1`, `elif x0 <= 1 and x1 >= 5: 2`, `else: 0` on $\{0..5\} \times \{0..6\}$ is exact at 4, its own size, since `==` takes two comparisons. The list found need not be the source list: the conjunction comes back as `if x0 < 3: 0`, `elif x1 >= 2: 1`, `else: 0`.
- **Six-bit parity (D4)** is the costly case: at cap 3 it is unresolved with `lower` 4. A capped search never reports the six-comparison threshold chain as the least.
- **An empty grid** is refused, as `general` refuses it.
- **D6**, weight 2: exact at 3, `if x0 < 5: 0`, `elif x1 < 2: 0`, `elif x0 + 2*x1 >= 35: 0`, `else: 1`.

### 6.8 Repair with nobody reasoning (FAULT-INVISIBLE, REPAIR-VISIBLE, REPAIR-INVISIBLE, REPAIR-BY-READING)

**Invisibility (FAULT-INVISIBLE).** A fault is invisible when the **multiset of weights is unchanged**: NB §5 lists swapped outputs and mirrored inputs. `is_invisible(faulty, healthy)` holds when the two have the same widths and activations and, **in every layer, the same multiset of weights and the same multiset of biases**. Then no statistic of a layer's weights that ignores their positions can see the fault (NB §15.1, item 3). Several things fail it: a weight exchanged with a bias, a number moved to another layer, and another activation. Two equal networks pass it, since the empty fault moves nothing. The check is exact.

**The three repairs.** Each takes the faulty network, the specification as a `RuleList`, and the domain it holds on: `visible(net, spec, domain)`, `invisible(net, spec, domain)`, `from_reading(net, spec, domain)`. **A repair agrees with the specification at every point of the domain** (the grade's agreement is 1). Each answers in one of three ways:
- `Some((net, None))`: the network already agrees, and is returned unchanged with no move;
- `Some((repaired, Some(move)))`: the repair, with the `Move` it made;
- `None`: it cannot repair.

A `Move` is one of three:
- `Outputs(order)`: row $r$ of the repair, with its bias, is row `order[r]` of the faulty network;
- `Inputs(order)`: column $c$ of the first layer is column `order[c]`;
- `Program(text)`: an edit program, one statement a line.

In Python a repair is `(network, move)` or `(None, None)`, with the move written `("outputs", order)`, `("inputs", order)` or `("program", text)`.

| Repair | Method | Bounded by |
|---|---|---|
| `invisible` | Enumerate the class. `invisible_candidates` lists the transpositions of two output rows and then of two input columns, $(i, j)$ with $i < j$: $\binom{a}{2} + \binom{d}{2}$ candidates, 6 for D5. The first that agrees is the repair | exact whenever the fault is one transposition |
| `from_reading` | Read the network with the structure reader. A network it cannot read is not repaired, and a reading equal to the specification leaves the network as it is. Otherwise try every renaming of the outputs, then every renaming of the inputs, each in lexicographic order of `order` without the identity. When the renamed reading equals the specification, the rows or columns are put in that order, and the result is kept if it agrees. At most `RENAMINGS` $= 8!$ renamings each; more outputs or inputs than that allows are refused | the reader's scope. One renaming reaches beyond one transposition, for example a cycle of three outputs |
| `visible` | Leave a network that agrees as it is: a network compiled from `2*x0 >= 4` has a unit with the common factor 2, and is not broken. Otherwise divide every first-layer unit whose weights and bias are whole with a common factor $g > 1$ by $g$, and set every output bias to the margin law's value (NB §3.4): 1 on the specification's default, 0 elsewhere. The result is kept if it agrees | one family of faults |

**Vectors.** These use D5 and its four faults, graded on its domain of 512 points.
- **The faults' agreement:** 7/16, 11/32, 3/32 and 55/256.
- **The six candidates, in order:** on swapped outputs (1, 2) they agree 0, 0, 1, 31/128, 207/256 and 59/256; on mirrored inputs (0, 2), 3/64, 37/256, 207/256, 9/32, 1 and 9/32.
- **`invisible`:**
  - The hot unit and the output bias give `None`.
  - Swapped outputs give D5 with `Outputs([0, 2, 1])`, and mirrored inputs give D5 with `Inputs([2, 1, 0])`.
  - D5 itself is returned unchanged.
  - Both invisible faults together give `None`.
- **`from_reading`:** the same answers. A cycle of three outputs, which `invisible` cannot repair, it repairs to D5.
- **`visible`:**
  - The hot unit gives D5 with `L1.W[3, :] *= 1/20` and `L1.b[3] *= 1/20`. The output bias gives D5 with `L3.b[0] = 1`. The two exchanges give `None`.
  - The network compiled from `if 2*x0 >= 4: 1`, `elif 3*x1 < 6: 2`, `else: 0` on $\{0, \dots, 4\}^2$ is returned unchanged, and so is the same network with unit 0 made hot. That fault changes no decision on the domain, so a visible fault can be harmless there.

**How the arms are judged.** All three are *arms*: they run beside ARM-NO-EDIT, ARM-REFERENCE, ARM-PLACEBO, ARM-RANDOM-SEARCH, ARM-MAJORITY, ARM-TRAINED under the same protocol and are judged by the same rule (STAT-PREREGISTERED). That rule is **a full repair on the report part**, because NB §12 shows that partial recovery is reached by random search alone.

### 6.9 Oracle, seed and ledger (ORACLE-BUDGET, ORACLE-FREE-GATES, ORACLE-HOST, ORACLE-BATCH, ORACLE-RESCORE, ORACLE-RUN-BYTES, SEED-STREAMS, LEDGER-HASH-CHAIN, LEDGER-REPLAY)

**The oracle.** The separations of NB §11.1 are enforced by **types**, not by discipline. The host owns a table's three parts; the programmer holds only an `Aim`, which borrows the host and reaches nothing but the aim part.

```rust
pub struct Budget(pub u32);                 // at most B scored calls; Budget(0) is the zero-feedback setting
pub struct Batch(usize);                    // Batch::new(n), n ≥ 1; n may exceed the aim part
impl Batch {
    pub fn new(n: usize) -> Result<Self, Error>;
    pub fn size(self) -> usize;
    pub fn draw(self, stream: &mut Stream, points: usize) -> Result<Vec<usize>, Error>;  // n picks, each below(points)
}
pub struct Host { /* parts, gate limits, budget and calls, report_read, mode, batch stream, offers */ }
pub struct Aim<'h> { host: &'h mut Host }  // the only handle a programmer ever holds

impl Host {
    pub fn new(table: &Table, parts: Split, budget: Budget, batch: Option<Batch>, mode: Mode,
               seed: Option<Seed>, max_params: Option<u128>) -> Result<Self, Error>;
    pub fn aim(&mut self) -> Aim<'_>;
    pub fn offer(&mut self, candidate: &Candidate) -> Ticket;        // the gates, the budget, the count, the batch
    pub fn score(&self, ticket: &Ticket) -> Result<(Option<Rational>, Vec<Gate>), Error>;  // changes nothing
    pub fn keeps(&self, candidate: &Network<Rational>, incumbent: &Network<Rational>) -> Result<bool, Error>;
    pub fn report(&mut self, net: &Network<Rational>) -> Result<Rational, Error>;  // once; then Err(ReportRead)
    pub fn record(&mut self, start: &Network<Rational>, best: &Network<Rational>, r#final: &Network<Rational>,
                  seen: Option<(Rational, Rational)>) -> Result<Run, Error>;      // the one reading, for a run
    pub fn max_params(&self) -> u128;                                // the size gate's limit
}
impl Aim<'_> {
    pub fn evaluate(&mut self, candidate: &Candidate) -> Result<(Option<Rational>, Vec<Gate>), Error>;
    pub fn calls(&self) -> u32;
    pub fn remaining(&self) -> u32;
}
pub struct Ticket { /* the offer's place, the call's place, the network, the batch's indices */ }
impl Ticket {
    pub fn offer(&self) -> u64;                                      // its place among the host's offers
    pub fn call(&self) -> Option<u32>;                               // its place among the scored calls, or None
}
pub fn rescore_exact(net: &Network<Rational>, points: &[Point]) -> Result<Rational, Error>;
```

**The host.**
- **The gate limits** are the table's inputs, the reference's outputs and, unless `max_params` says otherwise, the reference's parameter count: a candidate may not be larger than the network it replaces. `max_params()` gives the limit the gate uses. An observed table's reference is its majority lookup (§6.11), whose size grows with the inputs seen, so there the default admits far more than a rule's network: on D5 the reference has 57 parameters, and the lookup of D5's own points 292571.
- **The mode** is exact or float, and every score the host takes uses it. An interval mode is refused, and so is float mode on a curve, whose values are scored exactly.
- **A batch needs a seed**; without one the host is refused. Without a batch, every call scores on the whole aim part.
- **`keeps`** is true when the candidate's score on the select part is at least the incumbent's. It costs nothing and changes no count, and its answer never reaches the programmer.
- **`report`** scores the report part. It costs no call and may be read after the budget is spent, but only once: the second reading is refused with `ReportRead`, whatever the network.
- **`record`** is the same one reading, made for a run (§6.14): it takes every report-part score the gains need at once, and after it the report part cannot be read again.

**What `evaluate` does, in order:**
1. **Gates.** The candidate is a network, layers as written, or text, which is read under the grammar (L6) and is unreadable when it does not parse. An unreadable candidate fails the shape gate; `text::parse` names each unreadable line and its reason, such as `line 2 does not read: 1 value for 2 places`, and costs no call. The four gates run first. A candidate that fails them is answered `(None, gates)` and does not change the call count (NB §11.1, item 2; NB §7.3). The gates answer even after the budget is spent.
2. **Budget.** If `calls == B`, the call is refused with `BudgetSpent`.
3. **Score** on the whole aim part, or on a fresh batch of `n` points drawn **with replacement**, each `below(|aim|)`, from the stream `"oracle.batch"` (NB §11.2), so that the noise law of NB §8.1 applies as written. The batch draws itself: `Batch::draw` takes the next `n` draws `below(points)` on the stream it is given, and the host gives it its stream and the aim part's size, so the same seed gives a caller the host's batches. `points = 0` is refused and moves the stream not at all. One counter runs through all of the host's calls, and a refused call draws nothing. A batch score is right/n, with repeats counted. A call past the gates and the budget is counted and draws its batch even when its score cannot be computed, such as an exact score whose denominators overflow: its refusal is then its answer.

**Offered, then scored.** `evaluate` is two steps, and a caller may take them apart:
- `offer` takes steps 1 and 2, counts the call and draws its batch. Everything that fixes the call is decided there, in offer order. It never fails: a candidate that fails the gates, or a call past the budget, is answered in its ticket at once and costs nothing.
- `score` takes step 3 on the ticket's points, the whole aim part or the batch's indices, and reads nothing else. It changes nothing, so it gives the same answer whenever and however often it is asked. Tickets may be scored in any order, or at once, and answer as the same candidates evaluated one by one. A ticket whose batch does not index the host's aim part is refused with `OutsideDomain`.
- A ticket holds the candidate and the batch's indices, never the select or the report part.

On D5, split with seed 20261204, the hot unit 3 scores 109/255 on the aim part, 54/127 on the select part and 61/130 on the report part. Scored five times on batches of 64 from the same seed, it scores 15/32, 27/64, 15/32, 29/64 and 1/2, and the stream stands at 320 draws.

**Two modes (ORACLE-RESCORE).** `rescore_exact` is the exact agreement on points. On a network whose weights and inputs are whole numbers, float mode gives the same scores (NB §11.3): the reference and the four planted faults of D5 agree in both modes on each of the three parts.

**A run as bytes (ORACLE-RUN-BYTES).** `Run::bytes` writes an arm's run (§6.14) as ledger fields, each `<name> SP <byte length> LF <value> LF` as a record's are, in this order:
- `record arm-run`;
- `calls`;
- `seen`, the first and the best score seen joined by a space, or `-`;
- `aim` and `held-out`, the scores of `start` and of `best`, each pair joined by a space;
- `reported` and `ceiling`;
- `start`, `best` and `final`, each a network in its grammar.

Every score is exact, `p/q` in lowest terms, in either mode: a score counts the points decided right, and float mode changes only how each decision is taken. `Run::digest` is the SHA-256 of the bytes. On D5, split with seed 20261204, the no-edit arm on the hot unit 3 at budget 2 writes 1011 bytes, the same in both modes, with digest `8f2e2962…2dcf27`.

`Run::read` reads the bytes back to the same run, so every run that reads writes the bytes it was read from. It refuses with `OutsideDomain` and the operation `an arm's run read from bytes`, naming the first field that does not read:
- bytes that are not ledger fields: `its bytes are not ledger fields`;
- a field missing or out of place: `` field 7 is `best` where `start` belongs ``;
- a number or a network that does not read: `` `seen` is not two exact numbers: "1/2" ``, `` `final` is not a network ``;
- bytes that do not write back to themselves: `it does not write back to the same bytes`.

**The seed.**
- `Seed(u64)`. Each stream is keyed by the seed together with the stream's name: $K = \operatorname{mix}(\text{seed} \oplus \operatorname{fnv1a}(\text{name}))$, with `fnv1a` the 64-bit FNV-1a hash of the name's UTF-8 bytes (Fowler, Noll and Vo, 1991).
- The generator is built into the crate and is counter-based, so the k-th draw of a stream needs none of the k−1 draws before it. Draw k is $\operatorname{mix}(K + (k+1)\,\gamma \bmod 2^{64})$ with $\gamma$ = `0x9e3779b97f4a7c15`, SplitMix's golden gamma (Steele, Lea and Flood, 2014), and `mix` is Stafford's Mix13 finalizer (2011).
- A uniform integer in `0..n` rejects a draw $x \ge \lfloor 2^{64}/n \rfloor\, n$ and takes the next counter, and is otherwise $x \bmod n$. A uniform float in $[0, 1)$ is $(x \gg 11) \cdot 2^{-53}$.
- The arithmetic is integer only, so every wheel platform draws the same bits. A second implementation reproduces the test vectors: for seed 20261204 the stream `data.D1.threshold` has key `0x5297749bed14b61d` and first draw `0xefce3f2eccc6cf7a`.
- **The random network.** `Network::random(widths, seed, numerators, denominators, acts)` draws from the stream `net.random`. Unit by unit, it draws each weight of the unit's row and then its bias as `n/d`, with `n` drawn uniformly from the numerators and then `d` from the denominators.
  - The defaults are ±1…±4 and 1, 2, 4, so a default draw is dyadic and has no zero.
  - A unit whose row and bias equal an earlier unit's in the same layer is drawn again, so the units of a layer are **pairwise distinct by value** and a reordering always changes the weights. Values, not drawn pairs, are compared: `2/2` and `1/1` are one value. With numerators and denominators both `[1, 2]`, seed 0 and widths `[1, 6]`, the draw is `W = [1/2, 1, 2, 1, 2, 1/2]`, `b = [1, 1, 1, 2, 2, 1/2]`; comparing pairs would have kept the equal units `(1, 1)`.
  - A layer that needs more distinct units than its values allow, $k^{\,\text{inputs}+1}$ for $k$ distinct values, is refused: those values give 3, so `[1, 9]` is built and `[1, 10]` is refused ("3 distinct values cannot give 10 distinct units").
  - **Its cost** (0.8.7). The values are counted once, and only up to the widest layer's units: $k \ge r$ distinct values give $k^{\,\text{inputs}+1} \ge r$ distinct units, so the count is exact whenever a layer is refused. Each unit is drawn into one buffer and compared, as numbers, with the units the layer already holds, read in place: one by one in a layer of at most 64 units, and in a wider one only with those whose first eight values fold to the same 64-bit key. 64 is where the two cost about the same, measured. The draws, and so every network, are 0.8.6's. Until 0.8.7 a layer was drawn beside a copy of its units, searched one by one, so it took twice its memory while it was drawn and time quadratic in its width and in the lists. Measured on one machine, release builds: widths `[3, 16384, 1]` took 443 ms and now take 6.1 ms; widths `[1, 1, 1]` over numerators −2000 … 2000 and denominators 1 … 40, 3.3 s and now 7 µs; widths `[784, 512, 10]` reached 29.8 MB of heap and now 13.1 MB, the network's own 13.0 MB and little more.
  - `acts` defaults to relu for the hidden layers and linear for the output.
- Stream names are part of the API and are written into the ledger header: `data.D1.threshold`, `data.split`, `oracle.batch`, `arm.placebo`, and so on.

**The ledger.**
- **Records.** A ledger is an append-only sequence of records. A record's canonical bytes are its fields in a fixed order, each written `<name> SP <byte length> LF <value> LF`. The length is in bytes, so a value may hold any text, line breaks included. The order is:
  - `kind`;
  - `prev`, the lowercase hex SHA-256 of the record before, and 64 zeros for the first;
  - `streams`, each stream the step drew as `name@before..after`, joined by commas, or `-`;
  - the kind's `in.*` fields and its `out.*` fields, in the order the kind declares them.
- **Values.**
  - A whole number is written in decimal.
  - A fraction is `p/q` in lowest terms, with the sign on `p`.
  - A network is its grammar text.
  - Gate names are joined by commas.
  - An absent value or an empty list is `-`.
  - An answer is recorded verbatim.
- **The hash.** SHA-256 (FIPS 180-4) is implemented in the crate. It gives the five published vectors (`""`, `"abc"`, the 448-bit and the 896-bit message, a million `a`), and it equals the standard library's at every length from 0 to 200 bytes (`tests/test_ledger.py`). It reads the message's whole 64-byte blocks where they lie and writes out only the tail and its padding, at most two blocks, so a digest holds nothing beside the bytes it hashes; the crate's own test checks every tail from 0 to 300 bytes against the message padded whole. It can also be fed in pieces, and the bulk values, int8 vectors (§6.24) and blocks (§6.21), hash their bytes as they write them, so their `digest()` holds no copy of them at all: in JavaScript the digest of 6,000 int8 vectors of 4,096 dimensions leaves the module's memory as it was.
- **The end.** `Ledger::end` appends `{kind end, streams -, out.records n}`, where n counts the records before it. Without an end, a cut ledger would be a valid prefix of itself. Appending after the end, ending twice, and appending the kind `end` by hand are refused. `first_break` gives the first record whose `prev` is wrong.
- **A chain alone.** `Chain` keeps only what the next record needs: the head, the hash of the last record or 64 zeros before the first; the count of records; and whether it has ended. `append(record)` and `end()` check what `Ledger` checks, in its words, and give the record's bytes, which the caller keeps where it likes. `Chain::resume(head, count)` goes on from a head and a count as a chain gave them. It refuses, with the operation `a chain`, a head that is not 64 lowercase hex digits, and a count of 0 with a head that is not 64 zeros, or the reverse. A `Ledger` is a chain that keeps its records, so the bytes a chain gives, joined, are the bytes a ledger of the same records keeps, with the same head, however often the chain is resumed between them.
- **A session** (`Session::new(task, seed, budget, batch, mode)`) records an oracle session.
  - The header is `{kind header, streams -, in.seed, in.task, in.budget, in.batch, in.mode, in.streams}`, where `in.batch` is `-` without a batch.
  - `Session::with_rule(…, rule)` (in Python, `Session(…, rule=rule)`) adds `in.rule`, the success rule's text (§6.16), last in the header. The rule is then fixed in the same chain as the run, before any answer. Without a rule the header is unchanged, so every earlier ledger keeps its bytes. Replay reads the rule back from its text, and a text that is not a rule replays to `(0, in.rule)`. With P2 at budget 2, the vector session's header is 292 bytes and hashes to `6959bc16…feac2`.
  - `Session::declared(…, &Declared { rule, view, before })` (in Python, `Session(…, rule=, view=, before=)`) fixes up to three things before any answer, each optional and absent by default, last in the header in this order:
    - `in.rule`, as above;
    - `in.view`, the digest of the view the programmer is given (§6.17), 64 lowercase hex digits, or the session is refused;
    - `in.before`, the calls the programmer's server answered before the session (§6.18).
    A header without them keeps its bytes. Replay reads each one back, and a value that does not read replays to `(0, in.view)` or `(0, in.before)`. A count written with a leading zero does not read.
  - The one seed fixes the table's draws, the split and the batches: `from_rule(task, seed)`, `split(table, seed)`, and the host's batches.
  - `in.streams` names the session's streams in the order they are used: `data.<task>` when the table draws, then `data.split`, then `oracle.batch` with a batch.
  - `evaluate(answer)` records `{in.candidate, out.score, out.failed, out.refused, out.calls}`, whatever the oracle answers. `report(answer)` records `{in.network, out.score, out.refused}`. A refusal is a result, so it is recorded, then raised, and the call draws nothing. A report whose text does not read records `out.score -` and `out.refused OutsideDomain`, the candidate's own refusal. Nothing reached the report data, so the report is not spent: after `report("not a network")`, `report("arch 3-2 linear")` in the session below still scores 6/65.
  - `offer(answer)`, `score(ticket)` and `commit(ticket, result)` take `evaluate` apart, as the host's `offer` and `score` do. The record's streams and calls are fixed at the offer, and `commit` chains records in offer order: a record waits until every offer before it is committed, and `commit` gives how many it chained. **However the answers are committed, the ledger is the one the same answers give one by one.** `evaluate` is offer, score and commit, so it chains after every offer before it. A ticket committed twice, or not offered in the session, is refused with `OutsideDomain`. A report is refused, and not recorded, while an offer waits for its commit, since the report comes after every call. In Python and JavaScript a ticket keeps the answer `score` gave it, and `commit(ticket)` takes only the ticket, scoring it then if it never was.
  - `finish()` chains every offer still waiting, in offer order, scoring on the host any whose answer was never committed, and ends the ledger.
- **Replay (LEDGER-REPLAY)** reads the seed, the task and the settings from the header and the answers from the records. It derives every other byte again, and gives the first `(record, field)` that differs, or `NoEnd`. **A ledger that replays is reproduced byte for byte.** A Frontier run can therefore be audited: the open part is recorded, and everything else is derived again. The chain alone does not stop someone who rewrites the whole ledger; replay does. An answer is the open part, so a ledger whose answers were changed and rechained replays without a difference.

**Vectors.** The session is D5 with seed 20261204, `Budget(2)` and `Batch(8)`, in exact mode.
- Its answers are the dense texts of D5, of the hot unit 3, and of D5 with `L1.W[0, 0] = 10000000`, then `not a network`, then the hot unit again. The report reads D5.
- The five evaluates record, as `(score, failed, refused, calls, streams)`:
  - `(1, -, -, 1, oracle.batch@0..8)`;
  - `(1/2, -, -, 2, oracle.batch@8..16)`;
  - `(-, bound, -, 2, -)`;
  - `(-, shape, -, 2, -)`;
  - `(-, -, BudgetSpent, 2, -)`.
- The report records 1, and the end records 7.
- The records are 212, 481, 486, 475, 194, 477, 431 and 112 bytes. The header hashes to `aae85bd6…23baf7` and the head is `42282de2…ac9dc0`.
- **Tampering.**
  - Changing record 2's score breaks the chain at record 3, and replays to `(2, out.score)`. Rechained, the chain holds, and the replay still gives `(2, out.score)`.
  - Cutting the last two records gives `NoEnd`.
  - Removing the free evaluate and rechaining gives `(6, out.records)`.
  - Changing the header's seed gives `(1, prev)`, and rechained it gives `(2, out.score)`.

### 6.10 The socket and the Python carrier (SOCKET-PROGRAMMER, SOCKET-ZERO-FEEDBACK, SOCKET-BUDGETED, SOCKET-RECIPE, SOCKET-READER, SOCKET-HEALTHY)

```rust
pub enum Answer { Network(String), Edit(String), Recipe(Recipe), Reading(String), Choice(usize), Nothing }
pub struct Outcome { pub answer: Answer, pub verdict: Verdict, pub calls: u32, pub view: String }
pub struct Readings { pub network: Outcome, pub twin: Outcome, pub copy: Outcome, pub random: Outcome,
                      pub same: bool, pub exists: bool, pub random_right: bool, pub order: [usize; 4] }

pub enum Setting { Once, Budgeted, Recipe, Healthy }   // name() and FromStr: "once", "budgeted", "recipe", "healthy"
impl Session {                                         // a task posed in a setting, driven by the caller
    pub fn start(setting: Setting, task: &Task, host: Host) -> Result<Session>;
    pub fn view(&self) -> &[u8];
    pub fn digest(&self) -> &str;
    pub fn offer(&mut self, candidate: &Candidate) -> Ticket;
    pub fn score(&self, ticket: &Ticket) -> Result<(Option<Rational>, Vec<Gate>)>;
    pub fn calls(&self) -> u32;
    pub fn remaining(&self) -> u32;
    pub fn submit(self, answer: Answer) -> Result<Outcome>;
}
impl Reader {                                          // the reader setting, driven by the caller
    pub fn start(task: &Task, seed: Seed, cap: usize) -> Result<Reader>;
    pub fn order(&self) -> [usize; 4];
    pub fn view(&self, network: usize) -> Result<Vec<u8>>;
    pub fn submit(self, answers: [Answer; 4]) -> Result<Readings>;
}
```

**The view** is `Task::bytes` (§6.17): exactly the **Given** and the **Find** of a problem statement (NB §5) and nothing of its **Scored by**. The programmer reads it as bytes; the outcome keeps its digest.

**The library never calls the programmer.** The programmer is whoever answers: code, a person, or a model behind a server, which may answer asynchronously. The caller drives a socket as a value, a `Session` in its `Setting` or a `Reader`, and awaits anything it likes between the steps; fastwsp takes values and gives values (§1.2). So a programmer may answer asynchronously with no callback and no thread: `tests/test_host.py` drives a plan's sessions at once with asyncio and `tests/test_ledger.py` a session's tickets, answers landing in any order, and `tests/test_js.mjs` does both with promises, and each gives the record and the ledger the same sessions give one by one. Guard 5 in `tests/test_layout.py` holds the core to it: no public signature takes a closure or a trait object through which it would call the caller, `Network::map`'s pure function over its own values excepted, and nothing starts a thread.

**A session's steps.** `Session::start(setting, task, host)` refuses what the setting refuses, writes the view and holds the host, with its select and report parts; it is never read as a value. The caller shows `view` to its programmer, `offer`s the candidates it sends and `score`s them when it likes, in any order or at once (§6.9), and `submit`s the one answer, which is scored with `Task::score`. `submit` takes the session, so no call can be offered after the answer, and a run's calls are exactly the calls that informed its answer. A zero-budget call is `start`, then `submit`: an offer is answered `BudgetSpent` at once. `Answer::reply` gives the reply scored:
- a network, an edit or a reading is its text;
- a recipe is realized (§6.19) and written as network text, and one that does not realize is nothing;
- a choice is its index;
- nothing does not read, and the verdict says so.

`Answer::text(kind, text)` reads a text as the task's kind asks: a network for write and grow, an edit for repair and healthy, a reading for read, and nothing for choose. `Answer::form` names the variant. The oracle scores networks: a programmer scores an edit by applying it to the network in its view with `edit::apply`, which costs no call and refuses an edit that does not read with its reason, such as `an edit has no arch line`. `Outcome::calls` is the scored calls the programmer spent.

**Refusals at the start.**
- Every setting refuses a host whose calls left are not the budget the view states, so the view never lies about the budget.
- `Once` refuses a host with calls left, so every offer is `BudgetSpent` and costs nothing.
- `Budgeted` refuses a host with no calls left, which is `Once`'s setting.
- `Recipe` and `Healthy` take the budget the host holds, 0 or more. `Recipe` refuses a task other than write or grow, and `Healthy` a task other than P5.

**The recipe setting** takes a `Recipe` and nothing else. Another answer, even a right network as text, is refused in the verdict as "not a recipe", a result like any other. A recipe that does not realize does not read. Python and JavaScript each take a recipe in both their shapes, the `Recipe` itself or `{recipe}` holding a recipe or its text (in Python a `dict` with the key `"recipe"`), so a program moved from one to the other is read the same; that shape holding anything else is nothing.

**The reader** poses P4 four times, with no oracle: P4 forbids the table, so a `Reader` takes no candidates.
- **The four networks:**
  - the network itself;
  - its relabelled twin, with the output rows moved $y \to (y + 1) \bmod a$ and every number kept, so a reading that follows the weights moves its actions the same way and a recalled rule does not;
  - a symmetric copy (`sym::symmetric_copy` with the seed), the same function under other weights;
  - random weights at the network's widths and activations (`Network::random` with the seed).
- **The order** is drawn on the stream `socket.reader`, so a programmer that remembers its last answer cannot pass the copy by repeating it. `Reader::start(task, seed, cap)` builds the four tasks, draws the order and decides "exists", all at the start. The caller poses `view(i)` in `order`, or in any order it likes, and `submit`s the four answers by network.
- **What the controls report:**
  - `same` is true when the copy's reading and the network's both read and are one rule list (equal normal forms).
  - `exists` is whether `read::general` finds a reading of the random network within `cap`. Without one, "no rule", the answer nothing, is right.
  - `random_right` is also true for a reading in full agreement of size at most `cap`, even where `general` found none, since its candidate set is not every list.
- **Refused:** a task that is not P4; a curve, which has no labels to move; a network of one layer, which has no symmetric copy; tanh, which the exact reader refuses.
- **Vectors on D5's reference, seed 20261204, cap 4:**
  - The order is random, twin, copy, network, and the random network has no reading within the cap.
  - A reader that runs `general` on the network in its view scores (1, 4) on the network, the twin and the copy. It reads the copy the same, answers nothing on the random weights, and is right. Its twin reading is `if x0 < 2: 2` / `elif x1 >= 1 and x0 - x2 >= 1: 0` / `elif x1 >= 1: 2` / `else: 1`.
  - A reader that recalls D5's rule scores (0, 4) on the twin and (255/512, 4) on the random weights. It passes the copy and is wrong.
  - At seed 0 the random weights are constant: a reading exists, and nothing is wrong there.

**The healthy setting** poses P5, where leaving the network unchanged is a permitted answer. So here nothing is the empty edit and scores as unchanged, where `Once` and `Budgeted` would refuse it as not reading.

**The six sockets** fix the setting, not the programmer:

| Socket | Setting | Source | Status |
|---|---|---|---|
| `Setting::Once` | B = 0: one answer, with no look at a score | NB §1.5 | built |
| `Setting::Budgeted` | B ∈ {5, 10, 25, 50} | NB §14.1 | built |
| `Setting::Recipe` | the answer is a `Recipe`, realized by the crate | NB §9.2: a program's length does not grow with P | built |
| `Reader` | P4, with its three controls: the relabelled twin, a symmetric copy, and random weights | NB §5 | built |
| `Setting::Healthy` | P5, the negative control | NB §12.3 | built |
| `Session` | the programmer interface itself, Π(S, A, θ₀, 𝒪_B) → θ | NB §1.3 | built |

**From Python.** The user's code is the programmer; fastwsp is the host. The caller owns the loop:

```python
from fastwsp.host.socket import Session
from fastwsp.host.task import Task
from fastwsp.measure.oracle import Budget

def my_programmer(view, evaluate):     # user code: it may call anything, including a model
    text = ...                         # a network in the one grammar, an edit, a reading, or a Recipe
    score, failed = evaluate(text)     # Rust counts the call and applies the gates
    return text

session = Session("budgeted", Task.repair(table, faulty, 10, parts), table, parts, Budget(10), seed=7)
answer = my_programmer(session.view, lambda c: session.score(session.offer(c)))  # the caller may await here
out = session.submit(answer)
out.verdict, out.calls, out.view       # the exact score, the calls spent, the view's digest
```

`Session(setting, task, table, parts, budget, batch=None, mode="exact", seed=None, max_params=None)` builds a host of its own from the host's arguments, and has `view`, `digest`, `setting`, `offer`, `score`, `calls`, `remaining` and `submit(answer)`. `Reader(task, seed, cap)` has `order`, the names in the order to pose them, `view(name)` and `submit({name: answer})`, where a name not given is answered with nothing. A session cannot be used after its answer is submitted: `offer`, `score` and `submit` then raise `OutsideDomain`.

An answer is read in this order:
- a `Recipe` is a recipe;
- a `str` is read by `Answer::text` for the task's kind;
- an `int` that is not a `bool` is a choice;
- anything else is nothing.

`Outcome` gives `answer`, `form`, `verdict` (the tuple of `Task.score`), `calls` and `view`. A programmer that fails is the caller's to handle: it submits `None`, which is a result like any other.

**Inside the binding crate**, every function has the same shape:

```rust
#[pyfunction]
fn sym_canonical(net: &PyNetwork) -> PyResult<PyNetwork> {
    fastwsp::law::sym::canonical(&net.0).map(PyNetwork).map_err(to_py)
}
```

The matching Python file contains only this:

```python
"""fastwsp.law.sym: the symmetries of weight space (NB §2)."""
from fastwsp._fastwsp import sym_canonical as canonical, sym_flip as flip, sym_permute as permute, \
    sym_rescale as rescale, sym_symmetric_copy as symmetric_copy
__all__ = ["canonical", "flip", "permute", "rescale", "symmetric_copy"]
```

**The carrier contract.**

1. A `#[pyfunction]` body is one call to one `fastwsp::` path, plus conversions. It has no branch beyond `?`.
2. A value crosses as a frozen `#[pyclass]` that mirrors one Rust type and computes nothing of its own. Its methods are its getters, `__repr__`, equality and hashing, and single calls into the crate, such as `Rational`'s arithmetic or a network's `weights`.
3. A flat name in `fastwsp._fastwsp` is `<module>_<name>`, such as `sym_canonical` or `data_Table`, and a Python file re-exports it as `<name>`.
4. A Python file contains a docstring, `from fastwsp._fastwsp import … as …` lines and `__all__`, and nothing else. It exports exactly what it imports.
5. Exact numbers cross as `fractions.Fraction`, never as `float`. Only what is a double by its law crosses as `float`: a float-mode output and a float error bound. An interval crosses as `Interval`. Network and edit texts cross as `str`.
6. Long calls release the interpreter lock. The core is pure and needs none.
7. No Python callable crosses into Rust as a programmer: the caller drives the sessions, and a programmer's crash is the caller's to turn into an answer, such as `None`. **A programmer's crash is a result, not a fastwsp error.**
8. Errors (L13): `fastwsp.Refused` is the base class, and there is one subclass for each `Error` variant, with the same name. Each variant's fields cross with the first function that returns it.

**What the binary module carries.**
- `__version__`, and `__profile__`, `"release"` or `"debug"`, the profile it was built with;
- the registry (`registry_capabilities`, `registry_strata`, `registry_bands`, `registry_conformance`), the classes of its records (`registry_Capability`, `registry_Stratum`, `registry_Band`, `registry_CheckGroup`), and `error_names`;
- the value classes, one for each Rust type that crosses, among them `data_Table`, `data_Split`, `data_Draws`, `build_Recipe`, `read_RuleList`, `oracle_Host`, `oracle_Aim`, `oracle_Run`, `oracle_Ticket`, `socket_Session`, `socket_Reader`, `protocol_Plan`, `stat_Gains`, `stat_SuccessRule`, `stat_Evidence`, `task_Task`, `protocol_Record`, `socket_Outcome`, `socket_Readings`, `ledger_Ledger`, `ledger_Session` and `ledger_Chain`;
- the functions of the capabilities, among them `count_params`, `count_rounding_shift`, `net_forward` (with `mode` and `radius`), `num_float_error`, `text_parse`, `edit_apply`, `sym_canonical`, `table_agreement`, `build_compile_rules`, `gate_check`, `data_from_rule`, `data_split`, `fault_plant`, `read_grade`, `read_by_structure`, `oracle_rescore_exact`, `stat_se`, `stat_selection_gain`, `stat_gains`, `arm_random_search`, `repair_from_reading`, `protocol_plan`, `protocol_judge` and `ledger_replay`, and the value class `seed_Seed`, whose `draw(name, k)` gives draw k of a stream;
- `Refused`, with one subclass for each `Error` variant (L13).

A table, a split, an observed table, a run and a reply give their bytes as `bytes`, and each class reads them back with a static method, `Table.read(data)` or `Reply.read_all(data)`. A chain's `append(kind, fields, streams)` takes a record as `Ledger.append` does and gives its bytes.

`fastwsp.capabilities()` and the module `fastwsp.registry` re-export the registry, and `fastwsp.registry` its records' classes, `Capability`, `Stratum`, `Band` and `CheckGroup`. A module's `__all__` holds the entries of its capabilities.

**Types.** The package is typed: a stub beside each module, `<module>.pyi`, and the marker `py.typed`, both in the wheel. `tools/stubs.py` writes every stub from the binding. The names, parameters and defaults are the installed module's, and the types are those of the Rust signatures in `lib/python/src/lib.rs`: a `Vec<T>` going in is a `Sequence`, a count an `int`, an exact number `Rational | int | Fraction`, and a frozen `#[pyclass]` is a `@final` class. Where the binding builds a value by hand, as a `Fraction` or a tuple, Rust types it `PyAny`, so the tool's table `BUILT` states its Python type, and the tool refuses a `PyAny` the table leaves out or an entry Rust already types. Where an argument decides the type, as `forward`'s `mode` or `interval`'s `layers` does, the stub has an overload for each case. Where only the data decides it, as a label's type or a verdict's figures, the type is `Any`, as typeshed writes it, so a caller need not test what the data already says. `tests/test_stubs.py` holds every stub to what the tool writes; mypy's `stubtest` finds no difference between the stubs and the installed module.

**Refusals in Python.** An exception carries its variant's fields as attributes: `GrammarError.errors` is the list of `(line, reason)`; `OutsideDomain` has `operation` and `reason`; `Overflow` and `InexactRefused` have `operation`; `BudgetSpent` has `budget`; `ReportRead` has none. A conversion that fails on the way in is refused the same way, never as a builtin error. A layer width must be an `int` of at least 1, and a count or an index an `int` of at least 0. A `bool`, a `float` or a smaller number is `OutsideDomain`, and a number too large for its Rust type is `Overflow`. An exact number is a `Rational`, an `int` or a `Fraction`; a `float` given for one is `InexactRefused`.

**The handle a Python programmer holds.** §6.9 keeps the oracle's separations with Rust types: the programmer only ever holds an `Aim`, which borrows the host. A Python object cannot hold a borrow, so the binding has handles of its own:
- `Host` is a frozen `#[pyclass]` that owns the Rust host behind a lock. It has `keeps`, `report`, `calls`, `remaining` and the property `aim`.
- `host.aim` is an `Aim`, a frozen `#[pyclass]` that holds a reference to its host. It exposes `evaluate`, `calls` and `remaining`, and nothing that reaches the select or report parts. Every `Aim` of a host shares the host's count.
- `evaluate` takes a `Network`, a text or plain layers, and returns `(score, failed)` with `score` a `Fraction` or `None`.
- A session holds its host, which nothing outside it reaches, and ends with its answer, so no call after the answer is counted or scored. Three reasons decide it:
  - a call after the answer informs no answer, so counting it would inflate an arm's calls where arms are compared at equal calls;
  - a cap that is not enforced at the session is exceeded silently;
  - a late call would change a record already closed.

**The JavaScript carrier.** `lib/js` carries calls the same way, through wasm-bindgen, into one WebAssembly module.
1. An exported function body is one call to one `fastwsp::` path, plus conversions. A flat name is `<module>_<name>`, as in Python, and a class keeps its Rust type's name, or takes its module's prefix where another module's class has the name: the socket's `Session` is `socket_Session`, beside the ledger's `Session`.
2. `js/api.js` only places names. Each sits where the Python package has it, `<stratum>.<module>.<name>`, with the name in camelCase: `fastwsp.make.data.from_rule` is `make.data.fromRule`, and `fastwsp.ground.edit.project_out` is `ground.edit.projectOut`. `tests/test_layout.py` holds every placed name to a Python name of the same module, and `js/index.d.ts` to the same names.
   - A class has each attribute of its Python class as a property, and its settings object each setting the Python constructor takes by keyword, both in camelCase, after the same number of arguments; `tests/test_layout.py` holds both.
3. Exact numbers cross as text in the one grammar, `"3/4"` or `"-2"`, never as a JavaScript number.
   - Going in, a safe integer, a `BigInt`, such a text or an object whose text it is, a `Rational`, is read exactly. Any other number, with a fraction, past $2^{53}$, `NaN` or infinite, is `InexactRefused`.
   - In the plain layers the gates read, a text is an exact number, so the layers `Network.layers()` gives read back exactly.
   - A `u64`, such as a seed or a draw, crosses as a `BigInt`. A `u128`, the size gate's limit `maxParams`, a parameter count or a priority weight, and an `i128`, a rational's numerator or denominator, come out as decimal text. A `u128` goes in as that text too, or as a whole number, a safe integer or a `BigInt` up to $2^{128} - 1$. A count or an index crosses as a number.
   - An interval of interval mode is `{lo, hi}`, of numbers; a box is one exact `[lo, hi]` per input, as Python's pairs; a float-mode output is a number.
4. What goes in may be given in the form that reads it, and a result that is absent is `null`.
   - A network, an edit, a candidate or a success rule is its text or the object, whose `toString()` is its exact text. A specification for a repair is a rule list's text, read against the network's inputs and outputs.
   - A rule is `[comparisons, action]`, each comparison `[coefficients, op, rhs]`, the shape `Lookup.rules` gives; an objective is `[coefficients, constant]`.
   - A certificate is `{bound, x, tree, leaves, branches, fixed}`, with its tree as nested arrays, `["branch", active, inactive]` and the like; `verify` reads one back by its fields, giving a reason for what does not read.
   - A run, like a reply, is the object or an object with its fields. A ledger record, a view, and the bytes of a table, a split, a run, replies or a fold cross as a `Uint8Array`.
   - An answer is a text, read as the task's kind asks: a whole number for a choice, a `Recipe`, or `{recipe}` with a recipe or its text, or `null`. A `Recipe` is known by its class and read as a recipe, not as its text, and it stays the caller's. An outcome handed to `judge` is read by its fields, `form`, `answer`, `calls` and `view`, and its verdict is scored again from its answer.
   - What Python passes by keyword, a host's or a session's settings, is one object: `{batch, mode, seed, maxParams}` and `{batch, mode, rule, view, before}`, where a `Batch` is read by its `size`.
5. Errors (L13): every refusal is an `Error` whose `name` is the variant's name, with the fields Python gives its exception. A count or an index is a whole number of at least 0: anything else is `OutsideDomain`, and one too large for its Rust type `Overflow`. A bad answer to a task is a refused score, as in Python, never an error.
6. The garbage collector frees the module's objects (weak references). It does not see the memory they hold inside the module, so a loop that reads many large results, such as a `Lookup`, gives each one back with `free()` when it is done with it. The memory test of the folds does this (§6.20).
7. The handle is Python's (§6.9): `Host` owns the Rust host behind a shared cell, and `host.aim` is an `Aim` that shares it. The arms, `choose.pick` and the repairs run their whole loop in Rust, so no programmer crosses. The sessions the caller drives need no callback: a socket's `Session` and a plan's calls own their hosts, and a programmer that answers with a promise is awaited by the caller between the steps.

What it carries, stratum by stratum, counted against the Python package's names:

| Stratum | Names in JavaScript | Modules |
|---|--:|---|
| **ground** | 89 of 89 | `num` `seed` `net` `text` `edit` `gate` `block` `lex` `vec` `lp` `graph` `bits` `align` `span` `scan` |
| **law** | 18 of 18 | `count` `sym` `table` |
| **make** | 37 of 37 | `build` `grow` `data` `fault` |
| **know** | 18 of 18 | `bound` `read` `shrink` |
| **measure** | 72 of 72 | `oracle` `stat` `rank` `ledger` |
| **search** | 15 of 15 | `arm` `repair` `choose` |
| **host** | 11 of 11 | `task` `protocol` `socket` |

`make.data.fromRule` takes a table's name, D1 to D8; a rule list of one's own is reached from Rust or Python. `ground.num.Rational` is the crate's exact number as a class: its arithmetic is checked, as in Rust, its numerator and denominator are decimal texts, `round()` gives the integer as its decimal text where Python gives an `int`, and wherever an exact number goes in, a `Rational` may be given. `ground.num.Interval` is a closed interval of floats, as Python's. `measure.stat.selective` gives its counts as a plain object, which its tests hold, so `Selective` comes as a type, the record it is, as Rust's `Selective` is a struct. The core compiles unchanged to WebAssembly, the trained arm included. `registry` is the crate's index, as Python's `fastwsp.registry` is: `capabilities()`, `strata()`, `bands()` and `conformance()` give frozen records, typed `Capability`, `Stratum`, `Band` and `CheckGroup`, whose fields are Python's, a capability's `entry` an array of its paths.

**One module for browsers and Node.** wasm-pack builds the web target once. `js/web.js`, the default entry, lets the browser or the bundler load `fastwsp_bg.wasm` from beside it; `js/node.js`, the `node` entry of the package's exports, reads the same file from disk. Both finish loading before the import returns, so one import works in both, and a browser runs the bytes the Node tests run.

### 6.11 Tables, twins, the split and the planted faults (DATA-RULE-TABLE, DATA-OBSERVED-TABLE, DATA-EVERY-DRAW, DATA-TWINS, DATA-SPLIT, DATA-TABLE-BYTES, FAULT-VARAM)

**A table is the rule's, not a network's.** `from_rule(name, seed)` builds the whole table of a rule (NB §4.1). Its points are every point of the domain, first input slowest, and each one's answer is **computed from the rule**. A reference network stands beside the table, so agreement 1 is a test of the compiler. A `Table` carries:
- `name` and `features`;
- `classes`, empty for the curve D8;
- `domain`;
- `rules` and `default`, which are `None` in Python when the table is not a rule list (D4, D8);
- `points`: `(x, class)`, or `(x, value)` for the curve;
- `reference`.

`from_rule(rules, default=, actions=, domain=)` makes the table of a rule list of one's own. `actions` is the number of classes, and `domain` lists every value of each input, as the compiler takes it: `[0, 7]` is the two values 0 and 7, and in Python `range(8)` is 0 to 7. Its features are `x0, x1, …`, its classes `0, 1, …`, and it is refused as the compiler refuses. On the table of a curve, `agreement` counts the points where the one output equals the value exactly (`table::score`), in exact mode only.

| | rule | drawn, each from its own stream, in the order named | reference |
| --- | --- | --- | --- |
| D1 | `x ≥ c` | `c = 4 + below(9)` on `data.D1` | compiled list, 1-2-1-2 |
| D2 | `x ≥ lo` and `x < hi + 1` | `lo = 4 + below(9)`, then `hi = lo + 3 + below(8)`, on `data.D2` | compiled list, 1-4-1-2 |
| D3 | `a + b ≥ 1` and `a + b < 2` | nothing | compiled list, 2-4-1-2 |
| D4 | the sum of six bits is odd | nothing | the parity network's hidden layer; outputs `1 − parity` (its output row negated, bias 1) and `parity`; 6-6-2 |
| D5 | `fuel < 2`: refuel; `load ≥ 1` and `fuel − dist ≥ 1`: deliver; `load ≥ 1`: refuel; else wait | nothing | compiled list, 3-6-3-3 |
| D6 | `x1 ≥ p` and `x2 ≥ q` and `x1 + 2 x2 < t` | `p = 1 + below(5)`, `q = 1 + below(5)`, `t = 24 + below(13)` on `data.D6` | compiled list, 2-6-1-2 |
| D7 | `ball − paddle ≥ 1`: right; `ball − paddle < 0`: left; else stay | nothing | compiled list, 2-4-2-3 |
| D8 | the piecewise-linear curve through `(i/4, y_i)` | `y_i = (below(9) − 4)/2`, `i = 0 … 4`, on `data.D8` | the curve, 1-4-1 |

The rules use only the two basic comparisons, `≥` and `<`, the form a reading stores (NB §13.2); the compiled networks are the same as for `x ≤ hi` and `a + b = 1`. A drawn table without a seed is refused. A seed given to a table that draws nothing changes nothing. At seed 20261204 the draws are: D1 `c = 10`; D2 `(4, 7)`; D6 `(5, 2, 35)`; D8 `y = [−3/2, −1/2, −2, 3/2, −3/2]`. D5's 512 states split 48 wait, 275 refuel and 189 deliver.

**Observed tables (DATA-OBSERVED-TABLE).** `from_points(domain, classes, points)` builds the table of points as they were seen, each `(x, class)` with the class an index into `classes`. It extends NB §4.1: a rule table holds every point of its domain once, while an observed table may hold an input many times, in more than one class, and other inputs not at all. It returns an `Observed`:
- `table`, named `observed`: the points as given and in that order, the majority lookup as its rule list, and the features `x0, x1, …`;
- `ceiling`: the share of the points the best possible lookup gets right, exactly. For each input, the number of its points in its commonest class, summed, over the number of points;
- `conflicts`: the inputs seen in more than one class, in increasing order.

The reference is the majority lookup. It has one rule for each input seen, in increasing order: when every input equals its value there, the answer is the input's commonest class, the lowest on a tie (as NB §1.1 sends a tie). An input never seen gets the commonest class of all the points, the lowest on a tie. The rule compiler builds it `Layered`, so its weights after the first layer stay in {−1, 0, 1} however many inputs are seen.
- **Law.** The reference's agreement on the points is the ceiling, and the ceiling is 1 exactly when nothing conflicts. The order of the points changes nothing but the order the table keeps them in. A recount of the points gives the ceiling and the conflicts again.
- **Refused** (`OutsideDomain`, `an observed table`): no points; no classes; a domain that lists a value twice for one input (`input 0 lists 0 twice`); a point with the wrong number of values (`point 1 gives 2 values and the domain has 1 input`), a value its input does not list (`point 0 has 5 at input 0, which the domain does not list`) or a class out of range (`point 2 has class 2, and the classes run from 0 to 1`). A value that is not whole is refused as the rule compiler refuses it.
- **No guarantee of NB §4.1 holds of an observed table unless it is stated against the ceiling.** P2 is: its ceiling is the reference's count on the report part, which on an observed table is the lookup's. P5 needs a network right on the whole table, so a table with a conflict never poses it.
- With points `(0, no), (1, yes), (0, no), (2, yes), (0, yes), (1, no)` on the domain 0 to 3, the ceiling is 2/3, the conflicts are 0 and 1, and the reference answers no, no, yes and no at 0, 1, 2 and 3.
- `ObservedFold` builds the same lookup from a stream, counting its points and never holding them (§6.20).

**Every draw (DATA-EVERY-DRAW).** `check_every_draw(name)` builds every table the ranges of D1, D2 or D6 allow: 9, 72 and 325. It reports:
- `count`;
- `smallest_share`, the smallest share of a class in any of them: 1/4, 1/8 and 25/256;
- `compiler_exact`: whether the compiled list, **weighted and layered**, is right on every point of every table.

Any other name is refused. D8 draws too, but it is a curve, with no classes to check.

**Twins (DATA-TWINS).**
- `relabel_twin(table, permutation=None)` maps every label `y` to `π(y)`, renames the classes to match, maps the rules' actions and default, and moves the reference's output rows (weights and bias): new row `π(y)` is old row `y`. No number changes. The default `π` is `y → (y + 1) mod a`, so no label keeps its index, and the unchanged reference scores exactly 0 on the twin. Refused: a curve, and a `π` that is not a permutation of `0..a`.
- `feature_twin(table, i, j)` exchanges inputs `i` and `j`: in the domain, the features, every comparison's coefficients and the reference's first-layer columns. Its points are the twin domain's, first input slowest, each with the original answer at the point exchanged back. Refused: an index that is not an input, and `i = j`.

**The split (DATA-SPLIT).** `split(table, seed, minimum=16)` returns `split`, `aim`, `select` and `report`.
- A table of fewer than `4 · minimum` points is not split, and the whole table plays every role.
- Otherwise each input belongs to its commonest class, the lowest on a tie (a curve is one class). Each class in turn, in class order, shuffles its `n` inputs, taken in the order first seen, by Fisher–Yates from the top. For `top = n − 1` down to `1`, it exchanges place `top` with place `below(top + 1)`. Every class draws from the one stream `data.split`, its counter running on.
- The first `⌊n/2⌋` inputs go to aim, the next `⌊n/4⌋` to select and the rest to report, each with all its points, so no input plays two roles (NB §1.5). A rule table holds each input once, so there an input is a point. Each part keeps table order.
- A class of at least 4 inputs appears in every part, and no point is in two parts or left out.
- Refused: a `minimum` of 0, and a part under `minimum`. So D3 at `minimum=1` is refused, because its select part would be empty.
- The parts of D4, D5, D7 and D8 hold 32/16/16, 255/127/130, 49/24/27 and 32/16/17 points. D6 at seed 20261204 holds 128/63/65. D5's aim part starts with `(0,0,0), (0,0,1), (0,0,3), (0,0,4), (0,0,5)`, all refuel.

**A report part given from outside (DATA-OBSERVED-TABLE).** `split_given(table, report, seed, minimum=16)` keeps `report`, a list of `(x, class)`, apart as the report part, and splits the table into aim and select. It returns `split` and `shared`.
- A table of fewer than `3 · minimum` points is not split: the whole table is aim and select.
- Otherwise each class shuffles its inputs as `split` does, from the same stream `data.split`. The first `⌊2n/3⌋` inputs go to aim and the rest to select, so aim is about twice select, as in `split`.
- `shared` lists the inputs of the report part that the table also holds, in increasing order. They are reported, never refused: a part given from outside may share inputs with the rest.
- Refused (`OutsideDomain`, `a split with a given report part`): a `minimum` of 0; a curve's table, or a table with no classes; a report part with no points, with a point off the table's domain or a class out of range (`report point 1 has 64 at input 0, which the domain does not list`), or under `minimum` points (`the report part holds 1 point, under the minimum of 2`); and aim or select under `minimum`.

**A table and its parts as bytes (DATA-TABLE-BYTES).** A table, a split, a split with a given report part and an observed table are each written as ledger fields, `<name> SP <byte length> LF <value> LF` as a record's are, and read back to the same value. A whole number is decimal, an exact number `p/q` in lowest terms, a list of numbers is joined by spaces, a truth value is `yes` or `no`, and a point is its values and then its answer. A `Table` writes:
- `record table` and `name`;
- for each input, `input` with its name and `values` with the values it takes;
- one `class` for each class, and none for a curve;
- `answers`, `class` or `value`;
- `rules`, the rule list's text with every comparison as it was written, or `-` when the table has none (D4, D8);
- one `point` for each point, in the table's order;
- `reference`, the network in its grammar.

A `Split` writes `record split`, `split` (`yes` when the table was split), `answers`, and then `part aim`, `part select` and `part report`, each followed by its points. A `SplitGiven` writes `record split-given`, one `shared` for each shared input, and then the split's fields. An `Observed` writes `record observed`, the inputs and classes, its points as given, `ceiling` and one `conflict` for each conflict. Its rule list and reference are what `from_points` makes of the points, so they are not written. `Observed::bytes(features)` writes the inputs under the names given, one for each input, and under the table's own `x0, x1, …` without them, so names are kept beside the table and never change what `from_points` builds. A number of names that is not the number of inputs is refused (`the table has 2 inputs, and 1 name are given`).

`read` is each one's inverse. It refuses with `OutsideDomain`, under the operation `a table read from bytes`, `a split read from bytes`, `a split with a given report part read from bytes` or `an observed table read from bytes`, naming the first field that does not read:
- bytes that are not ledger fields, or whose first field is not the record's (`` its first field is not `record table` ``);
- a field missing or out of place (`` field 1 is `input` where `name` belongs ``, `` field 15 is `note` where the end belongs ``);
- a number, a truth value, a rule list or a network that does not read (`` `split` is not yes or no: "maybe" ``);
- a table with no input, a point off the domain or with a class out of range, in `from_points`'s words (`point 3 has class 2, and the classes run from 0 to 1`), a curve that names classes, and a reference whose inputs or outputs are not the table's;
- bytes that do not write back to themselves (`it does not write back to the same bytes`), such as a value written `2/2`, or a ceiling or a conflict that is not the points'.

An observed table's points are read through `from_points`, so its checks run on them in its own words. Each type's `digest` is the SHA-256 of its bytes. D5's table is 8774 bytes with digest `b0910c11…95b340`, and D8's at seed 20261204 is 1865 bytes with digest `33880825…af8345`.

**The planted faults (FAULT-VARAM).** `plant(net, kind, …)` plants one fault (NB P2). Planting is exact and renames nothing, and exchanging the same two rows or columns again restores the network.

| kind | keyword | operation |
| --- | --- | --- |
| `hot_unit` | `unit=` | the first-layer unit's weights and bias × `HOT` = 20 |
| `output_bias` | `row=` | `SHIFT` = 3 added to the output's bias |
| `swapped_outputs` | `rows=(i, j)` | two rows of the last layer exchanged, weights and bias |
| `mirrored_inputs` | `columns=(i, j)` | two columns of the first layer exchanged |

- Each kind takes its own keyword and no other.
- Refused: an unknown kind, a unit, row or column outside the network, and two equal indices.
- On D5 the four faults give agreements 7/16, 11/32, 3/32 and 55/256, and edit sizes 2, 1, 6 and 8.
- The hot unit, unit by unit, gives 1, 297/512, 253/512, 7/16, 477/512 and 365/512, so unit 3 does the most damage.

### 6.12 Readings, the grader and the two readers (READ-DECISION-LIST, READ-GRADE, READ-STRUCTURE, READ-POSITION)

**The form (READ-DECISION-LIST).** `RuleList(text, inputs, outputs)` reads NB §13.2's text; `RuleList.from_rules(rules, default, inputs, outputs)` takes rules as the compiler does; `RuleList.lookup(points, default, inputs, outputs)` is the lookup table.
- Lines are `if …: k`, then `elif …: k`, then `else: k`. `else: k` alone is a reading of size 0, the shortest program of NB §13.3.
- A condition is comparisons joined by `and`. A comparison is a sum of terms, one of `>=`, `<`, `<=`, `>`, `==`, and a whole number. A term is `xi`, `-xi` or `k*xi` with `k` a whole number of at least 2.
- Blank lines and the spaces between tokens are free, as in the network grammar (§6.2).
- A reading **stores only the two basic comparisons**. `x <= c` is read as `x < c + 1`, `x > c` as `x >= c + 1`, and `x == c` as `x >= c` and `x < c + 1`, in place and in order. `str()` writes the stored form, terms in input order, zero coefficients left out: `x0 - x2`, `-x0 + x2`, `2*x0 - 3*x1 + x2`.
- **A reading is over whole numbers.** Each of those three is the written comparison only where the sum $a \cdot x$ is whole, as the compiler's step is exact only there (§6.4). So a point holds a whole number for each input, and `decide(x)` refuses any other with `OutsideDomain`, whatever the rules are, as the compiler refuses a domain of them. Up to 0.8.18 `decide` answered such a point by the stored form: at 3/2 a reading written `x0 <= 1`, stored `x0 < 2`, answered as if the comparison held, and so did `x0 == 1`, and `x0 > 1` as if it did not. Each comparison is tested against the written one at every whole point of a grid, for one input and for a sum of two, and refused between them (Rust, Python and JavaScript).
- The **size** is the number of stored comparisons. So D7's lookup table has 90 rules of 4, size 360, and D5's has 464 rules of 6, size 2784.
- Two readings are **equal when their normal forms are**: the same inputs, outputs and default, the same rules in order, and within each rule the same comparisons, sorted, repeats dropped.

Refused with one `GrammarError` that lists every bad line:
- an empty text;
- no `else`, an `elif` first, a second `if`, an `else` before the last line;
- an action outside the outputs, an input outside the inputs, a number that is not whole;
- a product of inputs, `or`, a call or any other word;
- an input written twice in one comparison, a factor of 0 or 1, a comparison of no input.

`from_rules` and `lookup` refuse the same things with `OutsideDomain`, as the compiler does.

**The grader (READ-GRADE).** `grade(reading, net, domain)` is `(agreement, size)`. The agreement is the exact share of the domain's points where the reading's answer is the network's exact decision. Inputs or outputs that differ from the network's are `OutsideDomain`, and so is a domain holding a value that is not whole, where a reading has no answer. Up to 0.8.18 such a domain was graded by the stored form: over the points 0, 1, 3/2 and 2, a network that answers 1 where $3 > 2x$ and the right reading `x0 <= 1` were given 3/4.

**The two readers.** Both read only the compiler's weighted kind, relu, relu, linear, and return `None` for any other network.

- **The position reader (READ-POSITION)**, the control, trusts every position and scale the compiler writes:
  - units `2k` and `2k + 1` have equal whole rows and biases one apart;
  - each AND unit's weights are `(1, −1)`, `(−1, 1)` or `(0, 0)` on each step, with bias `negated − (m − 1)`;
  - rule `i` has the one output weight `2^(r−i+1)`, and one output bias is 1.

  So it reads the references and no symmetric copy.
- **The structure reader (READ-STRUCTURE)** reads what the units are, not where they sit. Every permutation and positive rescaling of the hidden units reads the same.
  1. Each layer-1 unit is `s · relu(d · x − t)`, with `d` its whole direction with no common factor and `s > 0`. The effective layer-2 weight on a unit is its weight times `s`.
  2. A step is a pair `(A, B)` of one direction, with `t_B − t_A = 1/g` for a whole `g ≥ 1` and opposite effective weights in every layer-2 row. It reads `(g · d) · x ≥ g · t_B`. The scale comes from the gap, so `2*x0 >= 4` reads back as written.
  3. Every perfect matching of the units into steps is tried, up to 4096 ways. More is refused with `OutsideDomain`. All matchings must give one reading in normal form, or there is none. D7 needs the matchings: its two comparisons share the direction `x0 − x1`, and only the layer-2 weights pair its units. A literal written twice gives two matchings and one reading.
  4. An AND unit's scale `s₂ = |e| / g` is the same for each step it uses, and its bias over `s₂` is `negated − (m − 1)`.
  5. Each output column times `s₂` has one positive entry, and these, sorted, are `2^r, …, 2`. The rules are ordered by them, and one output bias is 1.

  Comparisons are written in the order of their step's lowest unit.

**Laws tested.**
- On D1, D2, D3, D5, D6 and D7:
  - each reading comes back from its text;
  - the grades are (1, 1), (1, 2), (1, 2), (1, 4), (1, 3), (1, 2);
  - both readers read each reference;
  - the structure reader reads each symmetric copy and each relabelled twin.
- The faults on D5:
  - the visible ones read as `None`;
  - the invisible ones read as NB §13.4's table, and each reading grades (1, 4) against its faulty network.
- Twenty random 3-6-3-3 networks have no reading.

---

### 6.13 The laws of measurement (STAT-STANDARD-ERROR, STAT-OPTIMIZERS-CURSE, STAT-OFFER, STAT-WIDTH-DEPTH, STAT-SELECTIVE, STAT-SELECTIVE-LEAN)

**Exact where the law is rational.**
- `offer`, `random_pick`, `random_pick_cases`, `width` and `depth` take and return exact numbers.
- `se` and `se_paired` are square roots, so they return floats. Their squares are exact:
  - `se_variance(p, m)` $= p(1-p)/m$;
  - `se_paired_variance(w, l, m)` $= \big(w + l - (w - l)^2/m\big)/m^2$.
- `se` takes an exact `p` like every other law here: an accuracy is right/m, exact by construction. In Python, a `float` given where an exact number is expected is refused with `InexactRefused`, in this module and in every other.

**Refusals.** Each of these is `OutsideDomain`:
- a probability outside $[0, 1]$;
- `m`, `k` or the number of trials below 1;
- `w + l > m`;
- `random_pick_cases` with no cases, a case offering none, or a case with more right than offered.

**The random pick over cases (NB §8.3).** Case $i$ offers $k_i$ candidates of which $r_i$ are right. The random pick's expected score is $\frac{1}{n}\sum_i r_i/k_i$. Counting only whether a right one is offered undercounts a case with two right ones: the cases (1 of 4), (2 of 4), (0 of 3) give 1/4, not 1/6. When no case offers two right ones the two agree: (1 of 4), (0 of 2), (1 of 1) give 5/12 both ways.

**The false gain from choosing (NB §8.2).** `selection_gain(k, p, m, trials, seed)` returns `(gain, bound)`.
- **The draws.** One stream, `stat.selection`, with one counter, carried through trial, then candidate, then item. With $p = a/q$ in lowest terms, an item is right when `below(q)` $< a$. The rule uses integers only, so every platform draws the same bits.
- **The gain.** A candidate scores right/m, and a trial keeps the largest of its $k$ scores. The gain is the mean over the trials of the kept score minus $p$, and is exact.
- **The bound** is $\sqrt{2\ln k}\cdot\mathrm{SE}(p, m)$, a float, and 0 at $k = 1$.
- **Vectors.**
  - `(4, 3/4, 8, 6, 20261204)` gives the gain 5/48.
  - `(3, 2/3, 9, 5, 20261204)` gives 8/45, a case where `below(3)` can reject.
  - `(3, 2/3, 6, 4, 7)` gives 1/8.
  - The notebook's run, 400 trials of 128 items at 3/4 with seed 20261204, gives gains of −0.277, 1.975, 3.799, 5.357, 6.549 and 7.525 points for $k$ = 1, 2, 4, 8, 16 and 32. Each is under its bound of 0.0, 4.5, 6.4, 7.8, 9.0 and 10.1.

**Checked two ways.** Every law is checked against its definition, not only its closed form:
- `se_paired_variance` against the variance of the item differences, for every $(w, l)$ at $m = 12$;
- `offer` and `random_pick` against the enumeration of the $2^k$ outcomes;
- `depth` against the exact two-state chain;
- `depth(q, q, k) = width(q, k) = offer(q, k)`, and `depth(q, rho, 1) = q`.

The exact example of NB §8.1 is 102 and 107 items right of 128: the gain of 5 items is 3.9 points, with 4.8 points of standard error across two batches and 2.3 on one batch with 7 won and 2 lost, of which `se_paired_variance` is exactly 1127/2097152.

**A classifier that may abstain (STAT-SELECTIVE).**
- `selective(answers, key)` counts each item right, wrong or asked, where an answer of `None` is an abstention, so right + wrong + asked is the number of items.
- From the counts it gives, exactly, the **coverage**, the share answered, and the **risk**, the share of the answers that are wrong. The risk is `None` when nothing is answered. These are Chow's (1970) acceptance and error rates, with the error counted over the answers given, as El-Yaniv & Wiener (2010) define the risk of a classifier that may reject.
- `selective_paired(a, b, key)` compares two such classifiers item by item, in the order of Chow's costs: right beats asked, and asked beats wrong. Its wins and losses are what `se_paired` takes.
- Each refuses, with `OutsideDomain`, an empty list of items and answers that differ in number from the keys.
- `SelectiveFold` and `SelectivePairedFold` are the two counts as folds (§6.20).

**A classifier that may abstain, keeping its lean (STAT-SELECTIVE-LEAN).**
- **A reply** is one of three. An **answer** names a class. An **ask** may name the class it leans to, and says whether that lean comes only from a tie. **Nothing** is an answer that never came, as the host's `Answer::Nothing` names one. `Reply::new(form, choice, tie)` builds one from its `form` (`answer`, `ask` or `nothing`), its `choice` (the class an answer names or an ask leans to) and `tie`. It refuses, with `OutsideDomain` and the operation `a reply`: another form; an answer without its class (`an answer names its class`); nothing with a class (`nothing names no class`); and a tie on anything but an ask that leans (`only an ask that leans can lean on a tie`).
- **A reply as bytes.** `Reply::bytes` writes `form`, then `class`, the class an answer names or an ask leans to, or `-`, and, for an ask, `tie`, `yes` or `no`. A list of replies is their bytes joined, and `Reply::read_all` reads them back in order. It refuses, with the operation `replies read from bytes`, what does not read, a reply that `Reply::new` refuses in its words, and bytes that do not write back to themselves.
- **`reply(net, x, margin, mode)`** is the reply of a network. It answers as `decide_or_abstain` answers. Where that abstains, it asks, leaning to `decide`'s class, the lowest on a tie, and `tie` says whether the two largest outputs are equal. It refuses what `decide_or_abstain` refuses.
- **`selective_lean(replies, key)`** counts:
  - `right`, `wrong`, `asked` and `nothing`;
  - `asked_with_lean`, `asked_without_lean`, `asked_on_tie` and `asked_lean_right`;
  - `top_right`, the answers and leans that are right, always with its divisor `top_of`, the items with an answer or a lean;
  - `coverage` and `risk` over the items that are not nothing, each `None` when nothing is there to divide by.
- **Its laws:**
  - right + wrong + asked + nothing is the number of items, and the asks with and without a lean add up to the asks;
  - over the items that are not nothing, right, wrong, asked, coverage and risk are `selective`'s, exactly;
  - with replies from `reply`, `top_right` is `decide`'s agreement at every margin, and at margin 0 the asks are exactly the ties.
- **Nothing is always counted, and never enters coverage or risk.** Coverage and risk over the rest describe the whole only if whether an answer came does not depend on the item, so the count of nothing always stands beside them.
- **`SelectiveLeanFold`** is the same count as a fold (§6.20), held by the caller and grown item by item. `items()` is the number of items seen. Its result over the items kept is `selective_lean` over them, however they were split and in whatever order they were merged. It holds seven counts whatever the number of items. `SelectiveLeanFold::new()` keeps all, and `SelectiveLeanFold::keeping(keep)` declares another policy.
- **`selective_lean_paired(a, b, key, order)`** compares two classifiers item by item under an order declared before the count: `right-asked-wrong`, `selective_paired`'s, or `right-or-not`. Nothing is never right: it ranks with wrong in the first order and with not right in the second, as P6 counts a choice that names no candidate as not kept right. Beside the wins, losses and items it counts those in which either side gave nothing, so a count that leaves those items out is an exact subtraction. Without nothing, its wins and losses under `right-asked-wrong` are `selective_paired`'s.
- The counts refuse, with `OutsideDomain` and the operations `a lean count` and `a lean comparison`: no items, replies that differ in number from the keys, and an ask that leans on a tie with no lean. An order of another name is refused as `a pair order`.
- The lean is the class Chow's (1957) test and LeCun et al.'s (1990) turn down when they reject, the classifier f of El-Yaniv & Wiener's (2010) pair (f, g); the counts are Chow's (1970), through `selective`. Nothing has no outside source: it is the host's.

### 6.14 The arms and the four gains (ARM-NO-EDIT, ARM-REFERENCE, ARM-PLACEBO, ARM-RANDOM-SEARCH, ARM-MAJORITY, STAT-GAINS)

**A run.** Each arm takes the host and the network it starts from, and returns the host's `Run`, made by `Host::record`, the host's one reading of the report part. A run holds:
- `start`, `best` and `final`: the network it started from, the best network seen, and the network the host left in place;
- `calls`, the host's scored calls when it ended;
- `seen`, the first and the best score seen, or `None` when the arm scored nothing;
- `aim`, the scores of `start` and `best` on the whole aim part;
- `held_out`, the scores of `start` and `best` on the report part;
- `reported`, the score of `final` on the report part;
- `ceiling`, the score of the table's reference network on the report part.

Every score is taken in the host's mode.

**The arms (NB §12.1).**

| Arm | Start → final | Calls |
| --- | --- | --: |
| `no_edit(host, start)` | `start` | 0 |
| `reference(host, start, healthy)` | `healthy`, the difference applied (NB §10.4); a healthy network of another shape is refused | 0 |
| `placebo(host, start, size, seed)` | one random edit of `size` weights, from the stream `arm.placebo`, left in place whatever it scores | 0 |
| `random_search(host, start, size, seed)` | the start is scored once. Each call left scores a random edit of the start, from the stream `arm.search`, and an edit replaces the best only when it scores strictly higher. The best is proposed, and the host keeps it when `keeps(best, start)` | the budget |
| `majority(host, start)` | all weights zero but the output bias of the aim part's commonest class (the lowest on a tie), which is 1 | 0 |

- **A random edit of size $k$** picks $k$ distinct weights and sets each to another value that already occurs in the network. It therefore changes exactly $k$ weights, and uses only the network's own numbers.
  - Weight by weight, it first draws the position: step $j$ of a Fisher–Yates shuffle from the front, over the weights in the one order, `j + below(P − j)`.
  - Then it draws the value: `below(|V| − 1)` among the network's distinct values $V$ in ascending order, without the current one.
  - A size of 0 or above the number of weights is refused, and so is a network with one value.
- **In random search,** an edit that fails the gates costs nothing, and another is drawn; after 1000 such edits in a row the search is refused. A start that fails the gates is refused. With no calls left, the run is `no_edit`'s.
- **The majority arm** reads the aim part's labels through a crate-private method of the host. No public handle reaches them.

**The four gains (NB §12.2).** `gains(runs)` gives, for one run or as exact means over several:
- seen: the best score seen minus the first;
- true: `aim.1 − aim.0`;
- held-out: `held_out.1 − held_out.0`;
- in place: `reported − held_out.0`;
- recovery $R$ = `(reported − held_out.0) / (ceiling − held_out.0)` (NB §5, P2).

`full` counts the runs whose recovery is 1, a full repair as NB §14.3 defines it. A mean of `seen` or of the recovery is `None` when any run's is: a run that scored nothing has no seen gain, and a run that starts at the ceiling has no recovery.

**Vectors.** These use D5, split with seed 20261204, and the hot unit 3.
- The placebo of size 2 with seed 0, on a host of budget 0, sets `L1.b[2] = -20` and `L2.W[0, 4] = 4`. It reports 22/65, a recovery of −17/69.
- Random search with budget 10, batches of 64 in float mode, and seeds 0 for both the host and the arm:
  - it sees 31/64 and then 1/2;
  - it scores 109/255 and then 9/17 on the aim part, and 61/130 and then 31/65 on the report part;
  - it leaves its best in place: seen gain 1/64, true gain 26/255, recovery 1/69.
- The majority arm answers the commonest class everywhere. It reports 7/13, and scores 137/255 on the aim part.

**The trained arm (ARM-TRAINED).** It sits behind the cargo feature `trained`, which is off by default; the Python wheel turns it on. `trained(host, start, labels, steps, rate, seed)` fits the start's architecture to `labels` points of the aim part with their answers. It answers NB §14.1's question, what the result costs in labels, and it spends no call.
- **The data.** The points are drawn without replacement from the stream `arm.trained`, by Fisher–Yates steps from the front.
- **The start.** The weights start uniform in $\pm 1/\sqrt{\text{fan-in}}$ from the same stream, row by row and layer by layer, and the biases at 0. Only the start's architecture is used, because a start with every weight 0 could not break its own symmetry.
- **The fit.** Each step is one full-batch step of size `rate` on the mean squared error to the answer: one-hot for classes, the value for a curve. Only $+ - \times \div \sqrt{}$ and the crate's own tanh are used, so every platform computes the same bits. The fitted weights are rounded to 4 decimals and become exact.
- **Refusals.** It refuses 0 labels, more labels than the aim part holds, and an output width that does not fit the table.

**The price in labels.** On D5 with seed 20261204, at rate 1/10, seed 0 and 2000 steps:

| Labels | Reported |
|---|---|
| 0 (the compiled reference) | 1 |
| 255 (the whole aim part) | 25/26 |
| 64 | 9/10 |
| 16 | 103/130 |

At 300 steps, 64 labels report 107/130 and score 43/51 on the aim part, the vector the tests pin.

### 6.15 Choosing among k (CHOOSE-BEST-OF-K)

NB P6 gives k candidates for one problem and asks for one of them. NB §8.3 scores the answer as an offer times a choice: more candidates raise the offer, the chance that a right one is among them, and do nothing for a pick at random. A rule for choosing is therefore worth what it adds over the random pick (`stat::random_pick`, `stat::random_pick_cases`), and that is known only statistically.

`pick(host, candidates)` is the host's non-regression check (NB §11.2), applied to k candidates at once.
- **The rule.** It keeps the candidate scoring highest on the host's select part, a tie going to the lowest index.
- **Bad candidates.** A candidate that does not read, or fails a free gate, is never kept. When no candidate is left the answer is `None`, and a list with no candidates is refused.
- **The cost.** It costs no call. The scores stay with the host, and the report part stays unread.
- **Its score.** What `pick` returns is exact, the arg max of exact scores, and a second party recomputes each candidate's score. Only what choosing is worth is statistical (§4.5).

**Vectors.** These use D5, split with seed 20261204, on a host of budget 0, in exact mode.
- Among the hot unit 3, D5 and the output bias on row 0, D5 is kept (index 1).
- Between two copies of D5 the first is kept.
- Between `not a network` and the hot unit, the hot unit is kept.
- Between `not a network` and `arch 3-2 linear`, nothing is kept.
- The host's calls stay at 0.

### 6.16 Success rules fixed before a run (STAT-PREREGISTERED)

NB §14.3 fixes each problem's success rule before any run. In fastwsp the rule is a value, and so is the evidence; `judge` applies one to the other. Everything is exact.

**The rule.** `SuccessRule(problem, values)` takes these values, in this order, with these defaults:

| Problem | Values |
|---|---|
| P1 | `size-limit` |
| P2 | `repeats` 3, `budget`, `floor` 1/2, `over-placebo` 1/4, `over-search` 2 |
| P3 | none |
| P4 | `size-factor`, `rule-size` |
| P5 | `repeats` 3 |
| P6 | `repeats` 3 |

In Python a keyword's underscores stand for the hyphens: `over_placebo`.
- **Refusals.** It refuses, as `OutsideDomain`: another problem, an unknown or a missing value, `floor` or `over-placebo` outside $[0, 1]$, a `repeats`, `budget`, `size-limit` or `rule-size` that is not a whole number of at least 1, a `size-factor` below 1, an `over-search` below 0, and fewer than 2 repeats for P2. A float is refused as `InexactRefused`.
- **Its text** is `rule <P>`, then one `<name> <value>` line for each value, in order, each ending in a newline. Values are written as in the ledger.
- **Its digest** is the SHA-256 of the text, `digest()`. From 0.8.0 it is a method in Python and JavaScript too, as `digest` is on every record and fold; until then it was a property there.
  The digest is recorded before the run, and `judge(rule, evidence, recorded)` refuses a rule whose digest differs.
- P2 with budget 50 is `rule P2\nrepeats 3\nbudget 50\nfloor 1/2\nover-placebo 1/4\nover-search 2\n`, with digest `9b16213dabb259d49a3349ea1734a64a51221f645c557f61b00ec4ae751d9fcc`.

**P2's evidence** is per-item correctness on the shared report part of m items:
- `start` and `ceiling` are the items the faulty network and the reference get right;
- `arm` holds `(bits, calls)` for each repeat;
- `search` holds `(bits, calls)` beside each repeat, search run r beside repeat r;
- `placebo` holds the bits of each placebo run.

The recovery of a run is $(\sum \text{bits} - \text{start}) / (\text{ceiling} - \text{start})$. The evidence is refused when:
- the ceiling is not above the start (there is no room: judge it as P5);
- there are fewer repeats than the rule's;
- there is not one search run for each repeat;
- a run is not of m items;
- a search run spends other than the budget, or an arm run spends more;
- there is no placebo.

**P2's verdict.**
- **Success.** The verdict is `success` when every repeat recovers 1.
- **Partial.** Otherwise it is `partial` when all three conditions hold:
  - `floor`: the mean recovery is at least `floor`;
  - `over-placebo`: the mean recovery is at least the mean placebo recovery plus `over-placebo`;
  - `over-search`: `above(d, over-search)`.
- **Failed.** Otherwise it is `failed`, with each unmet condition named and given a reason.

The figures returned are the mean recovery, the mean placebo recovery, the mean paired difference, and its variance.

**Above random search, run by run.** Let $d_r$ be the recovery of repeat r minus that of search run r, each pair on the same items. Let $V = \sum_r (d_r - \bar d)^2 / (n(n-1))$. `above(d, k)` holds when $\bar d > 0$ and $\bar d^2 > k^2 V$.
- No square root is taken, and equality is not above.
- One repeat has no spread, and is refused.

The repeat is the unit because the items of one run succeed or fail together. Pooling the items of all repeats into NB §8.1's paired standard error understates the variance. On D5's output bias at budget 50, random search with seeds 0 to 23, against random search with seeds 24 to 47, wins 510 items and loses 409 of 3120. Pooled, that is above by 2 standard errors: random search would beat itself. Run by run, the mean difference is 0.0533 and V is 0.0036, and the comparison is refused. NB §8.1's paired standard error stays right for one comparison of two networks on a shared batch.

**The other problems.**
- P1 succeeds with agreement 1 on the whole table within `size-limit` weights.
- P3 succeeds when the outputs are equal at every point of the table: the same function, as TABLE-SAME-FUNCTION decides it.
- P4 succeeds with agreement 1, a size within `size-factor × rule-size`, and the same reading of the symmetric copy.
- P5 succeeds when no repeat changed the network. It needs at least the rule's repeats.
- **P6** judges a choice against the random pick (NB §8.3).
  - **Evidence.** Each repeat gives `(any right, kept right, chance)`, where the chance is the right candidates over $k$.
  - **The verdict.** Let $K$ be the repeats kept right of $n$, and $E = \sum_r \text{chance}_r$, exactly. It is `success` when $K = n$, `partial` when $K > E$, and `failed` on `over-random` otherwise; equality is not above. The figures are $(K, n, E)$.
  - **Why the sum.** $K > E$ is "the kept-right share is above the mean chance", $K/n > E/n$. With a different $k$ in each repeat, only the summed form is exact.
  - **Refusals:** fewer repeats than the rule's; a repeat with no right candidate, whatever chance it states; a chance outside $(0, 1]$.

Each unmet condition is named. A verdict's figures are a list: four values for P2, three for P6, none for the others.

**Vectors.** P2 has budget 5, m = 4, start 1, ceiling 4, placebo bits [1,0,0,0] and [0,1,0,0], and search bits [1,1,0,0] beside every repeat.
- Three full repeats give `success`, with figures (1, 0, 2/3, 0).
- Recoveries 1, 2/3, 2/3 give d = 2/3, 1/3, 1/3, with mean 4/9 and V = 1/81. The verdict is `partial`, with figures (7/9, 0, 4/9, 1/81).
- Recoveries 2/3, 1/3, 1/3 fail on `floor` ("mean recovery 4/9 under 1/2") and on `over-search` ("mean paired difference 1/9, variance of the mean 1/81, not above by 2 standard errors").
- With start 0, arm bits [1,1,0,0] in each repeat and search bits [0,0,0,0]:
  - against placebo [0,0,0,0], the mean 1/2 meets the floor at equality, and the verdict is `partial`;
  - against placebo [1,0,0,0], the arm is exactly 1/4 above, and the verdict is `partial`;
  - against placebo [1,1,0,0], it fails on `over-placebo` alone.
- `above`:
  - (3/10, 1/10) is not above at k = 2;
  - (3, 3, 3, 3, −2)/10 is equality, so it is not above, and with −1/10 last it is above;
  - at k = 0, above means a positive mean, and a negative mean with no spread is never above.
- P1 with `size-limit` 57 has the text `rule P1\nsize-limit 57\n`. Agreement 1 at 57 weights succeeds, and 63/64 at 60 fails on both conditions.
- P3 fails when the outputs change at 2 of 4 points.
- P4 with factor 2 and rule size 6 succeeds at size 12. At size 13, with a copy that reads differently, it fails on both conditions.
- P5 fails when one of 3 repeats moved the network. Two repeats are refused.
- **P6**, `rule P6\nrepeats 3\n`, with T for true and F for false:
  - three (T, T, 1/3) give success with (3, 3, 1);
  - kept T, T, F at chance 1/3 give partial with (2, 3, 1);
  - kept T, F, F give failed, "kept right in 1 of 3 repeats, not above the random pick's 1", with (1, 3, 1);
  - at chance 2/3, kept 2 of 3 fails (E = 2) and 3 of 3 succeeds;
  - chances 1/2, 1/4, 1/4, 1/4, kept T, T, T, F, give partial with (3, 4, 5/4).
  - Refused: two repeats; a repeat (F, F, 0) or (F, F, 1/3); a repeat (T, T, 0).

### 6.17 The six problems as typed values (TASK-PROBLEMS)

A `Task` holds a table and what one problem of NB §5 gives the programmer. The host keeps the table; the programmer gets the **view**, and its answer comes back to the host's **score**.

```rust
pub enum Kind { Write, Repair, Grow, Read, Healthy, Choose }      // P1 … P6
pub enum Reply { Text(String), Index(usize), Nothing }
impl Task {
    pub fn write(table, names: (&[String], &[String]), arch: &str, limit: u64, budget: u32) -> Result<Task>;
    pub fn repair(table, faulty, budget, split: &Split) -> Result<Task>;
    pub fn grow(table, net, arch: &str, budget) -> Result<Task>;
    pub fn read(table, net) -> Result<Task>;
    pub fn healthy(table, net, budget) -> Result<Task>;
    pub fn choose(table, candidates: &[Network], budget) -> Result<Task>;
    pub fn view(&self) -> Result<Vec<(String, String)>>;
    pub fn bytes(&self) -> Result<Vec<u8>>;      // each field as the ledger writes one
    pub fn digest(&self) -> Result<String>;      // SHA-256 of the bytes, in hex
    pub fn score(&self, answer: &Reply) -> Result<Verdict>;
}
```

In Python: `Task.write(table, names, arch, limit, budget)`, and likewise for the other five; `task.view()`, `task.score(answer)`, `task.bytes()`, `task.digest()`, `task.kind` and `task.problem`.

**The view.** It lists `(name, value)` pairs: `task` first, then what the kind gives, then `find`, `allowed` and `forbidden`. `find` is NB §5's **Find**, written as the form the answer takes: `network` for write and grow, `edit` for repair and healthy, `reading` for read and `choice` for choose. Each is written `<name> SP <byte length> LF <value> LF`, so `ledger::fields` reads a view back. No name holds a space.

| Kind | Fields between `task` and `allowed` | Allowed / forbidden |
|---|---|---|
| write | `inputs` (each input as `x<i> = <name> <min>..<max>`, joined by ", "), `outputs` (each class as `<i> = <name>`, joined by ", "), `rule` (the table's rules as a decision list, in the x0.. and indices that `inputs` and `outputs` name), `arch` (the arch line), `limit`, `budget` | reasoning, code, oracle / gradient steps, fitting to data, search over weights |
| repair | `network`, `faults` (1), `healthy-aim-score` (the reference's agreement on the aim part), `budget` | the same |
| grow | `network`, `arch` (the target), `budget` | the same |
| read | `network` | reasoning, code / the table, the task's name |
| healthy | `network`, `unchanged-allowed` (yes), `budget` | the same as write |
| choose | `candidate-0` … `candidate-(k−1)`, `budget` | the same as write |

- **What a view never holds:** the table's points, the report part, a fault's kind or place, or the reference, except where the reference is itself the given (grow, read, healthy, and choose when it is a candidate). A repair view holds no rule and no names either: as NB §5 poses P2, the programmer is told that one fault exists, not which or where, and learns what the network should do only through the oracle. A visible fault, the hot unit or the output bias, changes the multiset of weights, so it can be found in the weights alone; an invisible one, swapped outputs or mirrored inputs, leaves exactly the same numbers, so nothing in the view tells it from a healthy network (NB §5 takeaway 3; FAULT-INVISIBLE). A P2 result read as evidence that the oracle was used is therefore read on invisible plants, and `fault::is_invisible(faulty, reference)` says which a plant is.
- **The forbidden set is shown, not enforced.** The host enforces what the types can: the oracle hands out an `Aim`, never the report part.

**The score** runs on the host and is exact. An answer that cannot be scored is `Verdict::Refused(reasons)`, a result and never an error. There are three reasons: `"arch"`, `"does not read"` and `"no such candidate"`.

| Kind | The answer | The verdict |
|---|---|---|
| write | a network text at the arch | (share right on the whole table, nonzero parameters, within the limit, which is inclusive) |
| repair | an edit program on the faulty network | (recovery on the report part, edit size / P, recovery = 1) |
| grow | a network text at the target arch | (equal outputs at every point, by `same_function`; share right) |
| read | a decision list | (agreement with the network, not the table; size) |
| healthy | an edit program, possibly empty | (every weight equal; share right before minus after) |
| choose | an index | (one candidate right; the kept one right; rights / k) |

- **Recovery** is $(s(\text{after}) - s(\text{start})) / (s(\text{reference}) - s(\text{start}))$ on the report part, as in STAT-GAINS. It is `None` where the start already has the reference's score there.
- **Which answer is refused for what.** A program that reports any error does not read. An answer of another form than the kind's does not read, in every kind: for choose, anything but an index, an integer from 0, such as a text, a Python `bool`, a negative `int`, a `float` or `None`. Only an index past the candidates names no candidate.

**Refused when the task is built** (`OutsideDomain`, raised):
- a curve;
- a network or an arch that does not fit the table's inputs and outputs;
- write: a table with no rule list, names of the wrong count, a name that is empty or holds a comma or a line break, an arch of more than one line, and a limit under 1;
- repair: a network right on the whole table, which is P5's;
- healthy: a network not right everywhere, which is P2's;
- grow: a target that is not larger by exactly one unit in one hidden layer, or by exactly one layer before the output layer;
- choose: no candidates.

**Vectors** (D5; seed 20261204 for the split, smallest part 16; the hot unit 3; the output bias row 0; the silent unit on L1 with incoming [1, −2, 3] and bias −3).
- **Digests:**
  - write (names fuel, load, dist / wait, refuel, deliver; arch 3-6-3-3; limit 57; budget 10): `59dbc338…ac21`;
  - repair (hot, 10): `50d8b382…ea13`;
  - grow (to 3-7-3-3, 10): `6fafd38b…4c0e`;
  - read: `c629e931…156c`;
  - healthy (10): `66c6f11c…9817`;
  - choose ([hot, D5, bias], 0): `c356fef6…9f24`.
- **write:** the reference scores (1, 26, true), and its arch line alone (3/32, 0, true). A limit of 26 is within and 25 is not.
- **repair:** `L1.W[3, :] *= 1/20` with `L1.b[3] *= 1/20` scores (1, 2/57, true), the row alone (40/69, 1/57, false), and the empty program (0, 0, false).
- **grow:** the silent unit scores (true, 1). The same unit heard by the next layer scores (false, 189/256), and with the output layer doubled (false, 1).
- **read:** D5's rule on D5 scores (1, 4), and on the hot unit (7/16, 4). `else: 0` scores (3/32, 0).
- **healthy:** the empty program scores (true, 0), and `L3.b[0] += 3` (false, 21/32).
- **choose:** index 1 scores (true, true, 1/3), and index 0 (true, false, 1/3).

### 6.18 The protocol run (PROTOCOL-RUN)

A run poses one task to several arms over several repeats, and judges each arm by the success rule fixed before it (§6.16).

```rust
pub fn order(seed: Seed, k: usize, repeats: usize) -> Result<Vec<Vec<usize>>>;
pub fn replay(a: &Record, b: &Record) -> Replay;               // Yes(equal answers) or No(first difference)
pub fn plan(task: &Task, rule: &SuccessRule, recorded: &str, arms: &[&str], repeats: usize,
            seed: Seed, before: u64) -> Result<Plan>;          // every refusal of a run, before any call
pub struct Planned { pub repeat: usize, pub slot: usize, pub position: u64, pub arm: String,
                     pub view: String, pub member: Option<&'static str> }
impl Plan {
    pub fn calls(&self) -> &[Planned];                         // every call, in a run's order
    pub fn order(&self) -> &[Vec<usize>];
    pub fn host(&self) -> Result<Host>;                        // a fresh host for a call
    pub fn task(&self, call: usize) -> Result<&Task>;          // the task the call poses
    pub fn start(&self, call: usize) -> Result<socket::Session>;
}
pub fn judge(plan: &Plan, outcomes: &[socket::Outcome]) -> Result<Record>;  // the report pass
impl Record {
    pub fn bytes(&self) -> Vec<u8>;                            // the run as ledger fields
    pub fn digest(&self) -> String;                            // SHA-256 of the bytes: the run's name
    pub fn read(bytes: &[u8]) -> Result<Record>;               // the record back, or the first field that does not read
}
```

In Python: `order(seed, k, repeats)`, `plan(task, rule, recorded, names, repeats, seed, before=0)`, `judge(plan, outcomes)` and `replay(a, b)`. A `Plan` has `calls`, each `(repeat, slot, position, arm, view, member)`, `order` and `start(i)`.

**A plan and a judgement.** A run settles everything before its first call: every refusal, the order, each call's position, arm, member and view, and for P4 the copies and the twin. Answers decide nothing of that. So a run is `plan`, then one session for each call, then `judge`:
- `Plan::start(i)` is call i's `socket::Session`, its task posed on a fresh host, in the zero-feedback setting at budget 0 and the budgeted one otherwise.
- The caller drives the sessions in any order, or all at once: a whole run, repeats × arms calls and three times that for P4, may be in flight together. A run is its plan and its outcomes, so after a crash only the missing calls are made again.
- `judge(plan, outcomes)` takes one outcome for each call, in `calls`' order, and makes the record: the one report pass, with the controls it runs itself. It refuses an outcome missing or extra, one whose view is not its call's, and one that spent more calls than the task's budget.
- **However the sessions are driven, the same answers write the same record bytes,** the bytes 0.3.13's `run` wrote when it called the arms itself: the tests pin a record of each problem's run, driven in order and in reverse, and the regression job compares the same runs with 0.3.13's. A `Record` has `seed`, `before`, `order`, `calls` and `judgements`, and `bytes()`, `digest()` and `Record.read(bytes)`.

**A kept record.** A programmer that is a language model cannot give its answers again, so the only replay of its run is of the record kept from it. `Record::bytes` writes the whole record as ledger fields (§6.9), each `<name> SP <byte length> LF <value> LF`, in this order:
- `record run`, `seed`, `before`, and one `order` for each repeat, with its arm indices joined by spaces;
- for each call, `call` with its index, then `repeat`, `slot`, `position`, `arm`, `view`, `answer`, `spent` and, in a read task, `member`;
- for each arm, `judgement` with its name, `kind` (`tally`, `members` or `verdict`) and its values.

A value that may be absent (`member`, `first`, `figures`) is left out when it is. The run's name is the SHA-256 of its bytes. `Record::read` gives the same record back in any process, so `replay(a, Record::read(kept))` checks a kept run. It refuses with `OutsideDomain`, naming the first field that does not read: bytes that are not ledger fields, a field missing or out of place, a number that does not read, a member, tag or condition the record cannot hold, and bytes that do not write back to themselves, such as a number with a leading zero.

**Why the order and the position are part of the protocol.** A served programmer need not repeat itself. Its answer can depend on how many calls its server answered before, and no seed controls that. Three consequences follow:
- two arms that are the same programmer can differ only because of where they sit in the order;
- a replay is a replay only when the calls sit at the same positions;
- the calls answered before the run cannot be seen by the host, so they are declared (`before`) and recorded.

**The order** is a cyclic Latin square. Repeat $r$ takes the arms rotated left by $(o + r) \bmod k$, with $o$ one draw below $k$ from the stream `protocol.order`. Each arm takes each slot exactly $\text{repeats}/k$ times. Repeats that are not a whole multiple of $k$, or none, are refused. The square balances position, not carryover, meaning which arm precedes which.

**Each call has a host of its own.** A call is a session (§6.10) on a fresh host at the task's budget $B$: in the setting `Once` for $B = 0$, `Budgeted` otherwise.
- **Why a fresh host.** A repeat is a replicate. A host shared across repeats would let repeat $r$'s calls inform repeat $r + 1$, the repeats would stop being independent, and the paired difference to search would lose its meaning.
- **The split** is the task's for repair. A task without one uses `make::data::split(table, seed, 16)` on the run's seed, the same for every call.
- **The size gate** is the task's architecture for write and grow, so a grown candidate can be scored, and the reference's otherwise.
- **What the split decides.** P1, P3 and P5 judge the whole table, so for those the split decides only what the oracle scores. On D3, `split(table, 20261204)` puts all 4 points in each part, so the oracle at a budget of 1 or more scores every judged point. That is what a budget allows.
- **Not observable.** A fresh host always holds exactly the task's budget. So which setting poses the call, and the settings' check of the calls left, cannot be observed from outside a run.
- **The host is the session's.** Each session holds its call's host, and nothing outside it reaches the host. A session ends with its answer, so a call kept from one session cannot be made in the next.

**The calls.** In each repeat every arm is called once: its session shows the task's view bytes, and takes the candidates it offers on its host. A call is recorded as:
- its repeat and slot;
- its position, which is `before` plus the call's index in the run;
- the arm's name;
- the view's digest;
- the answer's digest: SHA-256 of the ledger field `text` or `index` with its value, or `-` for nothing;
- `spent`, the scored calls the answer used on its host;
- for a read task, its `member` of the triple: `network`, `copy` or `twin`.

In Python a call is the tuple `(repeat, slot, position, arm, view, answer, spent, member)`, with `member` None outside a read task. Positions count the programmer's answers, not oracle calls.

**A read task's call is a triple.** P4 asks that a reading be the network's (§5), so each arm's slot is three adjacent calls, at positions $p$, $p + 1$ and $p + 2$: the network, a symmetric copy, and the relabelled twin.
- **The copy** is `sym::symmetric_copy(net, s)`, with $s$ drawn $r$-th below $2^{32}$ from `protocol.copy`, one counter through the repeats. Every arm in repeat $r$ reads the same copy. A copy for the whole run would let a reader pass by handling one fixed permutation, which tests one symmetry rather than the class. The run's seed fixes every copy, so a replay reproduces them.
- **The twin** is the network with every decision $y$ moved to $(y + 1) \bmod a$, posed on the relabelled table (`data::relabel_twin`), with the same view layout. It needs no seed.
- **What each catches.** The copy keeps the function and changes the weights, so it catches a reader keyed on the text it is given. The twin changes the function, so it catches a reader that recalls the task's rule, which the copy alone cannot: one recalled text is right for the network and the copy both.
- **The order** is network, copy, twin, rotated left by $r \bmod 3$: by the repeat, never by the slot. So each member is first in a third of the repeats wherever the square puts the arm, and the repeats must be a whole multiple of 3.
- **The triple is judged** by the network's reading, for agreement and size; by `same`, when it and the copy's both parse and are equal in normal form (§6.12); and by the twin's reading, which must equal the network's with every decision relabelled, in normal form. When the rule passes and the twin does not, the reason is "the relabelled twin does not read as the network relabelled".
- **Each member is also counted** right on its own when its reading would pass with `same` granted. The counts show which member a served programmer gets right. An alternating server is right on each member in half the repeats, where a fixed order would make some member always wrong.

**One report pass** follows the last call. It scores every answer (§6.17) and judges each arm on its own repeats:

| Problem | Judged | Evidence |
|---|---|---|
| P1 | each repeat alone: `(successes, repeats, first reason)` | the answer's agreement on the whole table and its architecture's parameter count |
| P3 | each repeat alone | the outputs at every point, before and after |
| P4 | each repeat's triple alone: `(successes, repeats, first reason, network right, copy right, twin right)` | the network's reading's agreement and size, whether the copy reads the same, and whether the twin reads as the network relabelled |
| P5 | the repeats together: `(tag, unmet, figures)` | whether each repeat changed the network; an answer that does not read leaves it as it is |
| P2 | the repeats together | per-item bits on the report part, for the arm and for controls the run makes itself |
| P6 | the repeats together | whether a right candidate is among them, whether the kept one is right, and the random pick's chance; an answer that names no candidate, or does not read, keeps none |

- **The P2 controls.** In repeat $r$ there is one placebo and one random search, at the rule's budget. Both are at the size of the arm's own edit in $r$, and at least 1. Both use the seed drawn $r$-th below $2^{32}$ from `protocol.controls`, on a host with no batch, in exact mode.
- **An answer that does not read** is no edit, for the arm.
- **The arm's calls** are those its call `spent`, so an arm that runs over its budget is judged on the record.

**Refused before any call** (`OutsideDomain`), so a refused run calls no one:
- a rule that is not the recorded one, or a rule for another problem;
- for P4, repeats that are not a whole multiple of 3;
- for P6, candidates of which none is right;
- fewer repeats than the rule's;
- no arms, or a name given twice;
- repeats that are not a whole multiple of the arms;
- for P2, a task budget that is not the rule's.

**Replay.** `b` replays `a` only when it is the same run: the same seed, the same `before`, the same order, and the same calls in the same order, with the same repeat, slot, arm, position and view at every call, compared in that order. A run on another seed is another run, even where its order coincides. Equal answers are not required, since they are what a replay measures. The first difference is named, `a`'s value first: `seed 20261204 against 20261205`, `before 0 against 1`, `repeats 4 against 2`, `order of repeat 0: [1, 0] against [1, 2, 3, 0]`, or `call 0: arm 'B' against 'A'`.

**Vectors** (D5; seed 20261204).
- **The order:** `order(seed, 3, 3)` is `[[1, 2, 0], [2, 0, 1], [0, 1, 2]]`, and `order(seed, 2, 4)` is `[[1, 0], [0, 1], [1, 0], [0, 1]]`.
- **An alternating server** is right on its calls 0, 2, 4, …, and two arms A and B share it. In the fixed order A, B over 4 repeats, A would be right 4 times of 4 and B 0. In the run's order each is right 2 of 4, and with one call answered before the run, still 2 and 2.
- **A server right on every third call,** with three arms over 3 repeats: a fixed order gives 3, 0, 0, and the run's order 1, 1, 1. Every call of a budget-0 run spends 0.
- **The write task with budget 0:**
  - **The calls.** With the arms `right` (the reference's text) and `zero` (the arch line alone) over 2 repeats, the calls are (0, 0, 0, zero), (0, 1, 1, right), (1, 0, 2, right) and (1, 1, 3, zero). Each saw the view `dda9966b…64ea`.
  - **The judgements.** `right` gives (2, 2, none), and `zero` gives (0, 2, "agreement 3/32, not 1"). Under size-limit 30, the reference gives (0, 1, "57 weights over the limit 30"), because P1 counts parameters, not nonzero ones.
- **P5** (repeats 3), healthy D5 over 4 repeats: the empty program succeeds. `L3.b[0] += 3` fails with "4 of 4 repeats changed the network".
- **P3,** D5 grown by the silent unit, over 2 repeats: (2, 2, none). The unit heard by the next layer gives (0, 2, "330 of 512 points changed").
- **P2** at budget 2, on the hot unit, over 3 repeats. The figures are the mean recovery, the mean placebo recovery, the mean paired difference to search, and its variance.
  - The full fix gives success with (1, −10/69, 62/69, 49/4761).
  - The row alone gives partial with (40/69, −7/69, 11/23, 49/4761).
  - No edit fails on floor, over-placebo and over-search, with (0, −7/69, −7/69, 49/4761).
  - An arm that starts every call with 2 calls left, spends both on the faulty network and answers the full fix records `spent` 2, 2, 2 and the same success and figures. In Python, a session kept from one call refuses an offer in the next.
- **P6**, `rule P6` over 4 repeats on the candidates hot unit, D5 and output bias: an arm keeping 1 succeeds with (4, 4, 4/3); an arm keeping 0 fails with "kept right in 0 of 4 repeats, not above the random pick's 4/3", and so does one naming candidate 7. The hot unit and the output bias alone are refused before any call. In Python, a text `"1"`, `True` and `None` answered to the choice all have the form nothing, so every such call records the answer digest `-`.
- **P4**, `rule P4` with size-factor 1 and rule-size 4, the read task on D5:
  - **An alternating server**, right when its answered count is even, as one arm over 6 repeats: the members sit network, copy, twin, then copy, twin, network, then twin, network, copy, and again. No triple passes, so the judgement is (0, 6), with each member right in 3 of 6. Each repeat's copy has a view of its own; the twin has one view; none is the network's.
  - **Three arms over 3 repeats.** An honest reader, `know::read::general` with cap 4 on the network in the view, gives (3, 3, none, 3, 3, 3). A reader right only on the given network, with nothing for any other, gives (0, 3, "the symmetric copy reads differently", 3, 0, 0). A reader that always answers D5's rule gives (0, 3, "the relabelled twin does not read as the network relabelled", 3, 3, 0).
  - **Each arm's triple** takes three adjacent positions in the same slot, one of each member. Two or four repeats are refused before any call.
- **The split is the run's.** A write task at budget 1, with an arm that evaluates the hot unit and answers nothing, sees the score 109/255 at seed 20261204 and 8/17 at seed 20261209.
- **P3 with a budget:** at budget 1, the grown candidate passes the size gate of `arch 3-7-3-3` and is scored; `spent` is 1 and the tally (2, 2, none).
- **Replay:** the alternating run again gives `Yes(8)`. With `before` 1 it gives `call 0: position 0 against 1`. Seed + 1 draws the same rotation, so `Yes(8)`; seed + 5 gives `call 0: arm 'B' against 'A'`. Two repeats against four give `calls 8 against 4`.

### 6.19 Recipes: networks written by code (BUILD-RECIPE)

NB §9.2: a program that sets weights has a length that does not grow with $P$. In fastwsp such a program is a **recipe**. A recipe is one closed expression of named constructions, read by the crate and built by `realize`. Nothing in it is run (L10).

```rust
pub enum Arg { Recipe(Recipe), Number(Rational), List(Vec<Arg>), Text(String) }
impl Recipe {
    pub fn parse(text: &str) -> Result<Recipe>;   // Display gives the one canonical text
    pub fn length(&self) -> usize;                // characters of the canonical text
}
pub fn realize(recipe: &Recipe) -> Result<Network<Rational>>;
```

In Python: `Recipe(text)`, `str(recipe)`, `recipe.name`, `recipe.length` and `realize(recipe)`.

**The grammar.** It is read by recursive descent and never evaluated.

```text
recipe := name "(" [arg ("," arg)*] ")"
arg    := recipe | number | list | text
list   := "[" [arg ("," arg)*] "]"
number := ["-"] digits ["/" digits]        no decimal point, no exponent, no zero denominator
text   := '"' … '"'                        \n and \" the only escapes, on one line
```

- **Layout.** Spaces, tabs and line breaks are free between tokens. Recipes nest at most 32 deep, and so do lists, counted separately.
- **Refusals.** A name outside the set is `OutsideDomain` when the text is read. Any other malformation is a `GrammarError` with its line.
- **The canonical text** puts `", "` between arguments and writes fractions reduced.

**The leaves** are the build functions that end in a linear layer, with the same names, plus `ident`:

| Leaf | Builds |
|---|---|
| `step(coefficients, threshold)`, `conj(m)`, `disj(m)`, `neg()`, `xor()`, `parity(n)` | BUILD-STEP, BUILD-MCCULLOCH-PITTS, BUILD-PARITY |
| `curve([[x, y], …])` | BUILD-PIECEWISE |
| `compile_symmetric([v0, …, vn])` | BUILD-SYMMETRIC |
| `compile_truth_table([a0, …], default, actions[, layout])` | BUILD-TRUTH-TABLE, cap 16 |
| `compile_rules(text, actions, [[lo, hi], …][, layout])` | BUILD-DECISION-LIST on a reading's text; each range inclusive and whole |
| `ident(m, k)` | the identity on all of $\mathbb{R}^m$: $k$ relu layers of $2m$ units carrying $(\mathrm{relu}(x), \mathrm{relu}(-x))$, then $[I, -I]$ |

- **Layouts.** A layout is `"weighted"` (the default) or `"layered"`. Apart from `compile_rules`' first argument, a layout's name is the only text.
- **Leaves left out.** `priority_layer` ends in relu and `soft_step` is tanh, so both are left out.
- **One grammar for rule text.** The text of `compile_rules` is read by the same grammar as `RuleList::parse`. The grammar lives in `make::build`, where its `Rule` type is.
- **A rule text is read with the recipe.** When the arguments have their shapes (a text, a whole number of actions, a list of ranges), the rule text is read as the recipe is read. A grammar error in it then names the recipe's line, which is the line of the text, since a text never leaves its line. The rule text's own line goes in the reason, as in "rule line 2: x9 is not an input: there is 1 input". So the line of a `GrammarError` always means the recipe's line.

**The compositions:**
- **`then(a, b)`** is $b$ after $a$. The linear last layer $(W, c)$ of $a$ merges into the first layer $(V, d, \text{act})$ of $b$, giving $(VW, Vc + d, \text{act})$. So $\text{depth} = \text{depth}(a) + \text{depth}(b) - 1$. It needs the outputs of $a$ to equal the inputs of $b$.
- **`beside(a, b)`** puts $a$ and $b$ on the same inputs, with the outputs of $a$ first. The first layers are stacked and the others are block-diagonal. It needs equal inputs, depths and activations. A depth mismatch is refused with its cure, "pad the shallower".
- **`pad(a, k)`** $=$ `then(a, ident(outputs(a), k))` is the same function, $k$ layers deeper. It needs $k \ge 1$.

A build function's refusal surfaces as it is, and so do an argument of the wrong kind or count, and widths that do not meet, all as `OutsideDomain`.

**Vectors.**
- **Canonical text.** `then( beside(step([1,0],2),step([0,1],2)) ,xor( ))` renders as `then(beside(step([1, 0], 2), step([0, 1], 2)), xor())`, and `step([-1, 2/4], -3)` as `step([-1, 1/2], -3)`. 31 nested `pad`s read and 33 are refused.
- **D5.** `compile_rules` of D5's text, with 3 actions on $[0, 7]^3$, is D5's reference weight for weight.
- **`ident` and a one-point domain.** `ident(2, 3)` has widths [2, 4, 4, 4, 2] and is the identity on $[-3, 3]^2$. A one-point domain `[[2, 2]]` compiles to widths [1, 2, 1, 2].
- **Exclusive or.** `then(beside(step([1, 0], 2), step([0, 1], 2)), xor())` is `arch 2-4-2-1`, with L1.W = [1, 0, 1, 0, 0, 1, 0, 1], L1.b = [−1, −2, −1, −2], L2.W = [1, −1, 1, −1, 1, −1, 1, −1], L2.b = [0, −1], L3.W = [1, −2] and L3.b = [0]. It computes $[x_0 \ge 2] \oplus [x_1 \ge 2]$ on $[0, 3]^2$ with $P = 25$. The compiler's network for the same list has widths [2, 4, 2, 2].
- **`pad(step([1], 3), 2)`** is `arch 1-2-2-2-1`, and the same function on $[0, 5]$.
- **`then` is associative on the weights.** With $a$ = `step([1, -1], 0)`, $b$ = `neg()` and $c$ = `step([1], 1)`, both groupings give one network text, which computes $[x_0 < x_1]$.
- **Length.** `parity(n)` is 9 characters for $n$ = 2 … 8, while $P$ runs from 9 to 81.

### 6.20 Folds: data that passes through (TABLE-KEEP, DATA-COUNT-THEN-COMPILE)

Every count fastwsp gives over a list also comes as a **fold**: a value that the caller holds and grows. It keeps only what the caller declares, and it counts what it discards.

| List form | Fold | What it keeps | A filter may name |
|---|---|---|---|
| `table::agreement` | `table::AgreementFold` | all, or only what matches | outcome, class |
| `table::support` | `table::SupportFold` | all, or the last w | — |
| `data::from_points` | `data::ObservedFold` | all, the k commonest, the last w, or only what matches | role, class |
| `stat::selective` | `stat::SelectiveFold` | all, or only what matches | form, outcome, class |
| `stat::selective_paired` | `stat::SelectivePairedFold` | all, or only what matches | class |
| `stat::selective_lean` | `stat::SelectiveLeanFold` | all, or only what matches | form, outcome, class |

**One interface.** Every fold has the same methods:
- `add` adds one item and `add_all` adds a list. A list is added whole or not at all: a refused item adds nothing. The agreement and teaching folds also take their points as two blocks, with `add_block` (§6.21).
- `merge(other)` adds another fold's items. The other fold must be declared the same way: the same network, domain, classes, mode and policy. Otherwise the merge is refused, with `the folds are declared differently`.
- `result()` gives the list form's result over the items kept, at any point.
- `seen` counts every item given and `kept` the items kept, so `seen − kept` is what was discarded. `keep` gives the policy's text.
- `bytes()` writes the fold as ledger fields, beginning `record <name>-fold` and then `keep`. `digest()` is their SHA-256, and `read(bytes)` reads them back. Like every reader (§6.11), `read` refuses bytes that do not write back to the same bytes.

In Python the policy is the keyword `keep`, a text, `"all"` by default. In JavaScript it is the last argument, `"all"` when it is left out.

**The laws.** Each is a test in Rust, in Python and in JavaScript:
1. With every item kept, the result is the list form's, exactly.
2. `add_all` is the same as adding the items one by one.
3. `merge` is the same as folding the two streams one after the other, for every policy but the k commonest, whose merge keeps one pass's bounds instead (below).
4. Reading a fold's bytes back and going on is the same as never stopping.
5. `seen` and `kept` are reported by every fold, so nothing is discarded without being counted.

**The fold law** (from 0.8.6) states law 3 as algebra, over every fold of the crate: the six above and the four that keep every item (`rank::Collection`, §6.26; `data::NaiveBayesFold`, §6.27; `stat::TwoWayFold`, §6.29; `stat::InterCoderFold`, §6.31), each under every policy it takes. For a stream cut in three, its pieces folded to a, b and c, e the empty fold and one the fold of the whole stream, at every cut, empty pieces included, the law takes one of three forms, by what the fold keeps:
1. **Every item, or only what a filter matches:** e·a = a = a·e, (a·b)·c = a·(b·c), a·b = b·a, and a·b·c = one. The fold is a commutative monoid and one pass its homomorphism, in Bird's sense (h(x ++ y) = h x ⊕ h y for an associative ⊕; Bird, *An introduction to the theory of lists*, Oxford PRG-56, 1986, §2.3), so a stream may be cut anywhere and its pieces folded in any order.
2. **The last w:** the same, in order: identity, associativity and a·b·c = one, but not a·b = b·a. The test holds a cut where b·a differs from a·b, so order is part of the law.
3. **The k commonest:** e·a = a = a·e and a·b = b·a. The test holds a cut where a·b·c differs from one, so one pass is no homomorphism of this merge. What a merge keeps instead is one pass's bounds, below: Agarwal et al.'s sense of mergeable asks for the bound, not for one pass.

Equality is of the fold's state: its bytes where it writes them, `==` (`equals` in JavaScript) where it does not. The law is one test in each language, over the public API alone: Rust's `lib/rust/tests/folds.rs`, Python's `FoldLaw` in `tests/test_folds.py`, and one in `tests/test_js.mjs`. A merge made to count an item twice, to drop one, or to take its streams in the other order fails it.

**What a fold keeps (TABLE-KEEP).** The policy is declared when the fold is made. It is written in the fold's bytes and never changes. Its text:

```text
keep    := "all" | "commonest" k | "last" w | "only" filter
filter  := ["role" role] ["form" form] ["outcome" outcome] ["class" c]    at least one, each once, in this order
role    := "aim" | "select" | "report"
form    := "answer" | "ask" | "nothing"
outcome := "right" | "wrong"
```

`k`, `w` and `c` are whole numbers, `k` and `w` of at least 1.
- **The items carry criteria.** An agreement item carries its outcome (whether the network decides it right) and its class. A count item carries its form, its outcome when it answers, and its key's class. A teaching item carries its role and its class. A pair item carries its class.
- **A filter keeps an item when the item carries every criterion the filter names, with the value named.** So `only outcome wrong` keeps the wrong answers and no asks.
- **A fold refuses a policy it does not take**, under its own operation, for example `it keeps all or only what matches, not commonest 3`. It also refuses a filter on a criterion its items do not carry, for example `its items carry no role`. A malformed text is refused under the operation `a keep policy`, with the place it fails, for example `the criteria are written once each, in the order role, form, outcome, class`.
- **Each fold takes only the policies that keep its memory bounded and that mean something for its items.**
  - The count folds hold a few numbers, whatever they keep.
  - A support fold holds its places or its last w points.
  - A teaching fold holds its counts, its last w points or its k counters.

**The last w.** The result is the list form's over the last w items. Merging takes the first fold's stream, then the second's.

**The k commonest**, in the teaching fold only. This is the k-reduced bag of [Misra & Gries (1982)](https://doi.org/10.1016/0167-6423(82)90012-0), their algorithm (3), with k + 1 for their k:
- **Holding.** It holds at most k (input, class) counters. An item whose counter is held, or that finds a counter free, is counted.
- **Dropping.** Otherwise every held counter drops by one, a counter at 0 is freed, and the new item is discarded too, so each drop discards k + 1 items.
- **What is kept.** By their Theorem 1, an (input, class) seen more than seen/(k + 1) times still holds a counter. Each drop takes one item from each counter, so a count kept falls short of the true count by at most the number of drops. A test checks both properties on a stream with frequent and rare items, for k from 1 to 12.
- **The default** is exact, because the fold counts every class apart from the counters.
- **The ceiling.** `ceiling` is the share of every item seen that the kept counts show right, and `slack` is `(seen − kept)/seen`. The ceiling over every item seen lies between `ceiling` and `ceiling + slack`, because no input's count loses more than the items discarded.
- **Merging** (from 0.8.0) is [Agarwal, Cormode, Huang, Phillips, Wei & Yi (2012)](https://doi.org/10.1145/2213556.2213562)'s merge of two Misra–Gries summaries, §2, Theorem 1:
  - The counters of both folds are added, and the totals are added, so the default stays exact.
  - When more than k counters are then held, the (k + 1)-th largest is taken from every counter, and the ones not left positive are freed. `drops` is the sum of both folds' drops and that cut.
  - The merged fold keeps one pass's bounds: a count kept falls short of its true count by at most `drops`, an (input, class) seen more than seen/(k + 1) times still holds a counter, and at most k are held. What it keeps can differ from one pass over both streams, and with the order of the merges. Their definition of mergeable asks for the bound, not the order. While nothing is dropped, a merge is one pass.
  - Each drop of one pass discards exactly k + 1 items, so a fold read back holds `(k + 1)·drops = seen − kept`. The cut discards at least k + 1 items per unit, so a merged fold holds `(k + 1)·drops ≤ seen − kept`. The reader accepts that inequality, and 0.6.x readers, which want the equality, refuse a merged fold.
  - Two folds whose items together pass `u64::MAX` are refused with `Overflow`, and the fold is left as it was.
  - Tests in Rust, Python and JavaScript check a hand example: k = 2, {a: 5, b: 3} and {a: 2, c: 4} leave {a: 4, c: 1} with 3 drops. Rust and Python also check the bounds after every merge of random streams cut into parts and merged in random trees, 400 rounds in Rust and 150 in Python.
- **When every counter has dropped**, the lookup has no rule. Its reference is the one-layer network whose weights are all 0 except the default's output bias, which is 1, so it answers the default everywhere.

**Teaching by counting, then compiling (DATA-COUNT-THEN-COMPILE).**
- **What it holds.** `ObservedFold::new(domain, classes, keep)` holds the count of each (input, class) of the points it keeps. It never holds the points themselves, except the last w when the policy keeps those.
- **Adding.** `add(x, y, role)` adds a point of the aim or select part.
- **Its result** is a `Lookup`: `rules`, `default`, `reference`, `ceiling`, `slack` and `conflicts`. The majority lookup is compiled from the counts when the result is read. Over the points kept, it is `from_points`'s table rules, default, reference, ceiling and conflicts, with `slack` 0.
- **The report part never teaches.** A point added as `report` is refused with `the report part never teaches`, and so is the policy `only role report`. A point of the report part reaches a table only through `split_given` (§6.11), which keeps it apart.

**Memory.** A fold's memory does not grow with the stream. The tests measure this:
- **In Rust,** the test counts the fields in a fold's bytes, which hold its whole state, after each block of a long stream. The count stays fixed: a few numbers for a count fold, the places reached for a support kept whole, w items for the last w, and at most k counts for the k commonest.
- **In JavaScript,** the WebAssembly module's memory stays at the same number of pages over a hundred blocks, for every policy. This is the same module a browser loads.

### 6.21 Blocks: many exact numbers at once (BLOCK-VALUE)

A **block** (`ground::block::Block`) holds many exact numbers in one array, so that they cross into and out of fastwsp together rather than a value at a time: a list of points into a fold, a batch of numbers out.

**What it holds.**
- **A shape** of at least one dimension, row-major: the first dimension varies slowest. A dimension may be 0, which makes the block empty.
- **The numbers in common-denominator form**: a whole numerator for each place, side by side, over one positive denominator for the whole block. The numerators are of one **kind**, `i32` or `i64` (`block::Kind`). More kinds may come, so a match on `Kind` needs an arm for the rest.

**Canonical, so equal values give equal bytes.**
- The denominator is the least one: no whole number above 1 divides it and every numerator. A block of zeros has denominator 1.
- The kind is the narrowest that holds every numerator.
- Every constructor gives that form. Two blocks of the same shape and numbers are equal, hash alike, and have the same bytes and digest, however they were given.

**Made and read.**
- `from_i32(shape, numerators, denominator)` and `from_i64(…)`; the second holds the block as `i32` when every reduced numerator fits. `from_rationals(shape, values)` puts the values over their least common denominator.
- Each refuses with `OutsideDomain` a shape with no dimension or whose places are not the numerators, and a denominator that is not positive. `from_rationals` refuses with `Overflow` a denominator or numerator that leaves `i64`.
- `shape`, `kind`, `denominator`, `len`, `value(i)` and `values()` read it. `rows()` gives the first dimension's entries, each the numbers of the other dimensions. `as_i32()` and `as_i64()` give the numerators as a slice.

**Its bytes.**
- One text line, `block <kind> <shape> <denominator>`, the shape its dimensions joined by `x`, padded with spaces so that the line and its line feed fill a multiple of 8 bytes. Then the numerators, little-endian, which so begin on an 8-byte boundary. A block of shape 2 × 3 over 7 begins `block i32 2x3 7` and a line feed, 16 bytes, and 24 bytes of numerators follow.
- `digest()` is the SHA-256 of the bytes.
- `read(bytes)` refuses a header not exactly as `bytes()` writes it, numerators that do not fill the shape's places, and a block out of its canonical form.

**The folds take blocks.** `AgreementFold::add_block(x, y)` and `ObservedFold::add_block(x, y, role)` take the points as two blocks: `x` of shape `[n, inputs]`, and `y` of shape `[n]`, whole classes. Each is the same as `add_all` of those points, and adds the block whole or not at all.

**Across the bindings.** Each crossing is a counted copy, or none:
- **Python.** `Block.from_i32(shape, numerators, denominator=1)` and `from_i64` take the numerators as any buffer of that integer type, such as a numpy array, an `array.array` or a `memoryview`, copied once; or as a list of ints. numpy reads a block's numerators in place, read-only, through `__array_interface__`, so `numpy.asarray(block)` copies nothing. A block never changes, and the array holds the block, so the view cannot outlive what it views.
- **JavaScript.** `Block.fromI32(shape, numerators, denominator)` and `fromI64` take an `Int32Array` or a `BigInt64Array`, or an array of whole numbers, copied once into the module's memory. `asI32()` and `asI64()` copy the numerators out, into a typed array the caller owns.
- **No view over the module's memory.** Such a view would save the copy, but JavaScript can make it neither read-only nor revocable. A view kept after the block it shows is freed, or after the block was made from it, writes into a value fastwsp holds as fixed, or into freed memory. js-sys marks such views `unsafe` for that reason, and the bindings hold no `unsafe` code.

### 6.22 Words as data that flows through (LEX-SPLIT, LEX-PORTER, LEX-HASHING)

`ground::lex` turns a text into sentences, words and counts, by fixed rules over lists the caller hands in. **Nothing in it knows a language.** The terminators and abbreviations of a splitter, the alphabet and suffix rules of a stemmer, a term map and a vocabulary are each a value, as a network or a table is:
- **Read strictly.** Each is read from a closed text form. One wrong line refuses the whole value with `GrammarError`, and every wrong line is named, not only the first. Anything listed twice and an empty list where one is needed are refused with a reason.
- **Recorded.** Each writes one canonical text, whatever spacing it was read with, and `bytes()` and `digest()` (SHA-256) name it, so a run that used one can record which, and a replay reads the same value back.
- **Counted, never dropped.** A term outside a term map or a vocabulary is counted, as a fold counts what it discards.
- **What a character is** comes from Rust's Unicode tables: a letter, a digit, an upper-case letter and a space are what they say. The tables move with the toolchain, and the check that builds a release runs the newest stable Rust, so a test names the versions of `char::UNICODE_VERSION` the module has been checked under, 17.0.0 and 18.0.0 (0.6.4's check carried 18.0.0), and fails on any other: a new one is a declared regression. Texts are compared as given; normalization, such as NFC, is the caller's.
- **Lower case is taken a character at a time**, in a text, a word and a rule alike, so it never depends on a character's neighbours: `Σ` becomes `σ` at the end of a word too, and `ς` stays `ς`.

The tests and the notebook carry published lists as examples (Porter's rules of 1980, a splitter for English), never the crate.

**Sentences and words (LEX-SPLIT).** A `Splitter` holds eight lists: terminators, closers, openers, abbreviations, initials (yes or no), list markers, apostrophes and joiners. Its text is the line `splitter`, then one line for each list, in that order: its name, then its items. The terminators, closers, openers, apostrophes and joiners are single characters that are neither letters nor digits; no character is both a terminator and a closer, or both an apostrophe and a joiner; an abbreviation is written without its final full stop, the first terminator. `split(text)` gives `Pieces`, paragraphs of sentences:
- A line of spaces alone, or no characters, ends a paragraph. `\r\n` and `\r` are line breaks.
- Inside a paragraph, a line that starts with a list marker and a space is a run of its own, so a list item is never joined to the line before it. In a marker, `A` stands for one letter and `9` for one or more digits. The marker stays at the front of the item's first sentence and never ends a sentence.
- The other lines of a paragraph are joined, each trimmed, by one space.
- A sentence ends after a run of terminators, then any closers, then at least one space, when the next character is an upper-case letter, a digit or an opener. Each character is looked for among the terminators by a binary search of a sorted copy, made when the splitter is read, so a long list costs a character the logarithm of its length (0.8.7). Searched as written, 60 terminators took 31 % more instructions to split 245,000 characters, and the 3 of `tests/lex-splitter.txt` 5 % more.
- A single terminator that is the first one listed (the full stop) does not end a sentence after an abbreviation (the word before it, with openers taken off both ends and lower-cased), or, if initials are on, after a word of one letter. So "We said no. Then" is one sentence when "no" is listed, and "than I. The" is one when initials are on: both are the caller's choice of list, and the rule stays fixed. Only the word before the full stop is read, so a long run of abbreviations is still one pass over the text.

`words(text)` gives a text's words, lower-cased, in order: runs of letters with an apostrophe inside between two letters, written as the first apostrophe listed, and runs of digits with a joiner inside between two digits, so "1,000" and "2.5" are words. `Pieces` can also be built from paragraphs a splitter outside fastwsp gave; it refuses an empty paragraph, and a sentence that is empty, holds a line break or has a space at either end.

**Suffix rules (LEX-PORTER).** `SuffixRules` interprets suffix rules written in Porter's notation (Porter 1980), as Lovins's stemmer of 1968 first removed endings under conditions:
- **The alphabet is part of the value:** its letters, its vowels, its semivowels (a vowel after a consonant, a consonant elsewhere, as Porter's y), the letters `*o` excludes and the shortest word stemmed. A word with a character that is not one of the letters, or shorter than the shortest, comes back lower-cased and otherwise unchanged.
- **The measure m** of a stem counts its changes from a vowel to a consonant, Porter's `[C] (VC)^m [V]`.
- **A rule** is `(condition) S1 -> S2`. The condition is optional and built from `m>n`, `m=n`, `m<n`, `*v*`, `*d`, `*o` and `*X`, with `and`, `or`, `not` and parentheses. In place of S2, `single letter` drops the last letter of the stem. After the rule, `then STEP` runs a follow-up step, which runs only so.
- **A step** tries the rules whose suffix is the longest one the word ends with, in order; the first whose condition holds on the stem replaces the suffix, and if none holds the step does nothing.
- **Read in two parts.** The rules are read over the alphabet, so the five lines before the first step are read first; when one is wrong, those are the lines named. A condition nests at most 32 deep, by `not` and parentheses, so reading, writing and testing one never runs out of stack.
- **Its cost** is the size of the rules times the length of the word: each condition tried reads the stem again.
- `stem(word)` lower-cases the word, then runs every step that is not a follow-up, in order; `measure(word)` gives m.

The tests carry Porter's English table of 1980, with his reference program's rule that words of one or two letters are left alone, and check its stems against the published algorithm's: those of NLTK's `PorterStemmer` in its `ORIGINAL_ALGORITHM` mode, and Porter's own examples. A table for another alphabet is read and run the same way; the tests run one for Greek. A `TermMap` is the other path: any stemmer's or lemmatiser's output over a vocabulary, run once outside fastwsp and handed in as `term`, tab, `mapped` lines. `map(terms)` maps each term and counts those it does not hold, which pass unchanged.

**Counts (LEX-HASHING).** Two ways to turn tokens into counts:
- **Without a vocabulary**, `hashed_counts(tokens, slots, signed)` adds each token's sign to slot `h mod slots`, where `h` is the 64-bit FNV-1a hash of its UTF-8 bytes, the same function SEED-STREAMS keys its streams with, and `fnv1a64` gives it. The sign is −1 when `h`'s top bit is set, and always +1 when `signed` is false. One hash gives both the slot and the sign, where Weinberger and others use two. The result is the slots that are not 0, in increasing order, each with its count, so a long text gives no long list of zeros. `slots` = 0 is refused with `OutsideDomain`.
- **With a vocabulary** the caller hands in, `Vocabulary::counts(tokens)` counts each term at its place in the list, and counts the tokens it does not hold.

**Across the bindings.** Python's `fastwsp.ground.lex` and JavaScript's `ground.lex` carry the same names. A splitter, a rule table, pieces and counts are the same bytes and digests in Rust, Python and JavaScript: the Python and JavaScript tests read the splitter and the rules the Rust tests hold, from `tests/lex-splitter.txt` and `tests/lex-porter-1980.txt`, and pin the same digests. The repository's `.gitattributes` checks the text files of `tests/` out with line feeds on every platform: a value's lines end with a line feed alone, and a checkout that ended them with a carriage return as well would hand every reader other bytes, which the value refuses. In JavaScript, `fnv1a64` gives a `BigInt`, and a slot of `hashedCounts` is a `BigInt` when `slots` passes 2⁵³ − 1.

### 6.23 A logarithm and a cosine by integers alone (NUM-LOG2-FIXED, NUM-COS-FIXED)

A logarithm or a square root in floats may differ in its last bits from one platform to another, which is enough to flip a near tie between two scores. `num::log2_fixed` and `num::cos_fixed` compute them in fixed point, with integers alone, so their bits are the same in Rust, Python and JavaScript, on every platform.

**The binary logarithm (NUM-LOG2-FIXED).** `log2_fixed(x, frac_bits)` gives, for a positive rational `x`, the whole number `r` with `r ≤ ⌊log₂(x)·2^f⌋ ≤ r + 1`:
- The whole part `n` comes from the bit lengths of the numerator and the denominator, and one comparison.
- `y = x / 2^n`, in `[1, 2)`, is held as a 62-bit fixed-point integer: by a shift and one division where the numerator shifted to 62 places fits in 128 bits (a shift alone for a whole number), and otherwise by long division a bit at a time, so nothing larger than 128 bits is formed. Both give the same `y` (0.8.13).
- Each of `f` squarings gives one binary place: it is 1 when `y² ≥ 2`, and `y²` is then halved. `y` stays below 2^63, so `y²` is one product of two 64-bit words, and fits in 128 bits.
- Each squaring is truncated, which only lowers `y`, so the result is never above the floor. Together the truncations lower `log₂(x)·2^f` by less than `2^(f − 59)`, so the result is the floor itself unless the floor lies that close, and then one below. At a power of two nothing is truncated, and the result is exact.
- `frac_bits` is at most 48, which keeps that margin below 2^−11. `x ≤ 0`, and more places, are refused with `OutsideDomain`.

**The cosine (NUM-COS-FIXED).** `cos_fixed(dot, norm2_a, norm2_b, frac_bits)` gives, from a dot product and two squared norms, exactly `sign(dot)·⌊|dot|·2^f / √(norm2_a·norm2_b)⌋`:
- It is the integer square root of `⌊dot²·2^(2f) / (norm2_a·norm2_b)⌋`, since the floor of the square root of a floor is the floor of the square root. The quotient comes from long division a bit at a time, in 128 bits.
- A second party checks it with two products: `c²·na·nb ≤ dot²·2^(2f) < (|c| + 1)²·na·nb`. The result lies in `[−2^f, 2^f]`.
- A squared norm that is not positive (a zero vector has no direction), `dot² > norm2_a·norm2_b`, which no two vectors give, and `frac_bits` above 62 are refused with `OutsideDomain`; `dot²` or `norm2_a·norm2_b` past 128 bits with `Overflow`.

**Across the bindings.** Python's `log2_fixed` and `cos_fixed` take an exact number and whole numbers and give an `int`; JavaScript's `log2Fixed` and `cosFixed` give the whole number as its decimal text, as every 128-bit integer crosses. Neither has a default number of places: the caller names it.

### 6.24 Vectors as int8 codes (VEC-INT8)

Vectors arrive as data: an encoder's output, or counts from the hashing trick. fastwsp computes no vector of its own and calls no model. `vec::Int8Vectors` holds many vectors of one dimension as int8 codes, each vector with one scale, after the absmax scheme of [Dettmers et al. (2022)](https://arxiv.org/abs/2208.07339). The scale is a dyadic number, so the codes are exact and the same on every platform.

**Reading.** `from_f64(dim, values)` reads each finite double exactly, as the dyadic number it is. `from_i64(dim, values)` reads whole numbers exactly, at any size, which a double could not. Values are row-major, `dim` to a vector. `from_sparse(dim, rows)` reads vectors given sparsely, one list a vector of `(index, value)` pairs with the indices increasing and below `dim`, every value not listed 0: the hashing trick's counts as `hashed_counts` gives them (§6.22). It gives the vectors `from_i64` gives for the same values written out, the same codes, scales and bytes, and nothing is held beside the codes but the pairs. In Python and JavaScript only the pairs cross: 6,000 documents hashed into 4,096 slots cross as a few hundred thousand pairs, where written out they would cross as 24,576,000 numbers of 8 bytes, 196 MB, into a module whose memory never shrinks.
- A vector's scale is `s = m·2^e`, with `2^23 ≤ m < 2^24`: the least such number with `127·s` at least the vector's peak, its largest magnitude. A vector of zeros has codes 0 and the scale `(0, 0)`.
- Each value `x` is coded as `x / s`, rounded to the nearest whole number, ties to even. So every code lies in `[−127, 127]`, the peak codes to `±127`, and every value lies within `s/2` of its code's value.
- `dim = 0`, a number of values that is not a multiple of `dim`, a value that is not finite, and a sparse index at or past `dim` or not past the one before it in its row are refused with `OutsideDomain`; codes past what memory can hold, with `Overflow`.

**What the codes give.** Each is between vector `i` of one set and vector `j` of another (or the same) set of one dimension:
- `code_dot` is the dot product of the codes, exact.
- `cosine(…, frac_bits)` is `cos_fixed` of the codes' dot product and squared norms (§6.23), in which the scales cancel. A vector of zeros has no direction and is refused.
- `cosines(i, other, frac_bits)` is the cosine of vector `i` with each of `other`'s vectors, in order, each as `cosine` gives it and `None` (`null` in JavaScript) for a vector of zeros in `other`: one call ranks a set by its cosine to one vector, where `cosine` takes a call a vector. A vector `i` of zeros is refused.
- `similarity` is `s_i·s_j·(q_i · q_j)`, the dot product of the codes' values, as an exact number.
- `bound` is `s_i·s_j·(2‖q_i‖₁ + 2‖q_j‖₁ + d)/4`, also exact. For the vectors `x`, `y` that were read, `|x · y − similarity| ≤ bound`: each product `x_k·y_k` differs from its codes' by at most `|q_ik|·s_i·s_j/2 + |q_jk|·s_i·s_j/2 + s_i·s_j/4`.
- So a ranking holds where the bounds separate it. If `similarity(a, b) − bound(a, b) > similarity(a, c) + bound(a, c)`, then `a · b > a · c` for the vectors read.
- `similarity` and `bound` are refused with `Overflow` when the product of the two scales needs a denominator past 128 bits. For two vectors with the same peak, measured at 384 dimensions, peaks from 10^−10 to 10^18 hold.

**Bytes.** The bytes are a text line `int8 <len> <dim>`, padded with spaces so that the line and its line feed fill a multiple of 8 bytes. Then come each vector's scale, `m` as a `u32` and `e` as an `i32`, little-endian, and then the codes, one byte each. `read` takes back only that canonical form: a code of −128, a non-zero vector with no code of ±127 or a mantissa outside `[2^23, 2^24)`, and zeros with a scale are refused. Equal vectors give equal bytes and digests. The codes are not a kind of block (§6.21): a block's kind is the narrowest that holds its numerators, and an `i8` kind would change existing blocks' bytes.

**Across the bindings.** Python's `fastwsp.ground.vec.Int8Vectors` reads a buffer of doubles or of `int64`, or a list, and `from_sparse` lists of `(index, value)` tuples. numpy reads the codes in place, read-only, through `__array_interface__`, with the shape `(len, dim)`. JavaScript's `ground.vec.Int8Vectors` reads a `Float64Array`, a `Float32Array` (each value widened exactly), a `BigInt64Array` or an array, and `fromSparse` arrays of `[index, value]` pairs, and copies the codes out as an `Int8Array`. `similarity` and `bound` are exact numbers, as every exact output is (a `Fraction`; exact text), and the cosine is a whole number (an `int`; decimal text).

### 6.25 Text tiled by its vocabulary (LEX-TEXTTILING, LEX-TEXTTILING-DEPTH)

TextTiling, after [Hearst (1997)](https://aclanthology.org/J97-1003/), cuts a text where its vocabulary changes. It comes in two stages, each its own capability, so that units other than Hearst's token-sequences can be tiled through the same depth stage. Each stage is exact.

**The block scores (LEX-TEXTTILING).** `lex::block_scores(tokens, w, k, frac_bits)` is Hearst's block comparison (§5.2.1).
- The tokens are the text's, in order, each the index of its term or none. A token with no term counts towards the size of its token-sequence and not towards the similarity, as Hearst's stop words do. Which words are stop words, and how a word becomes a term (lower case, a stem by `SuffixRules`, a place in a `Vocabulary`, a hashed slot), is the caller's (§6.22).
- The tokens are cut into token-sequences of `w` tokens; the last holds what is left. Gap `i` lies between sequences `i` and `i + 1`, after the first `(i + 1)·w` tokens.
- Its two blocks are the `k` sequences that end at sequence `i` and the `k` that start at sequence `i + 1`, each cut short at the text's start or end. (The paper's printed index ranges hold `k + 1` sequences; its prose, followed here, says `k`.)
- A block's weight for a term is its count there, as the paper's evaluated version has it. The score is the cosine of the two blocks' counts, `⌊cos·2^f⌋` exactly, by `cos_fixed` (§6.23). A gap where either block holds no term scores 0: the blocks share nothing.
- The distinct terms are numbered by their order, inserted one token at a time into an ordered set, so the memory beside the tokens is in the distinct terms alone. Each token then enters and leaves each block once and finds its number by a search, so the scores take time linear in the tokens but for those searches. A `k` past the text's sequences is the whole text on each side. `w = 0`, `k = 0` and `frac_bits` past 62 are refused with `OutsideDomain`, and a product of two squared norms past 128 bits (blocks of about 2^32 tokens of one term) with `Overflow`. A text of one token-sequence has no gap.

**The depth stage (LEX-TEXTTILING-DEPTH).** `lex::tile(scores, width, rounds, cutoff, min_apart)` takes any exact gap scores: `block_scores`', or any other exact score of the gaps between units, such as a cosine of sentence vectors (§6.24). It gives a `Tiling`: the smoothed scores, each gap's depth and the boundaries.
- **Smoothing** (§5.4). `rounds` times, each score becomes the mean of its own and those of the `width/2` gaps on each side, taken from the round before. At the ends it is the mean of the gaps there are. An odd `width` is refused; a width of 0 or no rounds leave the scores as they are.
- **Depth** (§5.3). From each gap the scores are climbed to the left while the next one is not smaller, and to the right the same way. The depth is the two climbs' heights summed, `(s_l − s_i) + (s_r − s_i)`. The climbs cross equal scores. A gap on a slope climbs on one side only, and its depth is that climb's height, but no valley lies there, nor at a step of equal scores on a slope. It is 0 at a peak, where the scores climb no higher on either side. Every gap of a flat floor between two higher scores has the same depth, and each lies in the valley.
- **The cutoff** (§5.5). A gap is a candidate where a valley occurs, "the depth of the valley (if one occurs)" as the paper puts it: the scores climb on both sides of it, or on its one side at the first or the last gap, which is half a valley. So no neighbour's score is below its own. Its depth must then exceed the cutoff. With `s̄` and `σ` the mean and the population standard deviation of all the gaps' depths, that is `s̄ − σ` (`Cutoff::Liberal`) or `s̄ − σ/2` (`Cutoff::Conservative`). `Cutoff::Above(d)` is a fixed exact depth instead, for scores whose `s̄` and `σ` are not yet known, such as those of a text still being read.
- `σ` is irrational in general, so the test is decided by squares. With `n` gaps, `S = Σd` and `V = nΣd² − S²`, a depth `d` exceeds `s̄ − cσ` exactly when `S − nd < 0` or `(S − nd)² < c²V`. A depth exactly at the cutoff does not exceed it.
- **Spacing** (§5.3). The candidates are taken deepest first, and the earlier gap first among equal depths. Each is taken only if it lies at least `min_apart` gaps from every boundary taken. Hearst requires at least three intervening token-sequences: `min_apart` 3. `min_apart = 0` is refused.
- Sums, means and squares that leave the rationals of `i128` are refused with `Overflow`. Fixed-point scores of 16 binary places stay far inside them; of 62, the squares of their depths do not, and each round of smoothing can multiply the denominators by up to `width + 1`. A round that changes nothing ends the smoothing.

Hearst's parameters (`w`, `k`, the smoothing, the cutoff, the spacing) are arguments with no default, and so are the stop words and the terms (R18). Boundaries are gaps between token-sequences. Moving them to the nearest paragraph break, as the paper does when breaks are marked, is the caller's: gap `i` lies after token `(i + 1)·w`. How good the boundaries are is a question for a measure such as Pk or WindowDiff on a corpus, which this release does not claim.

**Across the bindings.** Python's `fastwsp.ground.lex.block_scores` takes a list of ints and `None` and gives ints, and `tile(scores, width, rounds, cutoff, min_apart)` takes ints or `Fraction`s with `cutoff` `"liberal"`, `"conservative"` or an exact depth (an int or a `Fraction`; a float is refused), and gives a `Tiling` whose `smoothed` and `depths` are `Fraction`s. JavaScript's `ground.lex.blockScores` takes an array of numbers and `null` and gives decimal texts. `ground.lex.tile` takes whole numbers, `BigInt`s or exact texts, its `cutoff` `"liberal"`, `"conservative"` or an exact depth in any of those forms, and gives a `Tiling` of exact texts and its boundaries. It reads the tokens in place into a list of their number, so a text's tokens take 8 bytes each in the page's memory and no more.

### 6.26 Documents ranked by BM25 (RANK-BM25)

BM25 scores a document's relevance to a query from term counts. fastwsp takes it as [Robertson & Zaragoza (2009)](https://doi.org/10.1561/1500000019) give it: their equation 3.15, with the weight of equation 3.3, which is the weight when there is no relevance information.

**The collection is a fold.** `rank::Collection` keeps what BM25 reads of a collection and nothing else: the number of documents `N`, their summed length `L`, and for each term the number of documents `n` that contain it.
- A document is the indices of its terms, each once for each time it occurs. Which words are terms and which stop words are left out is the caller's, through `ground::lex` or any other means (R18).
- `add(document)` counts one document, and `merge(other)` adds another collection's documents. The empty collection is merge's identity, merging commutes and associates, and adding a document is merging a collection of that one document. So any order of the same documents gives the same collection.
- Its memory is in the distinct terms: each document's terms are counted once by a set built one insertion at a time.

**The score.** `Collection::bm25(query, document, k1, b, frac_bits)` sums, over the query's terms, the weight of each term the document holds `tf > 0` times:

```text
w = log((N − n + 0.5)/(n + 0.5)) · tf / (k1·((1 − b) + b·dl/avdl) + tf),   avdl = L/N
```

- A term repeated in the query counts again, as the paper's §3.5.1 says the original's query-frequency factor came to. A query term the document lacks adds nothing. The document need not be in the collection.
- The equation is the paper's as printed. It has no `(k1 + 1)` factor, which §3.5.1 notes changes no ranking, and its weight is negative for a term in more than half the collection. The paper names no base of logarithm and no remedy for the negative weight, and fastwsp adds none: a caller who wants another weight has the counts.
- `k1` and `b` are exact numbers with no default. The paper gives no rule for them; it reports 0.5 < b < 0.8 and 1.2 < k1 < 2 as reasonably good in many circumstances.

**In fixed point, and what that keeps.** The logarithm is in base 2, by `log2_fixed` (§6.23), and each term's weight is taken at `2^f` and floored: with `r = log2_fixed((2N − 2n + 1)/(2n + 1), f)` and `B = (1 − b) + b·dl·N/L`, a term adds `⌊r · tf / (k1·B + tf)⌋`. So a score is a whole number, the same on every platform. Where `b = 0` the length does not enter, and where `k1 = 0` the factor is 1.
- `log2_fixed` lies within 2 units below `log₂(x)·2^f`, and the factor after it lies in `(0, 1]`. So each term's floored weight lies within 3 units below its real weight at `2^f`, and a score `S` within `3q` below the real score `R`, for a query of `q ≥ 1` terms: `R − 3q < S ≤ R`. An empty query scores 0.
- Where two documents' scores for one query differ by at least `3q`, their real scores are ordered the same way. That holds in any base, since a change of base scales every score alike. Equal or nearer scores leave the real order undecided.
- `tests/test_measure.py` checks every score against this definition, computed with `Fraction` from the library's own `log2_fixed`, and against the real score with its logarithms taken to sixty digits.

**Ranking.** `Collection::rank(query, documents, k1, b, frac_bits, top)` scores each document as `bm25` does and gives the `top` of highest score as `(index, score)` pairs, the index the document's place among `documents`.
- The highest score comes first and, among equal scores, the lowest index, so the same collection, query and documents always give the same ranking. `top` at or past the number of documents ranks them all.
- The order is the computed scores'. Where two differ by at least `3q`, the real scores are in the same order; nearer than that, the order is the computed one's.
- `documents` is any iterator: each document is scored as it comes and let go, and only the `top` are held, in a heap, however many documents pass. Each query term's logarithm is taken once for the whole ranking.
- Every document is scored, whatever `top` is, so a document `bm25` refuses is refused by the ranking too, and the parameters are checked even where there are no documents.

**Refusals.** `OutsideDomain` for an empty collection, `k1 < 0`, `b` outside `[0, 1]`, `frac_bits` past 48 (`log2_fixed`'s limit), and a collection of length 0 when the document holds a query term and `k1·b > 0`, where the average length 0 leaves `B` undefined. `Overflow` where a product leaves `i128`. A weight's numerator is `r·tf` times the denominators of `k1`, `b` and `L`, so `k1` and `b` of small denominators, such as 6/5 and 3/4, leave room for collections of billions of tokens. A `k1` or `b` read from a double carries a denominator of `2^52` and may not.

**Across the bindings.** Python's `fastwsp.measure.rank.Collection` takes lists of ints and gives the score as an int, with `k1` and `b` ints or `Fraction`s; it is equal to another collection of the same counts. JavaScript's `measure.rank.Collection` takes arrays of whole numbers, read in place, and gives the score as decimal text, with `k1` and `b` exact values; `equals` compares two collections. Both have `rank`, with `top` left out for all:
- Python's takes a list of documents and gives a list of `(index, score)` tuples.
- JavaScript's takes an array of documents, each read only as it is scored, so the module never holds them all, and gives a frozen array of frozen `[index, score]` pairs, the score as decimal text.

### 6.27 Naive Bayes, counted, then compiled (DATA-NAIVE-BAYES)

Naive Bayes classifies a document by the class of the largest posterior, each word independent of the others given the class. fastwsp takes the multinomial event model of [McCallum & Nigam (1998)](https://www.cs.tufts.edu/~nr/cs257/archive/andrew-mccallum/event-models.pdf), with labelled documents, so each `P(c | d_i)` of their equations is 0 or 1. It is teaching by counting, then compiling, as DATA-COUNT-THEN-COMPILE is (§6.20): the counts are a fold, and the model is a network.

**The fold.** `data::NaiveBayesFold::new(terms, classes)` holds the counts over a vocabulary of `terms` term indices, `|V|`, and `classes` classes.
- A document is the indices of its terms, each once for each time it occurs, as BM25's are (§6.26). Which words are terms is the caller's (R18).
- `add(document, class)` counts the documents of each class `D_c`, the occurrences `N_ct` of each term in each class, and their sum `N_c` over the vocabulary. A token whose index lies outside the vocabulary is counted aside, in `outside()`, and adds to no estimate; a score leaves it out.
- `merge(other)` adds another fold's documents; the two must have the same vocabulary and classes. The empty fold is merge's identity, and any order or split of the same documents, merged, gives the same fold.
- Its memory is in the distinct pairs of a class and a term seen in it, `distinct()`: each document is counted one token at a time.

**The scores.** The paper's equation 4 gives the prior and its equation 6 the word estimate with the Laplacean prior:

```text
θ_c = D_c / D,   θ_{t|c} = (1 + N_ct) / (|V| + N_c)
```

By its equation 7 a document goes to the class of the largest posterior; a class of no documents, whose prior is 0, is never chosen there, and fastwsp refuses it, as its prior has no logarithm. A document's length and multinomial coefficient are the same for every class, so that is the class of the largest `log θ_c + Σ_t N_t log θ_{t|c}`, with `N_t` the document's count of term `t`. `scores(document, frac_bits)` gives that sum for each class, in base 2, each logarithm by `log2_fixed` (§6.23) at `2^f`:

```text
S_c = log2_fixed(D_c / D, f) + Σ_t N_t · log2_fixed((1 + N_ct) / (|V| + N_c), f)
```

A token outside the vocabulary adds nothing to any score.

**The network.** `network(frac_bits)` compiles the same sums into a one-layer linear network `L1`, of `|V|` inputs, the document's count of each term, and one output a class. The weight from term `t` to class `c` is `log2_fixed((1 + N_ct)/(|V| + N_c), f)`, and the bias is `log2_fixed(D_c/D, f)`. At a document's counts its outputs are the scores exactly, so `decide`, which sends a tie to the lowest index, chooses by the scores. It holds `classes × |V|` weights where the fold holds only the pairs it has seen; a class's weights for the terms it never saw are one value, computed once.

**What the floors keep.** `log2_fixed` lies within 2 units below `log₂(x)·2^f`. A document of `n` tokens in the vocabulary takes `1 + n` logarithms for each class, so with `R_c` the real sum at `2^f`, `R_c − 2(1 + n) < S_c ≤ R_c`.
- Where one class's score leads another's by at least `2(1 + n)`, its real posterior is the larger, in any base of logarithm. A nearer lead leaves the real order undecided, so the largest score, and `decide`'s choice, is naive Bayes's choice where it leads every other by `2(1 + n)`, and may be another class within that.
- For a fold of two classes or more, `decide_or_abstain` on the network in exact mode with the margin `2n + 1` answers only a class that leads every other by that much. So it gives the exact posterior's largest class, or abstains.
- `tests/test_make.py` checks every score against this definition, computed with `Fraction` from the library's own `log2_fixed`, and against the real sums with their logarithms taken to sixty digits; the network's outputs against the scores; and every class `decide_or_abstain` answers against the real posteriors.

**Refusals.** `OutsideDomain` for a vocabulary of no terms, no classes, a class outside the fold's, a merge of folds that differ in vocabulary or classes, `frac_bits` past 48, a fold of no documents, and a class of no documents, whose prior 0 has no logarithm. `Overflow` where a count leaves `u64`, a score leaves `i128`, or the network's `classes × |V|` weights leave `usize`; `add` and `merge` refused leave the fold unchanged.

**Across the bindings.** Python's `fastwsp.make.data.NaiveBayesFold` takes lists of ints and gives the scores as ints and the network as a `Network`; it is equal to another fold of the same counts. JavaScript's `make.data.NaiveBayesFold` takes arrays of whole numbers, read in place, and gives the scores as decimal text and the network as a `Network`; `equals` compares two folds.

### 6.28 Learning one mistake at a time (REPAIR-PERCEPTRON, REPAIR-WINNOW)

The repairs of §6.8 read the network and the specification. Two more learn from labelled points instead, one mistake at a time, and give what they learned as an edit (§6.2): the network they end on, the edit from where they began, and every mistake in the order made, in a `repair::Learned`. A mistake, `repair::Mistake`, is the pass, the point's index and the class chosen. Each takes the points in order, pass after pass, and stops after a pass with no mistake, since the passes after it would change nothing; `converged` says it stopped so. Otherwise it stops after `passes`. Every mistake is kept, so a run that does not converge holds up to `passes × points` of them.

**The perceptron.** `repair::perceptron(start, points, passes)` is the perceptron of [Collins (2002)](https://aclanthology.org/W02-1001/), his Figure 2, with one feature block a class: a point's features for class `c` are its `x` and a constant 1 placed in class `c`'s row, so a class's score is its row of `W` times `x` plus its bias, summed as `forward` sums (§6.2): the products in order, then the bias. The choice is the largest score, a tie going to the lowest class, as `decide` chooses. So where `decide` gives a choice at a point, the perceptron's is the same. Collins leaves a tie open; here a tie that misses the point's class is a mistake. At a point of class `y` where the choice is `z ≠ y`:

```text
W[y] += x,  b[y] += 1,  W[z] −= x,  b[z] −= 1
```

- Collins starts from 0 and runs a fixed number of passes. `start` is any network of one linear layer, so the perceptron is a repair: from the network naive Bayes compiles (§6.27), the edit says what the mistakes changed, and `tests/test_search.py` repairs one that misclassifies a document it was counted from.
- His Theorem 1 bounds the mistakes from 0: where some `U` of norm 1 scores every point's class above every other by at least `δ`, and `R` bounds the norm of every feature difference, at most `R²/δ²` mistakes are made, however many passes are run. It is a theorem over the reals; the weights here are exact fractions, the same values, so it holds wherever no step overflows. The crate's tests check it on separable points of known `U`, with one pass more than the bound allows mistakes, so the run must converge.

**The averaged perceptron.** `repair::averaged_perceptron(start, points, passes)` is Collins's refinement in his §2.5, the "averaged parameters". Each weight and bias is the mean of the values it held after each point of each pass, for `n` points and `T = passes`:

```text
γ_s = Σ_{t = 1 … T, i = 1 … n} α_s^{t,i} / nT
```

- The run is the perceptron's from the same arguments, with the same mistakes, passes and `converged`. The `Learned` it gives holds the averaged network, and the edit to it from `start`.
- A run that converges before `T` passes holds its last weights through the passes it does not run, which would change nothing. So its average is the one Collins's `T` passes give.
- The mean is exact. Each parameter's sum is a fraction, added to only where the parameter changes (its value times the points it held for), so a parameter that does not change costs nothing a point. The sums are divided by `nT` at the end, so an averaged weight may carry the denominator `nT`.
- Collins found the averaged parameters significantly better than the final ones on his tagging and chunking development data. `tests/test_search.py` checks the average against the weights summed after every point with `Fraction`.

**Winnow.** `repair::winnow(points, alpha, theta, variant, passes)` is the algorithm of [Littlestone (1988)](https://doi.org/10.1007/BF00116827), his Algorithms 3 and 4, on points whose values and class are 0 or 1. The paper learns online, from each example as it comes; here the points are taken in passes, as the perceptron's are. Every weight starts at 1, and the choice is 1 where `s = Σ w_i x_i > θ`. The paper leaves `s = θ` open, as "not critical" to its results, and its proofs promote only where `s ≤ θ`, so a tie chooses 0. On a mistake only the weights of the inputs of 1 change:
- on a point of class 1, promotion: each is multiplied by `α`;
- on a point of class 0, `Winnow::Eliminate` (WINNOW1) sets each to 0, for good, and `Winnow::Demote` (WINNOW2) divides each by `α`.

The weights are exact, powers of `α` or 0. The network is one linear layer of two outputs, `[0, s − θ]`: row 0 all zero with bias 0, and row 1 the weights with bias `−θ`. Winnow computes `s + (−θ)` as `forward` does, so `decide`, a tie going to class 0, makes Winnow's choice at every input where that sum stays within `i128`, and refuses with `Overflow` elsewhere. The edit runs from the network of weights all 1. `θ` is any exact number, and the paper's bounds hold where their conditions do. They are stated in the docs and checked by the crate's tests:
- its Theorem 7, for a target `x_{i1} ∨ … ∨ x_{ik}`: WINNOW1 with `α > 1` and `θ ≥ 1/α` makes at most `αk(log_α θ + 1) + n/θ` mistakes;
- its Theorem 9, for a target with `μ_i ≥ 0` such that `Σ μ_i x_i ≥ 1` where it is 1 and `≤ 1 − δ` where it is 0, `0 < δ ≤ 1`: WINNOW2 with `α = 1 + δ/2` and `θ ≥ 1` makes at most `(8/δ²)(n/θ) + (5/δ + 14 ln θ / δ²) Σ μ_i`.

**Refusals.** `OutsideDomain` for no points or no passes, points of different lengths or of none, and a class outside the network's outputs. The perceptron also refuses a `start` that is not one linear layer. Winnow also refuses `α ≤ 1` and a value or a class other than 0 or 1. `Overflow` where any step leaves `i128`: a product, a score, a weight or a bias, and Winnow's `−θ` and `s + (−θ)`; repeated demotions by an `α` that is not whole reach it soonest. The averaged perceptron refuses as the perceptron does, and with `Overflow` also where `nT` passes `2^64` or a sum leaves `i128`.

**Across the bindings.** Python's `fastwsp.search.repair.perceptron`, `averaged_perceptron` and `winnow` take points as `(x, class)` pairs and Winnow's variant as `"eliminate"` or `"demote"`. They give a `Learned` whose `mistakes` are `(pass, point, chosen)` triples. JavaScript's `search.repair.perceptron`, `averagedPerceptron` and `winnow` take `[x, class]` pairs and give a `Learned` whose `mistakes` are `[pass, point, chosen]` arrays. `tests/test_search.py` replays every run with `Fraction` and finds the same mistakes and the same weights, and `tests/test_js.mjs` pins Python's.

### 6.29 How a score depends on what was varied (STAT-TWO-WAY-ANOVA, STAT-PERMUTATION-TEST)

A run varies things: the arm, the task, the seed. Two measures say how much of a score follows each, and whether a difference is larger than chance gives.

**The two-way analysis of variance.** Fisher's analysis of variance into more than two portions ([Fisher 1925](http://psychclassics.yorku.ca/Fisher/Methods/chap7.htm), §42) splits a table with one value a cell, rows by columns, such as seeds by arms. With `r` rows, `c` columns, row sums `R_i`, column sums `C_j`, grand sum `G` and `N = rc`, its sums of squares about the grand mean are:

```text
SS_rows    = Σ R_i²/c − G²/N        on r − 1 degrees of freedom
SS_columns = Σ C_j²/r − G²/N        on c − 1
SS_total   = Σ y² − G²/N            on N − 1
remainder  = SS_total − SS_rows − SS_columns   on (r − 1)(c − 1)
```

- `stat::TwoWayFold::new(columns)` folds the table a row at a time. `add_row` takes one value a column, so one value a cell is the fold's shape, and a row of another length is refused. It keeps each column's sum, the sum of the squares of the rows' sums and the sum of the squares of the values, so its memory is in its columns, never in its rows. Rows added and merged in any order and grouping give the same fold, wherever no step overflows.
- `result()`, and `stat::two_way(table)` for a whole table, give a `TwoWay`: each sum of squares, its degrees of freedom and its mean square, and the ratio of each mean square to the remainder's, `None` where the remainder is 0. Every number is exact, and the values may be any exact numbers.
- Fisher judges a mean square against the remainder's by `z`, half the natural logarithm of their ratio, read against his table. Here the ratio itself is given, exactly, with no logarithm and no significance level. The permutation test gives the significance.
- `tests/stat-fisher-1925-table-44.txt` holds Fisher's Table 44, the frequency of rain at Richmond by hour and month, each row and column summing to the total he prints. The crate, Python and JavaScript all give his Table 45 from it exactly: months 78823/12 (he prints 6,568.58) on 11 degrees of freedom, hours 4618/3 (1,539.33) on 23, the remainder 45835/12 (3,819.58) on 253.

**The permutation test.** The crate deals the arrangements and judges; the caller computes the statistic, and is never called (§1.2). `stat::Permutations::new(blocks, draws, seed, name)` takes each block's number of units. An arrangement moves units only within their blocks, and there are `N = Π n_b!` of them, the identity among them.
- Where `N − 1 ≤ draws`, the test is **exhaustive**: its arrangements are the `N − 1` that are not the identity, the first block's slowest, each block's in lexicographic order.
- Otherwise it is **drawn**: `draws` arrangements, with replacement. Arrangement `k` is dealt by Fisher–Yates from the top within each block, on the stream `name` of the seed `seed.draw(name, k)` (SEED-STREAMS), so any one is dealt without the others, and it does not depend on how many are drawn.
- `arrangement(k)` gives the units in their new places. The caller computes its statistic at each, and `p_value(observed, statistics)` counts the `b` at least as large as the observed one, a tie counted as extreme, and gives `(b + 1)/(m + 1)` for `m` arrangements. That is the p-value of [Phipson & Smyth (2010)](https://doi.org/10.2202/1544-6115.1585). The observed statistic is the data's own, the identity's, and the `+ 1` counts it.
- Exhaustive, it is the exact permutation p-value (their §5): the crate's tests check that for every arrangement taken as the data, the share of arrangements at most `α` is at most `α`. Drawn, it is valid, a little above the exact value (their §6), and never 0.
- Their arguments permute the labels of a whole sample. Within blocks, the arrangements form a group with the identity in it, so where the units of a block are exchangeable each is as likely as the data's own, and the arguments hold as they stand. Their §5 also draws fewer distinct permutations without replacement; this test enumerates every one or draws with replacement.
- For the lower tail the caller hands back `−t`, for both tails `|t|`. The crate's tests judge Fisher's months against 99 arrangements of the months within each hour: none reaches his sum of squares, so `p = 1/100`.

**Refusals.** `OutsideDomain` for a table of no rows or no columns, a row of another length, fewer than two rows or two columns, no blocks, a block of no units, no draws, an arrangement past `count()`, and statistics that are not one an arrangement. `Overflow` where a step of the exact arithmetic leaves `i128`, the units number past `usize`, or a fold or an arrangement is more than memory can hold. `add_row` and `merge` refused leave the fold unchanged.

**Across the bindings.** Python's `fastwsp.measure.stat` gives `two_way`, `TwoWay`, `TwoWayFold`, `Permutations` and `PValue`, with exact numbers as `Fraction`s and `total` an int or `None`. JavaScript's `measure.stat` gives `twoWay`, `TwoWay`, `TwoWayFold`, `Permutations` and `PValue`, with exact numbers as texts and `total` decimal text or `null`. `tests/test_measure.py` checks every table against Fisher's partition from the means with `Fraction`, and deals every drawn arrangement again from SEED-STREAMS' stated generator. `tests/test_js.mjs` pins Python's values.

### 6.30 The host packages: the part that waits, and the Worker

The core takes values and gives values, synchronously: it reads no clock and no environment (L4), never calls a programmer (L14), and opens no file and starts no thread. What waits, what runs it in a Worker and what keeps its values in files is in the host packages of `host/`, released on their own line (`host-v*`). They depend on the core within one minor and use only its public names; nothing in the core names them.

**`run`** (`@fastwsp/host` and `fastwsp-host`). It starts the session of every call of a protocol plan (§6.18), awaits the call's programmer, any async function, for its answer, submits it, and judges the plan, with at most `limit` calls at once. The outcomes reach `judge` in the plan's order, so the record is the one a one-by-one run writes, whatever finished first. The programmer holds the session without `submit`, and every use of it throws once its call has ended. A programmer that throws or overruns its `timeout` answers nothing and is named in `failed`.

**`@fastwsp/host/worker`**, in JavaScript. A WebAssembly memory grows and never shrinks, so the way to give it back is to end the Worker that holds it.
- `runInWorker(job, input, options)` starts a fresh dedicated module Worker (in Node, a worker thread). The Worker loads the core once, imports the module `job` and runs its default export, `async (input, tools) => result`. The Worker is ended when the job settles, fails or is aborted, so each run starts from the module's memory at load. Aborting `signal` ends the Worker at once, even inside a synchronous call. The page itself never loads the core.
- The job's `tools` are `fastwsp` (the Worker's one core), `core(fn)` (its time counted as the core's), `sample()`, `send(message, transfer)` and `openStore(name)` (its time counted as the store's).
- `measure` holds the time to load the core and the job, then the time inside the core, in stores and elsewhere. It also gives the module's memory, `memory.buffer.byteLength`, at load and at the end (also the peak, as it never shrinks), with samples at most every `every` milliseconds. That is the measure the memory run takes (§9.6): the module's memory in a fresh Worker. It is read through the glue beside the core's entry, so it is `null` when a bundler resolves the core by name.
- What crosses is counted. The buffers given in `transfer` move into the Worker. A result that is an `ArrayBuffer`, or a typed array that is its whole buffer, moves out. Anything else is cloned. A value of the core stays in its Worker, and its `bytes()` cross instead.
- The Worker refuses a core of another minor with a `RangeError` naming both versions.

**A Worker that stays** (`startWorker(job, input, options)`, with `runInWorker`'s options). It is for a module that costs much to load, or keeps what it built from one call to the next. The Worker runs the module's default export once, `async (input, tools) => object`, and stays until the page ends it. The page calls the object's functions, its own and its class's methods, by name.
- `call(name, args, { transfer, signal })` gives `{ result, measure }`. Calls run one at a time, in the order made: the page holds the calls not yet sent and sends one only once the one before it is answered, so each call's measure is its own. That measure is the call's time (`core`, `store`, `other`, `total`), the memory at its start and end, and the samples taken during it. The memory a call grows stays with the Worker.
- A function that throws rejects its call with an error of its name and message, and the Worker stays. A call to a name the object does not give is refused on the page.
- Aborting a call's `signal` withdraws it if it has not been sent. A call already running can only be stopped by ending its Worker, as with `runInWorker`, so aborting it ends the Worker, and every call still waiting rejects with the same reason.
- `end(reason)`, or the start's `signal`, ends the Worker at once. Every call not answered rejects with the reason, as does every later call. `ended` settles with the reason the Worker ended, including an error that ended it by itself, and never rejects.
- Why not "session": in `@fastwsp/host` a session is the protocol's (§6.18), which `run` opens for each call.

**A worker that stays, in Python** (`fastwsp_host.worker.start_worker`). It is the twin of `startWorker`, and its unit is a process: a fresh Python that imports the core once, unless `core=False`, and then the job. A process gives back all its memory when it ends, and killing it is the one way to stop a synchronous call. The caller stays async, as the process's pipes are asyncio's.
- `job` is a function a module defines, or `"module:function"`. The worker imports it by that name with the caller's import path, so a function of `__main__` is refused. It is run once as `job(input, tools)`. What it gives, a mapping of functions or an object with methods (not names that begin with an underscore, not properties, and not a built-in value), holds what `await worker.call(name, args)` calls, as `fn(args, tools)`; the job and its functions may be sync or async.
- Calls run one at a time, in the order made, and each gives `Answer(result, measure)`. The measure holds seconds (`core`, `other`, `total`; `load` for the start), the memory at the start and end, read once with the first and the last sample, and samples. The memory is the process's peak resident memory, which never falls, the measure §9.6 takes for Python, and `None` on Windows.
- What crosses is pickled, each value on its own, so one that cannot cross fails its call alone. An exception crosses as itself where it can, with its traceback in the worker as a note, or else as `WorkerError` with its name and message.
- Cancelling a call not yet sent withdraws it, and cancelling one that is running kills the worker. `end(reason)` kills it and waits until it is gone. Every call not answered then raises `WorkerEnded(reason)`, and `ended` gives the reason. The job's prints go to stderr, so they never mix with the frames on stdout.
- `import fastwsp_host` imports nothing of the core, so a worker with `core=False` holds none.

**A worker that stays, in Rust** (`fastwsp_host::worker::start_worker`, the crate `fastwsp-host`). It is the same worker with a thread as its unit. In Rust a call need not cross anything: the job is a closure run once on the thread, and what it gives is the worker's state, which is made there and never leaves, so it need not be `Send`.
- `start_worker(job, options)` runs `job(&tools)` on a new thread and waits for it. A job that panics fails the start (`StartError::Panic`); `try_start_worker` takes a job that gives a `Result`, and its error fails it (`StartError::Job`).
- A call is a closure, `f(&mut state, &tools)`, not a name: `worker.call(f)` runs it on the thread and gives `Answer { result, measure }`. Calls run one at a time, in the order made, from any number of threads, as the `Worker` is `Send` and `Sync` whatever the state. `worker.send(f)` queues a call and gives a `Pending`, which waits (`wait`, `wait_timeout`, which gives the call back) or is withdrawn while it waits.
- The measure is the other twins': time (`core`, `other`, `total`, as `Duration`s), the memory at the start and end with what it grew, and samples at most every `every`, with the first and the last always taken. Memory is what `Options::memory`'s reader gives, read on the thread: the bytes in use of a counting global allocator, for instance. Without a reader it is `None`. `grew` is signed, as a reader of bytes in use sees bytes given back.
- A call that gives an error gives it as its result, and the worker stays. A call that panics ends the worker, as the state it leaves may be half changed, and every call not answered gives `Ended::Panic` with the panic's message.
- Nothing stops a running call on a thread. `worker.end()` fails the calls waiting (`Ended::End`), waits for the running one, and gives back the state's memory by dropping it on the thread before it returns. A long call can read `tools.ending()` and return early. Dropping the `Worker` ends it without waiting (`Ended::Dropped`). The Python twin is the form for a call that must be stoppable from outside.
- No `unsafe`, no dependency but the core, and nothing in the core names it. Its lockfile holds the core by path, so `tools/bump.py` moves the lockfile with the core and leaves the crate's version to the host line.

**A job without the core.** With `core: false`, either form loads no core, for a job whose own module already holds what it needs, such as a Rust crate built for the web with the core linked in. `tools.fastwsp` and the measure's version are then `null`. `tools.watchMemory(memory)` adds a `WebAssembly.Memory`, or a function giving bytes, to what samples and measures read. They read the core's memory and every memory watched, added together, or `null` when there is none.

**The store** (`openStore(name, { directory })`). It is a folder of the origin's private file system (OPFS), or of any directory handle of its shape. Files are read and written through a `SyncAccessHandle`, which a browser gives only in a dedicated Worker. It holds what any value of the core gives: canonical `bytes()`, a `read` that takes back only that form, and `digest()`, their SHA-256.
- `put(value)` writes the bytes to the file named by the digest and gives the digest. A file already of that length is left as it is, and a shorter or longer one, as a write cut short leaves, is written again. Where the browser gives a quota, the write is checked against it first, and nothing is written past it (`QuotaExceededError`).
- `get(digest)` reads the file and refuses it with `DigestMismatch` unless the SHA-256 of what it read is the digest. Then `get(digest, Type)` gives `Type.read` of the bytes. So a file cut short or changed is refused, never read as another value.
- `has`, `delete` and `list` work by digest. `persisted()` says whether the browser keeps the origin's storage from eviction, which the page asks for (`navigator.storage.persist()`).
- Where the browser has Web Locks, each use of a file holds a lock named for it, so a second Worker or tab waits rather than failing.
- No format enters the store: a value is anything with `bytes()` and `digest()`.

**Tests.** `tools/host.sh js` packs both packages, checks the host tarball holds exactly its files, and runs `host/js/test` in Node beside the packed core:
- a job's result and measure, and the moves;
- each run starting from the memory at load after a run that grew 4 MiB;
- samples, messages, a job's error by name and message, the version refusal, an abort inside a synchronous loop, and bad options;
- a Worker that stays: what it holds kept from call to call, calls made at once run in turn, a call that throws leaving the Worker, a name not given refused, the moves, the memory a call grows carried to the next, a call withdrawn, a running call aborted, `end`, the start's `signal`, a Worker that exits by itself, a start that throws or gives no functions, a class's methods, and messages and samples kept with their calls;
- no core: `tools.fastwsp` null and the memory the job watches;
- in Python (`host/python/tests/test_worker.py`): the same cases for `start_worker`, with a class and an async start as jobs, a worker that exits by itself, a core outside 0.6 refused, `core=False` importing no core, and the job's prints reaching stderr while the frames stay whole;
- in Rust (`host/rust/tests/worker.rs`, by `tools/host.sh rust`): a fold of D5 kept across calls, its digest the fold made directly; calls from four threads, each thread's in its order; the time inside the core and outside; samples, the memory reader and `on_sample`, with `every` at zero and at its greatest; a call withdrawn while it waits and a running one given back; `wait_timeout`; a call that panics, the calls behind it and every later one; a call that fails, the worker staying; a start that fails and one that panics; `end` failing the calls waiting, waiting for the running one and dropping the state before it returns; a long call that sees the worker ending; a worker dropped; and a state that is not `Send`. `host/rust/tests/memory.rs` counts the bytes in use with its own global allocator: the fold a call grows, about 190 KB, stays through the next call, and all of it is given back when the worker ends;
- the store over a directory in memory, including a file cut short, a changed byte, the quota and the locks.

`host/js/examples/worker` runs the same in a browser by hand. In it, D5's points are stored as two blocks and read back by digest for each of 500 batches of a fold, and the fold is stored and read back. Three runs at once share the files under their locks. A Worker that stays holds a fold across calls, each of which adds 500 batches read from the store, and a call that never ends is aborted.

### 6.31 Two coders' agreement beyond chance (STAT-COHEN-KAPPA, STAT-SCOTT-PI)

Two coders put the same items into one of `k` categories: a network and the reference, or two programmers. The share of items they agree on (TABLE-AGREEMENT counts it) says too much, as chance alone agrees on some. Cohen's kappa ([Cohen 1960](https://doi.org/10.1177/001316446002000104)) and Scott's pi ([Scott 1955](https://doi.org/10.1086/266577)) take chance out, as [Artstein & Poesio (2008)](https://doi.org/10.1162/coli.07-034-R2), §2.4, set them out. Both are `(A_o − A_e)/(1 − A_e)`, where `A_o` is the share agreed on and `A_e` the agreement expected by chance. With `N` items, `D` of them agreed on, `r_k` and `c_k` the items the first and the second coder put in category `k`, and `n_k = r_k + c_k`:

```text
A_e (Cohen) = Σ r_k c_k / N²          each coder's own distribution
A_e (Scott) = Σ n_k² / 4N²            one distribution for both, their labels pooled
κ = (N·D − Σ r_k c_k) / (N² − Σ r_k c_k)
π = (4N·D − Σ n_k²) / (4N² − Σ n_k²)
```

- `stat::InterCoderFold::new(categories)` folds the items. `add(first, second)` takes one item's two categories, `add_count(first, second, count)` a cell of a confusion table, `add_all(first, second)` two lists of labels, and `merge` another fold over the same categories. It keeps each coder's count of each category and the count agreed on, so its memory is in its categories, never in its items, and items added and merged in any order and grouping give the same fold.
- `result()`, and `stat::inter_coder(first, second, categories)` for two whole lists, give an `InterCoder`: `items`, `agreed`, `observed`, `cohen_expected`, `cohen_kappa`, `scott_expected` and `scott_pi`, each field named after its author. Every number is exact: the four sums are whole numbers on 128 bits, and each value is reduced to its lowest terms there before it must fit `i128`.
- An abstention is no category here. The caller declares it a category of its own or leaves the item out, so none is counted silently.
- Where both coders put every item in one and the same category, chance agrees on every item and both values are `0/0`. That is refused, never given as NaN or as 1. Over whole numbers it is the one test that the denominator is 0, so it costs nothing. Where only one coder uses one category, kappa is exactly 0, with no special case.
- The coefficients alone are given, with no standard error or test. The significance is the permutation test's (§6.29): permute one coder's labels and compute kappa again at each arrangement.
- Laws tested: `π ≤ κ`, equal where the two coders' counts are; both lie in `[−1, 1]`; swapping the coders changes neither; `observed` is `D/N`; a fold split anywhere and merged in either order is the one pass. Artstein & Poesio's worked example (§2.7, Table 4, 100 utterances in three categories) is given exactly: `A_e` 99/250 and κ = 121/151 (they print 0.396 and 0.8013), `A_e` 2007/5000 and π = 2393/2993 (0.4014 and 0.7995).
- The credits to Cohen (1960) and Scott (1955) rest on Artstein & Poesio's account, which quotes Scott (pp. 322–323). The published papers themselves have not yet been read, and the credits will be checked against them.

**Refusals.** `OutsideDomain` for no categories, no items, the `0/0` above, a label past the categories, and two lists of different lengths. `Overflow` past `u64::MAX` items, where `4N²` leaves 128 bits (from 2⁶³ items), where a value in its lowest terms leaves `i128`, or where a fold is more than memory can hold. `add`, `add_count`, `add_all` and `merge` refused leave the fold unchanged.

**Across the bindings.** Python's `fastwsp.measure.stat` gives `inter_coder`, `InterCoder` and `InterCoderFold`, with exact numbers as `Fraction`s. JavaScript's `measure.stat` gives `interCoder`, `InterCoder` and `InterCoderFold`, with exact numbers as texts and each count a number, or a `BigInt` past 2⁵³ − 1. `tests/test_measure.py` checks every table against the definitions with `Fraction`, and `tests/test_js.mjs` pins Python's values, at the extreme counts too.

### 6.32 Linear programs, exact and certified (LP-SIMPLEX)

A linear program here is `max g · x` subject to rows `a_r · x ≤ β_r`, with `x` free in Qⁿ. Its dual is `min Σ u_r β_r` subject to `Σ u_r a_r = g`, `u ≥ 0`. Either may be infeasible, and both may be ([Dantzig 1963](http://www.rand.org/pubs/reports/R366.html), §6-3). Until 0.8.4 the program was part of BOUND-BRANCH-AND-BOUND, which needs only its maximum over a node of the box (§6.5). It is now a capability of its own in `ground::lp`, and the complete bound rests on it.

- `lp::maximize(rows, g)` gives one of three answers, each with what proves it:
  - `Optimal { value, x, u }`: `x` meets every row, and `u ≥ 0` with `Σ u_r a_r = g` and `g · x = Σ u_r β_r = value`. By weak duality no point that meets the rows does better.
  - `Unbounded { x, ray }`: `x` meets every row, `a_r · ray ≤ 0` for each row, and `g · ray > 0`.
  - `Infeasible { y }`: `y ≥ 0` with `Σ y_r a_r = 0` and `Σ y_r β_r < 0`, so the rows added with `y` say `0 ≤ Σ y_r β_r < 0` (Farkas), whether or not the dual is feasible.
- `lp::verify(rows, g, &solution)` checks an answer against the rows alone, exactly, and gives the reasons it fails, empty when it holds. A vector of the wrong length is a reason. It never runs the simplex.
- **The method** is the simplex method of Dantzig (1951), solved on the dual, in two phases as Dantzig (1963, §5-2) sets them out. Each right side is made non-negative, with one artificial variable a row, and Phase I minimizes their sum. An artificial left in the basis at zero is pivoted out, and a row with no real entry is deleted as redundant. The pivot is Rule I of [Bland (1977)](https://doi.org/10.1287/moor.2.2.103). The entering column is the first with a negative reduced cost. Among the rows tied at the least ratio, the leaving one is that whose basic variable has the least index. Under this rule the method cannot cycle. Every pivot is exact, so the ties are exact and the theorem holds as stated.
- **How each answer is reached.**
  - When the dual's Phase II ends, its basis names the primal rows held tight, and `x` solves them. Where they do not fix every coordinate the free ones are 0, and that point is optimal too.
  - When Phase II finds a column that grows without end, the dual is unbounded, and that column gives `y`.
  - When Phase I ends above 0 the dual is infeasible, and the artificial columns give the ray. Whether the primal has a point at all is then the same solver run with `g = 0`, whose dual `u = 0` always meets. That run answers optimal, which gives `x`, or infeasible, which gives `y`.
- **Both infeasible.** Inside the complete bound the program answered "unbounded" when the primal and the dual were both infeasible. No released path reached that case, because every node of the bound holds a point of the box (§6.5). LP-SIMPLEX answers it as infeasible, with `y`.
- **Cost.** Each pivot is polynomial in the rows and the variables. The number of pivots is bounded only by the number of bases, and Bland's rule has exponential worst cases.
- **Laws tested.**
  - The four cases of primal and dual are told apart.
  - A minimum is the maximum of the negated objective.
  - A coordinate no row fixes is 0 at the optimum.
  - No variables, or no rows, still gives one of the three answers.
  - Over 3,000 seeded programs, each answer appears more than 100 times, and every certificate holds.
  - Python checks 600 more programs and JavaScript 300, each against `verify`; Python also checks every certificate with `Fraction`, apart from `verify`.

**Refusals.** `OutsideDomain` for a row whose width is not `g`'s. `Overflow` where a number of the answer, or of a step to it, needs more than 128 bits. The largest `i128` itself is answered exactly.

**Across the bindings.** Python's `fastwsp.ground.lp` gives `maximize(rows, g)` and `verify(rows, g, answer)`.
- A row is a pair `(a, beta)` of exact numbers.
- An answer is a tuple: `("optimal", value, x, u)`, `("unbounded", x, ray)` or `("infeasible", y)`, every number a `Fraction`.
- `verify` reads the tuple back. An answer that does not read is a reason, not an exception.

JavaScript's `ground.lp` gives `maximize` and `verify`, with the same answers as arrays and every number as exact text. `tests/test_ground.py` and `tests/test_js.mjs` pin the crate's cases, the same in both.

### 6.33 A segmentation against a reference (STAT-PK, STAT-WINDOWDIFF)

A segmentation splits a text of `N` units (sentences, token-sequences) where its topic changes, as TextTiling does (§6.25). Two measures say how far one segmentation, the hypothesis, agrees with another, the reference, by a probe of `k` units moved along the text, and each is the share of the probes it penalises, so 0 is full agreement. Pk is given as [Pevzner & Hearst (2002)](https://aclanthology.org/J02-1002/) describe it in their §1.2; WindowDiff is theirs, their §3. With `b(i, j)` the boundaries between units `i` and `j`:

```text
probes     i = 0, 1, …, N − k − 1, each from unit i to unit i + k
Pk         = #{ i : (b_ref(i, i+k) = 0) ≠ (b_hyp(i, i+k) = 0) } / (N − k)
WindowDiff = #{ i :  b_ref(i, i+k) ≠ b_hyp(i, i+k) } / (N − k)
```

- `stat::segment_probes(units, reference, hypothesis, k)` gives a `SegmentProbes`: `probes`, `pk_penalties`, `window_diff_penalties`, and `pk` and `window_diff` as exact shares of those counts. A segmentation is its boundaries as gaps, gap `g` lying between unit `g` and unit `g + 1`, strictly increasing: the form `lex::tile` gives them in, so TextTiling's output goes in as it comes out.
- `k` is the caller's. Pevzner & Hearst take half the mean reference segment, `N/(2(B + 1))` for `B` boundaries, and give no rounding, so none is taken here.
- A probe's counts change only where a boundary enters it (at probe `g − k + 1`) or leaves it (at probe `g + 1`), so the probes are counted from change to change, the four lists of changes merged as they come. The cost is in the boundaries, not in the units: a text of 2⁶⁰ units with a few boundaries costs what they cost.
- Laws tested: every Pk penalty is a WindowDiff penalty, so `pk ≤ window_diff`; both are 0 when the two are equal; the counts are the same either way round. A missed boundary between long segments costs Pk exactly `k` probes; two boundaries where the reference has one, within one probe, cost WindowDiff and not Pk, Pevzner & Hearst's second problem with Pk, their §2.2. Over 3,000 seeded segmentations the sweep equals a recount of every probe by the definition.
- The credit for Pk is to Pevzner & Hearst (2002), the earliest record of Pk as computed here that has been read. They attribute it to Beeferman, Berger & Lafferty (1999), not yet read here; the same authors' [1997 paper](https://aclanthology.org/W97-0304/), read, defines `P_μ`, a probability of agreement over a distance distribution, of which Pk is the error at the fixed distance `k`.

**Refusals.** `OutsideDomain` for `k` of 0 or of `N` or more, so no probe fits; a boundary at a gap the text lacks; and boundaries that do not increase. Nothing overflows: every count is below `N`.

**Across the bindings.** Python's `fastwsp.measure.stat` gives `segment_probes` and `SegmentProbes`, the shares as `Fraction`s. JavaScript's `measure.stat` gives `segmentProbes` and `SegmentProbes`, the shares as texts and each count a number, or a `BigInt` past 2⁵³ − 1. `tests/test_measure.py` and `tests/test_js.mjs` check them against the definition.

### 6.34 Weighted rows and personalised PageRank (GRAPH-ROWS, GRAPH-PROPAGATE, RANK-PAGERANK)

A graph of `n` nodes is held by its rows: for each node the nodes it points to, each with a whole weight, and the row's total. An edge's share is its weight over its row's total, so the rows read as a matrix `P` with `P[u][v] = w / total(u)`, exactly. A row of no weight has no shares: what reaches it goes no further, so `P` is substochastic. Whatever counted the weights, co-occurrence in a window or links between pages, is the caller's; nothing language-specific is here. Personalised PageRank, for a restart distribution `v` and a damping `d`, is the `π` with

```text
π = d·π·P + (1 − d)·v,   so   π = (1 − d)·v·(I − dP)⁻¹
```

the share of its time a walk spends at each node when at each step it follows an edge with probability `d`, in proportion to the edge's share, and restarts from `v` otherwise. In this form it is [Haveliwala's (2002)](https://doi.org/10.1145/511446.511513) equation 5, with `α = 1 − d` and `p = v`.

- `graph::Rows::from_counts(n, edges)` takes `(from, to, count)` triples, and `Rows::from_weights(n, edges)` exact non-negative weights, each row scaled by the least common multiple of its denominators, which keeps every share. Repeated edges add, an edge of weight 0 is dropped, and an edge from a node to itself is kept. `row(u)`, `total(u)` and `share(u, v)` read them back, the share as a `Rational`.
- **Held compactly.** Each node's edges sit together in increasing order: 20 bytes an edge (target, weight and the share as a double) and 20 a node (where its row starts, and its total on 128 bits). The rows are built in place, counted once and placed once, each row then sorted and its repeats added where it lies; beyond what they hold this takes 4 bytes a node and 16 bytes an edge of the longest row, and where edges repeat, up to 12 bytes more an edge given. In the memory run (§9.6), 2,000 nodes and 100,000 edges hold 2,040,004 bytes, and that is also the build's peak.
- `graph::propagate(rows, v, d, steps)` takes `steps` steps of `x_{t+1} = d·x_t·P + (1 − d)·v` from `x₀ = v`, in integers at scale 2⁶², and gives a `Propagated`: each node's lower end and one slack for all, so each true value lies exactly in `[lower, lower + slack]`. Every split by `d`, every share and the restart are floored, and what each floor removes is counted:
  - a row's shares sum to its total, so what one row loses to its floors is what it spread less what it gave, a whole number;
  - the split by `d` loses a remainder over `d`'s denominator, counted exactly;
  - the restart loses less than a unit a start node a step, counted as a unit.

  Nothing is rounded up, and what a floor removes would only have added to the values, so no value passes its upper end. `top(k)` gives the highest nodes in order, as groups: two neighbours are apart when the first's lower end is above the second's upper end, and the last group runs on while each next node is not apart from the one before it. It is the iteration by which Page, Brin, Motwani & Winograd (1998) compute PageRank (§2.6), their source of rank `E` (Definition 1) being `v`, and a single page for a personalised PageRank (§6).
- `rank::pagerank(rows, v, d, k, max_steps)` gives a `PageRank`: every node's estimate, one radius proved around all of them, the top `k` as groups, and the steps taken. It iterates in doubles from `v` and stops when the order of the top `k` is proved, when a step's change stops falling (the doubles' noise), or after `max_steps`.
- **The proof** (this design's own). For any `x`, the residual `r = (1 − d)·v + d·x·P − x` gives `π − x = r·(I − dP)⁻¹ = Σ dᵏ·r·Pᵏ`, and no row of `P` sums past 1, so every `|π_u − x_u|` is at most `‖r‖₁ / (1 − d)`. Iterating, the residual of `x_t` is `x_{t+1} − x_t`, so each step's change `δ` bounds the next iterate's distance by `d·δ / (1 − d)`; that bound, in doubles, only says when to judge. The judgement computes the residual in outward-rounded intervals (NUM-INTERVAL), at most twice: when the running bound first separates the top `k + 1` and, if that does not decide, when the iteration ends. Each share's double is widened to enclose the exact share, by one unit each way where the weight and the total are below 2⁵³ and by four past that, and `d` and `1 − d` are intervals of the exact rationals, so the radius holds for them, not only for their doubles.
- **The groups.** The nodes are sorted by estimate, a tie to the lower index. Two neighbours are in order when their estimates differ by more than twice the radius, rounded down; those that are not go into one group, and the last group runs on past the `k`-th node while each next node is within twice the radius of the one before it. Every member of a group is then proved above every member of the groups after it, every node left out is proved below every node given, and `decided()` says every group is one node. Inside a group the nodes come by estimate, each within twice the radius of the one before, so their order is not proved; two members further apart may be. An exact tie, as two nodes that the rows reach alike give, is never broken: the doc example's nodes 1 and 2 come as `[1, 2]` however long it iterates.
- **Three departures** from the method as published. An edge's share is its weight over its row's total, not one over the row's length. A row of no weight passes nothing on: no self-link is added and nothing is re-injected through `E`, so the ranks sum to at most 1. The iteration stops when the order is proved, not when a step falls below a tolerance. [Brin & Page (1998)](https://doi.org/10.1016/S0169-7552(98)00110-X) take `d` near 0.85 (§2.1.1), and add it to a single page or a group of pages for personalisation (§2.1.2); `d` is the caller's, any exact rational in `(0, 1)`.
- **Credit.** The draft of Page, Brin, Motwani & Winograd read here, dated 29 January 1998, prints no authors; they are named as Brin & Page (1998) cite it, their reference [7]. The bound `‖r‖₁ / (1 − d)` is derived here; a survey that may give it, Langville & Meyer (2004), has not yet been read.
- **Laws tested.**
  - On a graph with a cycle, a self-edge, uneven weights and a row of no weight, and on one whose weights pass 2⁵³ up to `u64::MAX`, at several `d` and restarts, every exact value, computed in rationals, lies in `propagate`'s interval and within `pagerank`'s radius of its estimate, after 0, 1, 5 or 1,000 steps. Python checks 150 seeded graphs for `propagate` and 120 for `pagerank` the same way, with `Fraction`.
  - Across groups the exact PageRanks are in the groups' order, nothing left out is above the last group, and the groups follow their rule both ways: neighbours across groups apart by more than twice the radius, inside a group by no more. At 1,000 steps every order there is decided.
  - With rows that keep all their mass and an exact start, one step's slack is exactly what its floors removed. Where every loss lands on one node, the slack is reached there.
  - The radius of `0 → 1` at `d = 1/2` after no steps is 2, as `‖r‖₁ / (1 − d)` gives, rounded up by at most 10⁻¹⁴.
  - Twins stay one group, unreached nodes tie at 0, and the one-pass search for the highest `k + 1` agrees with a sort.
  - In the memory run, PageRank's top 10 over the 100,000 edges, at `d = 17/20`, peaks at 80,192 bytes and holds 16,464.

**Refusals.** `OutsideDomain` for `n` past `u32::MAX`, a node not below `n`, more than `u32::MAX` edges, a negative weight, a restart whose weights do not sum to 1, `d` outside `[0, 1]` for `propagate` or `(0, 1)` for `pagerank`. `Overflow` where a repeated edge's counts pass `u64`, where a row's multiple or a scaled weight passes `u64`, or where a denominator of `d` or of `v` passes 2⁶⁴, so every product of `propagate` stays in 128 bits.

**Across the bindings.** Python's `fastwsp.ground.graph` gives `Rows(n, edges)`, `Rows.from_weights`, `propagate` and `Propagated`, every exact number a `Fraction`; `fastwsp.measure.rank` gives `pagerank` and `PageRank`. JavaScript's `ground.graph` gives `Rows(n, from, to, counts)`, the edges as three arrays of one length, typed (`Uint32Array`, and `BigUint64Array` for weights past 2³²) or plain; `Rows.fromWeights`, `propagate` and `Propagated`, every exact number as text; `measure.rank` gives `pagerank` and `PageRank`, the estimates as a `Float64Array`. `tests/test_ground.py`, `tests/test_measure.py` and `tests/test_js.mjs` pin the crate's cases, the same in all three.

### 6.35 Sets as bitsets, and the attribute of the most information chosen exactly (BITS-SET, STAT-INFORMATION-GAIN)

To choose a question about `N` items, each attribute's values split the items still in play, and the attribute whose split tells the most about the items' classes is asked. Two pieces do it: a set of items held so that its size and its meeting with another set are counted in a pass over machine words, and the gain of a split, held so that two gains compare exactly.

- `bits::Bits` is a set of members below `n`, held as `⌈n/64⌉` words, member `m` the bit `m mod 64` of word `⌊m/64⌋`: 8 bytes for every 64 members it may hold, whatever it holds. The bits past `n` are always 0, so its size is the sum of its words' population counts. `intersection`, `union` and `difference` give new sets; `intersect_with`, `union_with` and `difference_with` change a set in place and allocate nothing; `intersection_count` counts the members of two sets' meeting without building it. The names are those of sets, since `and` and `or` are Python's keywords (§3.2). Two sets of different `n` are refused, and so is `n` past `2³² − 1`, so every member fits 32 bits, WebAssembly's too.
- `stat::information_gain(table)` takes a table of whole counts, a row for each value of the attribute and a column for each class, and gives an `InformationGain`: the classes' entropy before (`prior`), its expectation once the value is known (`posterior`), and the gain between them, in bits. With `N` items, `c_j` a class's count, `n_i` a value's and `c_ij` a cell's, each `0⁰` taken as 1:

  ```text
  N · gain = log₂( N^N · Π c_ij^c_ij / (Π c_j^c_j · Π n_i^n_i) )
  ```

  It is [Quinlan's (1986)](https://doi.org/10.1007/BF00116251) `gain(A) = I(p, n) − E(A)` (§4) over any number of classes, the entropy [Shannon's (1948)](https://doi.org/10.1002/j.1538-7305.1948.tb01338.x) `H = −Σ p log p` (§6, Theorem 2). ID3 took up the information-based choice, Quinlan writes, following a suggestion of Peter Gacs.
- `stat::split_gain(counts)` is the gain of a split when each item is its own class: `log₂ N − Σ (n_i/N) · log₂ n_i`, the entropy of the split itself and Quinlan's split information `IV(A)` (§7). It is the gain of a table with a class for each item, exactly.
- **Held exactly.** The gain is held as its sum of `k · log₂ k` terms, so a gain of 0 is known as 0: `is_zero()` is true exactly when every cell's count times `N` is its row's count times its column's, the value and the class independent. The three values in bits are `Interval`s of doubles that hold the true value: each `log₂ k` from `log2_fixed` at 48 places (NUM-LOG2-FIXED), within two units of its own, and the ends enclosed outward. Each count's logarithm is taken once for the three, the gain's counts being the prior's and the posterior's, and each end, a sum over `N · 2⁴⁸`, is enclosed in integers without being reduced (§6.1's `Rational::enclose`), so a split of `d` distinct counts takes `d + 1` logarithms, in one walk over the prior's and the posterior's counts in order that holds nothing (0.8.13). Choosing the next of 16 attributes over 10,000 items, each split counted from bitsets, took 0.048 ms in Rust, 0.072 in Python and 0.163 in Node, against 0.158, 0.181 and 0.353 before (one machine, release builds).
- **Compared exactly.** `order(other)` compares two gains, over the same or different numbers of items. Two whose intervals in bits are apart are in that order, since the intervals hold the true gains. Otherwise it is the sign of `N_b · (N_a · gain_a) − N_a · (N_b · gain_b)`, each count divided first by their greatest common divisor, a sum `Σ a_k · log₂ k` with whole coefficients. It is read in fixed point when the ends are apart. Otherwise it is read over a coprime base of the `k`, numbers above 1 that share no factor, made by splitting any two that share a factor `g` into `a/g`, `g` and `b/g`; such numbers are multiplicatively independent, so the sum is 0 exactly when every exponent over them is 0. Otherwise the two whole numbers whose ratio the sum is the logarithm of are multiplied out in 64-bit words and compared, each at most `GAIN_WHOLE_BITS`, 2²⁰ bits, a number `Π q^e` counted as `Σ e · b(q)` bits, `b(q)` the bits of `q`: never fewer than it takes, so one a little under the limit may be refused. The fixed point's width is `2 · Σ |a_k|` units of 2⁻⁴⁸, growing with the counts: near 2⁶⁴ items, two splits a few items apart are refused with `Overflow`, where at 2⁴⁰ items they are settled. Over counts that differ, both above about 2⁶², a coefficient scaled to the common count can pass `i128`, so two gains within about 2⁻⁴⁴ bits of each other are refused too; gains apart in bits are ordered whatever their counts.
- **Chosen exactly.** `stat::choose(gains)` gives a `Choice`: `best()`, every index whose gain is the largest, in increasing order, so that the caller's rule settles a tie (the first index, for one), and `multiplied()`, the comparisons whole numbers settled. A gain of 0 is never chosen: `None` when no gain is above 0. `stat::ChoiceFold` is the same choice given one gain at a time, holding only the best gain seen, so a caller may compute each attribute's gain, add it and let it go.
- **One question, in memory.** The memory run (§9.6) holds 500 sets of 10,000 members, the values of 50 attributes of 10 values, in 644,000 bytes, 1,288 a set, and that is also the build's peak. Three questions over them, each attribute's split of the candidates counted against its 10 sets, its gain added to a `ChoiceFold`, and the candidates narrowed in place to one value of the chosen attribute, peak at 2,552 bytes above what was held before in Rust, and grow JavaScript's module memory by nothing.
- **Laws tested.**
  - Quinlan's Table 1 (§4): the prior is his 0.940 bits and the gains of outlook, temperature, humidity and windy his 0.246, 0.029, 0.151 and 0.048 bits, each printed to three places by truncation, inside the intervals; outlook is chosen.
  - `4⁴ · 3³ = 3³ · 2² · 2² · 2² · 2² = 6,912`: the splits `(4, 3, 1, 1, 1, 1)` and `(3, 2, 2, 2, 2)` of 11 items tie exactly, at every precision, and both are chosen.
  - Every order against the whole numbers multiplied out by hand: 3,000 pairs of seeded tables at every precision from no binary places, where nearly every comparison falls through to the coprime base and the whole numbers, to 48; Python checks 300 pairs of up to 40 items with its own integers, and each value against its definition to 60 digits.
  - A coprime base factors every value given, `u64::MAX` and `2⁶³` among them, and its numbers share no factor.
  - About one bit over `2⁶⁴ − 1` items against about 2⁻⁵⁹ bits over `2⁶⁴ − 2` are ordered by their intervals; two gains of exactly one bit, whose intervals only touch, tie; two splits within about 2⁻¹²⁰ bits over those counts are refused, in Rust, Python and JavaScript.
  - The sets meet, join and differ as sets do, in place and not, on every size around the word boundaries, against `BTreeSet`, Python's `set` and JavaScript's `Set`.
  - Mutations of each comparison step, the intervals' order, the ends' two units, the independence test and the tie are caught; so are the bitset's mask, its counts and its in-place steps.

**Refusals.** `OutsideDomain` for a member not below `n`, `n` past `2³² − 1`, sets of different `n`, words that are not `⌈n/64⌉` or set a bit past `n`, a table with no row or no class, rows of different lengths, or no items. `Overflow` where a count's sum passes `u64`, where a comparison the fixed point cannot settle would need a whole number counted past 2²⁰ bits, and where gains over counts that differ, near in bits, have a coefficient past `i128` at their common count.

**Across the bindings.** Python's `fastwsp.ground.bits` gives `Bits(n, members)`, with `&`, `|` and `-` beside `intersection`, `union` and `difference`; `fastwsp.measure.stat` gives `information_gain`, `split_gain`, `InformationGain`, `choose`, `Choice` and `ChoiceFold`, `order` as -1, 0 or 1. JavaScript's `ground.bits` gives `Bits(n, members)`, members a `Uint32Array` or an array, `words` a `BigUint64Array`; `measure.stat` gives `informationGain`, `splitGain`, `InformationGain`, `choose`, `Choice` and `ChoiceFold`. The module can take an object of its own from JavaScript only by taking it whole, so `choose` takes a copy of each gain in turn and adds it to a fold: the caller keeps its gains, and one copy at a time is held beside them. `tests/test_ground.py`, `tests/test_measure.py` and `tests/test_js.mjs` pin the crate's cases, the same in all three.

### 6.36 A ranking measured by its gains (RANK-PRECISION-AT-K, RANK-AVERAGE-PRECISION, RANK-DCG, RANK-NDCG)

A ranking is given as its documents' gains, whole numbers in rank order, one a document: 0 for a document that is not relevant, and above 0 for one that is, the level of its relevance where the caller's judgements have levels. The judgements are the caller's; the four measures read them as given.

- `rank::precision_at_k(gains, k)` is the relevant documents among the first `k`, over `k`, an exact `Rational`. A ranking shorter than `k` counts its missing places as not relevant, so precision at `k` divides by `k` for every ranking. It is the precision after a document cut-off that [Harman (1994, §4.2)](https://www-nlpir.nist.gov/projects/irlib/pubs/sp500215/sp500215_text/01_007.txt) gives after 100 documents and the TREC appendix "Common Evaluation Measures" ([NIST, 2007](https://trec.nist.gov/pubs/trec16/appendices/measures.pdf)) at several; neither names an origin.
- `rank::average_precision(gains, recall_base)` is the precision after each relevant document, summed, over the relevant documents retrieved when no recall base is given, as Harman gives it, or over the recall base, every relevant document of the topic, when it is, as the appendix does, a relevant document not retrieved counting 0. It gives an `AveragePrecision`: `exact()`, `bounds()`, `relevant_retrieved()` and `over()`, what the sum was divided by.
- **Exact where it fits, enclosed always.** The precisions' denominators are the ranks of the relevant documents, and their sum's is a common multiple of them, so it passes `i128` soon: 24 relevant documents at ranks 11 to 89, whose precisions' denominators are coprime, already pass it. `exact()` is the fraction where every partial sum fits, and `None` otherwise. `bounds()` is always an interval of doubles that holds it. Each precision `j/i`, the `j`-th relevant document at rank `i`, is taken at `2^s` and floored, `S` the sum of the floors and `c` the number that were not exact, so the real sum at `2^s` lies in `[S, S + c]`. With `m` relevant documents, `s = 125 − bits(m)`, so the sum stays below `2^126` and `s` is never below 61. The two ends over `R` are floored and ceiled, then enclosed over `2^s` outward (§6.1). The width is below `(m + 2) · 2^-s / R`, at most `3n · 2^-s` of the value for a ranking of `n` documents: a few units in the last place below `2^30` documents, however small the average precision. One relevant document at rank 1,000,000 is held within two units, and so are the 24 that pass `i128`.
- `rank::cumulated_gain(gains)` is [Järvelin & Kekäläinen's](https://doi.org/10.1145/345508.345545) CG (2000; [2002](https://doi.org/10.1145/582415.582418), §2.1): `CG[i]` the sum of the first `i` gains, exactly.
- `rank::discounted_cumulated_gain(gains, base)` is their DCG (2002, §2.2) with a logarithm of base `b`, a whole number of at least 2: `DCG[i] = CG[i]` for `i < b`, and `DCG[i − 1] + G[i] / log_b i` from `i = b` on, so no rank is raised by its discount. Their 2000 paper discounts every rank after the first, which is the same at `b = 2`. A term at `i = b^j` is `G / j` exactly; any other is `G · log₂ b / log₂ i`, its two logarithms from `log2_fixed` at 48 places (NUM-LOG2-FIXED, §6.23), so it lies between `G · r_b / (r_i + 2)` and `G · (r_b + 2) / r_i`, each `+ 2` dropped at a power of two, where the logarithm is exact.
- **Summed in fixed point.** The two ends are summed as whole numbers at `2^s`, each term's floored and ceiled, and each value is the two sums over `2^s`, enclosed. An `Interval` sum would widen by a unit in the last place at each addition; this one does not. `s` starts at 62 and falls only at the rank whose sum, or whose gain, needs it to keep the sum below `2^126`, the sums shifted down and the high end rounded up, so a gain that comes later never widens a value before it. A value is widened by its logarithms, about `2^-46` of it, and by at most one unit of `2^-s` for each discounted term, however long the ranking. Until a discounted gain above 0 enters, it is the tightest interval around a whole number: at a base past the ranking, the DCG is the CG exactly.
- `rank::normalized_cumulated_gain(gains, recall_base)` and `rank::normalized_discounted_cumulated_gain(gains, recall_base, base)` are their nCG and nDCG (2002, §2.3, eq. 5): each rank's value over the ideal's, the ideal being the recall base's gains, highest first, then zeros (eq. 4). The nCG is an exact `Rational` at every rank. The nDCG is the quotient of the two DCG intervals, `[a.lo / b.hi, a.hi / b.lo]`, each end exact through `Rational::from_f64` and `enclose` where its doubles read back, and stepped outward otherwise; the ideal's first gain is above 0, so it never divides by 0. Where the ranking's relevant documents are documents of the recall base, each once with its gain there, every value is in `[0, 1]`; nothing here can check that, and a gain past the recall base's gives a value above 1. Both walk the ranking and its ideal together, a rank at a time, holding only the recall base's gains above 0 beside what they return.
- **In memory.** The memory run (§9.6) ranks 10,000 documents, document `i` of gain level `(7919i mod 101) mod 10` of 0, 0, 0, 0, 0, 0, 0, 1, 2, 3, against a recall base of its gains and 1,000 more of 1. Its average precision, its DCG at base 2 and its nDCG peak at 352,768 bytes and hold 320,000 in Rust, the two vectors of 10,000 intervals at 16 bytes a value, and grow JavaScript's module memory by 524,288.
- **Laws tested.**
  - Their example ranking `G' = 3, 2, 3, 0, 0, 1, 2, 2, 3, 0`: its CG exactly; its DCG at base 2 at every rank to the two places they print; its nCG against their ideal exactly, the recall base given in any order and with zeros; its nDCG at rank 2 the tightest interval around `5/6`.
  - The appendix's example, relevant at ranks 1, 2, 4 and 7 of four: `93/112`, and `93/140` with a fifth never retrieved; Harman's form the same; any gain above 0 relevant.
  - 400 seeded rankings: the bounds within four units in the last place, holding the exact average wherever it fits (over 100 of them) and the doubles' sum within `10⁻¹²` where it does not (over 20).
  - DCG at bases 2, 3, 10 and 16 against the doubles' logarithm, every interval narrower than `10⁻¹²`; at bases 10, 11 and `u64::MAX`, the CG exactly; three gains of `u64::MAX` at base 4, `3 · (2⁶⁴ − 1)` exactly.
  - 10,000 seeded gains at bases 2, 3, 7 and 1,000: every interval within `2^-45` of its value, never falling, and never above the CG.
  - Three gains of 1, then `2²⁰` of `u64::MAX`: the third value stays within `2^-46` of itself.
  - Python checks every DCG interval against the value to 60 digits, over 300 and 10,000 seeded gains, and the average precision against its own fractions; the same bits are pinned in Python and JavaScript.

**Refusals.** `OutsideDomain` for `k = 0`; for an average precision with no recall base and no relevant document retrieved, a recall base of 0, or one below the relevant documents retrieved; for a base below 2; and for a recall base with no gain above 0. `Overflow` where a cumulated gain passes `u64`.

**Across the bindings.** Python's `fastwsp.measure.rank` gives `precision_at_k`, a `Fraction`; `average_precision(gains, recall_base=None)` and `AveragePrecision`, `exact` a `Fraction` or `None` and `bounds` an `Interval`; `cumulated_gain`, a list of `int`; `discounted_cumulated_gain` and `normalized_discounted_cumulated_gain`, lists of `Interval`; and `normalized_cumulated_gain`, a list of `Fraction`. JavaScript's `measure.rank` gives `precisionAtK`, an exact text; `averagePrecision(gains, recallBase)` and `AveragePrecision`, `exact` a text or `null`, `bounds` an `Interval`, `relevantRetrieved` and `over` a number, or a `BigInt` past 2⁵³ − 1; `cumulatedGain`, a `BigUint64Array`; `normalizedCumulatedGain`, exact texts; and `discountedCumulatedGain` and `normalizedDiscountedCumulatedGain` as `{lo, hi}`, two `Float64Array`s of one length, 16 bytes a value and nothing to free. Gains are a `Uint32Array`, a `BigUint64Array` or an array. `tests/test_measure.py` and `tests/test_js.mjs` pin the crate's cases, the same in all three.

### 6.37 The exact McNemar test, and its mid-p (STAT-MCNEMAR, STAT-MCNEMAR-MID-P)

Two classifiers, or any two methods, judged item by item on the same items: is the difference between them more than one evaluation's luck? The items they agree on tell nothing of that. The paired comparisons of §6.13 already count the others, `wins` where the first did better and `losses` where it did worse, from `selective_paired`, `SelectivePairedFold::result` and `selective_lean_paired`, the counts the paired standard error takes (NB §8.1). The test takes the same two counts.

- `stat::mcnemar(wins, losses)` gives a `McNemar`: `wins()`, `losses()`, `exact()` and `bounds()` for the exact conditional p (STAT-MCNEMAR), and `mid_exact()` and `mid_bounds()` for its mid-p (STAT-MCNEMAR-MID-P). It is [Fagerland, Lydersen & Laake's](https://doi.org/10.1186/1471-2288-13-91) account (2013). Given the `n = wins + losses` discordant items, under the hypothesis that the two do equally well, the wins are binomial `(n, 1/2)`, the chance of `x` being `C(n, x) / 2^n` (their eq. 3). With `m` the smaller count, the exact p is `min(1, 2 · Σ_{x ≤ m} C(n, x) / 2^n)` (eq. 4); twice the tail passes 1 only when the counts are equal. The mid-p is that less `C(n, wins) / 2^n`, or `1 − C(n, m) / 2^(n+1)` when the counts are equal (eq. 5 and 6), so 1/2 when no item is discordant. They recommend it: the exact test is conservative. The two p-values are one function, as kappa and pi are (§6.31).
- **Exact where it fits.** The binomials are built in `u128`, each from the one before by `C(n, x + 1) = q·k + (r·k)/d`, with `q, r` the quotient and remainder of `C(n, x)` by `d = x + 1` and `k = n − x`, so nothing on the way passes the coefficient built. The fractions are reduced by their shared powers of two and checked into a `Rational`. The exact p fits for every pair of up to 127 discordant items, and the mid-p for every pair of up to 126; at 127 no mid-p fits, and at 128 only the even split's p, which is 1. Past that, the p of equal counts is 1 at any size, and any other fraction fits only where a power of two cancels, and the binomials pass `u128` within 128 steps once `n` passes 255, so the exact attempt is short whatever the counts.
- **Enclosed always.** Where a fraction does not fit, the walk encloses it. Each term `C(n, x) / 2^n`, from `x = 0` to `m`, is a double times a power of two kept apart as a whole exponent, so `2^-n` never underflows; each step multiplies by `(n − x)/(x + 1)` and adds to the sum, in doubles rounded to nearest. A ratio is at least 1, as `x < m ≤ n/2`, and the term and the sum are scaled down by `2^200`, exactly, when the term passes `10^60`, so every value on the way is positive and normal. Each result is then the exact one times `1 + δ`, `|δ| ≤ 2^-53`. A term passes `2x` roundings of its own and then `m − x + 1` additions, so the sum, of positive terms, lies within `γ_{2m+1}` of the true one, relatively, and the last term within `γ_{2m}`, `γ_k = k·u / (1 − k·u)` as for float mode's bound (§6.1). Past `n = 2^53`, where `n − x` is rounded too, `3m + 1`; `x + 1` never is, as `m ≤ 2^28`. The interval is that, widened outward once, and scaled into doubles at the end, the low end down, to 0 below every double, and the high end up, to the least subnormal at worst. The p is twice the sum, and the mid-p twice the sum less the last term, or 1 less half the last term when the counts are equal.
- **Its cost.** The walk takes `m` steps and holds two doubles and an exponent: about 3 ns a step in a release build, `2^28` steps in 0.81 s. Its interval is about `4m · 2^-53` wide relatively: `2^-31` at `m = 2^20` and `2^-23` at `2^28`. `MCNEMAR_STEPS`, `2^28`, is the most it takes. Past it the test is refused: `2^32` steps would take 13 s. An earlier form of the walk rounded each operation outward, which cost 9 ns a step, three times as many, for an interval half again as wide.
- **In memory.** The memory run (§9.6) tests 2^20 wins against 2^20 + 1,024 losses, a walk of 2^20 steps, and 6 against 16: nothing allocated in Rust, and no growth of JavaScript's module memory.
- **Laws tested.**
  - Their two tables exactly: Bentur et al.'s 1 and 7, p 9/128 and mid-p 5/128; Cavo et al.'s 6 and 16, 13757/262144 and 145499/4194304; each the tightest interval around its fraction.
  - No discordant item, 1 and 1/2; equal counts, 1; an odd split as even as it can be, 63 against 64, p 1 exactly.
  - Symmetric in the two counts, `u64` counts included.
  - Every pair of up to 126 discordant items: both values equal to their definitions over a row of Pascal's triangle built by additions alone, and inside the walk's intervals.
  - Where the fractions stop fitting, as above, and the walk's bounds taken there; 1 against 127 within a few units in the last place.
  - 0 against 5,000, whose p is `2^-4999`: the bounds `[0, 2^-1074]`. 400 against 600 within `10^-12` of the value Python's `Fraction` gives, relatively.
  - `u64::MAX` against 1 is `Overflow`; `u64::MAX − 1` against 1 answers in two steps; past `MCNEMAR_STEPS` it is refused before the walk starts, and the largest walk allowed is timed in the release build, under 5 s, its mid-p against `sqrt(2 / (π n))`.
  - The paired fold's counts give the same test as `selective_paired`'s.
  - Python checks 300 seeded pairs of up to 2,000 items against the definitions in `Fraction`: exact where given, and inside the bounds always.

**Refusals.** `Overflow` where `wins + losses` passes `2^64 − 1`, and `OutsideDomain` where the smaller count passes `MCNEMAR_STEPS`. Nothing else: with no discordant item the p is 1 and the mid-p 1/2.

**Across the bindings.** Python's `fastwsp.measure.stat` gives `mcnemar(wins, losses)` and `McNemar`, `exact` and `mid_exact` a `Fraction` or `None`, and `bounds` and `mid_bounds` an `Interval`. JavaScript's `measure.stat` gives `mcnemar(wins, losses)`, each count a safe integer or a `BigInt`, and `McNemar`, `exact` and `midExact` an exact text or `null`, `bounds` and `midBounds` an `Interval`, and `wins` and `losses` a number, or a `BigInt` past 2⁵³ − 1. `tests/test_measure.py` and `tests/test_js.mjs` pin the crate's cases, the same in all three.

### 6.38 Abbreviations learnt from a text's counts (LEX-PUNKT)

LEX-SPLIT's full-stop rule needs a list of abbreviations, and the list is delivered (§6.22): the crate holds no language. Punkt's first stage learns such a list from the text itself, from counts alone. `lex::PunktFold` is that stage, the type-based classification of [Kiss & Strunk](https://aclanthology.org/J06-4003/) (2006, §2.1 and §3). Their second stage, which decides each full stop from the token after it, is LEX-PUNKT-TOKEN (§6.40).

- **The counts.** A token is a run of characters that are not spaces. Its core runs from its first alphanumeric character to its last, a letter or a numeral of any script as Unicode classes them, with the full stops directly after that last one. Quotation marks, brackets, commas and question marks outside the core are no part of it, and a token with no such character is not counted. The full stop is the first terminator of the `Splitter` the fold is made with. A core that ends in exactly one full stop is a **candidate**: its type is the rest, lower-cased by the module's rule (§6.22). A core that ends in none is a token of its type without a full stop. A core that ends in two or more is an ellipsis, counted among the tokens and nowhere else. The paper takes corpora already cut into tokens and gives no rule, so this one is the crate's reading, and `add_counts(word, with_period, without_period)` and `add_tokens(n)` take the counts of any other.
- **The score.** Of `N` tokens, `C(•)` end in one full stop; of a type `w`, `k` tokens do and `c` do not. The paper revises the log-likelihood ratio by fixing its two hypotheses (eq. 3 to 5): a full stop follows `w` as often as it follows any token, `p0 = C(•)/N`, against it almost always does, `pA = 99/100`. The binomial coefficients cancel, and `log λ = −2·(k·ln(p0/pA) + c·ln((1 − p0)/(1 − pA)))`. Three factors scale it: `e^(−length)`, the length being the type's characters less its internal full stops (eq. 8, 9); the internal full stops plus 1 (eq. 10); and `length^(−c)` (eq. 11). `w` is an abbreviation where the product is at least `3/10` (eq. 12), a threshold the authors set by hand. `PunktFold::new` takes their two values, and `PunktFold::with(splitter, alternative, threshold)` any `0 < pA < 1` and any exact threshold, of either sign and of any size.
- **Exact, then enclosed.** The counts, `p0`, `pA` and what each leaves of 1 are exact rationals. Each logarithm is `log₂ q · ln 2`: `log₂ q` from `log2_fixed` at 48 binary places, whose result `r` puts `log₂ q · 2^48` in `[r, r + 2)` (§6.23), and `ln 2` held between two adjacent doubles. `1/e` is held so too, and `e^(−length)` and `length^(−c)` are powers of it and of the length by squaring, each product stepped outward; a power below every double is `[0, the least subnormal]`. With `c = 0` the second term is dropped, the binomial's `0^0 = 1`. A candidate has a full stop, so `p0 > 0`; and where `c > 0` those tokens are among `N` and not among `C(•)`, so `p0 < 1`: no logarithm of 0 arises. Nothing of a platform's mathematical library is called, so `log_lambda()` and `score()` are the same intervals everywhere. Each logarithm is held to `2^-47`, so the ratio's interval is about `(k + c)·10^-14` wide whatever the ratio's size: a few parts in `10^15` of each ratio of the paper's table, and widest relative to a ratio near 0, where `p0` is near `pA`. A logarithm of a power of two is exact, `log2_fixed` giving it with no error, and adds no width. So a ratio that is exactly 0 by such logarithms, as where `p0 = pA`, is `[0, 0]`, and its score with it.
- **Three verdicts.** The threshold lies between two adjacent doubles, or is one, whatever its size (§6.1), so a double reaches it exactly when it reaches the upper of the two. A type is an `Abbreviation` where the score's low end reaches the threshold, `Ordinary` where its high end is below it, and `Undecided` where the interval holds it. Whether a score can equal the threshold is not known, so the third answer is kept and never guessed. An undecided type is not in `abbreviations()`, and `undecided()` counts them. LEX-PUNKT is certified on a logarithm that is bounded (NUM-LOG2-FIXED): the logarithm's stated error is what the enclosure is made of.
- **What it is for.** `PunktTypes::abbreviations()` is the learnt list, written as a `Splitter` lists abbreviations. `Splitter::with_abbreviations(more)` gives a splitter with its own list and then each new one, each checked as `Splitter::read` checks it, so its text and digest record the list used. The paper adds a delivered list to the learnt one the same way (its §6.4.4). The splitter's own full-stop rule then applies (§6.22); it is not the paper's second stage.
- **A fold.** `add(text)` counts a text, and `merge(other)` joins two folds made with the same full stop, alternative and threshold. Texts added one after another, or counted apart and merged, give what the texts joined by any space give. `result()` gives a `PunktTypes`: `tokens()`, `periods()`, and each candidate in the order of the types' code points as a `PunktType`, with `word()`, `with_period()`, `without_period()`, `length()`, `internal()`, `log_lambda()`, `score()` and `verdict()`. `punkt_types(splitter, text)` is the fold over one text. A count that would pass `u64` is refused, and then nothing is counted.
- **In memory.** The fold keeps two counts for every type it has seen, since a type may take its first full stop late: it grows with the distinct types, not with the text. The memory run (§9.6) folds 100,000 tokens of 5,000 types, one in seven with a full stop, and reads the result: 0.82 MB at its peak in Rust and 0.48 MB held, the result's list sized once, and 13 pages, 0.81 MB, in JavaScript.
- **The paper's table.** Table 2 lists fourteen candidates of a sample of 351,529 tokens, each with its two counts, its ratio and its score, and does not give `C(•)`. Every `C(•)` from 20,993 to 20,996 gives the fourteen ratios and thirteen of the scores as printed, to the two places printed. The other is `1990s`, 5 with a full stop and 1 without: the equations give 0.03, and the table prints 0.26, which is the ratio scaled as if the type had one internal full stop and no token without one. And `mo`, printed 0.30 and set above the table's line, comes to 0.2989 by eq. 12, below `3/10`. The crate follows the equations as printed, and the tests pin both rows as `Ordinary`.
- **Laws tested.**
  - `ln 2` and `1/e` each between its two doubles, proved by integers at `2^-100`.
  - Table 2 by its equations, with 20,994 full stops: every ratio and score within 0.005 of the print but the score of `1990s`, each interval narrower than `10^-12` of its value, and the nine abbreviations the equations give, `mo` not among them.
  - The token rule case by case: quotation marks and brackets, `Inc.,`, `e.g.`, `U.S.A.`, an ellipsis, a dash, a number, a fraction and a superscript as Unicode's alphanumerics, a Greek word lower-cased, and an ideographic full stop as the splitter's.
  - A text counted, type by type; the fold's law, by a second `add` and by `merge`; a text of no tokens.
  - The three verdicts exactly, by thresholds at an enclosure's low end, just above it, at its high end and just above that.
  - A logarithm that is exact adds no width: 99 tokens of 100 with a full stop give the ratio and the score as `[0, 0]`; an alternative of `1/2` against `p0 = 1/4` gives a ratio narrower than `2·10^-15`, and `p0 = 1/3` one wider than `5·10^-15`.
  - Every threshold taken, `1/(3·2^100)` among them, and the verdicts against it.
  - `e^(−length)` below every double, and `c` and the counts at the ends of `u64`.
  - Every refusal below; a count refused leaves the fold as it was.
  - The learnt list in a splitter: a sentence no longer ends at a learnt abbreviation, and the digest records the union.
  - 300 seeded texts of letters of three scripts, digits, both kinds of space and the marks a core holds or sheds: the fold's law line by line and merged from two halves, the candidates' counts summing to `C(•)`, and each learnt list one a splitter takes.
  - Python recomputes the table and 300 seeded counts from the equations to 60-digit decimals, each inside the binding's interval, and counts a text by the token rule written again in Python.
  - JavaScript gives the same doubles as Python for the table's rows and a text's, and the same digest for the union.

**Refusals.** `OutsideDomain` where the alternative is not between 0 and 1; where `add_counts` is given a type that is empty, holds a space, is not lower-cased or ends in the full stop; and where `merge` is given a fold of another full stop, alternative or threshold. `Overflow` where a count would pass `u64`. `Splitter::with_abbreviations` refuses an abbreviation that is empty or holds a space with `OutsideDomain`, and one not lower-cased or ending in a full stop with `GrammarError`, as `Splitter::read` does.

**Across the bindings.** Python's `fastwsp.ground.lex` gives `PunktFold(splitter, alternative=None, threshold=None)`, `PunktTypes`, `PunktType`, `punkt_types(splitter, text)` and `Splitter.with_abbreviations(more)`: the alternative and the threshold are `Fraction`s, the ratio and the score `Interval`s, and the verdict its name. JavaScript's `ground.lex` gives `PunktFold`, `punktTypes(splitter, text)` and `Splitter.withAbbreviations(more)`; a result is a plain frozen record, its counts numbers, or `BigInt`s past 2⁵³ − 1, and it holds no WebAssembly memory. `tests/test_lex.py` and `tests/test_js.mjs` pin the crate's cases, the same doubles in all three.

### 6.39 Two proportions compared by their likelihood (LEX-DUNNING)

Two counts are often to be compared: does a word follow another more often than it follows anything else, is a term more frequent in one collection than in another. A test that takes the counts as normally distributed fails where they are small, and most counts of a text are. [Dunning](https://aclanthology.org/J93-1003/) (1993, §5.3) gives the likelihood ratio of two binomials for it, and `lex::log_likelihood(k1, n1, k2, n2)` is that ratio, enclosed.

- **The ratio.** `k1` successes of `n1` trials against `k2` of `n2`, with `p1 = k1/n1`, `p2 = k2/n2` and the pooled `p = (k1 + k2)/(n1 + n2)`. With `L(p, k, n) = p^k (1 − p)^(n − k)`, `−2 log λ = 2·[log L(p1, k1, n1) + log L(p2, k2, n2) − log L(p, k1, n1) − log L(p, k2, n2)]`. By its four logarithms it is `2·[k1·ln(p1/p) + (n1 − k1)·ln((1 − p1)/(1 − p)) + k2·ln(p2/p) + (n2 − k2)·ln((1 − p2)/(1 − p))]`, a term whose count is 0 left out, since a factor to the power 0 is 1. Where the two proportions are really one, it is distributed as χ² with one degree of freedom for large samples, which is what a threshold on it is read against.
- **Exact, then enclosed.** As LEX-PUNKT's ratio (§6.38): the three proportions and their four quotients are exact rationals; each logarithm is `log₂ q · ln 2`, `log₂ q` from `log2_fixed` at 48 binary places (§6.23) and `ln 2` between two adjacent doubles; nothing of a platform's mathematical library is called, so `ratio()` is the same interval everywhere. A logarithm of a power of two is exact and adds no width. The low end is never below 0, since the ratio is not.
- **Its width.** Each logarithm is held to `2^-47` and is multiplied by a count, so the interval is about `(n1 + n2)·10^-14` wide whatever the ratio's size: `3·10^-10` for a table of 31,777 bigrams, `8·10^-9` for a corpus of 847,207 tokens. At totals near `2^64` it is some `3·10^5` wide. A ratio is then read only where it is far from the threshold, and `reaches` says where it is not.
- **Exactly 0.** Where `k1·n2 = k2·n1` the two proportions are equal and the ratio is 0: `[0, 0]` is given, with no logarithm taken. Nowhere else is the ratio 0, and nowhere else is the interval's high end 0.
- **Which way.** The ratio says how far apart the two proportions are, and is as large for one far below the other as for one far above it. `ordering()` compares `p1` with `p2` exactly, `k1·n2` against `k2·n1` in 128 bits. [Kiss & Strunk](https://aclanthology.org/J06-4003/) (2006, §2.2) show why it is needed: of the four words of their Table 1, all with ratios far above their threshold, two follow a sentence boundary less often than a token at large does. Their condition (eq. 7), `C(w1, w2)/C(w1) > C(w2)/N`, holds exactly where `p1 > p2`, the pooled proportion lying between the two.
- **A threshold.** `reaches(threshold)` is three-valued, as LEX-PUNKT's verdict is: `Some(true)` where the interval's low end reaches the threshold, `Some(false)` where its high end is below it, and `None` where the interval holds it. The threshold is any exact number, between two adjacent doubles or one of them (§6.1). The crate holds no threshold of its own: 7.88, the 99.5% point of χ² with one degree of freedom, and 30 are the two Kiss & Strunk use, and a caller's are values handed in.
- **A pair of words.** `pair_likelihood(pair, first, second, tokens)` takes the four counts Kiss & Strunk write as `C(w1, w2)`, `C(w1)`, `C(w2)` and `N`. The two binomials are the second word after the first, `pair` of `first`, and the second word after any other token, `second − pair` of `tokens − first`; `counts()` gives the four as they were compared. Dunning's own table of a bigram's four counts, `k(AB)`, `k(A¬B)`, `k(¬AB)` and `k(¬A¬B)` (his §6.1), goes to `log_likelihood` directly, by its rows or by its columns: the two give one number.
- **Cost and memory.** Four logarithms of 48 squarings each, whatever the counts, and nothing allocated: the memory run (§9.6) computes 10,000 pairs' ratios in no bytes in Rust and no page in JavaScript.
- **The sources' tables.**
  - Dunning's Table 2 prints 56 bigrams of a text of 31,777, each with its four counts and its `−2 log λ`. All 56 come out as printed, to the two places printed, by rows and by columns.
  - Kiss & Strunk's Table 1 prints four ratios to four places for a corpus their text gives as 847,206 tokens and their Table 7 as 847,207. With 847,207 three are as printed and `erstens` is 82.1378 where 82.1377 is printed; with 847,206 only `erstens` is as printed. The tests take 847,207 and hold each ratio to one unit of the fourth place.
- **Laws tested.**
  - Dunning's 56 rows: each ratio within 0.005 of the print, by rows and by columns, the two intervals meeting, every ordering `Greater`.
  - Kiss & Strunk's four rows through `pair_likelihood`: the counts mapped, the ratio, eq. 7 in whole numbers equal to the ordering, and all four above 30.
  - Equal proportions exactly `[0, 0]`, up to `u64::MAX`; all of 1 against none of 1 as `4·ln 2`, widened only by `ln 2`'s two doubles; one of 3 against none of 3 wider, its logarithms of `4/5` and `6/5` not exact.
  - 3,000 seeded counts up to `2^62`: the same interval whichever binomial comes first, the ordering reversed, the low end never below 0, `[0, 0]` exactly where the proportions are equal, and the width within `(n1 + n2)·10^-14` and a few units in the last place.
  - A threshold at an interval's low end, inside it, at its high end and just above; a negative one, `1/(3·2^100)` and `i128`'s largest.
  - Every refusal below, and 500 seeded counts at the end of `u64`, each answered or refused as `Overflow`.
  - Python recomputes the 56 rows, the four, and 1,500 seeded counts from the definition to 60-digit decimals, each inside the binding's interval, and pins six intervals to the bit.
  - JavaScript gives those six intervals bit for bit, and the first row of Dunning's table, Kiss & Strunk's four, the thresholds and the refusals as Python does.

**Refusals.** `OutsideDomain` where a total is 0 or a count is larger than its total; from `pair_likelihood`, where the pair is counted more often than one of its words; the two words, the pair counted once, more often than there are tokens (`first + second − pair` past `tokens`); the first word never occurs, or is every token. `Overflow` where a quotient of two proportions, in lowest terms, leaves `i128`: never while the four counts are below `2^63`, and for some above, as `2^64 − 3` of `2^64 − 1` against 5 of `2^64 − 5`.

**Across the bindings.** Python's `fastwsp.ground.lex` gives `log_likelihood(k1, n1, k2, n2)`, `pair_likelihood(pair, first, second, tokens)` and `LogLikelihood`: `counts` a tuple, `ratio` an `Interval`, `ordering` -1, 0 or 1, and `reaches(threshold)` `True`, `False` or `None`, the threshold an int or a `Fraction`. JavaScript's `ground.lex` gives `logLikelihood`, `pairLikelihood` and the class `LogLikelihood`: the counts safe integers or `BigInt`s, `reaches` giving `true`, `false` or `null`; an instance holds a little WebAssembly memory until `free()`. `tests/test_lex.py` and `tests/test_js.mjs` pin the crate's cases, the same doubles in all three.

### 6.40 Each full stop decided from the token after it (LEX-PUNKT-TOKEN)

LEX-PUNKT says which types are abbreviations (§6.38). That is not yet where the sentences end: an abbreviation may end a sentence too, and a single letter or a number with a full stop may be an initial or an ordinal, which no count of the type alone can tell. The second stage of [Kiss & Strunk](https://aclanthology.org/J06-4003/)'s Punkt (2006, §2.2 and §4) decides each full stop from the token after it, by three heuristics whose evidence is again the text's own counts. `lex::PunktContextFold` counts that evidence, its result `lex::PunktContext` decides it, and `PunktContext::marks(text)` tags every full stop of a text.

- **Tokens and types** are the type stage's (§6.38): a token is a run of characters that are not spaces, its core runs from its first letter or numeral to its last, its type is the core lower-cased, and the full stop is the splitter's first terminator. A core followed directly by one full stop has a final full stop; by two or more it is an ellipsis, a token of no type. Two or more full stops in a row with no letter or numeral beside them are an ellipsis standing alone: no token, so `N` is the type stage's, but it is tagged as one. Any other run with no letter or numeral that holds a terminator, a question mark set apart by a space or a full stop on its own, is a terminator standing alone: no token either, and not tagged. A run with neither, a dash, is nothing at all. A number is a type of numerals only, of any script, and every number is one type, `##number##`, in a pair and among the starters (the paper's footnote 7). A number has no case, whatever its numerals, some being letters too and cased (`Ⅷ`, `ⅷ`), and a single numeral is a number, never a single letter. A single letter is a token whose core is one letter as written, whatever its lower case is: `İ` is one, though its type has two characters. A full stop that does not follow a letter or numeral directly, as after a closing bracket or on its own, follows no type: there is nothing to learn of it, and it gets no mark.
- **Where a token stands.** A **sure sentence boundary** is a single full stop after a type that is no abbreviation, no single letter and no number (the paper's §4.1.3), with no other terminator after it. A token after a token with no terminator at all is **clearly inside a sentence**. A token after anything else, an abbreviation, an ellipsis, a single letter or a number with a full stop, a question mark, a terminator standing alone, and the first token of a text are **in doubt**, and are left out of the counts that need to know. So a caller who knows where a heading or a paragraph ends adds each as a text of its own.
- **What is counted.** For each type: its tokens `C(w)`; those directly after a sure sentence boundary, `C(<S>, w)`; and four facts, whether it is ever written with an upper-case first letter, ever with a lower-case one, ever upper-case clearly inside a sentence, and ever lower-case after a sure sentence boundary. The paper's Table 3 prints six counts a type; its Figure 3 reads four of them, and each only as none or some, so the four facts are all the heuristic needs. For each single letter and for the number type: how often each type follows it, `C(w1, w2)`. And `C(<S>)`, the tokens directly after a sure sentence boundary.
- **The orthographic heuristic** (Figure 3), for the token after a full stop. Upper-case first letter: a sentence boundary where its type is written lower-case somewhere and never upper-case clearly inside a sentence; otherwise undecided. Lower-case first letter: no sentence boundary where its type is written upper-case somewhere, or never lower-case after a sure sentence boundary; otherwise undecided. A first character with no case: undecided.
- **The two ties** are LEX-DUNNING's ratio of a pair (§6.39), with its ordering `Greater`, the paper's eq. 7. A **collocation** is two types around a full stop whose ratio, of `C(w1, w2)`, `C(w1)`, `C(w2)` and `N`, reaches 7.88, the 99.5% point of χ² with one degree of freedom. A **frequent sentence starter** is a type whose ratio of `C(<S>, w)`, `C(<S>)`, `C(w)` and `N` reaches 30. Both thresholds are the paper's and are values a caller may replace, each any exact number. Four counts that make no table, as a first word that is every token, are no tie.
- **Proved or not taken.** Each ratio is an interval (§6.39). A tie is taken only where the interval's low end reaches its threshold. A ratio whose interval holds the threshold proves neither answer: the tie is not taken, and `undecided()` counts every such ratio. Where it is 0, every mark is the one the counts give. LEX-PUNKT-TOKEN is certified on that: the counts and the four facts are exact, and each threshold is read only where an enclosure clears it.
- **The marks** (the paper's Figure 1, §4.2 and §4.3). Every token-final full stop is first tagged as the type stage has it: `A` after a listed abbreviation, `E` for an ellipsis, `S` otherwise. The token after it may change it:
  - an abbreviation longer than one letter, or an ellipsis, becomes `AS` or `ES`, an abbreviation or an ellipsis that also ends its sentence, where the orthographic heuristic says a sentence boundary, or the next token is upper-case and a frequent sentence starter;
  - a single letter, a possible initial whatever the type stage said of it, is `A` where it and the next type are a collocation and the next is no frequent sentence starter, or the orthographic heuristic says no sentence boundary, or the next token is upper-case and its type is never written lower-case, a name. It is never made a sentence boundary;
  - a number, a possible ordinal, is `A` by the first two of those, the number type standing for it;
  - any other full stop keeps its tag, and so does one with no token after it;
  - an ellipsis standing alone is what follows the full stop before it, and has no first letter: that full stop keeps the type stage's tag, and the token after the ellipsis decides the ellipsis alone;
  - a terminator standing alone is what follows the full stop before it in the same way, and that full stop keeps the type stage's tag. It gets no mark itself, a full stop on its own included: Punkt's evidence is of the type a full stop ends, and it ends none.

  A `PunktMark` gives `stop()`, where the full stop stands, `end()`, where its token ends, `first()`, the type stage's tag, `tag()`, the tag kept, and `reason()`, the heuristic that set it: `TypeStage`, `Orthographic`, `Starter`, `Collocation` or `Initial`. `ends_sentence()` is true where the tag kept is `S`, `AS` or `ES`, and a sentence ends at `end()`.
- **Numbers as ordinals or not.** A language that writes `12.` for "twelfth" needs the third rule, and one that does not loses little by it: the paper ran every corpus both ways (its §6.4.1). `PunktContextFold::with(splitter, abbreviations, collocation, starter, ordinals)` takes the choice with the two thresholds; with it off, a number with a full stop is a word like any other. The choice changes the marks alone: the counts are the same either way, and what follows a number with a full stop is in doubt in both.
- **The crate's readings.** The paper takes corpora already cut into tokens and leaves open what the token stage's counts range over. Six readings are the crate's, each from the paper's own text, and the marks are theirs:
  - a pair is counted wherever its two types meet, with a full stop between them or without. The paper states its test over `C(w1)`, `C(w2)` and `N`, which count every token of a type, and only a pair counted the same way makes the four numbers one table;
  - a token after a question mark or an exclamation mark is in doubt, neither after a sure sentence boundary nor inside a sentence, since the paper's sure boundaries are full stops;
  - two or more full stops are an ellipsis, with a word before them or standing alone;
  - the token after a full stop is the next token with a letter or numeral, and its type is the one counted. An ellipsis standing alone stands between: the paper's ellipsis is a token, so the full stop before one is decided by nothing, no pair is counted across it, and what follows it is in doubt;
  - a terminator standing alone stands between in the same way. The paper's corpora set a question mark against its word; a text that sets a space before it would otherwise have the word after it counted as upper-case clearly inside a sentence, which the same text without the space never does;
  - a number has no case and is never a single letter, whatever its script: the paper folds every number into one type (its footnote 7), and its orthographic heuristic reads the case of words. A single letter is told by the token as written, since lower-casing may give one letter two characters.
- **The abbreviations are handed in** as a plain list, each written as a type is: the list LEX-PUNKT learnt, one delivered, or both. Whatever LEX-PUNKT takes as a type is taken as an abbreviation, so a learnt list is never refused. `punkt_marks(splitter, text)` is the two stages over one text: the type stage's list, then this fold and its marks. It gives the marks alone: a caller who must know how many ties were left undecided builds the fold and reads `undecided()`.
- **A fold.** `add(text)` counts a text, and `merge(other)` joins two folds made with the same full stop, terminators, abbreviations, thresholds and treatment of numbers. Texts added one after another give what the two folds merged give. A text is not its two halves: a text's first token is in doubt, and no pair is counted across two texts. `tokens()`, `sure()`, `distinct()`, `pairs()` and `counts(word)` read the fold. `result()` gives the `PunktContext`: `starters()` and `collocations()`, each with its ratio as a `LogLikelihood`, `written(word)`, the four facts, `is_starter(word)`, `abbreviations()`, `thresholds()`, `ordinals()` and `undecided()`.
- **What a small text gives.** Two types that each occur once and meet are a collocation in any text of 20 tokens or more: one of one against none of the rest gives nearly `2·ln N + 2`, which passes 7.88 there, and from 77 tokens on where the second occurs once more elsewhere. The paper's threshold is a test's and asks no least count, and the crate follows it; a caller who wants more evidence raises the threshold.
- **What it leaves wrong.** The paper names two cases (its §4.3 and §6.4.6): a single letter or a number that ends a sentence is never made a boundary, and an abbreviation or an ellipsis that ends one before a name finds no evidence, a name being never lower-case. A third follows from §4.2 as it stands: a name that starts many of a text's sentences becomes a frequent sentence starter, and a title before it is then tagged `AS`. The paper asks a collocation of initials and numbers only, so nothing holds the title and the name together. The crate follows the paper, and `reason()` says `Starter` at each such mark.
- **In memory.** The fold keeps two counts and four facts for every type that is not a number, and a count for every distinct pair; the context keeps the facts and the ties, and no pair that is no collocation. The memory run (§9.6) folds 100,000 tokens of 5,000 types, one in seven with a full stop and one in eleven a number, reads the result and marks the text's 14,286 full stops: 1.30 MB at its peak in Rust and 0.64 MB held, and 18 pages, 1.12 MB, in JavaScript.
- **The paper's tables.**
  - Table 3 prints six types with their counts and says what Figure 3 gives for each: every decision it states comes out as stated.
  - Table 1 prints four words after a sentence boundary: `dennoch` and `erstens` are starters and `ist` and `zu` are not, by the ordering, though all four ratios pass 30 (§6.39).
- **Laws tested.**
  - Table 3's decisions and Table 1's four words, with both token counts the paper gives.
  - A text in which every change of Figure 1 happens, each by the heuristic that makes it, and the marks that differ with numbers not treated as ordinals.
  - An ellipsis standing alone after an abbreviation, after an ellipsis and after an initial: the full stop before it keeps its tag, the same text without it is decided by the word, and no pair is counted across it (Rust, Python and JavaScript).
  - A question mark, an exclamation mark and a full stop each set apart by a space: the words after them have the facts the same text gives without the spaces, no pair is counted across one, the full stop before one keeps its tag, and a dash is still nothing (Rust, Python and JavaScript).
  - Five numerals of other scripts, cased and not, each in the place of `5`: the same marks, the same counts and no fact of case, with numbers treated as ordinals and not (Rust, Python and JavaScript).
  - `İ`, whose lower case is two characters and ends with a mark that is no letter: the type stage learns its type and the token stage takes it, both stages run in one call, and `İ.` is a single letter, listed or not (Rust, Python and JavaScript).
  - Offsets on a text of three scripts, in bytes in Rust, characters in Python and UTF-16 units in JavaScript.
  - The counts of a text, type by type; the fold's law by a second `add` and by `merge`, and a text against its two halves.
  - Thresholds from `i128`'s smallest to its largest, and one inside a ratio's interval, which is counted and not taken.
  - Every refusal below, each in the words LEX-PUNKT refuses a type with, and every word LEX-PUNKT takes as a type taken as an abbreviation; a count at the end of `u64`.
  - 300 seeded texts whose marks are the same lines in Rust, Python and JavaScript, by six digests the three test files share.
  - Python writes the rules again from the paper, the ratio by Dunning's definition to fifty digits, and holds the binding to them mark for mark: on the text of Figure 1's changes, on the seeded texts, and on two model texts of 2,500 sentences with a known answer for every full stop. There the type stage alone gets more than one sentence end in twenty-five wrong and the two stages fewer than one in thirty-five, and each one still wrong is a case the paper says it leaves: a single letter or a number that ends a sentence, and an abbreviation or an ellipsis that ends one before a name.

**Refusals.** `OutsideDomain` where an abbreviation is empty, holds a space, is not lower-cased, or ends with the full stop, which is what LEX-PUNKT refuses of a type (§6.38) and in the same words; and where `merge` is given a fold of another full stop, terminators, abbreviations, thresholds or treatment of numbers. `Overflow` where a count would pass `u64`, and then nothing is counted; and from `result()` where a ratio's fractions leave `i128`, never while the tokens are below `2^63`.

**Across the bindings.** Python's `fastwsp.ground.lex` gives `PunktContextFold(splitter, abbreviations, collocation=None, starter=None, ordinals=True)`, `PunktContext`, `PunktMark` and `punkt_marks(splitter, text)`: a threshold is an int or a `Fraction`, a tag and a reason are their short names (`"A"`, `"E"`, `"S"`, `"AS"`, `"ES"`; `"type"`, `"orthographic"`, `"starter"`, `"collocation"`, `"initial"`), and `stop` and `end` count characters. JavaScript's `ground.lex` gives `PunktContextFold`, `PunktContext` and `punktMarks(splitter, text)`: a threshold is a safe integer, a `BigInt` or a fraction's text, as `"197/25"`; a mark, a starter and a collocation are plain frozen records, a mark's `stop` and `end` counting UTF-16 units as a string's indices do and a tie's `ratio` the two ends of its interval; and a fold or a context holds WebAssembly memory until `free()`. `tests/test_lex.py` and `tests/test_js.mjs` pin the crate's cases, the same marks in all three.

### 6.41 Two token sequences side by side (ALIGN-EDIT, ALIGN-DIFF)

Two texts cut into tokens are often to be compared: a transcript against its reference, a new draft against the old, two lists of words. `ground::align` sets two token sequences side by side by the **script** that turns the first into the second. The method is the table of [Wagner & Fischer](https://doi.org/10.1145/321796.321811)'s string-to-string correction problem (1974), which is known here by its abstract: the paper itself has not yet been read, so the table below is derived, it is proved by an exhaustive comparison, and none of the paper's own examples is a test. Tokens are any values with an equality, compared whole and never hashed. The module cuts no text and holds no table of any language: the caller delivers the tokens.

- **A script.** A script reads the first sequence, of `m` tokens, and the second, of `n`, from left to right with one cursor in each. `Step::Keep` takes a token of the first that equals the token of the second and moves both cursors; `Step::Substitute` replaces a token of the first by a different token of the second and moves both; `Step::Delete` drops a token of the first; `Step::Insert` puts a token of the second. It ends with both cursors at the ends. A `Script` holds steps only, as runs `(step, count)` with no count 0 and no two neighbouring runs of one step; it holds no token and no copy of either sequence. `kept()`, `substituted()`, `deleted()` and `inserted()` are the sums of its runs, `cost()` is the last three together, `first_len()` the kept, substituted and deleted, and `second_len()` the kept, substituted and inserted. None is written beside the runs, so none can be misstated. `Kind::Edit` allows all four steps and `Kind::Diff` no substitution. The distance is defined over scripts of this form.
- **The table.** Let `D[i][j]` be the least cost of a script between the first `i` tokens of the first sequence and the first `j` of the second. A script for `(i, j)` with `i, j > 0` ends in exactly one step: one that pairs the two last tokens, kept at no cost where they are equal and substituted at 1 where they are not, a deletion after a script for `(i − 1, j)`, or an insertion after a script for `(i, j − 1)`. So `D[i][0] = i`, `D[0][j] = j`, and `D[i][j]` is the least of `D[i−1][j] + 1`, `D[i][j−1] + 1` and `D[i−1][j−1]`, plus 1 where the two tokens differ.
- **A kept token is always right.** Neighbouring cells of the table differ by at most 1, so where the two last tokens are equal `D[i][j] = D[i−1][j−1]`, and the code takes it without looking at the other two.
- **No substitution.** In a script of kind `Diff`, `m` is the kept and the deleted and `n` the kept and the inserted, so its cost is `m + n` less twice the kept: the least cost is reached by the most kept tokens, and those are a longest common subsequence. Its table is the one above without the substitution. `common_length` computes that length directly, each cell the greater of its two neighbours or one more than the cell before both, and `diff_script` computes the cost: two paths to one number.
- **Two rows.** Row `i` needs row `i − 1` only, and exchanging the two sequences exchanges deletions and insertions, so the distance and the common length are the same either way round and the rows run along the shorter sequence. `edit_distance`, `common_length` and `error_rate` take at most `16·(min(m, n) + 1)` bytes, and `m·n` comparisons.
- **Which script.** Several scripts may reach the least cost; `edit_script` and `diff_script` give one, always the same. Walk back from `(m, n)` to `(0, 0)`, at each cell taking the first that applies: the two tokens are equal, `Keep`; under `Edit`, `D[i][j] = D[i−1][j−1] + 1`, `Substitute`; `D[i][j] = D[i−1][j] + 1`, `Delete`; otherwise `Insert`. The script is those steps in reverse. So `ab` against `ba` is `substitute 2` under `Edit` and `insert 1, keep 1, delete 1` under `Diff`, and `aa` against `a` is `delete 1, keep 1`. Which of the four applies at a cell is known when the cell is filled, so the table holds the step, one byte a cell, and never the costs: `(m + 1)·(n + 1)` bytes, two rows of counts along the second sequence, and 16 bytes a run, in a list that doubles as it grows, so up to twice that is reserved. Only the sum is the same for every least script; how it divides into substitutions, deletions and insertions is this script's alone.
- **The stated product.** Every function takes `cells`, the product the caller allows, and refuses before any work where `(m + 1)·(n + 1)` is more. The product is taken in 128 bits and refused where it does not fit them, which a slice of tokens of no size can reach. The two script functions also refuse past `MAX_CELLS`, `2^26 = 67,108,864`, whatever `cells` says, so a table never passes 64 MiB and `u64::MAX` asks for that ceiling; the table is reserved before it is filled, and a reservation that fails is a refusal too. Two sequences of 8,191 tokens each are exactly at the ceiling. Past it two sequences get their distance and their common length, in two rows, and no script: a search that is fast where two long sequences are close, and a script in linear memory, are not built.
- **What a script proves.** `Script::check(first, second)` reads a script against two sequences in one pass, with no table and no allocation, in 39 lines that call none of the five functions and share no helper with them. It tests the two lengths first, so that every position a step names lies inside its sequence, then each kept token for equality and each substitution for inequality. An accepted script proves that its cost is reached: the distance of its kind is at most `cost()`, and under `Diff` the two sequences have a common subsequence of `kept()` tokens. It does not prove that no cheaper script exists. That side has no short certificate here: it rests on two methods agreeing, the two rows against the full table and the common length against the diff script, and on the exhaustive comparison below, which is why the index gives both capabilities a check by enumeration and not an independent one. A true script that is not the least, delete all and insert all, passes `check`.
- **The error rate.** `error_rate(reference, hypothesis, cells)` is the edit distance of the hypothesis from the reference over the reference's length, an exact `Rational` in lowest terms: what is called the word error rate when the tokens are words. It can pass 1, as `a` against `bcd` gives 3.
- **The text.** A script's canonical text is the line `alignment`, the line `kind edit` or `kind diff`, then one line a run in order: the step's word (`keep`, `substitute`, `delete`, `insert`), one space, and the count in decimal, from 1 to 18446744073709551615 with no sign and no leading zero. Each line ends with one line feed. The script of two empty sequences has no run and is the two first lines alone. `bytes()` is the text in UTF-8 and `digest()` its SHA-256 in hex, as for every value of the library. `Script::read` accepts the canonical text only, and its last step writes again what it read and compares it with the text byte for byte. A count is 64 bits on every surface, never the platform's word: a script holds counts, not positions.
- **Its tests.**
  - Twelve pairs of words by their letters, `kitten` and `sitting`, `Sunday` and `Saturday`, `ABCABBA` and `CBABAC` and the empty ones among them, a pair of sentences by their words, and `ab`, `c` against `a`, `bc`, which have the same letters and no token in common: each with its edit script and its diff script, cost and runs, as a plain table and the walk back written apart from the code give them, and eleven of the texts' digests, the same in Rust, Python and JavaScript.
  - Every ordered pair of the 364 sequences of length 0 to 5 over three letters, 132,496 pairs: both scripts pass `check`; the edit script's cost is the two rows' distance; the diff script's kept tokens number the common length and its cost is `m + n` less twice that; both scripts have the lengths `m` and `n`; `|m − n| ≤ distance ≤ max(m, n)`, `distance ≤ diff cost ≤ 2·distance`, and the diff cost has the parity of `m + n`; the distance is 0 exactly where the two sequences are equal, and both scripts are then one run of kept tokens; both values are the same either way round; and each script reads back from its text. The distances sum to 399,384 and the diff costs to 568,026, the sums the plain table gave.
  - The common lengths of the 16,129 pairs of sequences of length 0 to 6 over two letters sum to 51,144, and both costs keep the triangle inequality over the 29,791 triples of sequences of length 0 to 4.
  - Forged scripts are each refused by `check` with the step named and both positions: a kept token over two unequal tokens, a substitution over two equal ones, a count raised by one, a deletion exchanged for an insertion; a text of kind `edit` relabelled `diff` is refused by the reader at each line that substitutes.
  - The extremes: a product of 0, 3 and 4 against one token and one token; `cells` of `u64::MAX`; a run of `u64::MAX`, which is a script, and one more, which is an overflow; two sequences of `usize::MAX` tokens of no size, refused by all five functions; 8,192 tokens a side refused a script before any table is made. Python and JavaScript probe the release build at the ceiling: 8,191 tokens a side are given their script, which `check` accepts, and 8,192 are given their distance and their common length. In JavaScript a script whose count is 2³² or more, which WebAssembly's word of 32 bits cannot hold, is refused by `check`'s test of the lengths and never cut to fit.
  - Python holds the distances and the diff costs of the 14,641 pairs of length 0 to 4 over three letters to a plain table written in the test.
  - A plain reference written apart from the code, `tests/reference/align.py`, in Python with the standard library alone: a whole table by the least over the last step, the common length by a table of its own, the walk back, the text, a reader, and a check. It gives the twelve pairs with their digests and the three sums above. Python holds the built package to it. Over the 14,641 pairs, both values and both scripts are the reference's, run for run, with their texts and digests. Over the 1,600 pairs of length 0 to 3, every script of the two lengths is made, true or not, 186,035 in all: `check` passes exactly the true ones, and the least cost among them is the cost returned, which is the lower side by enumeration. Each least script of those pairs is forged at every run, a step renamed, a count raised or lowered by one, and each forgery is refused, the true script and delete all, insert all being the controls. Every list of up to three runs with the counts 0, 1, 2, 2⁶⁴ − 2 and 2⁶⁴ − 1 is made or refused as the reference says. And seven texts, each with one byte dropped, added or replaced at every place, are read exactly where they are canonical.

**Refusals.** `OutsideDomain` from each of the five functions where the table has more cells than `cells`, the reason giving the product and the limit; from the two script functions past `MAX_CELLS`; from any of the five where its two rows, or a script's table or runs, cannot be reserved; from `error_rate` where the reference is empty. From `Script::new`, `OutsideDomain` for a run of count 0 or a substitution under `Kind::Diff`, and `Overflow` where a joined run, a length or the cost would pass `u64::MAX`; one run of `u64::MAX` alone is a script. From `Script::check`, `OutsideDomain` as above. From `Script::read`, `GrammarError` with every wrong line named from 1: a wrong or missing first or second line, an unknown step, a count that is 0, signed, with a leading zero or past 64 bits, two neighbouring runs of one step, a substitution under `kind diff`, a length or the cost past 64 bits, named at the line where the total first passes, a blank or spaced line, a carriage return, a missing last line feed. No call is refused part of the way: the work of each is known before its first cell.

**Across the bindings.** Python's `fastwsp.ground.align` gives `Script(kind, runs)`, `Script.read(text)`, `edit_distance`, `edit_script`, `error_rate`, `common_length` and `diff_script`: tokens are a list of `str`, a kind and a step are their words, `runs` is a list of `(step, count)`, the counts are properties, `check` returns `None`, and the rate is a `Fraction`. JavaScript's `ground.align` gives the class `Script` and `editDistance`, `editScript`, `errorRate`, `commonLength` and `diffScript`: tokens are an array of strings, a string that holds a lone surrogate being refused as `OutsideDomain`, since it has no UTF-8 form and would be read as another token (Python refuses such a `str` itself, with `UnicodeEncodeError`); `runs` is a frozen array of `[step, count]`, a count going out is a number, or a `BigInt` past 2⁵³ − 1, and going in a safe integer or a `BigInt`; the rate is exact text, and an instance holds a little WebAssembly memory until `free()`. In both, `cells` is a whole number from 0 to 2⁶⁴ − 1, and anything else is refused as a count is everywhere. `MAX_CELLS` is a Rust item only. `tests/test_align.py` and `tests/test_js_align.mjs` pin the crate's cases.

### 6.42 Offsets in three units, a tiling and a forest of spans (SPAN-UNITS, SPAN-COVER, SPAN-NEST)

A text is counted in three ways at once: Rust and the files on disk count bytes of UTF-8, Python counts scalar values, and JavaScript counts UTF-16 units. An offset means nothing until its unit is said, and a place between two characters is the same place in all three. `ground::span` converts an offset from one unit to another exactly, and holds what is said about stretches of a sequence as labelled intervals: the one partition of the sequence into runs, and the forest the intervals make when they nest. Nothing here knows a language or a script (R18): the module reads the first byte of each character and nothing else.

- **A boundary** is a place between two characters, the start and the end included, with the bytes, the scalar values and the UTF-16 units before it. A character of 1, 2, 3 or 4 bytes is one scalar value and 1, 1, 1 or 2 units. [RFC 3629](https://www.rfc-editor.org/rfc/rfc3629) (§3) gives the bytes: a first byte `0xxxxxxx`, `110xxxxx`, `1110xxxx` or `11110xxx` opens a character of one, two, three or four bytes, the last for the numbers from 0x10000, and a byte `10xxxxxx` opens none. [RFC 2781](https://www.rfc-editor.org/rfc/rfc2781) (§2.1) gives the units: a number below 0x10000 is one unit, and one from 0x10000 is two. So the first byte of a character says all three widths. That is the whole method, and it is why no text is encoded or decoded: the input is a `&str`, well formed by its type.
- **The index.** `UnitIndex::new(text, stride)` keeps the text's three lengths and a sparse set of marks: mark `k`, for `k` from 1 to `⌊bytes / stride⌋`, is the first boundary at or after byte `k · stride`. It holds 24 bytes a mark and no copy of the text; the text is handed in again with each question. `convert(text, offset, from, to)` finds the last mark at or before the offset by binary search and reads the text from there, at most `stride + 8` bytes, since two marks in a row are at most `stride + 3` bytes apart. The stride changes the speed and the bytes of the index and never an answer. `len(unit)` is the text's length in a unit.
- **An offset inside a character** is refused: a byte offset that is not at the start of a character, and a UTF-16 offset between the two units of one. The reason gives the two boundaries beside it, as `byte offset 8 is inside a character; the boundaries beside it are 6 and 10`, and `neighbours(text, offset, unit)` gives the same two as numbers, the offset twice when it is a boundary. A conversion from a unit to itself asks the same: the offset must be a boundary. A scalar offset is never inside a character.
- **A span** is the half-open `[start, end)` with a label: `Span::new(start, end, label)`, the label a `u32` whose meaning is the caller's. It contains position `p` when `start ≤ p < end`, and it is in whatever unit the caller counts.
- **The cover.** `cover(len, spans)` gives the one partition of a sequence of `len` positions into maximal runs of a constant set of labels: each run has the labels of the intervals that contain its positions, strictly increasing, and a gap is a run with none. The runs are not empty, the first starts at 0, each starts where the one before ends and the last ends at `len`, so every position lies in exactly one run, and the pieces of a byte sequence, joined, are the sequence. Two runs in a row never carry the same labels. The intervals may overlap, repeat and come in any order, and none of that changes the bytes of the answer; an empty interval inside the sequence changes nothing. A cover is by label set, not by interval: two intervals of one label that meet make one run, and a caller who needs them kept apart gives them different labels. The method sorts the `2n` ends, sweeps them once and keeps a count for each label that is open, so there are at most `2n + 1` runs. The labels open are read only where a run is written: a set of the labels that have opened or closed since the last run says whether the set has changed, so a short interval under many open labels costs no pass over them.
- **Nesting.** Two intervals cross when the first starts before the second, the second starts inside the first, and the first ends before the second does. `nest(spans)` gives `Nesting::Laminar` with the `Forest` when no two cross, and otherwise `Nesting::Crossing { first, second }`. A family of sets in which any two are disjoint or one inside the other is called laminar; the definition was read in a general reference and its origin was not traced. The method below was written here from that definition, with its proof; it is a sort and a stack, common means for which no work was read. Two intervals that only touch (`[0, 5)` and `[5, 8)`) do not cross and neither contains the other; two with one end in common nest.
- **The method** takes the intervals in **canonical order**, by start ascending, then end descending, then as given, against a stack of those still open. Every interval on the stack that ends at or before the new one starts is popped. If the top then ends before the new one ends, the pair crosses. Otherwise the top is the parent, and the new one is pushed. The stack is always a chain, each interval containing those above it, so every interval left on it contains the new one and every one popped ended before it starts. The pair reported is fixed: `second` is the first interval in canonical order that another crosses from the left, and `first` is the last in that order of those that do.
- **The forest.** `parent(i)` is the innermost interval that contains interval `i`, `depth(i)` how many contain it, and `span(i)` the interval as given. Of two equal intervals the one given later is the inner: that order is fixed, and it is the only choice the forest makes. `innermost(position)` takes the last interval in canonical order that starts at or before the position and climbs from it until one contains the position: any interval that contains the position starts no later, so it contains that last one or is it. `chain(position)` is every interval that contains the position, outermost first.
- **Each answer is checked apart** (T7). `check_index(text, index)` reads the text's bytes once, classing each by its top bits, and confirms the three lengths, the number of marks and each mark. `check_cover(len, spans, cover)` builds each label's union by sorting and merging, apart from the sweep, and tests that each run lies inside one interval of the union of every label it carries, that the runs tile the sequence, that the runs carrying a label fill that label's union exactly, and that two runs in a row differ: a partition into maximal runs of a constant set is unique, so these hold of one cover only. `check_nesting(spans, nesting)` confirms a crossing by its four strict inequalities, any pair that truly crosses being enough to say the intervals do not nest; and a forest by its intervals being the ones given, each parent containing its child, an equal parent given earlier, and the children of each parent, and the roots, not overlapping. Then any two intervals are nested or disjoint, and each parent is the innermost container. It confirms what the forest answers from beside its parents too: each depth is 0 for a root and one more than its parent's otherwise, and the order `innermost` reads is the canonical one, every interval once. Each checker returns a truth value and calls nothing of the method it checks.
- **Bytes.** Each value has one byte form, named by the SHA-256 of its bytes (`digest()`), and `read` accepts exactly what `bytes` writes. The form is this module's own, not the padded head of `vec` and `block`: a fixed head line of ASCII ended by one line feed, then little-endian fields, every offset, count and index 8 bytes on every platform and a label 4. An index is `span-units 1`, the stride, the three lengths, the number of marks and the marks, `53 + 24 · marks` bytes. A cover is `span-cover 1`, the length, the number of runs, and each run's start, end, number of labels and labels. A forest is `span-forest 1`, the number of intervals, and each interval's start, end, label and parent, `2^64 − 1` for a root; a crossing is `span-crossing 1` and the two indices, 32 bytes. `read` tests structure, so that no method of a value read from forged bytes can panic or loop; whether the value is true of an input is the checker's question. On a 32-bit platform, WebAssembly among them, a number past `2^32 − 1` is refused on reading with `Overflow` and never wrapped.
- **In memory.** An index holds 24 bytes a mark beside the 56 of the value itself, at most 2^20 marks. A cover holds `16 · runs + 8 + 4 · labels` bytes in three flat arrays; building it takes `32 · n` bytes for the sorted ends, 48 for each label open at once and at most `56 + 20 · t` for `t` labels that open or close at one position, beside the cover as it grows, at most three times what it holds at the end. A forest holds 48 bytes an interval, the intervals as given among them, since `innermost` reads them, and building it takes 8 more an interval. The checkers are held to sizes too: `check_index` allocates nothing; `check_cover` takes at most 56 bytes an interval while it runs (the intervals sorted by label, their unions and a count for each union) and answers false for more than 2^22 intervals, which `cover` refuses; `check_nesting` takes 8 bytes an interval. The memory run (§9.6) builds the index of a text of 1 MiB at a stride of 64 and the cover and the nesting of 100,000 spans, 50,000 nested pairs along a line: 9.53 MB at its peak in Rust and 8.77 MB held, and 150 pages, 9.38 MB, in JavaScript.
- **The sources' own examples.** RFC 3629's four examples (§7) and RFC 2781's (§5) are tests: their bytes are the ones printed, and their lengths in the three units are 7, 4, 4; 9, 3, 3; 9, 3, 3; 7, 2, 3; and 7, 4, 5.
- **Laws tested.**
  - A text with a character of each width: every conversion and each refusal's words, at four strides, and the index's marks, bytes and digests worked by hand; the empty text.
  - Every text of up to four characters over one character of each width, at five strides: every offset in every unit against the standard library's own encoders, the round trip, the neighbours, and that the stride changes no answer.
  - A worked cover with an overlap, a merge and an empty interval, its 137 bytes and digest; covers of nothing, of a gap, and of the whole of the largest sequence under the largest label.
  - Every list of up to two intervals over four positions and two labels: each position's labels counted apart, the tiling, the count of each label, order and repetition, and the checker's verdict on every other list's cover.
  - A worked forest with a tie, its parents, depths, chains and digest; crossing, touching and shared ends; the fixed pair among three crossings.
  - Every list of up to three intervals over five positions against a search of all pairs: the verdict, the pair, the parents, the depths and every chain.
  - Forged answers, each refused by its checker with the true one passing: a length or a mark changed, a run's end moved, a label added or removed, runs merged or split, a parent replaced by the grandparent, a sibling or itself, a crossing named for a nested, a touching or an exchanged pair, and a forest for intervals that cross.
  - Bytes changed one at a time: read or refused, never a panic, and what is read writes the same bytes.
  - The same digests in Rust, Python and JavaScript.
  - Against a plain reference written apart, the slow and obvious method in standard-library Python (`tests/reference/span.py`), on the built package: every text of up to five characters at five strides, every offset in every unit, with the index's bytes; every list of up to three intervals over five positions and two labels, with the cover's bytes; every list of up to four intervals over six boundaries, with the verdict, the pair, the parents and the bytes.
  - Each checker accepts the true answer and no other: every index of another text of the same length in bytes, every other small list's cover, every way of giving up to three intervals a parent or none, and every pair of indices named as a crossing.
  - Answers forged as bytes, a field at a time: each is refused by the reader where it is no value and by the checker where it is a value that is not true, with a true one passing beside each group; counts that would wrap a length are refused; and a thousand well-formed indexes drawn by seed, and every forged forest of up to three intervals, answer each question or refuse.
  - The checker of a forest takes nothing on trust: a depth or the order changed, with every parent left true, is refused.

**Refusals.** `OutsideDomain` where a stride is 0 or an index would hold more than 2^20 marks; where an offset is past the end or inside a character; where a text is not the one the index was built from, by its length in bytes or found while reading it; where a unit's name is not `byte`, `scalar` or `utf16`; where a span starts past its end; where an interval ends past the sequence, or a call is given more than 2^22 intervals, or a cover would hold more than 2^22 labels over its runs; where `nest` is given an empty interval, which contains no position; and where bytes are not the form `bytes` writes, the reason naming the field. `Overflow` where bytes hold a number past the platform's `usize`.

**Across the bindings.** Python's `fastwsp.ground.span` gives `UnitIndex(text, stride)` with `length(unit)`, `convert(text, offset, source, target)` and `neighbours`, a unit by its name; `Span(start, end, label)`, hashable; `cover(length, spans)`, `Cover`, and `Run` with `labels` a tuple; `nest(spans)`, `Nesting` with `kind`, `forest` and `crossing`, and `Forest`; and `check_index`, `check_cover` and `check_nesting`. `length("scalar")` is `len(text)`. JavaScript's `ground.span` gives the same under `checkIndex`, `checkCover` and `checkNesting`; a run is a plain frozen record, `Nesting.crossing` an array of two, and what is `None` in Python is `undefined`. `length("utf16")` is the string's `length`; a lone surrogate in a string reaches the index as U+FFFD, three bytes and one unit. Spans are read from an array of `Span`s or of records with `start`, `end` and `label`, and are not consumed. An offset there is a number below 2^32. A number that is not a whole number in range is refused by the bindings' reader of counts: below 0 with `OutsideDomain`, past the platform's range with `Overflow`. `tests/test_span.py` and `tests/test_js_span.mjs` pin the crate's cases, the same digests in all three.

### 6.43 Rows with strict ones: a point, or multipliers that refute them (LP-STRICT)

Rows `a_r · x ≤ β_r` say where a point may lie. A rule or a formula also needs rows that hold strictly, `a_r · x < β_r`, and the answer "no point" needs a proof as much as a point does. `lp::feasible(rows, strict)` takes the rows of §6.32 and, beside each, a mark that makes it strict, and says whether one point meets them all. [Dantzig (1963)](http://www.rand.org/pubs/reports/R366.html) gives the two theorems behind this in homogeneous form in his §6-4: an inequality that holds wherever a system of inequalities holds is a non-negative combination of them (Theorem 6, p. 137, which he gives as Farkas' lemma), and a chosen subset of a system is met strictly or else multipliers use one of that subset (Theorem 8, p. 139, under the heading of Motzkin's transposition theorem). Neither Farkas' paper nor Motzkin's has been read here. The form built, rows with right sides and a mark each, is not taken from the book: it is derived below from the certificates of `lp::maximize`, and the tests hold the derivation.

- `lp::feasible(rows, strict)` gives one of two answers, each its own proof:
  - `Feasible::Point { x, gap }`: every row is met at `x`, and every strict row with the gap added, `a_r · x + gap ≤ β_r`, where `gap > 0`. So `a_r · x < β_r` on each strict row.
  - `Feasible::None { y }`: one multiplier a row, `y ≥ 0`, `Σ y_r a_r = 0`, and `t = Σ y_r β_r` below zero, or zero with a strict row whose multiplier is above zero. If a point `x` met every row, then `0 = Σ y_r (a_r · x) ≤ t`, so `t` could not be below zero. Where `t = 0` and a strict row is used, that row's `y_r (a_r · x) < y_r β_r` puts the sum below `t`, which is `0 < 0`. So `t` says which contradiction the multipliers show: below zero, `0 ≤ a negative number`; zero, `0 < 0`.
- `lp::verify_feasible(rows, strict, &answer)` checks an answer against the rows and the marks alone and gives the reasons it fails, empty when it holds. It calls neither `feasible` nor `maximize` nor `verify` and shares no function with them: it multiplies, adds and compares fractions, in 89 lines. Lengths come before arithmetic: the marks are as many as the rows and every row has the first row's width, or it refuses; `x` has one entry a variable, or `y` one a row, or that is the one reason given. A multiplier names a row by its position and by nothing else, so a strict row is used only by the multiplier at its own place. Its sums are added in a stated order: each `a_r · x` from the first coefficient on, the rows in order; `Σ y_r a_r` a column at a time; then `Σ y_r β_r`. A sum or a product past 128 bits ends the check with `Overflow`, the reasons found before it not given. Two fractions are added over their common denominator, as the crate's rationals add them, so a sum is refused there too where its lowest terms would fit: with `M` the largest `i128`, `M/2 − M` is refused, though `−M/2` fits. So an answer `feasible` gave is passed, or the check ends in `Overflow`; it is never given a reason.
- **The method** is one linear program. A variable `δ`, the gap, is added: row `r` becomes `a_r · x + s_r δ ≤ β_r`, with `s_r = 1` where it is strict and 0 where it is not; one row more caps the gap, `δ ≤ 1`; and `lp::maximize` maximizes `δ`. Its answers, read as `lp::verify` checks them, give the two here.
  - Infeasible, with `y`: the gap's column of `Σ y_r a_r = 0` holds the strict rows' multipliers and the cap's, none negative and summing to 0, so each is 0. Cut to the rows, `y` adds the rows that are not strict to `0 ≤ Σ y_r β_r < 0`.
  - Optimal with a value above zero: the point, cut to `x`, with the value as its gap. The cap holds the gap to at most 1, and it is 1 where no row is strict.
  - Optimal with a value not above zero, and multipliers `u`: over the rows `Σ u_r a_r = 0`; the strict rows' multipliers and the cap's sum to 1; and `Σ u_r β_r` is the value less the cap's multiplier. That is below zero, or it is zero with the cap's multiplier zero, where the strict multipliers sum to 1 and so one of them is used. Cut to the rows, `u` is the refutation.
  - Unbounded cannot be: the ray would need `δ ≤ 0` from the cap and `δ > 0` from the objective. It is a refusal that says so, never a panic.
  - So every system `maximize` does not refuse gets a point or a refutation, and by the two arguments above never the wrong one. That rows with strict ones have one or the other follows; it is not assumed.
- **The gap** is the largest margin every strict row can keep at once, up to 1. It belongs to the rows as written, not to the set of points: a strict row multiplied by a positive number has the same points and another gap. Where it is below 1, the strict rows lowered by any more than it have no point.
- **The bytes.** `Feasible::bytes()` is a text line, `feasible point <n>` or `feasible none <m>`, padded with spaces so that the line and its line feed fill a multiple of 8 bytes; then each number in 32 bytes, its numerator and then its denominator, each an `i128`, little-endian, the fraction in lowest terms with its denominator above zero. A point's numbers are `x` and then the gap; the others are `y`. `digest()` is their SHA-256 in lowercase hex. `Feasible::read` tests the length against the header's count before it allocates anything, and then takes only what writes back the same bytes: a number not in lowest terms, a count with a leading zero, other padding and another length are refused by that one rule. It does not judge the answer; the checker does. `lp::feasible_bytes`, `feasible_read` and `feasible_digest` are the same three as functions of the module, which is how the bindings carry them.
- **Cost and memory.** One call of `maximize`, so the cost of §6.32, with no polynomial bound on the pivots and no step budget. For `m` rows of `n` numbers the gap program and the tableau that solves it hold `(m + 1)(n + 2) + (n + 1)(m + n + 3)` numbers of 32 bytes, and past 1,048,576 of them `feasible` refuses. Its peak is below `32(m + 1)(n + 3) + 64(n + 1)(m + n + 3) + 32(3m + 8n + 12)` bytes. The first term is the program: each row's `n + 1` coefficients, its right side and its vector's header. The second is the tableau, whose rows are grown as they are filled, so each may hold room for up to twice its `m + n + 3` numbers. The third is what is linear: the costs of the two phases, a pivot's row, the signs, the multipliers, and room for a ray with its zero objective, which `maximize` holds only where a program's dual has no point; the gap program's dual always has one, the cap's multiplier alone, so that room is never used, and the bound counts it all the same. Under the limit that is at most 89,478,560 bytes, reached with 349,523 rows of no variable. The rows handed in are copied once, into the program, which is counted. The checker holds one sum at a time and its reasons. The memory run's case `strict` (§9.6) measures 64 rows of 8 numbers, 65,376 bytes at the peak against a bound of 74,656, and holds 273 smaller shapes, with a point and with none, below the bound too. At the two corners of the limit it measures 83,885,984 bytes for 349,523 rows of no variable, against the bound's 89,478,560, and 67,075,904 for one row of 1,020 numbers, against 67,239,328.
- **Laws tested.**
  - The one system the pages read state, Dantzig's problem 7 of p. 144, which asks the reader to show that neither the primal nor the dual of `x1 − x2 ≥ 2`, `−x1 + x2 ≥ −1`, `x ≥ 0` "has a feasible solution", is refuted by `y = (1, 1, 0, 0)`, and by halves with every row strict. The book states the system and does not work it.
  - Twenty worked systems more give the answers stated, among them no rows, rows of no variable, `0 < x < 1` at `1/2` with gap `1/2`, `1/4 < x < 1/3` at `7/24` with gap `1/24`, and the ends of `i128`.
  - Every answer passes the checker; the gap is above zero and at most 1, and 1 where no row is strict; multipliers are one a row, none negative and not all zero.
  - Every system of one variable and up to three rows with coefficients and right sides in −1, 0, 1 and every marking, 6,174 in all, is decided as the bounds the rows set, read directly, decide it.
  - Over 2,000 seeded systems of up to 3 variables and 6 rows, the decision is the same with the rows in another order and with each row scaled, and a row added or marked strict never turns no point into a point. These hold wherever both calls give an answer: scaling a row, or adding one, can take a step past 128 bits.
  - Eleven forged answers get their reasons word for word, the same in Rust, Python and JavaScript: a negative multiplier, rows that do not cancel, a sum above zero, a sum of zero that uses no strict row, a point past a row, a point on a strict row's edge, a gap of zero or below, a vector of the wrong length. Two controls still hold: multipliers scaled, and a point with a smaller gap.
  - The bytes of five answers have the lengths, headers and digests stated, which Python's `hashlib` and Node's `crypto` give too; an answer reads back; and no single changed byte of an answer reads as an answer written in other bytes.
  - Python checks each answer with `Fraction`, apart from the checker, and 400 seeded systems more.
  - A plain reference written apart from the crate, in Python with the standard library alone (`tests/reference/lp.py`), holds the package to Fourier–Motzkin elimination. Every system of one or two variables and up to three rows with numbers in −1, 0, 1 and every marking, 166,608 in all, is decided as elimination decides it and with the largest gap elimination finds, and so are 2,000 seeded systems of up to 3 variables and 6 rows. On every such system of up to two rows the checker gives the reference's reasons word for word over grids of points and multipliers, and no answer of the kind elimination denies passes, so none of these systems has passing answers of both kinds among them.
  - Answers forged one field at a time get the reasons the reference gives: each multiplier negated, raised, lowered, zeroed and scaled; each coordinate moved; the gap at zero, below it and too large; each length; each mark; each coefficient and right side. A forged answer passes only where elimination agrees with it. The controls pass, or end in `Overflow` where the reference says a sum of theirs passes 128 bits: multipliers scaled, the rows turned round with their marks and multipliers, and a smaller gap.
  - At the ends of `i128` the checker says what checked whole numbers say, or refuses with `Overflow`, on every row of one variable with its numbers from both ends and on every pair of rows with two multipliers; and on every system of one or two rows from the ends the method gives an answer its checker passes or cannot add up, or `Overflow`, never a panic. Those run in the debug build; the release build is held to the reference on a table of such answers and systems, from Python.
  - Each byte of six answers' bytes changed to eleven values, every cut, and the bytes with each of five pieces set after or before them, read as the reference reads them, and a count that no length can keep is refused, in the 64 bits of the crate's build and the 32 of WebAssembly.

**Refusals.** `OutsideDomain` where the marks are not as many as the rows; where a row's width is not the first row's; and, from `feasible` alone, where the numbers pass 1,048,576: one row of 1,021 numbers is refused and one of 1,020 is decided. `Overflow` where a number of the gap program's solution, or of a step to it, needs more than 128 bits, as `maximize` refuses and under its words; and where a sum or a product of the checker's does, under the checker's own, `rows with strict ones`, even where the whole sum would fit. A sum counts as its two fractions are added, over their common denominator; a product counts in lowest terms. `Feasible::read` refuses with `OutsideDomain` whatever is not exactly an answer's bytes. A system `maximize` cannot decide in 128 bits is not decided here either: no wide numbers.

**What it does not do.** It gives no smallest set of rows that clash, decides no group of rows apart from the rest, takes no equality as one row (two rows say it), has no objective (`maximize` has), and no unknowns held to whole numbers.

**Across the bindings.** Python's `fastwsp.ground.lp` gives `feasible(rows, strict)`, `verify_feasible(rows, strict, answer)`, `feasible_bytes(answer)`, `feasible_read(data)` and `feasible_digest(answer)`.
- The marks are a list of `True` and `False`, one a row.
- An answer is a tuple, `("point", x, gap)` or `("none", y)`, every number a `Fraction`.
- `verify_feasible` reads the tuple back, and an answer that does not read is a reason, not an exception; `feasible_bytes` and `feasible_digest` refuse one with `OutsideDomain`.

JavaScript's `ground.lp` gives `feasible`, `verifyFeasible`, `feasibleBytes`, `feasibleRead` and `feasibleDigest`, with the same answers as arrays, every number as exact text and the bytes a `Uint8Array`; a mark that is not `true` or `false` is refused. `tests/test_lp.py` and `tests/test_js_lp.mjs` pin the crate's cases, the same in both.

### 6.44 A fold written, carried and gone on with (LEX-FOLD-BYTES, GRAPH-ROWS-BYTES, RANK-COLLECTION-BYTES)

A fold counts in one pass and merges, so its work can be shared out. To share it out, a fold begun in one place must reach another whole: written, carried, read and gone on with. Four values are written as ledger fields, the form a table's bytes take (§6.11): the two Punkt folds (`lex::PunktFold`, §6.38; `lex::PunktContextFold`, §6.40), a collection's counts (`rank::Collection`, §6.26) and weighted rows (`graph::Rows`, §6.34). Each has `bytes()`, the one canonical record; `digest()`, the SHA-256 of those bytes in lowercase hex; and `read(bytes)`, which gives the value back or refuses. For rows the writer is `record()`, since `Rows::bytes()` is already the number of bytes the rows hold, and stays so. Nothing that existed changes its result.

- **The form.** A field is `<name> SP <byte length of the value> LF <value> LF`, the value in UTF-8, and a record is its fields in a fixed order with nothing before, between or after them. The first field is `record` with the kind. A whole number is decimal digits with no sign and no leading zero. An exact number is `p` or `p/q` in lowest terms, `-` first when negative. Values inside a field are joined by one space. A map is written in its own order: words ascending by their bytes, which is code-point order, and indices ascending.
- **A Punkt fold** is `record punkt-fold`; `stop`, the full stop; `alternative` and `threshold`, exact numbers; `tokens`; `periods`, the tokens with one final full stop; and one `type` a type held, ascending by its word, as `<with a full stop> SP <without> SP <word>`.
- **A Punkt context fold** is `record punkt-context-fold`; `stop`; `terminators`, in code-point order; `abbreviations`, ascending, the empty value when there are none; `collocation` and `starter`, the two thresholds; `ordinals`, `yes` or `no`; `tokens`; `sure`; `number`, the counts of the one type every number is, as `<count> SP <after a sure boundary> SP <seen>`; one `type` a type, ascending, as those three and the word; and one `pair` a pair, ascending by its first type and then its second, as `<count> SP <first> SP <second>`, the number type written `##number##`. `seen` is the four facts of the orthographic heuristic as a whole number: 1 upper-case, 2 lower-case, 4 upper-case inside a sentence, 8 lower-case after a sure boundary.
- **A collection** is `record collection`; `documents`; `length`; and one `term` a term held, ascending by its index, as `<index> SP <documents that contain it>`.
- **Rows** are `record rows`; `nodes`, the number `n` of nodes; and exactly `n` fields `row`, node 0 first, each `<target> SP <weight>` for every edge of the row, ascending by target, the empty value for a row of no edges. The totals and the shares are functions of the weights and are not written. A row is not divided by a common factor: the weights are the value, not only their shares.

**The laws**, each held by a test that breaks it:

1. *Round trip.* For every value the public calls make, `read(bytes(v))` is `v`.
2. *One form.* Where `read(b)` gives `v`, `bytes(v)` is `b`. So two values are equal exactly when their bytes are, and a digest names one value.
3. *Hand-over.* For texts or documents $x_1 \dots x_k$ and every cut $0 \le j \le k$: fold $x_1 \dots x_j$, write, read, add $x_{j+1} \dots x_k$; the digest is that of the fold of $x_1 \dots x_k$ made in one piece. The cut is between two `add` calls, never inside a text: what a Punkt fold says of a token depends on the token before it, and a text is counted whole.
4. *Merge after hand-over.* Two parts, each written and read, merge to the digest of the whole.
5. *The digest* is the SHA-256 of the bytes, checked against Python's `hashlib` and Node's `crypto`, not against the library.
6. *One route.* Rust, Python and JavaScript write the same bytes and digests for the same value.
7. *Total.* `read` returns a value or `OutsideDomain` for every byte string, and never panics: every one-byte change and every truncation of each example, and seeded bytes, are refused or read to a value that writes exactly those bytes.
8. *The record pays.* No number written in a record sizes memory: `read` allocates at most a constant times the record's length. The 34 bytes `record 4\nrows\nnodes 10\n4294967295\n` name four thousand million nodes and hold no row; they are refused before anything of that size is asked for, because the `row` fields are counted, and each row judged, before the rows are built.
9. *Safe to go on.* A value that was read never panics or wraps when it is added to, merged, decided or scored: `read` refuses every record that breaks what the value's own counting keeps.

**What a value's own counting keeps**, and `read` asks of a record. What a field must keep by itself or against the fields before it (a word's form, the order within its kind, a target below `nodes`, a pair's types held) is asked as that field is read; what holds across the record (the sums, the bounds of a count, the full stop among the terminators, the number of rows) is asked after the last field is in its place. Every sum is taken in 128 bits, so no sum wraps.

- *A Punkt fold:* the full stop is one character a `Splitter` takes as a terminator, and the splitter's own reading decides it; `0 < alternative < 1`; each type is not empty, holds no space and is lower-cased; the types ascend; `periods` is the sum of the types' tokens with a full stop; `tokens` is at least the sum of all the types' tokens. A type counted no times is read, as `add_counts(word, 0, 0)` makes one. A type that ends in the full stop is read too: `add` makes one where a letter's lower case ends in the full stop (the lower case of `İ` is `i` and a combining dot, and a splitter may take that dot as its full stop), though `add_counts` refuses to be given one.
- *A Punkt context fold:* the terminators are ones a `Splitter` takes, in code-point order, the full stop among them; each abbreviation is written as the fold is given them, and they ascend; each type is not empty, holds no space, is lower-cased and is not a number, is counted at least once, and the types ascend; for the number type and every type, no more tokens stand after a sure boundary than it has tokens, `seen` holds the four facts and no other, upper-case inside a sentence only with upper-case, lower-case after a sure boundary only with lower-case and with a token after one, and no fact for a type never counted; the types' tokens are at most `tokens`; the tokens after a sure boundary are at most `sure`, and `sure` at most `tokens`; each pair is counted at least once, names the number type where a number was counted or a type held, and the pairs ascend; the pairs that begin with a type are counted at most as often as the type, and so are the pairs that end in it.
- *A collection:* the terms ascend; each is in at least one document and at most `documents`; the sum of those counts is at most `length`; and `length` is 0 where there is no document. An index past what the platform holds is refused, never wrapped: on 32 bits, as in a browser, an index of 2³² does not read.
- *Rows:* `nodes` is at most 2³² − 1; the number of `row` fields is `nodes`; in a row the targets ascend and are below `nodes`, and every weight is at least 1; the edges are at most 2³² − 1. The rows are then built as `from_counts` builds them.

Last, the value read is written and compared with the bytes: a number spelt `00` or `6/20`, a second space or a field in another order reads to a value that writes other bytes, and is refused with `it does not write back to the same bytes`. So `read` is the check of the bytes, and it trusts none of them: it reads the bytes alone, takes the fields in their order, each one's place before its numbers and its numbers before what it must keep, so that a record with two faults is refused for the first field at fault, and shares with the writers only the field form, the digest and the number types.

**What it does not prove.** A record that keeps every relation is read, whether or not it is the fold of some text: `read` proves those relations, and no more. A type of a context fold written as counted once, after a sure end and in lower case, without the fact that it was seen in lower case after a sure end, keeps them all, and no text makes it. A relation was kept only where no value the public calls make breaks it; the hand-over law over seeded texts of several scripts and over every graph of at most three nodes is the test.

**Refusals.** Every refusal is `OutsideDomain`, its operation `a Punkt fold read from bytes`, `a Punkt context fold read from bytes`, `a collection read from bytes` or `rows read from bytes`, its reason naming the first field that does not read: bytes that are not ledger fields; another kind of record; a field missing, out of place or past the end; a number that does not read; a field out of order or twice; a relation above; and bytes that are not the one spelling. The writers and `digest` refuse nothing. There is no budget: one pass over the record.

**Memory.** A record is at most `|word| + 72` bytes a type of a Punkt fold, `|first| + |second| + 49` a pair, 50 a term, 32 an edge and 26 a node. A writer builds it in one buffer that grows as it fills, each field made beside it before it is joined on; a context fold's abbreviations are first joined in a list of their own. `digest` holds what the writer holds and lets it go. `read` holds the fields' text, the list of them, which doubles as it fills, a copy of the field it is reading, and the value's bytes written back to be compared; a context fold also holds each type that ends a pair once more until it is read, and its terminators are judged by a splitter's own reading of them. No number written in the record sizes any of this (law 8); what it comes to depends on the record's shape, and no one formula is claimed for every record. With `|b|` the record's length, `F` its fields and `S` the size of a string's header (24 bytes at 64 bits, 12 at 32), the memory run (§9.6) holds `read`, beside the bytes read and the value built: under `2·|b| + 6·S·F` for a collection of 65,536 terms, its case `collection-bytes`; under `6·|b|` for a Punkt fold of one type of a million bytes, and for a context fold with such a type and a pair that ends in it; and under `12·|b|` for a context fold of 50,000 terminators and for one of 100,000 abbreviations, a list being the costliest field. A forged field of a million spaces, and a full stop that is a long list, are refused under `6·|b|`, the refusal's own words counted. For rows the fields are let go before the rows are built and are read again as the edges are counted and placed, so no list of edges stands beside the rows: beside them and the fields `read` takes what `from_counts` takes, and 16 bytes an edge of the row being read.

**Across the bindings.** In Rust each of the twelve is a method of its value (`fold.bytes()`, `PunktFold::read(bytes)`), and the value's module gives a function that calls it, under the name it has in Python (`punkt_fold_bytes(&fold)`, `rows_read(bytes)`). In the bindings the twelve are those functions, in the modules of the values: Python's `fastwsp.ground.lex` gives `punkt_fold_bytes`, `punkt_fold_digest`, `punkt_fold_read`, `punkt_context_fold_bytes`, `punkt_context_fold_digest` and `punkt_context_fold_read`; `fastwsp.measure.rank` gives `collection_bytes`, `collection_digest` and `collection_read`; `fastwsp.ground.graph` gives `rows_record`, `rows_digest` and `rows_read`. The bytes are `bytes` and a digest a `str`. JavaScript's `ground.lex` gives `punktFoldBytes`, `punktFoldDigest`, `punktFoldRead`, `punktContextFoldBytes`, `punktContextFoldDigest` and `punktContextFoldRead`; `measure.rank` gives `collectionBytes`, `collectionDigest` and `collectionRead`; `ground.graph` gives `rowsRecord`, `rowsDigest` and `rowsRead`. The bytes are a `Uint8Array`, and a value read is `free()`d like any other. `tests/test_bytes_folds.py` and `tests/test_js_bytes.mjs` hold the same examples, byte for byte, as the crate's own tests.

**What it does not do.** No bytes for the results of a fold (`PunktTypes`, `PunktContext`, `PageRank`, `Propagated`), for a naive Bayes fold or for a bit set. No hand-over inside a text. No binary or fixed-width form, and no reader or digest of a stream: the record and its fields are held once. No ledger entry or chain: this gives the bytes and the digest that those take.

### 6.45 A table of names, and every place they stand in a text (SCAN-TRIE, SCAN-AHO-CORASICK)

A caller often holds a list of names and a text, and needs every place a name stands in it: which name, from which byte to which. `ground::scan` gives that in two parts. `scan::Names` is the table: a static set of byte strings, held as a tree in which names that begin alike share nodes. `scan::Matcher` reads a text once and gives every occurrence of every name as a `scan::Hit`, a name that ends inside a longer one included. Nothing here knows a character, a word or a language: a name is bytes, every offset counts bytes, and the one rule about neighbours is read from a class of byte values the caller hands in.

**What was read.** The method is the "pattern matching machine" of [Aho & Corasick](https://doi.org/10.1145/360825.360855) (1975), in the words of the paper's abstract. Only the record of the paper and its abstract have been read here, not its body. So the machine is derived below from its definition, the crate's tests hold it against a plain search, and the paper's own tables are not among the tests. SCAN-AHO-CORASICK is recorded as extended. The table is a trie. The earliest record of it that has been read is the entry "trie" of the Dictionary of Algorithms and Data Structures ([Black](https://xlinux.nist.gov/dads/HTML/trie.html), 2019): "A tree for storing strings in which there is one node for every common prefix. The strings are stored in extra leaf nodes." That entry is not the origin: it lists de la Briandais (1959) and Fredkin (1960), and neither paper has been read here, so no example of theirs is among the tests. SCAN-TRIE is recorded as extended from it: the table is static, and a name is marked at the node where it ends, with no leaf beside it.

- **The table.** `Names::new(names, limit)` takes byte strings in any order, each of at least one byte and no two equal. They are numbered from 0 in increasing byte order, a name before every longer name it begins. `number(name)` and `name(number)` are each other's inverse, and each is `None` where there is none. `longest_prefix(text)` is the number of the longest name that begins the text. `nodes()` is 1 for the root and 1 for every distinct prefix of a name that is not empty; `len()` is the number of names.
- **The table's bytes** are a line `names <count> <tail>`, padded with spaces so that the line and its line feed fill a multiple of 8 bytes, as an `Int8Vectors` writes its head (§6.24); then for each name in order two `u64`, little-endian: how many leading bytes it shares with the name before, and how many more it has; then the tail, those remaining bytes of each name in order. `digest()` is the SHA-256 of the bytes. The same names give the same bytes in whatever order they came, and `Names::read(bytes, limit)` reads only what `bytes()` writes. The names `he`, `she`, `his` and `hers` are 10 nodes and 89 bytes: the head `names 4 9`, the pairs (0, 2), (2, 2), (1, 2) and (0, 3), and the tail `hersisshe`.
- **The machine.** Let S be the set of prefixes of the names: the nodes of the table, the empty string its root. For a node v other than the root, let f(v) be the longest proper suffix of v that is a node, and o(v) the longest proper suffix of v that is a name, where there is one.
  - *Where it stands.* After a text x the machine stands at q(x), the longest suffix of x in S. S is closed under prefixes, so every suffix of xb in S that is not empty is ub with u a suffix of x in S. So q(xb) is the first of q(x), f(q(x)), f(f(q(x))), … that has a child by b, extended by b, and the root where none has.
  - *What ends there.* A name p ends at the end of x exactly when p is a suffix of q(x): p is in S, and every suffix of x in S is a suffix of the longest one. The names that are suffixes of a node v are v itself if it is a name, then o(v), o(o(v)), …, each shorter than the one before. So the hits that end at a position are read off that chain, and leaving the chain out would lose exactly the names that end inside longer ones.
  - *The links*, node by node in breadth-first order. f of a child of the root is the root. For a deeper node v = ub, f(v) is the first of f(u), f(f(u)), … that has a child by b, extended by b, and the root where none has. o(v) is f(v) where f(v) is a name, and o(f(v)) otherwise. Each of these is shallower than v, so it is ready when v needs it.
  - *The cost.* The depth rises by at most 1 a byte and falls by at least 1 at each move along f, so n bytes cost fewer than 2n moves, however many names there are. A move is one binary search among a node's children, at most 256 of them. Beside the moves, each name that ends where a byte settles costs one step along o, taken twice: once to count it against the budget and once to give it. With no class every such step gives a hit. With a class, a name whose byte before is inside the class costs its steps and gives nothing: under the class of the one byte `a`, the names `xa`, `xaxa` and so on to m repeats cost up to m steps at every second byte of a long run of `xa`, and that run holds m hits in all.
- **The boundary rule.** A class is a set of byte values, handed to `Matcher::new(names, boundary)` as bytes in any order, repeats allowed. An occurrence of a name at the bytes `start..end` stands when `start` is 0 or the byte before it is outside the class, and `end` is the end of the text or the byte at `end` is outside the class. With an empty class every occurrence stands. The rule reads those two neighbours and nothing else: with the names `he` and `she` and the class of the one byte `x`, `hex` and `xhe` hold no hit, and `she` holds both names.
- **Hits.** A `Hit` is `start`, `end` and `pattern`: the offset of its first byte, the offset one past its last, both `u64` counted from the start of the whole text, and the name's number. Hits come in increasing order of `end` and, where two end together, of `start`. `hits_bytes(hits)` is a line `hits <count>`, padded as above, then 24 bytes a hit, three `u64`; `hits_digest` is its SHA-256.
- **A text in chunks.** `start()` is a `ScanState` at position 0. `push(state, chunk, budget)` reads the next bytes of the text, and `close(state)` gives the hits that stand if the text ends where the state is, without changing it. With no class, a hit is given by the push that reads its last byte, and `close` gives nothing. With a class, a hit is given by the push that reads the byte after it, or by `close`. However a text is cut into chunks, empty ones included, the hits joined and the final state are those of one push of the whole text. `find(text, budget)` is one push and one close.
- **The budget.** `push` reads its chunk byte by byte, and the hits one byte settles are given together or not at all. Before a byte whose hits would make the list longer than `budget`, it stops and returns the hits so far with the number of bytes it read; the state stands after exactly those bytes, and the caller pushes the rest of the chunk again. `most_at_once()` is the most hits one byte can settle: the size of the largest set of names in which each is a suffix of the next. A budget of at least that always reads a byte. With the names `a`, `aa` and `aaa` it is 3, and the text `aaaa` holds 9 hits.
- **The state's bytes.** `state_bytes(state)` is the line `scan`, 8 bytes with its line feed; the raw SHA-256 of the matcher's bytes, 32 bytes; three `u64`: the position, the length of the suffix and the length of the window; the suffix, which is the longest end of the text read so far that begins a name; and the window, a byte for each of the last symbols read, 1 where the symbol is in the class, oldest first, 0 where the text had not begun. The window is empty with no class or no name, and otherwise 1 longer than the longest name: the byte before a hit is never further back. No node is numbered in these bytes, so another build needs no numbering of nodes to take a scan over. `read_state(bytes)` reads the bytes of a state of the same matcher, and what it reads `state_bytes` writes back byte for byte; a scan continued from a state handed over so gives the same hits and the same final digest. The reader holds the refusals below and does not ask whether a scan could have reached the state: with the one name `a` under the class of `a`, the bytes that say position 1, the root, and that one byte inside the class are written by no scan, and they are read. A matcher's bytes are the line `matcher`, the class as 32 bytes of bits, and the table's bytes.
- **The checker.** `verify(names, boundary, text, hits)` gives the reasons a list of hits is not exactly the standing occurrences, at most the first 8, and none when it is. It trusts no matcher: it reads the table only through `Names::len` and `Names::name`, and touches no node and no link. For each hit, in this order: it names a name of the table and a span of the text of that name's length; the text there is the name; both neighbours are outside the class; it comes strictly after the hit before, by its end and then its start. Then it counts: a plain search, every name at every offset, must find exactly as many standing occurrences as there are hits. Hits that are true, distinct and as many as exist are all of them. Each hit alone is cheap to check; that none is missing is known only by the recount. The cost is at most the length of the text times the bytes of all names, in comparisons; `verify` takes no budget and runs to its end.

**Refusals.** `OutsideDomain`: from `Names::new`, a name of no bytes, a name given twice, a `limit` above `MAX_NODES`, which is 16,777,216, and names that need more than `limit` nodes; from `Names::read`, such a `limit`, more nodes than `limit`, and any bytes `bytes()` would not write: a head that is not exactly as written, a length that is not the head's, a name with no bytes of its own, a name out of order, and a count of shared bytes that is more than the name before has or less than the whole shared beginning; from `push`, `close`, `state_bytes` and `state_digest`, a state of another matcher, which the same names under another class also is; from `read_state`, another head, another matcher's digest, another window, a wrong length, a suffix longer than the position or that begins no name, a window byte that is neither 0 nor 1 or is set before the start of the text, and a window that disagrees with the suffix about a byte both hold. `Overflow`: from `push`, a chunk that would take the position past 2⁶⁴ − 1. `BudgetSpent`: from `push`, where the first byte of the chunk settles more hits than the budget, and from `find`, where the text holds more hits than the budget; what `find` found is then not returned, and `push` is the way to keep it. A refused `push` leaves the state as it was. `verify` refuses nothing: a hit past the end of the text, or naming no name, is a reason.

**In memory.** With N nodes and k names, a table holds at most 13·N + 4·k + 4 bytes, and takes at most 37·N + 20·k + 4 while it is made, beside the names it is given. A matcher holds its table and 8·N + 4·k bytes more; while it is made it also holds 4·N + 4·k bytes and, once, the table's bytes. A state holds 44 bytes and its window, and no part of the text. A push holds 24 bytes a hit and reserves no more than its budget; it makes no copy of the chunk. `verify` holds a copy of the names. A table of more than `limit` nodes is refused before it is made, from the names' shared beginnings or from the head line of the bytes. The memory run (§9.6) makes a table of 20,000 names in 47,660 nodes: it holds 699,584 bytes, which is 13·N + 4·k + 4, and its making peaks at 1,860,447. A matcher of that table with the 20,000 hits of one text holds 1,947,296 bytes, the table, 461,280 bytes of its own and a list of hits grown to room for 32,768, and peaks 104 bytes over that. In JavaScript the table grows the module's memory by 41 pages, and the matcher with its hits by 13 more.

**Across the bindings.** Python's `fastwsp.ground.scan` gives `Names(names, limit)` over `bytes`, with `len(table)`, and `Matcher`, `ScanState`, `hits_bytes`, `hits_digest` and `verify`; a hit is a tuple `(start, end, pattern)` of ints, and `push` gives `(hits, read)` and advances the state it is given. JavaScript's `ground.scan` gives `Names`, `Matcher` and `ScanState`, with `len()`, `longestPrefix`, `mostAtOnce`, `stateBytes`, `stateDigest` and `readState`, and `hitsBytes`, `hitsDigest` and `verify`; names, texts and bytes are `Uint8Array`s, a hit is a frozen record `{start, end, pattern}` whose offsets are numbers, or `BigInt`s past 2⁵³ − 1, and `push` gives `{hits, read}`. `MAX_NODES` is a constant of the crate; both bindings state its value and refuse a larger limit as the crate does. The digests of a table, a matcher, a state and a list of hits are the same in Rust, Python and JavaScript, and `tests/test_scan.py` and `tests/test_js_scan.mjs` hold them.

**What the tests hold.** In the crate: every set of at most three names of one to three bytes over two letters, 470 sets, against the definitions of the table, with every text of up to seven bytes; and each of those sets under each of the four classes over the two letters, with every text of up to six bytes, against a plain search, in one push and in every cut into two chunks under the least budget, the state handed over as bytes between the chunks, and against `verify`. One worked example was read, in the encyclopedia article on the algorithm (Wikipedia, "Aho–Corasick algorithm", read 2026-12-24): the names `a`, `ab`, `bab`, `bc`, `bca`, `c` and `caa` in the text `abccab`. The crate gives its seven hits, `c` at 2 and `a` at 4 among them, which only the chain gives. `tests/reference/scan.py` is a plain reference written apart from the crate, with no tree and no link: the table's answers and bytes from the sorted names, the standing occurrences by a plain search, which push gives which hit under a budget, and the bytes of a matcher, a state and a list of hits. `tests/test_scan.py` holds the Python package against it: the 470 tables with every text of up to seven bytes; each table under each of the four classes with every text of up to five bytes, 118,440 scans, whole and in every cut in two with the state handed over as bytes; each push under every budget from 0 to one more than `most_at_once()`, on the tables of at most two names; a table's bytes and a state's bytes with one byte changed or the end cut or lengthened, read exactly where the reference reads them and written back as read; and lists of hits with a hit dropped, repeated or exchanged, a field changed, or any choice among the occurrences that do not all stand, each passed by `verify` exactly where it is the true list.

**What it does not do.** Bytes only: no alphabet of token numbers. No case is folded and nothing is normalised. No choice of the longest hit or of hits that do not overlap: every standing occurrence is given, which is what lets a caller choose. No near matches, and no classes or wildcards inside a name. The table is static: no name is added or removed, and only the longest prefix is given, not every one. A scan is carried forward and handed over; two states are not merged.

## 7. Coverage

### 7.1 From the notebook to fastwsp

| NB | What the notebook establishes | fastwsp |
|---|---|---|
| §1.1 | The object; the decision is the arg max | NET-VALUE, NET-FORWARD |
| §1.2 | The parameter-count law | COUNT-PARAMS (the convolutional count is outside v1, §1.2) |
| §1.3 | Programming as a map Π(S, A, θ₀, 𝒪_B) → θ; the verbs read, fix and write, plus grow and choose | TASK-PROBLEMS, SOCKET-PROGRAMMER; the strata make, know and search |
| §1.4 | The edit size ‖Δ‖₀ and the share ρ | COUNT-EDIT, EDIT-DIFF |
| §1.5 | The budgeted oracle; aim, select and report; B = 0 | ORACLE-BUDGET, ORACLE-FREE-GATES, ORACLE-HOST, ORACLE-BATCH, DATA-SPLIT, SOCKET-ZERO-FEEDBACK |
| §2.1–§2.3 | The three symmetry families | SYM-PERMUTE, SYM-RESCALE, SYM-SIGN-FLIP |
| §2.4 | A position has no meaning; addresses must survive growth; relabelling is not a symmetry | NET-VALUE (addresses), SYM-CANONICAL, SYM-COPY, DATA-TWINS |
| §3.1–§3.7 | The constructive vocabulary, the compiler and its size law | BUILD-STEP, BUILD-MCCULLOCH-PITTS, BUILD-PARITY, BUILD-PRIORITY, BUILD-DECISION-LIST, BUILD-PIECEWISE, BUILD-SOFT-STEP, COUNT-COMPILED |
| §4.1–§4.3 | Datasets defined by rule, every draw checked, twins, the three roles | DATA-RULE-TABLE, DATA-EVERY-DRAW, DATA-TWINS, DATA-SPLIT, TABLE-EXHAUSTIVE |
| §5, P1–P6 | Six problem statements | TASK-PROBLEMS; P2 → FAULT-VARAM; P3 → TABLE-SAME-FUNCTION; P4 → READ-DECISION-LIST, READ-GRADE, READ-STRUCTURE, READ-POSITION, SOCKET-READER; P5 → SOCKET-HEALTHY; P6 → CHOOSE-BEST-OF-K |
| §6.1–§6.5 | Growth that keeps the function, and why it saves budget | GROW-SILENT-UNIT, GROW-NET2WIDER, GROW-NET2DEEPER, GROW-DEEPER-TANH |
| §7.1 | Edits as short programs; the projection edit | EDIT-PROGRAM, EDIT-PROJECT |
| §7.2–§7.3 | Four total gates and the spot check; a failed gate costs nothing | GATE-VALIDITY, GATE-SPOT-CHECK, ORACLE-FREE-GATES |
| §8.1–§8.4 | Noise, the false gain, offer times choice, width against depth | STAT-STANDARD-ERROR, STAT-OPTIMIZERS-CURSE, STAT-OFFER, STAT-WIDTH-DEPTH |
| §8.5 | The two controls for "it understood" | ARM-PLACEBO, ARM-RANDOM-SEARCH |
| §9.1–§9.3 | Weights as text, weights written by code, what written networks look like | TEXT-LENGTH, BUILD-RECIPE, SOCKET-RECIPE, COUNT-SIGNATURE |
| §9.4 | Rounding | COUNT-ROUNDING, BOUND-SAFE-DECISION, NUM-FLOAT |
| §10.2–§10.4 | One grammar, three decisions, the difference of two networks | TEXT-GRAMMAR, EDIT-PROGRAM, EDIT-DIFF |
| §11.1–§11.3 | The oracle as machinery; two modes of arithmetic | ORACLE-BUDGET, ORACLE-FREE-GATES, ORACLE-HOST, ORACLE-BATCH, ORACLE-RESCORE, NUM-RATIONAL, NUM-FLOAT |
| §12.1–§12.3 | Model-free arms, four gains, the healthy network | ARM-NO-EDIT, ARM-REFERENCE, ARM-PLACEBO, ARM-RANDOM-SEARCH, STAT-GAINS, SOCKET-HEALTHY |
| §13.2–§13.4 | The form of a reading, its two-part grade, two readers | READ-DECISION-LIST, READ-GRADE, READ-STRUCTURE, READ-POSITION, SYM-CANONICAL |
| §14.1–§14.3 | Arms, controls, success rules fixed in advance | PROTOCOL-RUN, ARM-MAJORITY, ARM-TRAINED, SOCKET-ZERO-FEEDBACK, SOCKET-BUDGETED, SYM-COPY, STAT-PREREGISTERED, TABLE-AGREEMENT |
| §14.4 | Predictions about programmers | not capabilities. PROTOCOL-RUN is how each one would be tested |
| §14.5 | Decisions not taken | §1.2 of this document takes them |
| §15.1 | The synthesis; two faults that are provably invisible | FAULT-INVISIBLE |
| §15.2 | One seed, the standard library only, exact arithmetic, no result typed in | SEED-STREAMS, NUM-RATIONAL, LEDGER-HASH-CHAIN, LEDGER-REPLAY; laws L2–L4 |

Every chapter of the notebook from §1 to §15 lands in at least one capability. The one exception is §14.4, which is a set of predictions about programmers; fastwsp provides the machinery to test them, not the predictions themselves.

### 7.2 Forty-six extensions

Each extension has no notebook section of its own. Each is derived from a stated anchor, and none adds a new kind of claim.

| Code | Extension | Derived from |
|---|---|---|
| NUM-INTERVAL | Outward-rounded intervals | NB §9.4 bounds the effect of rounding at one point; an interval carries the bound through a whole network |
| NUM-LOG2-FIXED | A binary logarithm by integers alone | NB §11.3's two modes of arithmetic: where a float's last bits would differ between platforms, a logarithm computed in integers gives the same bits everywhere, within one unit of the floor |
| NUM-COS-FIXED | A cosine by integers alone | NB §11.3, as NUM-LOG2-FIXED: the floor of the cosine in fixed point, exactly, by the integer square root |
| NET-REJECT-OPTION | A decision that may abstain | NB §1.1's decision, which abstains when the largest output does not lead by more than a margin, over every output or over those legal at the point |
| BUILD-SYMMETRIC | The symmetric-function compiler | NB §3.3 (parity is one symmetric function) and §3.6 (hinges make all of them) |
| BUILD-TRUTH-TABLE | The truth-table compiler | NB §3.2 (gates) and §13.3 (a lookup table is the size to beat) |
| BOUND-INTERVAL | Interval propagation | NB §9.4, taken from a point to a box |
| BOUND-LINEAR-RELAXATION | Linear relaxation | NB §9.4, tightened |
| BOUND-BRANCH-AND-BOUND | The complete bound | NB §4.1's exhaustive check, for domains too large to enumerate |
| BOUND-UNIT-STATUS | Unit status | NB §6.1: a unit that never fires is the dual of one that nobody hears |
| READ-GENERAL | The general reader | P4 for networks the compiler did not write (NB §15.2) |
| DATA-OBSERVED-TABLE | A table of observed points | NB §4.1's table, built from the points as they were seen rather than from a rule, with the best any lookup can do on them |
| DATA-COUNT-THEN-COMPILE | Teaching by counting, then compiling | NB §4.1's table, built as DATA-OBSERVED-TABLE builds it but from a stream, keeping the counts and never the points |
| DATA-TABLE-BYTES | A table and its parts as ledger fields | NB §4.1's table, written as NB §15.2 writes a ledger, so that a table, its parts and its names can be kept and read back exactly |
| TABLE-KEEP | What a fold keeps, declared | NB §4.3's three roles, which a fold's filter names, together with each item's form, outcome and class; the fold counts every item it discards |
| TABLE-SUPPORT | Where the given points lie | NB §4.1: a built table knows its answer everywhere; support says where the points given reach |
| GROW-SILENT-INPUT | An input nobody listens to | NB §6.1's silent unit, moved to the input side |
| SHRINK-DEAD, SHRINK-MERGE, SHRINK-SILENT, SHRINK-IDENTITY | Four ways to shrink | NB §6's four growth moves, run backwards |
| SHRINK-UNHEARD-INPUT | Removing an input nobody listens to | GROW-SILENT-INPUT, run backwards |
| ORACLE-RUN-BYTES | An arm's run as ledger fields | NB §12.2's run, written as NB §15.2 writes a ledger, so that its scores and networks can be kept and read back exactly |
| STAT-SELECTIVE | The measures of a classifier that may abstain | NB §8.1: its wins and losses go to the paired standard error |
| STAT-SELECTIVE-LEAN | The lean of a classifier that may abstain, and answers that never came | STAT-SELECTIVE, with each ask's lean kept and a fourth case for an answer that never came; NB §8.1's paired standard error takes its wins and losses under a declared order |
| REPAIR-VISIBLE, REPAIR-INVISIBLE, REPAIR-BY-READING | Three repair arms | P2 solved by structure; NB §13, takeaway 6 (a reading shows the fault); NB §12's arms as the bar |
| LEX-SPLIT | Sentences and words by fixed rules over delivered lists | NB §4.1's table, whose points come in as data: a text comes in as data too, and is cut by rules over lists the caller hands in, so the same text and lists always give the same pieces |
| LEX-PORTER | Suffix stripping by rules in Porter's notation | NB §4.1, as LEX-SPLIT: a word's stem is computed by rules handed in as a value, read strictly and named by its digest |
| LEX-HASHING | The hashing trick, and counts over a delivered vocabulary | NB §4.1, as LEX-SPLIT: tokens become exact counts, a table's input; the hash is the FNV-1a that SEED-STREAMS keys its streams with |
| LEX-TEXTTILING | TextTiling's block scores, in fixed point | NB §11.3, as NUM-COS-FIXED: the cosine of two blocks' term counts, given exactly by integers, so the same text scores the same on every platform |
| LEX-TEXTTILING-DEPTH | TextTiling's depths and boundaries, on any exact gap scores | NB §11.3 and §4.1: exact numbers in, exact decisions out; the standard deviation's cutoff is decided by comparing squares, so no square root is taken |
| VEC-INT8 | Vectors as int8 codes, with an exact similarity and its bound | NB §11.3, as NUM-COS-FIXED: vectors that arrive as data become whole numbers whose products are the same on every platform, and the bound says where their ranking is the vectors' own |
| RANK-BM25 | BM25 relevance in fixed point, from a collection folded by its counts | NB §11.3 and §8.1: a logarithm in integers gives every platform the same score, and a stated bound says where a ranking is the real one; the collection is a fold, as §6.20's tables are |
| DATA-NAIVE-BAYES | Multinomial naive Bayes, counted, then compiled to a network | DATA-COUNT-THEN-COMPILE: a model taught by counting and compiled into NB §1.1's network, so `decide` is its choice; NB §11.3 and §8.1, as RANK-BM25: a logarithm in integers gives every platform the same scores, and a stated lead decides the real posterior |
| REPAIR-PERCEPTRON | The perceptron, as edits from any one-layer linear network | REPAIR-VISIBLE's arms and NB §1.1's network: each mistake is an edit of NB §2's grammar, so learning from labelled points is a repair, and a network compiled by counting, such as DATA-NAIVE-BAYES's, can be repaired where it errs |
| REPAIR-WINNOW | Winnow, its weights exact, as a two-output network | REPAIR-PERCEPTRON's learning by mistakes, with multiplicative updates: its weights are exact powers of `α`, so NB §1.1's `decide` makes its choice at every input, a tie included |
| GRAPH-ROWS | Weighted rows, held exactly and compactly | NB §1.1's layers are rows of weights; here any graph's rows are whole weights, each edge's share of its row exact |
| GRAPH-PROPAGATE | A fixed number of propagation steps, every floor counted | NB §9.4 bounds the effect of rounding at one point; an iteration in integers counts every floor it takes, so each value is enclosed exactly |
| RANK-PAGERANK | Personalised PageRank's top k, its order proved | NB §9.4, as NUM-INTERVAL: the rounding of an iteration in doubles is bounded once in outward-rounded intervals, and the bound says which order is proved |
| BITS-SET | Sets as bitsets, counted exactly | NB §4.3 splits a table's points into parts by role; here any set of items below `n` is held as words, and the size of two sets' meeting is counted without building it |
| STAT-INFORMATION-GAIN | Information gain, chosen exactly, a tie given whole | NB §8.1 measures what a score says of items; here what an attribute's values say of the items' classes, in bits, held as a sum of `k · log₂ k` terms so that the largest is chosen exactly |
| RANK-PRECISION-AT-K | Precision after a document cut-off | NB §8.1 measures an accuracy over items scored right or wrong; here the relevant documents among a ranking's first `k`, over `k`, an exact fraction |
| RANK-AVERAGE-PRECISION | Average precision, exact where it fits and always enclosed | RANK-PRECISION-AT-K after each relevant document, summed: exact while its fraction fits `i128`, and always held, as NUM-INTERVAL holds a value, from each precision floored in fixed point and the floors counted |
| RANK-DCG | Cumulated gain, and discounted cumulated gain enclosed | NB §8.1's accuracy over graded gains, each discounted by its rank: the sums exact, each discount from NUM-LOG2-FIXED, summed in fixed point so that every platform gives the same interval |
| RANK-NDCG | Each rank's gains over the ideal's | RANK-DCG against the ideal ranking of a recall base the caller gives: an exact fraction at every rank, and a quotient of intervals rounded outward |
| STAT-MCNEMAR | The exact McNemar test, exact where it fits and always enclosed | NB §8.1 compares two arms by the paired standard error of their wins and losses; here the chance, under no difference, of a split of the discordant items at least as uneven as the one seen: a binomial tail, exact while its fraction fits `i128`, and always held as NUM-INTERVAL holds a value, its rounding bounded once |
| STAT-MCNEMAR-MID-P | The McNemar test's mid-p, exact where it fits and always enclosed | STAT-MCNEMAR less the chance of the count seen, or 1 less half of it when the counts are equal: the same tail, one subtraction more |
| LEX-PUNKT | Punkt's type stage: abbreviation types learnt from a text's counts | NB §4.1, as LEX-SPLIT: the abbreviations its full-stop rule takes as a delivered list, here learnt from the text's own counts by a likelihood ratio; its logarithms from NUM-LOG2-FIXED, the score held as NUM-INTERVAL holds a value, and a verdict given only where the interval clears the threshold |
| LEX-DUNNING | Dunning's log-likelihood ratio of two binomials, enclosed | NB §4.1, as LEX-PUNKT: the likelihood ratio of two counts, there with its hypotheses fixed, here as Dunning gives it for any two binomials; its logarithms from NUM-LOG2-FIXED, the ratio held as NUM-INTERVAL holds a value, and a threshold read only where the interval clears it |
| LEX-PUNKT-TOKEN | Punkt's token stage: each full stop decided from the token after it | NB §4.1, as LEX-PUNKT: the full stops a list of abbreviations leaves open, each decided from the token after it by the text's own counts; its two ties are LEX-DUNNING's ratio of a pair, taken only where the interval clears the threshold |
| ALIGN-EDIT | the fewest substitutions, deletions and insertions between two token sequences, with the script | NB §4.1, as LEX-SPLIT: the tokens a text is cut into, here two sequences of them compared token by token; the least number of edits by a table over the two, the script its witness, and the error rate a NUM-RATIONAL |
| ALIGN-DIFF | the longest common subsequence's length and a shortest script of deletions and insertions only | NB §4.1, as ALIGN-EDIT: the same table with no substitution, its kept tokens a longest common subsequence |
| LEX-FOLD-BYTES | The two Punkt folds as ledger fields | NB §4.1, as LEX-PUNKT and LEX-PUNKT-TOKEN: the counts those folds keep, written as NB §15.2 writes a ledger and DATA-TABLE-BYTES a table, so that a fold begun in one place is read and gone on with in another, to the digest of the fold made in one piece |
| GRAPH-ROWS-BYTES | Weighted rows as ledger fields | NB §1.1, as GRAPH-ROWS: the rows' whole weights, written as NB §15.2 writes a ledger, one row a node, so that rows built in one place are read back exactly in another |
| RANK-COLLECTION-BYTES | A collection's counts as ledger fields | NB §4.1, as RANK-BM25's collection: the counts it folds, written as NB §15.2 writes a ledger, so that a collection begun in one place is read, gone on with or merged in another, to the digest of the whole |
| SCAN-TRIE | A static table of names with shared prefixes | NB §4.3 splits a table's points into parts by role; here a set of byte strings is held as a tree whose nodes are their shared beginnings, so a name's number, a number's name and the longest name that begins a text are each one walk |
| SCAN-AHO-CORASICK | Every occurrence of every name in a text, in one pass | SCAN-TRIE's tree, with two links at each node: the text is read once, every name that ends at a byte is given, and a separate check holds each hit against the text and counts against a plain search |

### 7.3 What fastwsp deliberately leaves out

| Left out | Why |
|---|---|
| The predictions of NB §14.4 | They concern programmers, and fastwsp is never the programmer (L9) |
| The convolutional count of NB §1.2, and all other layer kinds | The core class is NB §1.1's feed-forward network; widening it would change every S score |
| A vocabulary or a language built into the crate, plotting, a model client, an array library, and running untrusted code | §1.2 |
| Fixing the numbers of one random draw | Seeded figures, such as the thresholds of D1, D2 and D6, the knots of D8, the splits and the simulations, come from fastwsp's generator (SEED). A claim about them is stated and checked as a claim that holds for every seed, never as the numbers of one draw (§9) |


### 7.4 Published methods

Each registry entry names the published method it computes and how fastwsp's relates to it (`method` and `relation`, with the departure as `relation.departure()`; in Python `method`, `relation` and `departure`).
- **A published method** is one whose source defines what the capability computes: an algorithm, a construction, a language or a measure. A practice of a study, such as how it ran its experiments, a figure a capability is checked against, or a fact it rests on, is credited (§5) and is not a method.
- **As published**: fastwsp computes the method as its source publishes it.
- **Extended**: fastwsp computes the method with a departure, named in the entry. This is unrelated to an extension of the notebook (§7.2), which is about the anchor.
- **fastwsp's own**: it computes no published method. Its credit, if any, names the practice, figure or fact it rests on.

The method's name is the one its source gives it, or, where the source names none, what the notebook says the capability is. Each departure is one the notebook, this document or the source states. These are the capabilities that compute a published method; the rest are fastwsp's own.

| Code | Published method | Relation | Departure | Credit |
|---|---|---|---|---|
| NUM-INTERVAL | interval arithmetic | as published |  | Young 1931; Sunaga 1958; Moore 1966 |
| NUM-LOG2-FIXED | the binary logarithm by repeated squaring | extended | a fixed number of squarings of a 62-bit fixed-point value, each truncated, so the result is never above the floor and at most one unit below it | Majithia & Levan 1973 |
| SEED-STREAMS | SplitMix, with the Mix13 finalizer and FNV-1a | extended | a stream is keyed by the seed and its name hashed with FNV-1a, in place of a split | Fowler, Noll & Vo 1991; Stafford 2011; Steele, Lea & Flood 2014 |
| NET-REJECT-OPTION | the decision to reject | extended | the margin is the gap between the two largest outputs, one of LeCun et al.'s three conditions, in place of Chow's fraction of the largest; a tie always abstains; the decision may be among the outputs legal at the point, and then the others count for nothing | Chow 1957; LeCun et al. 1990 |
| NET-SCALED | integer-arithmetic-only inference | extended | exact: nothing is quantized; each layer is scaled by the lcm of its denominators, relu's positive rescaling carrying the scale through, so whole numbers carry the rational network itself, and they run in f64 only where a bound over the domain proves that no sum or product is rounded | Jacob et al. 2018; Neyshabur, Salakhutdinov & Srebro 2015 |
| TEXT-GRAMMAR | the edit language of the car-policy replication | extended | fractions added, so a text is exact; a network is written in it from all zeros; one unreadable line refuses the whole text, where the source's parser skips it | Reini 2026 |
| EDIT-PROGRAM | the edit language of the car-policy replication | extended | fractions added, so an edit is exact | Reini 2026 |
| EDIT-PROJECT | a direction removed from a matrix's columns | extended | computed exactly as d d^T / (d^T d), so d need not have length 1 | Takehi, Teoh, Zhang & Khattab 2026 |
| LEX-PORTER | the Porter stemmer | extended | the suffix rules, their alphabet and the shortest word stemmed are a value the caller hands in, in Porter's notation; his English rules of 1980 are one such value | Lovins 1968; Porter 1980 |
| LEX-HASHING | feature hashing | extended | one 64-bit FNV-1a hash gives both the slot and the sign, where Weinberger and others use two | Fowler, Noll & Vo 1991; Weinberger et al. 2009 |
| LEX-TEXTTILING | TextTiling's lexical score by block comparison | extended | the cosine of the blocks' counts is exact in fixed point, by integers alone, and a gap whose block holds no term scores 0; the stop words and the terms are the caller's, as tokens left out and term indices | Hearst 1997 |
| LEX-TEXTTILING-DEPTH | TextTiling's smoothing, depth scores and cutoff | extended | on any exact gap scores, every step exact: a boundary is a gap the scores climb from on both sides (on its one side at an end), the cutoff s̄ − σ or s̄ − σ/2 is decided by comparing squares or is a fixed depth, and the spacing takes the deepest first, the earlier among equals | Hearst 1997 |
| LEX-PUNKT | Punkt's type-based classification of abbreviations | extended | the revised log-likelihood ratio and its three factors as printed, each score an interval that holds the real value, by the fixed-point binary logarithm with ln 2 and 1/e each between two adjacent doubles, the same on every platform; the verdict against the threshold is proved, or given as undecided where the interval holds the threshold; a token's core runs from its first alphanumeric character to its last with the full stops directly after, the full stop being the splitter's first terminator, which is the crate's reading where the paper takes tokens as given, and the counts of any other tokens are taken as counts; the alternative probability and the threshold are the paper's 99/100 and 3/10 or the caller's; the learnt list joins a splitter's delivered one; the counts are a fold that merges | Kiss & Strunk 2006 |
| LEX-DUNNING | the log-likelihood ratio of two binomials | extended | −2 log λ as an interval of doubles that holds the real value, by the fixed-point binary logarithm with ln 2 between two adjacent doubles, the same on every platform, and exactly 0 where the two proportions are equal; which proportion is the larger is given exactly, by whole numbers, since the ratio is as large either way; a threshold is read only where the interval's ends clear it; a pair of words is taken by the four counts Kiss & Strunk write, the pair's, each word's and the tokens', mapped onto the two binomials, the second word after the first against it after any other token, and their one-sidedness condition is that ordering; refused where a quotient of two proportions passes i128, which counts below 2^63 never do | Dunning 1993; Kiss & Strunk 2006 |
| LEX-PUNKT-TOKEN | Punkt's token-based classification of full stops | extended | the counts and the four facts the orthographic heuristic reads are exact; a collocation and a frequent sentence starter are each tied by the enclosed log-likelihood ratio of a pair, taken only where its interval clears the threshold, and a ratio whose interval holds its threshold is counted and not taken; every mark names the heuristic that set it; a pair is counted wherever its two types meet, a token after a question mark is in doubt, and an ellipsis standing alone is tagged, which are the crate's readings where the paper takes tokens as given; the thresholds are the paper's 7.88 and 30 or the caller's, and numbers are treated as possible ordinals or not; the abbreviations are a list handed in, the type stage's or another; the counts are a fold that merges | Kiss & Strunk 2006 |
| VEC-INT8 | absmax quantization into [-127, 127], a scale a vector | extended | the scale is the least 24-bit dyadic number that holds the peak, so the codes, the similarity and its bound are exact numbers, the same on every platform | Dettmers et al. 2022 |
| LP-SIMPLEX | the simplex method | extended | two phases as Dantzig 1963 sets them out and the pivot by Bland's Rule I, solved on the dual in exact rationals, every answer, optimal, unbounded or infeasible, given with its certificate | Dantzig 1951; Dantzig 1963; Bland 1977 |
| LP-STRICT | the theorems of the alternative for linear rows, as the account in his §6-4 states them, which is not their origin | extended | rows marked strict are decided with the rest by one linear program in exact rationals that widens a common gap; the answer is a point with its gap, or multipliers that combine the rows to 0 ≤ a negative number or to 0 < 0, and a checker reads it against the rows alone | Dantzig 1963 |
| GRAPH-PROPAGATE | the iteration that computes PageRank | extended | a fixed number of steps from the restart distribution v, in integers at 2^62: each split by d, each share and the restart floored and every floor counted, so each value lies exactly in [lower, lower + slack]; a row of no weight passes nothing on, where the draft re-injects the lost mass through E | Page, Brin, Motwani & Winograd 1998; Haveliwala 2002 |
| ALIGN-EDIT | the table of the string-to-string correction problem | extended | every substitution, deletion and insertion costs 1, where Wagner and Fischer's abstract speaks of the least cost of a sequence of edits; the table is derived in the design and proved by an exhaustive comparison, the paper being known by its abstract; tokens are compared whole and never hashed; of several least scripts the one read back from the end of the table, a kept token before a substitution before a deletion before an insertion; a script is checked against the two sequences in one pass, which proves its cost is reached, and that none is cheaper is shown by a second method's agreement; the work is the product of the two lengths, refused past a stated product | Wagner & Fischer 1974 |
| ALIGN-DIFF | the table of the string-to-string correction problem | extended | no substitution, which is the same table with a substitution priced as a deletion and an insertion; the script says so in its kind, and its cost is the two lengths less twice the common length; the script is held in the product of the two lengths, refused past a stated product | Wagner & Fischer 1974 |
| SPAN-UNITS | the encoding forms UTF-8 and UTF-16 | extended | no text is encoded or decoded: the three counts of a well-formed text are read from the lead byte of each character, kept at a sparse set of marks, and an offset inside a character is refused with the two boundaries beside it | Hoffman & Yergeau 2000; Yergeau 2003 |
| SCAN-TRIE | the trie | extended | built here from its definition, a tree of the names in which those that begin alike share nodes, as the dictionary entry read gives it; the papers that entry lists, de la Briandais 1959 and Fredkin 1960, are not yet read: static, made once from all its names; a name is marked at the node where it ends, with no leaf beside it; the names numbered in increasing byte order; the longest name that begins a text; canonical bytes with a digest, each name written as the count of bytes it shares with the name before and the rest; refused past a stated number of nodes | Black 2019 |
| SCAN-AHO-CORASICK | Aho and Corasick's pattern matching machine | extended | built here from the definition and proved against a plain search, the body of the paper not yet read: the names' tree with, at each node, a link to the longest proper suffix that is a node and a link to the nearest such suffix that is a name, so that every name ending at a position is given, those inside longer ones included; a boundary rule read from a class of bytes handed in; the state carried across chunks as bytes with a digest; each scan under a budget of hits; a separate checker compares each hit with the text and counts against a plain search | Aho & Corasick 1975 |
| COUNT-SIGNATURE | the share of exact zeros and the number of distinct values | as published |  | Lindholz et al. 2026 |
| SYM-PERMUTE | the permutation of a hidden layer's units | as published |  | Hecht-Nielsen 1990; Chen, Lu & Hecht-Nielsen 1993 |
| SYM-RESCALE | the positive rescaling of a ReLU unit | as published |  | Neyshabur, Salakhutdinov & Srebro 2015; Dinh, Pascanu, Bengio & Bengio 2017 |
| SYM-SIGN-FLIP | the sign flip of a tanh unit | as published |  | Sussmann 1992; Chen, Lu & Hecht-Nielsen 1993 |
| SYM-CANONICAL | a representative of the copies in a fundamental domain | extended | the representative is chosen by fastwsp's rule: each unit normalized for its activation, then the units ordered by their rows | Chen, Lu & Hecht-Nielsen 1993; Rüger & Ossen 1997 |
| TABLE-KEEP | the k-reduced bag, Misra and Gries's algorithm (3) | extended | k + 1 for their k, as one policy a fold may declare | Misra & Gries 1982; Agarwal et al. 2012 |
| BUILD-STEP | the step construction | as published |  | Gross 2026 |
| BUILD-MCCULLOCH-PITTS | threshold units for conjunction, disjunction and negation | extended | written with ReLU; NOT as a negative weight and a bias, the later relative form of their absolute inhibition | McCulloch & Pitts 1943; Minsky & Papert 1969 |
| BUILD-PARITY | the staircase solution for parity | extended | written down exactly, where theirs was found by learning | Rumelhart, Hinton & Williams 1986 |
| BUILD-DECISION-LIST | the decision list | extended | its tests are conjunctions of comparisons of integer features, not of Boolean literals, and it is compiled into a network | Rivest 1987 |
| BUILD-PIECEWISE | a piecewise-linear function as a two-layer ReLU network | as published |  | Wang & Sun 2005; Arora, Basu, Mianjy & Mukherjee 2018 |
| GROW-NET2WIDER | Net2WiderNet | as published |  | Chen, Goodfellow & Shlens 2015 |
| GROW-NET2DEEPER | Net2DeeperNet | extended | a paired form, x = relu(x) - relu(-x), makes it exact after any layer | Chen, Goodfellow & Shlens 2015 |
| DATA-TWINS | relabelled outputs as a test | extended | a feature twin added, which exchanges two input columns | Ahmed 2026 |
| DATA-NAIVE-BAYES | the multinomial event model with the Laplacean prior | extended | labelled documents only, so each P(c|d) is 0 or 1; the logarithm in base 2 by log2_fixed at 2^f, so a class's score lies within 2(1 + n) units below the real one for a document of n tokens in the vocabulary, and the choice by the scores, a tie to the lowest class, is the exact posterior's largest where it leads by 2(1 + n), in any base; compiled into a one-layer linear network read by decide; a token outside the vocabulary is counted aside and adds nothing to a score; a class with no documents is refused, where eq. 7 would never choose it; the counts are a fold | McCallum & Nigam 1998 |
| FAULT-VARAM | four planted faults | extended | on a feed-forward network: a first-layer unit in place of a spatial filter, and two input columns in place of the left and right electrodes | Varam, Aminosharieh Najafi & Atienza 2026 |
| BOUND-INTERVAL | interval bound propagation | extended | exact rational endpoints, never rounded | Moore 1966; Gowal et al. 2018 |
| BOUND-LINEAR-RELAXATION | DeepPoly | extended | exact rational bounds, each layer's intersected with the interval step, so never looser than intervals | Weng et al. 2018; Wong & Kolter 2018; Zhang et al. 2018; Singh et al. 2019 |
| BOUND-BRANCH-AND-BOUND | branch and bound | extended | every ReLU unit decided in a fixed order, each leaf an exact rational linear program, and the maximum certified | Land & Doig 1960; Bunel et al. 2018 |
| BOUND-UNIT-STATUS | stably active, stably inactive and unstable units | as published |  | Katz et al. 2017; Tjeng, Xiao & Tedrake 2019 |
| READ-DECISION-LIST | the decision list | extended | its tests are conjunctions of comparisons of integer features, not of Boolean literals | Rivest 1987 |
| SHRINK-MERGE | Net2WiderNet | extended | run backwards: two units with proportional rows merge into one | Chen, Goodfellow & Shlens 2015, run backwards |
| SHRINK-IDENTITY | Net2DeeperNet | extended | run backwards: an identity layer is removed | Chen, Goodfellow & Shlens 2015, run backwards |
| STAT-OPTIMIZERS-CURSE | the optimizer's curse | extended | measured, not corrected: simulated from the seed for k candidates of equal quality, with the bound sqrt(2 ln k) SE | Smith & Winkler 2006 |
| STAT-SELECTIVE | coverage and risk | extended | two classifiers compared item by item, right beating asked and asked beating wrong, under the paired standard error | Chow 1970; El-Yaniv & Wiener 2010 |
| STAT-SELECTIVE-LEAN | coverage and risk, with the class each rejection turned down | extended | a fourth case, nothing: an answer that never came, which neither source has | Chow 1957; Chow 1970; LeCun et al. 1990; El-Yaniv & Wiener 2010 |
| STAT-TWO-WAY-ANOVA | the analysis of variance into more than two portions | extended | the ratio of each mean square to the remainder's given exactly, where Fisher takes z, half its natural logarithm, against his table; no ratio where the remainder is 0; folded a row at a time over running sums, so its memory is in the columns; fewer than two rows or two columns refused | Fisher 1925 |
| STAT-PERMUTATION-TEST | the permutation p-value (b + 1)/(m + 1) | extended | arrangements within blocks: every one but the identity where they number at most the draws, the p-value then exact, else drawn with replacement, each dealt alone from a named seed stream; the caller computes each statistic and is never called; the larger statistic is the more extreme and a tie counts; arrangements are counted, not distinct values | Phipson & Smyth 2010 |
| STAT-COHEN-KAPPA | the coefficient of agreement kappa | extended | the coefficient alone, exact, with the shares it rests on, folded an item at a time over each coder's count of each category; no standard error or test; where both coders put every item in one category it is 0/0, and refused | Cohen 1960; Artstein & Poesio 2008 |
| STAT-SCOTT-PI | the index pi | extended | the coefficient alone, exact, with the shares it rests on, folded an item at a time over each coder's count of each category; no standard error or test; where both coders put every item in one category it is 0/0, and refused | Scott 1955; Artstein & Poesio 2008 |
| STAT-PK | the error metric Pk | extended | exact, as shares of whole counts; the probe's length k is the caller's, where Pevzner & Hearst take half the mean reference segment and give no rounding; counted from change to change, so the cost is in the boundaries, not the units; the same counts either way round | Pevzner & Hearst 2002 |
| STAT-WINDOWDIFF | WindowDiff | extended | exact, as shares of whole counts; the probe's length k is the caller's, where Pevzner & Hearst take half the mean reference segment and give no rounding; counted from change to change, so the cost is in the boundaries, not the units; the same counts either way round | Pevzner & Hearst 2002 |
| STAT-INFORMATION-GAIN | ID3's information gain | extended | over any number of classes by Shannon's entropy, where Quinlan's §4 takes two; N · gain held exactly as a sum of k · log₂ k terms, so two gains compare exactly, in fixed point where that settles it, else over a coprime base of the counts, else by multiplying out whole numbers of at most 2^20 bits, and refused beyond; a gain of 0 is known as 0 and never chosen; a tie is given whole; the choice is also a fold that holds only the best gain; the values in bits are enclosures; the split of each item its own class is his §7 split information IV(A) | Shannon 1948; Quinlan 1986 |
| STAT-MCNEMAR | the exact conditional McNemar test | extended | two-sided, twice the smaller binomial tail and at most 1, from the wins and losses the paired comparisons count; the exact fraction where it and the binomials summed to it fit 128 bits, and always an interval of doubles, from a walk in doubles whose rounding is bounded by γ and widened once at the end; refused past 2^28 steps of the walk | Fagerland, Lydersen & Laake 2013 |
| STAT-MCNEMAR-MID-P | the McNemar mid-p test | extended | the exact p less the chance of the count seen, or 1 less half of it when the counts are equal, so 1/2 with no discordant pair, as their eq. 6 gives; given with the exact p by one function; the exact fraction where it fits 128 bits, and always an interval of doubles from the same walk; refused past 2^28 steps of the walk | Fagerland, Lydersen & Laake 2013 |
| RANK-BM25 | BM25 with the weight of no relevance information | extended | eq. 3.15 as printed, without (k1 + 1), summed over the query's terms, a repeated one again; the logarithm is in base 2 by log2_fixed and each term's weight floored at 2^f, so a score lies within 3 units a query term below the real one and a lead of that much orders the real scores in any base; a term the document lacks adds 0; a collection of no terms is refused where k1·b > 0; the collection is a fold of its counts; rank orders documents by their scores, highest first, a tie to the lower index, and keeps as many as asked | Robertson & Zaragoza 2009 |
| RANK-PAGERANK | personalized PageRank | extended | an edge's share is its weight over its row's total, not one over the row's length; a row of no weight passes nothing on, with no self-link and nothing re-injected, so the ranks sum to at most 1; iterated in doubles from v until the order of the top k is proved, a step no longer falls, or max_steps are taken, the bound ‖r‖₁/(1 − d) then computed in outward-rounded intervals for the exact shares and d; neighbours not apart by twice that radius are given as one group, so an exact tie is never broken | Page, Brin, Motwani & Winograd 1998; Brin & Page 1998; Haveliwala 2002 |
| RANK-PRECISION-AT-K | precision at a document cut-off | extended | a document is relevant when its gain is above 0, and places past a ranking shorter than k hold none, so the share is always over k; an exact fraction | Harman 1994; NIST 2007 |
| RANK-AVERAGE-PRECISION | non-interpolated average precision | extended | one sum over two denominators: the relevant retrieved when no recall base is given, as Harman 1994 gives it, and all R relevant when it is, as the TREC appendix does; the exact fraction where the sum fits 128 bits, and always an interval of doubles that holds it, from each precision taken in fixed point at 2^s, s = 125 less the bits of the relevant count, floored and the floors counted; a document is relevant when its gain is above 0 | Harman 1994; NIST 2007 |
| RANK-DCG | cumulated gain and discounted cumulated gain | extended | the discount of their 2002 paper, ranks below the base undiscounted, which at base 2 is their 2000 rule; the base a whole number of at least 2; the cumulated gain exact, and the discounted one an interval at every rank from a fixed-point sum at 2^s, s from 62 down only as the sum needs, a term at a power of the base exact and any other between ends from log2_fixed at 48 places | Järvelin & Kekäläinen 2000; Järvelin & Kekäläinen 2002 |
| RANK-NDCG | normalized cumulated gain and normalized discounted cumulated gain | extended | the ideal vector is the caller's recall base, its gains highest first then zeros, to the ranking's length; the normalized cumulated gain an exact fraction at every rank, and the discounted one an interval holding the quotient of the two discounted vectors; refused when the recall base holds no gain above 0 | Järvelin & Kekäläinen 2002 |
| LEDGER-HASH-CHAIN | the linking scheme | extended | no time-stamping service and no signature: each record of an append-only ledger carries the hash of the one before | Haber & Stornetta 1991 |
| ARM-RANDOM-SEARCH | random search | as published |  | Anderson 1953; Brooks 1958 |
| REPAIR-PERCEPTRON | the perceptron variant of Figure 2 and the averaged parameters of section 2.5 | extended | on one linear layer, each class's row and bias its features, from any start where the paper starts from 0, so it repairs a network such as naive Bayes's; a tie, which the paper leaves open, goes to the lowest class, as decide's, and counts as a mistake; the weights exact rationals, Overflow past i128; a pass with no mistake ends the run where the paper runs a fixed number; no points or no passes refused; gives the edit from the start and every mistake; the averaged parameters are the exact mean over every point of every pass, a run that ends early holding its last weights through the passes it does not run, Overflow where the points times the passes pass 2^64 | Collins 2002 |
| REPAIR-WINNOW | WINNOW1 and WINNOW2 | extended | the weights exact rationals, Overflow past i128; a sum equal to θ, which the paper leaves open, chooses 0, as its proofs take it; θ any exact number, the bounds holding where their conditions do; the points taken in passes where the paper learns online, a pass with no mistake ending the run; compiled into one linear layer of two outputs [0, s − θ], read by decide; gives the edit from the weights all 1 and every mistake | Littlestone 1988 |

---

## 8. The road to 1.0

Every capability in the index is implemented, every notebook check is green, and each is proven in Rust beside the crate (§0, §9.1). Every wheel platform gives the same results, and each release gives what the one before it gave (§9.3). The surface is settled: Rust, Python and JavaScript carry the same names, a programmer may answer asynchronously, no open question touches a name or a type (§10), and each capability is scored on its code (§4.4) and has been scored a second time, independently (§4.5). What stands between that and 1.0.0 is the freeze. Each release below has one objective and is done when its test is met. A release that ships takes its row out of this table. Until then a release only adds and fixes.

| Release | Objective | Done when |
|---|---|---|
| **1.0.0** | **The API frozen.** | The release before it, unchanged or with fixes only. Each fix after it is a patch: 1.0.1, 1.0.2 and so on. |

**Until 1.0.0,** a release that changes the API is a new minor version: 0.4.0, 0.5.0 and so on. A patch release such as 0.2.1 adds and fixes, and removes or renames nothing. From 1.0.0 on, only a major release changes the API.

**What a freeze would lock in was changed first, in 0.8.0.** The 0.7 number was not used.
- **One form of `digest`.** `digest()` is a method on every record and fold, and on a success rule, in all three languages.
- **Room to grow.** In Rust, the records and open enums that may gain a field or a variant are `#[non_exhaustive]`: `host::protocol::Record` and `Judgement`, `host::task::Reply`, `make::fault::Fault`, `measure::ledger::Record`, and `measure::stat::Gains`, `Selective`, `SelectiveLean` and `SelectiveLeanPaired`. Code outside the crate reads their fields and matches them with a wildcard arm, so a later release may add to them without breaking it.
- **Exhaustive by design.** The closed sets stay exhaustive, among them `Mode`, `Stratum`, `PairOrder` and `Band`, and so does `measure::stat::Reply`, the reject option's three outcomes (answer, ask, nothing). The types callers write as literals also stay exhaustive: `Rule`, `Comparison`, `Written` and `Certificate`.

**Each release is a normal release of the pipeline:**
1. Each change writes what it changes for code that uses fastwsp under `## Unreleased` in `CHANGELOG.md`. `python tools/bump.py <version>` moves every crate, every lockfile and the npm package, and names that section after the version; it refuses a version with no Unreleased section.
2. Commit, and push the commit to `main`. The check gates it, then builds, tests and attests the wheels, the sdist and the npm package (§9.3).
3. When the check is green, run the release by hand on `main`: the dry run finds the check's files and verifies them, and publishes nothing.
4. Tag the commit. The release publishes the files the check built, unchanged (§9.3).

---

## 9. Conformance and CI

### 9.1 Tests inside each library

| Where | What it holds |
|---|---|
| `lib/rust/src/error.rs` | `Error::NAMES` lists every variant once, in order; every error has a message. |
| `lib/rust/tests/registry.rs` | The index: codes unique and well formed; each code names its module, and the module its stratum; module names unique; anchors are sections or problem statements; CDS is the sum of its parts and the bands partition it; a method is named exactly when the capability is not fastwsp's own, an extended one names its departure, and every named method is credited; **the figures this document publishes**: the number of capabilities, their number by guarantee, the extensions, the methods as published, extended and fastwsp's own, the mean, the bands, and each stratum's count and mean; exactly the capabilities the test lists claim to be implemented. |
| `lib/rust/tests/architecture.rs` | The shape: `src/` holds the root files and one folder per stratum; each folder holds exactly its modules; a stratum uses only the strata before it; each module names exactly its capabilities; unsafe code is forbidden (L11); the manifest declares no dependency (L2). |
| `lib/rust/src/lib.rs` | The front page's examples, where to start and one from each stratum, and the README's Rust example compile and run as doctests. |
| each capability's entry item | Its example compiles and runs as a doctest (below). |
| `lib/rust/tests/nb01_count.rs` … `nb15_ledger.rs` | **The 165 checks.** Each test is named after the claim it ports, for example `the_two_invisible_faults_leave_exactly_the_same_numbers`. A claim that quotes a seed-free figure must match it exactly: the edit sizes 2, 1, 6 and 8; the 57 weights of D5; 576 reorderings of a 3-4-4-2 network; a 19-rule limit under 10⁶. A claim about seeded figures must hold as a claim. The notebook holds each group's checks as cells, next to the law each one confirms (§9.2). |
| `lib/rust/tests/seeds.rs` | Every seed-dependent claim under seeds 0 … 99. NB §15.2 asks that a seeded claim hold for every seed; this test is that sweep, inside the gate. A check that names `SEED-STREAMS` is ported as a function of the seed, which its test runs under the notebook's seed; `seeds.rs` runs each such function under every seed. `cargo test` leaves it out; the gate runs it under the `sweep` profile, optimised, with a test build's overflow checks and debug assertions kept on. It runs one thread a core, but one thread in all under musl, whose allocator takes one lock for every thread: there the sweep took 1100 s on four threads and 216 s on one. |
| `lib/rust/tests/identity.rs` | **The identity run**: P1 on D5 with two arms over four repeats, in exact mode, under one seed. It prints `identity <digest>`, the SHA-256 of the record's bytes, and requires only that the run is one run: written twice it writes the same bytes, read back it writes them again, and each replays the other. It also scales D5's reference to whole weights (NET-SCALED, §6.2) and requires its `f64` path to give the exact outputs at all 512 points, so a platform whose floats round otherwise fails it. No digest is typed into the repository; CI requires every platform's to be equal (§9.3). `cargo test` leaves it out; the gate runs it here and as `wasm32-wasip1` under `tools/wasi.mjs` and requires the two to agree. |
| `lib/rust/tests/timing.rs` | **The timing run** (§9.5): the workload, `workload/mod.rs`, timed in Rust, printing a line a kind of weight with its exact sum. Nothing judges its times; it has no test harness, and `cargo test` leaves it out. |
| `lib/rust/tests/memory.rs` | **The memory run** (§9.6): the cases measured in Rust, printing a line a case with the most bytes the core allocated at once during it and the bytes its result holds, counted by the test's own global allocator. It has no test harness, and `cargo test` leaves it out. |
| `lib/rust/tests/refusals.rs` | Every variant of `Error` is returned by a public function (L5). One test for each variant holds a refusal to its exact error, fields included; one more holds the refusals to `Error::NAMES`, so a variant without a refusal fails it. |
| `lib/rust/tests/folds.rs` | **The fold law** (§6.20): every fold of the crate, under every policy it takes, over every cut of a seeded stream in three: identity, associativity, commutation and one pass for every item and only what matches; the same in order for the last w, with a cut where the order matters; identity and commutation for the k commonest, with a cut where a merge is not one pass. The public API only. |
| `lib/rust/tests/scaled.rs` | **The scaled network held** (NET-SCALED, §6.2): at every point of D1 to D8 under seeds 0 … 99, 1,049 points a seed, and of the timing run's five networks, 1,000 points each, the network scaled to whole weights has a bound below $2^{53}$, gives $C$ times the outputs, and its `f64` path gives the exact outputs. |
| each module | Unit tests: each capability's law, its refusals, and a round trip where one exists (L8). |

**Examples.** Each capability's first entry item carries a runnable example, which shows the capability at work and asserts what it returns. **Each of the 148 capabilities carries a runnable example** on its first entry item, a doctest that `cargo test` runs. None is declared without one. `tests/test_rustdoc.py` counts them from the source. A capability without one must be named in `tools/cds.py`'s `NO_EXAMPLE`, with its reason, and the test refuses one named there that has gained an example, so the list only shrinks. Every example on an item, a capability's or any other, stands under an `# Example` heading, so a reader that finds an item's example by its heading finds them all; the test refuses one that does not.

**Group sizes.** Group nbNN ports the checks of NB chapter NN: count 13, symmetry 9, vocabulary 18, datasets 17 + 9 = 26, faults 7, growth 12, gates 10, measurement 9, cost 8, text 9, oracle 8, arms 13, reading 14, protocol 7, ledger 2. That makes 165, the number the notebook's last cell prints.

### 9.2 Tests across the libraries

`tests/` holds what spans the languages. These tests run against the built package, never a source tree: locally in the project's virtualenv (`tools/gate.sh`), and in CI against the installed wheel on each of the seven wheel platforms (§9.3). Both are release builds, and `test_layout.py` requires it. `test_js.mjs`, and each `test_js_<module>.mjs` a module adds, runs in Node against the npm package installed from its tarball (`tools/npm.sh`, which copies and runs every `tests/test_js*.mjs`). `tests/test_spec.py` holds this list to the files of `tests/`, one entry each.

**The quick lane.** `tools/lane.sh <module>` answers in minutes whether one module holds, in any checkout or worktree of the repository, where `tools/gate.sh` is the whole gate. Its steps, each timed: for `lib/rust`, fmt, clippy with warnings denied, the module's tests, the registry test and the module's doc tests; the dependency laws (`tools/deps.py check`); for `lib/python`, fmt and clippy, then a release wheel built from that tree by `maturin build` and installed into a virtualenv of the tree, and with that Python the README's generated index (`tools/cds.py`), `tests/test_<module>.py` and the tests every release is held to (`test_layout.py`, `test_stubs.py`, `test_index.py`, `test_deps.py`, `test_docs.py`, `test_spec.py`, `test_readme.py`, `test_rustdoc.py`, `test_notebook.py`, `test_regress.py`); for `lib/js`, fmt and clippy, then the npm package built and packed from that tree and `tests/test_js_<module>.mjs` run against it (`tools/npm.sh --only`). `--rust` stops after the dependency laws, `--no-js` leaves the npm package out, and `--all` runs every test rather than the module's, and for the core also clippy on the test targets `--all-targets` leaves out, the documentation with warnings denied and the memory run. A module with no test of its own in `lib/rust` fails the plain lane, where a filter that names no test would otherwise pass. Everything it builds stays in the tree: the wheel and the virtualenv under `.lane/`, which git ignores, and the npm package in `lib/js/`. It never builds into the virtualenv the gate uses, so the trees of one clone do not disturb each other. The tools that render from the built crate (`tools/cds.py`, `tools/stubs.py`, `tools/notebook.py`) are run with the lane's own Python, `.lane/venv/bin/python`, to rewrite what a change makes stale: it reads that tree's build. Its last line is `lane: green`, or names the step that failed. `test_layout.py` holds it to that.

**The carrier and the surface.**
- `test_carrier.py` (L1): every Python file is a docstring, imports from `fastwsp._fastwsp` and `__all__`, and exports exactly what it imports. Every name resolves. No public name is a Python keyword, none but a method is a builtin, and no stratum star-exports a standard-library name.
- `test_stubs.py`: every module of the package, in the source and as installed, has a stub beside it, and the package the `py.typed` marker. Each stub is what `tools/stubs.py` writes, whose table states the type of each value the binding builds by hand and of nothing else; it declares exactly what its module exports, and each class it imports from the package is one its module exports.
- `test_refusals.py` (L13): every error variant reaches Python with its fields. A number given where a whole number is meant is read as one, or refused as `OutsideDomain` or `Overflow`; a float given for an exact number is `InexactRefused`. None of them is a builtin error.
- `test_layout.py`: the shape of the packages, and the guards that keep every name tested.
  - Shape: the binary module is a release build, as every wheel CI tests and publishes is, since a debug build gives the same results several times slower; each stratum holds the same modules in both languages; the package root holds only its strata, two modules, their stubs and the `py.typed` marker; each Python module names exactly its capabilities; every crate and the npm package carry one version; the registry reads the same from Python; every Rust error is a Python exception of the same name (L13); a release builds nothing, and publishes the files its commit's check built, each verified against the attestation of the job that built it (§9.3); a release refuses a version without its changelog entry, and `tools/bump.py` names the Unreleased section after the version it sets, refusing when there is none.
  - JavaScript: each name the npm package places is a Python name of the same module in camelCase, and its types declare the same names. The package carries every Python name, a record a module gives as a type its declarations name, so a name new to Python lands in npm in the same change. Each class has every attribute of its Python class, and its settings object every keyword setting of its Python constructor, after the same number of arguments. Each placed name is named by a Node test in `test_js.mjs`, called or checked as a result's class.
  - Python: each Python name is named by a test in `tests/`, imported from its module or reached as `<module>.<name>`.
  - Rust: each public function of the crate is called by a Rust test, in `lib/rust/tests` or in its file's own test module, by name or by a path passed as a value.
  - Guard 5 (L14): no public signature in `lib/rust/src` takes a closure or a trait object through which the core would call the caller (`Network::map`'s pure function excepted), and nothing in it starts a thread.

**The documents.**
- `test_readme.py`: the README is one text in four places. Each of its two Python examples, a network read and edited and a repair posed to a programmer through a socket, prints what it says. Its index section is what `tools/cds.py` renders from the crate and `lib/js/js/api.js`.
- `test_spec.py`: this document quotes every generated block verbatim and names every capability, and this list names every file of `tests/`.
- `test_docs.py`: the changelog holds an Unreleased section only at its top and each version once, newest first, and the entry of the version the packages carry unless an Unreleased section is being written above it. Every link from the documents into the repository, relative or by its GitHub URL, names a file that is here, and a heading there when it names one. Every capability code they name exists; every name and year in a capability's credit appears in ATTRIBUTIONS.md; nothing points outside the repository.
- `test_rustdoc.py`: the crate's two generated pages, `lib/rust/doc/index.md` and `levels.md`, are what `tools/cds.py --rustdoc` renders from the crate, and each is included where it belongs. Each code on the front page links to its entry item, through its module where the item needs a feature. Each capability's first entry item carries a runnable example, or is declared without one with its reason, and a declared capability that has gained one is refused. Every example on an item stands under an `# Example` heading.
- `test_index.py`: CAPABILITIES.csv's index columns are what `tools/cds.py --csv` renders from the crate, and its second scoring's columns are carried from the file. Each capability names a method exactly when it is not fastwsp's own, and a departure exactly when it is extended.
- `test_deps.py`: every public function, type and constant of the crate has an owner (T0), no capability reaches one of a later stratum (T1), no capabilities rest on one another (T2), and each capability's code reaches exactly what it declares it rests on or carries, less what it rests on and re-derives (T6), as `tools/deps.py` measures them (§5, §5.9). On small cores, each planted with one fault, it finds the item no capability names, the name that is no item of its module, the reach into a later stratum, a reach declared neither way, a carry the code does not make and a loop of resting on; it tells a call from a type only, and finds the strongly connected components as Tarjan finds them (SIAM J. Comput. 1(2), 1972, §4), on a chain of 50,000 without deep recursion.
- `test_notebook.py`: the notebook's stored outputs are what a fresh run prints, and it holds each group's checks in the registry's number. Each check imports only the entries of the capabilities it names, from their own modules. Each group is ported to Rust in `lib/rust/tests/<group>.rs`, with one test for each of its checks, in order, under a doc comment that states the check's claim word for word, and no two ported checks share a name. The scaffold notebook's stored outputs are what a fresh run prints, and each of its laws ran, green exactly when fastwsp implements the capabilities it names. Each law imports only the entries of those capabilities, and names a test that the file it names holds. Its exceptions to the composition laws, readings included, are the ones `lib/rust/tests/registry.rs` names.

**The strata, through Python.**
- `test_ground.py`: an interval of doubles holds its exact value; the float error bound is 0 where every value is a double, and refuses tanh; a seed's stream draws the same every time; an edit is the difference and applies whole; a projection removes a direction exactly; the gates name what fails; the spot check names each case got wrong; a network scaled to whole weights gives $C$ times the outputs, and floats the exact ones, at every point of D1 to D8 under seeds 0 … 99 and of the timing run's five networks, and its bound refuses the float path where a double could round. int8 codes are checked against their definition with Fractions at every exponent a double has: the least scale that holds the peak, each code rounded half to even, and the similarity within its bound of the exact dot product. A rational's, a network's and an edit's text read back at both ends of `i128`, and a number past either end is refused. Random networks whose layers are saturated, wider than 64 units, keyed alike or valued at the ends of `i128`, and one drawn from 160,000 pairs, have the digests 0.8.6 gave them, every unit of a layer distinct; a layer past what twelve values give is refused with their exact count.
- `test_law.py`: the parameter count is the weights and biases, past 64 bits too; an edit's size and share, the signature, the compiled size and the rounding shift; a symmetric copy, a permutation and a positive rescaling keep the function, with the digests the npm package pins, and a move that would change a relu function is refused; a table lists every point, the majority floor is the commonest label's share, and two networks are the same function only where every output agrees.
- `test_make.py`: a recipe has one canonical text, and a name outside the set or a malformed text is refused with its kind. The leaves build their functions' networks, D5's reference weight for weight, and a composition computes what it claims. Each construction computes its truth table, step, priority, curve or rule list at every input it is shown, with the texts the npm package pins. A near-identity layer keeps every decision of D5 in float mode; every draw of D2 is checked; a fault is invisible exactly when it moves the same numbers. Naive Bayes's fold counts and merges in any order and split; every score is its definition computed with `Fraction` and within 2(1 + n) units below the real sum, its logarithms to sixty digits; the network gives the scores, and a class `decide_or_abstain` answers at the margin 2n + 1 has the largest real posterior.
- `test_know.py`:
  - Bounds: intervals and linear bounds are exact on N0; a decision is safe only strictly; branch and bound proves N0's maximum, and the checker gives reasons for a forgery; unit status names each relu unit; a short or inverted box, or a float, is refused.
  - Shrinking: each shrink undoes its growth move exactly, and a dead unit goes on its box only.
  - Readers: the position reader reads the compiler's layout only; the structure reader reads through a permutation and a positive rescaling; a rule list reads, decides, normalizes and is built from rules or a lookup, with a bad input named.
  - The general reader reads D5, the hot unit at size 4 and none below, and a network no compiler wrote, and refuses a float. The smallest reading of D5 at weight 1 is exact at size 3 and grades (1, 3); at cap 2 it is unresolved, with D5's own rule as the best. Weights 0 and 10 are refused, as is a cap or weight that is not a count.
- `test_measure.py`: the aim shares the host's budget; the exact re-score is the share decided right; each standard error, offer, width, depth and pick at random equals its formula computed with `Fraction`, and the paired variance of NB §8.1 is 1127/2097152; the false gain of the best of k is pinned, and its bound is √(2 ln k)·SE; the gains of one run and of two; BM25's collection is a fold in any order and split, and every score is its definition computed with `Fraction` and within 3 units a query term below the real score, its logarithms to sixty digits; a ranking is the scores sorted highest first, a tie to the lower index, at every `top`. The two-way analysis gives Fisher's Table 45 from his Table 44 exactly, and every table's partition from the means; its fold is the same in any order and split. A permutation test enumerates every arrangement but the identity in order, deals each drawn one as SEED-STREAMS' stated generator deals it, counts ties, and its exhaustive p-value is exact.
- `test_search.py`: the candidate best on the select part is kept, a tie going to the lowest index; a candidate that does not read is never kept, nothing is spent, and no candidates is refused. The trained arm reports its pinned score, spends no call, and refuses 0 labels. The reference and the placebo spend no call; random search spends its budget and keeps its best; each run is as pinned. A visible fault is repaired by structure, an invisible one by the first transposition that meets the specification, and the reference's own reading needs no renaming. The perceptron and Winnow make the mistakes, and end on the weights, that a plain re-implementation with `Fraction` makes and ends on, over random points and starts; their edits carry the start to the end; the perceptron repairs a naive Bayes network that misclassifies a document it was counted from; the averaged perceptron makes the perceptron's mistakes and ends on the mean of the weights after every point of every pass; and each refuses what §6.28 says.
- `test_host.py`: every session is driven through a test driver that hands each view to a Python function.
  - Tasks: each of the six views has its digest, its fields in order and what to find, and a write view names each input and class its rule uses. Each kind scores its answers as pinned. A bad answer, of any Python type, is a refusal returned as a result; a task outside its problem is raised.
  - The protocol: the order balances an alternating server; each call and judgement is recorded; a programmer that raises gives nothing; a replay names its first difference; a kept record reads back from its bytes and replays, and bytes that do not write back are refused; a refused run calls no one.
  - P2: each call starts with the whole budget on a host of its own, records the two calls it spent, and finds the session it kept from the previous call refused. The split is the run's: the hot unit scores 109/255 at seed 20261204 and 8/17 at 20261209.
  - Choice: a choice is judged against the random pick, and candidates with none right are refused.
  - Reading: an alternating server's members sit network, copy, twin, then rotate by one each repeat, and it is right on each in 3 of 6. An honest reader gives (3, 3, None, 3, 3, 3); a reader of the given network only is wrong on every copy and twin; a reader that recalls the rule is wrong on every twin; four repeats are refused.
  - Settings: `once` gives one answer while every offer is `BudgetSpent`; a recipe answer scores as its network; a programmer that raises gives nothing; `budgeted` counts the two calls spent and leaves three. Each setting refuses the other's host. `recipe` refuses a right network given as text, and `healthy` scores `None` as unchanged and a nudged bias as damage 15/512.
  - Edits: an edit is scored by applying it to the network in the view. On D3 the constant edit scores 1/2 and the empty edit 1, and an arch line or `L9` is refused with its reason.
  - Sessions: a session ends with its answer, so an offer after it is refused, for a network and for an unreadable text alike. The reader takes no candidates, reads the four networks in the drawn order, and its controls pass an honest reader and fail one that recalls the rule; nothing on all four is right only on the random weights.
  - Asynchrony: a plan of P1 and of P2 at three repeats, its sessions driven at once with asyncio, is judged to the record of the same sessions driven one by one. A session answers the same whatever order its offers are scored in, with an `Outcome` that holds its answer; a reader answered in any order gives the same `Readings`; a session is refused after its answer.
- `test_ledger.py`:
  - The hash: the in-crate SHA-256 equals the standard library's at every length from 0 to 200 bytes, and a record is its length-prefixed fields.
  - Replay: a session recorded through the carrier replays, and a changed or cut ledger is found.
  - Success rules: a rule's digest is the standard library's SHA-256 of its text; a judgement needs the recorded digest; a float value is refused; a session's rule is the last field of its header, and replays.
  - Headers: a session fixes its view and the calls before in its header; a view that is not a digest, or a negative count, is refused.
  - Order: answers offered, then scored and committed in any order, from threads or with asyncio, write the ledger the same answers write one by one. A ticket committed twice is refused, and a report waits for every offer.
- `test_abstain.py`: a decision that may abstain answers as `decide` does, or abstains within its margin, in exact and float mode; among the legal outputs it decides only among them, and with every output legal it is `decide_or_abstain`; the selective counts and the paired wins and losses; their refusals.
- `test_observed.py`: an observed table has its ceiling and conflicts, a recount gives them again, and each of its refusals is held. A split keeps every observation of an input in one part, and a report part given from outside is kept apart, with its shared inputs named.
- `test_lean.py`: a reply is an answer, an ask that may lean, or nothing, and a network's reply keeps its lean. The four cases with the lean and its divisor are, without nothing, the selective counts. A fold gives the list form however the items are split. In a pair, nothing is never right, what it touches is counted, and an order is declared by name.
- `test_bytes.py`:
  - Tables: a table of each name, its twins and an observed table read back from their bytes to the same table; a split, split or not, and a split with a given report part, to the same parts.
  - Refusals: a field missing or past the end, or a class out of range, is refused with the field named.
  - Observed tables keep the names written beside them and refuse a wrong number of them; a ceiling that is not its points' does not write back.
  - Runs: an arm's run reads back in either mode, and replies in order.
  - Limits: the size gate's limit is the one given, and the reference's otherwise; an observed table's is its lookup's.
  - Chains: a chain gives the bytes a ledger keeps, with its head, after resuming, and refuses what a ledger refuses.
- `test_bytes_folds.py`: the two Punkt folds, a collection and weighted rows are written to the bytes and digests §6.44 gives, the digests checked against `hashlib`; each reads back to the same value; a fold or a collection cut between two texts or documents, written, read and gone on with, or merged, has the digest of the whole; a type whose lower case ends in the full stop is read back; texts made to break what `read` keeps (the numeral's placeholder written out, numerals that are letters, every kind of white space, ellipses and terminators standing alone) are read back, gone on with and merged, under five sets of terminators; a record that keeps every relation and that no text makes is read; the ends of 64 and of 127 bits are written and read, and a value read there refuses a count more with `Overflow`; every refusal names its field; and every one-byte change and truncation of each example is refused or reads to exactly the changed bytes; a record with two faults is refused for the first field at fault; and the package is held to a plain reading written apart from it (`tests/reference/bytes.py`, the standard library only): every run of at most three small documents (65,641), every graph of at most three nodes with weights up to 2 (19,768) and every run of at most three counts (9,724) is written byte for byte as the reading writes it, every run of at most four one-token texts (1,555) is read back and gone on with at every cut, and every one-byte change, every truncation and 33,600 records forged one step from a true one are read exactly where the reading says they are a value's, wherever it decides.
- `test_folds.py`: each fold gives its list form's result one item at a time, in blocks, merged and read back from its bytes. A filter keeps one class and counts the rest; the last w points give the support of the last w; a lookup taught by counting is the observed table's, and the report part is refused. The k commonest give a ceiling within their slack of the true one, merge as Agarwal et al. merge them, and keep one pass's bounds in any merge tree. A policy a fold does not take, and a malformed text, are refused. An observed fold's bytes read back with values at both ends of `i128`. `FoldLaw`: every fold keeps the fold law its policy names (§6.20).
- `test_lex.py`: a splitter, Porter's rules of 1980, a term map and a vocabulary read back from their own text to the same value and digest, refuse a wrong line by its number, and are the texts the crate's tests hold. The pieces of a text with abbreviations, initials and list items, the words of a text, the stems Porter's algorithm gives, the hashing trick against FNV-1a written again from its definition, at slots from 1 to 2^20, signed and not, and TextTiling: its block scores against the floor of the cosine's definition by squares of integers, its depth stage against Hearst's procedure written again with the standard deviation to fifty digits, and a text of two subjects cut where its subject changes. A long list of terminators, in scripts other than Latin, splits as 0.8.6 split it.
- `test_align.py`: the edit script and the diff script of each computed pair have their cost, their runs, their text and their digest; every pair of short sequences keeps the laws of §6.41 and gives the sums a plain table written in the test gives; a script is made from runs, reads back from its text alone and is a value; a forged script is refused by `check` with its step named, and a true one that is not the least passes; a table past the stated product, a product that is no whole number of 64 bits and a token that is no `str` are refused; the release build is probed at the ceiling, 8,191 tokens a side given their script and 8,192 refused it and given their distance; and the built package is held to the plain reference of `tests/reference/align.py`: both values and both scripts of every pair of short sequences, every script of two short sequences passed by `check` exactly where it is true and none cheaper than the one returned, every forged script refused, every short list of runs at the extreme counts, every text one byte from a script, and a `str` with a lone surrogate never taken for another token.
- `test_span.py`: an offset converted among bytes, scalar values and UTF-16 units on a text with a character of each width, at four strides, with each refusal's words and the index's bytes and digests; every text of up to three characters against Python's own encoders; the examples of RFC 3629 and RFC 2781 as they print. A worked cover and a worked forest with their bytes and digests, the extremes, every small list of spans against a count position by position and against a search of all pairs, and forged answers, each refused by its checker. A number that is not a whole number in range, refused on every call that takes one.
- `test_span_reference.py`: the span module against a plain reference written apart (`tests/reference/span.py`, standard library only): every text of up to five characters at five strides, every list of up to three spans over five positions and of up to four over six boundaries, with the bytes of each answer; each checker accepting the true answer and no other; answers forged as bytes, each refused by the reader or by the checker; values read from forged bytes answering every question or refusing; and a chain and a row of 50,000 spans.
- `test_lp.py`: rows with strict ones give the answers the crate's tests pin for 21 worked systems, each passing `verify_feasible` and, apart from it, a check by `Fraction`; a forged answer gets its reasons word for word, and one that does not read is a reason to the checker and a refusal to the bytes; the bytes are the ones written here from their description, with the digests `hashlib` gives, and no single changed byte reads as an answer written in other bytes; each refusal crosses with its variant and its words; and 400 seeded systems keep the laws. A second class holds the package to the plain reference of `tests/reference/lp.py`, written apart from the crate with the standard library alone: all 166,608 small systems and 2,000 seeded ones are decided as Fourier–Motzkin elimination decides them, with its largest gap; no system of up to two rows has passing answers of both kinds among grids of them; answers forged one field at a time, and answers at the ends of 128 bits, get the reference's reasons or an `Overflow`; and each byte changed reads as the reference reads it (§6.43).
- `test_scan.py`: a table of names numbers them in byte order whatever order they came in, gives each name's number and each number's name, the longest name that begins a text, and the bytes and digests the crate gives; every table of at most two names of one or two bytes over two letters keeps the table's laws. A matcher gives a name inside a longer one, settles a hit under a class at the byte after it or at the close, stops before the byte that would pass its budget and loses nothing, and is a plain search written again here on every such table, class and text of up to five bytes, however the text is cut in two, the state handed over as bytes. Each refusal is held with its operation, at the extreme numbers too, and the checker refuses every spoiled list and passes the true one. The package is held against `tests/reference/scan.py`, a plain reference written apart from the crate: every table of at most three names of one to three bytes over two letters, each under the four classes with every text of up to five bytes, whole and cut in two; each push under every budget; the bytes of a table and of a state with one byte changed; and forged lists of hits, passed exactly where they are the true list. Both capabilities name the record they were built from.

**JavaScript.**
- `test_js.mjs`:
  - Surface: every name the npm package places is a function of the module, and the README's JavaScript example prints what it says.
  - Tasks: the six views have the digests Rust and Python pin, and each kind scores as pinned; a bad answer is a refused score.
  - Numbers: an exact number is a safe integer, a `BigInt`, a text or a `Rational`, and any other number is `InexactRefused`; a count below 0, with a fraction or past 64 bits is refused. A `u128` goes in as the decimal text it comes out as, or as a safe integer or a `BigInt` up to $2^{128} - 1$, wherever one goes in; a text that is not a whole number, and a text or a `BigInt` past 128 bits, is refused. A `Rational` computes as Python's, and an `Interval` holds what Python's holds. A rational's, a network's and an edit's text, and an observed fold's bytes, read back at both ends of `i128`.
  - Refusals and gates: a refusal keeps its name and fields; a network, its text and its plain layers pass the gates alike, and the gates never throw; an edit applies as a text or an `Edit`.
  - Records: a run kept by Python reads back here with the same digest, writes back to the same bytes and replays. A session the caller drives, with tickets scored out of order and with promises, writes the ledger, the outcome, the readings and the record the same answers give one by one, with the digests Python pins.
  - Folds: each fold gives its list form's result and the bytes Python writes, and the module's memory does not grow over a hundred blocks of a stream. Every fold keeps the fold law its policy names (§6.20).
  - Parity: the counts, symmetries, tables, constructions, recipes, compiled rule lists, growth and shrinking, twins and draws, the bounds and the readers give what Python gives, network text for network text, with a `u128` count as its decimal text. A table gives its rules as a rule list gives them, and `null` when it is not a rule list. A decision among the legal outputs gives Python's answers and refusals. A certificate's tree has the digest Python's has, and `verify` reads a forgery back as reasons. A projection, the spot check and the float error bound are Python's. `Selective` is the type of the record `selective` and its fold give, field for field. Wide random networks and a long list of terminators give 0.8.6's digests, as in Python.
- `test_js_align.mjs`: `ground.align` from Node: the same pairs with the costs, runs, texts and digests Rust and Python give; a count past 2⁵³ − 1 a `BigInt`, in and out; the script's refusals, the reader's and `check`'s, each by its name and fields; the stated product read as a whole number of 64 bits; the ceiling probed as Python's test probes it; a token that holds a lone surrogate refused, never taken for another; and a count of 2³² or more, which WebAssembly's word of 32 bits cannot hold, refused by `check` and never cut to fit.
- `test_js_span.mjs`: the same worked values and digests as `test_span.py`, from the npm package: the conversions and their refusals, every small text against the platform's encoders, a lone surrogate, the cover and the forest with their checkers, bytes that are not the form, and a number past 32 bits refused with `Overflow`.
- `test_js_lp.mjs`: rows with strict ones give the answers Rust and Python pin, each passing `verifyFeasible`; a forged answer gets the same reasons, word for word; the bytes have the lengths, headers and digests stated, which Node's own SHA-256 gives too, and read back; each refusal keeps its name and its words, a mark that is not `true` or `false` among them; and a count that 32 bits cannot keep, or that 32 bytes a number cannot, is refused as bytes that are no answer's (§6.43).
- `test_js_bytes.mjs`: the same bytes and digests from the npm package, the digests checked against `node:crypto`; hand-over and merge after hand-over at every cut; the largest counts; an index past 32 bits refused, never wrapped; each refusal with its operation and reason; and the one-byte changes of an example of each value.
- `test_js_scan.mjs`: `ground.scan` gives what Python gives: the same numbers, bytes and digests of a table, a matcher, a state and a list of hits; the same hits against a plain search written again here, however a text is cut in two; the same refusals by name; an offset past 2⁵³ − 1 as a `BigInt`; and the checker's verdict on every spoiled list.

**Regression and timing.**
- `test_regress.py`:
  - The suite (`tools/regress.py`) calls every name the Python package carries, the registry and the refusals' classes included. Each case has one label; every case runs and gives the same text twice, with no address in it; nothing is declared that the suite does not hold.
  - Its comparison passes the same text and new cases, finds a changed or dropped case, takes a declared change, and refuses a declaration that names no change.
  - Its check of the names passes an added name and finds a removed one. It takes a removal a minor release declares, refuses any removal in a patch release, and refuses a declared removal of a name still carried.
- `test_timing.py`: the timing run's table (§9.5) sets runs side by side with each time's multiple of the first run's. It fails where two runs of a kind give different sums or a run leaves a kind out, refuses a file without timing lines, and warns of a slower run of the first run's library only in GitHub Actions.
- `test_memory.py`: the memory run's table (§9.6) sets runs side by side, each Rust and JavaScript figure with its share of its limit. It fails where the last run of either is over a limit or has a case without one, sets an earlier run of either beside it without judging it, never judges Python, warns of a Python run that takes more than half as much again only in GitHub Actions, and requires a limit for every case Rust and JavaScript run.

### 9.3 CI

`.github/workflows/check.yml` runs on every pull request and every push to `main`, unless the change is only under `host/`, and publishes nothing. Each push to `main` carries its own version (§8), so this is where a version is built and proven, once:

1. **Gate**, inside each crate. `lib/rust`: fmt, clippy with warnings denied and `cargo test`, both with every feature (clippy also on `seeds.rs`, `identity.rs`, `timing.rs` and `memory.rs` by name, since `--all-targets` leaves out a target `cargo test` skips), then `cargo doc` with warnings denied, so every link in the documentation resolves, then the seed sweep (`seeds.rs`, §9.1), then a publish dry run of the default build. `lib/python`: fmt, clippy with warnings denied. `lib/js`: fmt, clippy for `wasm32-unknown-unknown` with warnings denied. `host/rust`, against `lib/rust` by path: fmt, clippy with warnings denied, its tests and doctests, and `cargo doc` with warnings denied (`tools/host.sh rust`, §6.30).
2. **Wheels** for seven platforms, each built and proven on its own platform by `platforms.yml`. Each wheel targets the stable ABI of CPython 3.11 (`abi3-py311`, `requires-python >= 3.11`), so one wheel a platform serves every later CPython; 3.11 is the floor because its stable ABI holds the buffer protocol. On Linux x86_64 and arm64, musllinux x86_64 and arm64, Windows x64, and macOS x86_64 and arm64, `tools/platform.sh` runs:
   - `lib/rust`'s tests with the 165 checks, the seed sweep, and the identity run (§9.1);
   - the wheel, installed into a fresh virtualenv, with `import fastwsp` resolving to it, and **the cross-library tests against it** (§9.2), then `host/python`'s tests against it (`tools/host.sh`);
   - **the regression suite** against that wheel and against the last release installed from PyPI, each in its own virtualenv, compared, and the names each carries. The last release is the newest tag before the commit that PyPI serves, so a tag whose release is still publishing, or never published, is passed over;
   - **the timing run** (§9.5) in Rust, and in Python against that wheel and against the last release, set side by side in the job's summary;
   - **the memory run** (§9.6) the same way, Rust's figures held to their limits.

   A musllinux wheel's Rust half runs as a static musl build on the runner, and its Python half in an Alpine container: the official Python image for Alpine, pinned by its digest and pulled before the build, from Amazon ECR Public or else Docker Hub, which serve it with the same digest. The identity run also runs as `wasm32-wasip1` under Node's WASI, and **the eight identities must be equal**. No identity is typed into the repository: the platforms are checked against each other, and each release against the one before it.
3. **The sdist**, built by maturin.
4. **The npm package**, built once by wasm-pack and packed. The job checks that the tarball holds exactly its files, runs every Node test (`tests/test_js*.mjs`) against the package installed from it, and `@fastwsp/host`'s tests beside it (`tools/host.sh`, §6.30), times it and measures its memory, its figures held to their limits, each beside the last release on npm (`tools/npm.sh`, §9.5, §9.6).

On a push to `main`, each wheel that passed everything on its platform, the sdist and the npm tarball are attested with build provenance by the job that built them, and kept with the run. GitHub's free plan does not attest from a private repository; there the files are kept without.

`.github/workflows/release.yml` runs on a `v*` tag of a commit on `main`, and builds nothing:

1. **Gate.** The commit is on `main`, every crate version and the npm package's equal the tag, `CHANGELOG.md` has the version's entry and no Unreleased section, and a `check.yml` run of that commit on `main` passed. A tag on a commit with no passing check run is refused, so a version is tagged once its check is green.
2. **The files**: that run's seven wheels, sdist and npm tarball, nine files, each of the tag's version and each verified against its attestation, signed by this repository's `platforms.yml` (a wheel) or `check.yml`, from the tagged commit on `main`, on a runner GitHub hosts. The registries receive exactly these bytes.
3. **Publish**, once the files are verified: to crates.io, PyPI and npm by trusted publishing. PyPI and npm add attestations of their own to the files they receive, and the crate is attested from the bytes crates.io serves. A re-run skips a registry that already serves the version, but attests the crate crates.io serves again, so an attestation that failed after its upload is made good by re-running.
4. **The GitHub Release**, once all three registries serve the version. Its notes are the commit subjects since the previous tag, but for commits that touch only `host/`, and the registries' pages, and it carries the wheels, the sdist and the npm tarball. A re-run leaves an existing release as it is.

Run by hand on `main`, the release runs its gate and takes and verifies the files of `main`'s head, and publishes nothing: the dry run of a release before its tag.

**A release candidate.** A version `X.Y.Z-rc.N` is published as a prerelease everywhere. crates.io and PyPI hold it as one, which cargo and pip take only when asked for it by version; npm takes it under the dist-tag `next`, so that `latest` stays the last release; and its GitHub Release is marked a prerelease. Its wheels and sdist carry the PEP 440 form `X.Y.ZrcN`, as maturin writes it (`tools/bump.py --forms` gives each form). The last release before a commit sorts a candidate before its release, so `X.Y.Z` follows `X.Y.Z-rc.N`.

**The regression suite** (`tools/regress.py`) makes fixed calls through every name the Python package carries, the registry and the refusals' classes included, and writes what each gives, exactly: a Fraction as p/q, a fastwsp value by its text or its public attributes, a refusal by its class and message, a long text as its SHA-256. A case runs only where the installed fastwsp carries every name it calls, so the same suite runs on the last release, which leaves out what it lacks. The new build must give what the last release gave in every case both ran. A difference made on purpose is declared in `tests/regress-declared.txt`, with its reason, by the change that makes it; a declared case must differ, so the list is emptied after each release. A value is written with every public attribute it has, so an attribute a release adds to a returned value is a declared difference too.

**The names.** The new build must carry every name the last release carried. Before 1.0.0 a minor release may remove a name it declares in the same file as `-<name>` with its reason, and from 1.0.0 on only a major release may; any other release removes nothing, declared or not. This holds the rules of §8: a patch removes or renames nothing, and from 1.0.0 on only a major release changes the API, so a release candidate and its release carry the same names. A declared removal of a name still carried is refused.

The dependency check is a test, not a workflow step: `architecture.rs` refuses any dependency table in the manifest (L2), inside the existing `cargo test`.

### 9.4 The registry

`fastwsp::CAPABILITIES` is the index in §5, held as data in the crate and exposed to Python as `fastwsp.capabilities()` and `fastwsp.registry`. The tables of this document and of the README are rendered from it by `tools/cds.py`. A capability moves from `Planned` to `Implemented` only with its law, its refusals and at least one test (L8). `lib/rust/tests/registry.rs` lists the implemented capabilities by hand, so every move is deliberate. Each entry also declares what it rests on, carries and is checked by (§5.9); the same test holds those declarations to T1, T2, T3 to T5 and T7, and `tests/test_deps.py` holds them to the code (T6).

### 9.5 The timing run

The timing run times one fixed workload the same way in each library, so that each release shows whether the exact forward pass, and the scaled one, got faster or slower. It is `lib/rust/tests/timing.rs` in Rust, whose workload `lib/rust/tests/workload/mod.rs` is the one `scaled.rs` holds, `tools/timing.py` in Python and `tools/timing.mjs` in JavaScript.
- **The workload.** Five networks of widths 16-64-64-16, relu, relu, linear, each `Network.random` under seed 1 with its own kind of weight: `binary` (±1), `ternary` (−1, 0, 1), `sparse-whole` (two in three zero, the rest ±1 … ±3), `dyadic` (the defaults, ±1 … ±4 over 1, 2 and 4) and `fractions` (±1 … ±5 over 7, 9 and 10). Each runs over 1,000 points, input $i$ of point $p$ being the whole number $(7p + 3i + pi) \bmod 6$.
- **A line a kind**: `timing <library> <version> <kind> exact <µs> float <µs> scaled <µs> sum <text>`. Each time is the best of five passes over the points, one with `--quick`, in microseconds a point. Exact and float go through `forward` as a caller calls it; in float mode that includes converting the network on each call. Scaled goes through `Scaled.forward`, the network scaled to whole weights once over the inputs 0 … 5 (NET-SCALED, §6.2). The sum is that of every exact output at every point, so equal sums say the work was the same, and the scaled outputs must give the same sum. A release before 0.4.14 has no scaled network, and its line leaves `scaled <µs>` out.
- **The table.** `tools/timing.py --table` sets runs side by side, a row a kind and three columns a run, each time after the first run's followed by its multiple of the first run's that has the column; a run without a scaled time leaves that cell empty. It fails only when two runs of one kind give different sums. How fast is fast enough depends on the machine, so no time is judged; a later run of the first run's library more than half as slow again marks a GitHub Actions run with a warning, without failing it.
- **Where it runs.** The gate runs it once a pass in all three libraries and sets them side by side (`tools/gate.sh`). In CI each wheel platform runs it in Rust and in Python against the new wheel and against the last release, on the same machine, so the comparison with the last release is free of the differences between machines; the npm job runs it in JavaScript, beside the last release on npm. Each table goes to its job's summary, and the lines and tables are kept with the run.

### 9.6 The memory run

The memory run measures what a fixed set of cases takes in memory, the same way in each library, so that each release shows whether fastwsp got bigger, and what costs memory is on record. It is `lib/rust/tests/memory.rs` in Rust, `tools/memory.py` in Python and `tools/memory.mjs` in JavaScript.
- **The cases.** `load`, the package loaded, in Python and JavaScript; `forward`, the timing run's five networks through every exact, float and scaled pass over its 1,000 points; `stream`, an observed fold of table D5 under seed 20261204, its 512 points added 1,000 times; `stream-block`, the same with the points given as two blocks (§6.21); `result`, the first fold's result read, which compiles its majority lookup into a network; `table-250` and `table-1000`, an observed table of one point for each of that many distinct inputs of a 64 × 64 domain; `tiling`, TextTiling over 100,000 tokens of 997 terms, every fifth left out: the block scores of sequences of 20 tokens in blocks of 10, then the depth stage, smoothed once over a width of 2 with the conservative cutoff, boundaries 3 apart (§6.25); `bm25`, a BM25 collection of 1,000 documents of 100 tokens over 997 terms, then each document scored for a query of five terms (§6.26); `rank`, the same 1,000 documents ranked for that query in one call, the ten of highest score kept (§6.26); `bayes`, the same documents in four classes counted by a naive Bayes fold, each scored for every class, and the fold compiled into its network (§6.27); `lex`, a text of 2,000 sentences of twelve words in 100 paragraphs, split into its pieces and words by `tests/lex-splitter.txt`, each word stemmed by Porter's rules in `tests/lex-porter-1980.txt`, and the stems hashed into 2^16 signed slots (§6.22); `vectors`, the same 2,000 sentences as documents, each sentence's words stemmed, the stems hashed into 4,096 signed slots, the counts read as int8 vectors given sparsely, each vector's cosine to the first, and the vectors' digest (§6.24); `two-way`, a two-way fold of 2,000 rows of 100 columns, then its analysis, and `permutation`, 999 arrangements drawn of 1,000 units in ten blocks of 100, a statistic computed at each, and their p-value (§6.29); `learning`, the perceptron for five passes over 1,000 points of 64 values in four classes from a zero network, and Winnow's demotion for five passes over 1,000 points of 64 bits, and `averaged`, the averaged perceptron for the same five passes over the same points (§6.28); `rows`, weighted rows of 2,000 nodes built from 100,000 edges, 50 from each node, and `pagerank`, the personalised PageRank of node 0 over those rows, its top 10, at `d = 17/20` (§6.34); `bits`, 500 sets of 10,000 members, the values of 50 attributes of 10 values each, and `gain`, three questions over those sets from every member, each attribute's split of the candidates counted against its 10 sets, its gain added to a choice fold, and the candidates narrowed in place to one value of the chosen attribute (§6.35); `ranking`, a ranking of 10,000 documents measured against a recall base of its gains and 1,000 more: its average precision over that base, its DCG at base 2 and its nDCG (§6.36); `mcnemar`, the exact McNemar test of 2^20 wins against 2^20 + 1,024 losses, a walk of 2^20 steps, and of 6 against 16 (§6.37); `punkt`, Punkt's type stage over a text of 100,000 tokens of 5,000 types, every seventh with a full stop, folded and its result read (§6.38); `likelihood`, the log-likelihood ratio of 10,000 pairs of words among 1,000,000 tokens, the last kept (§6.39); `punkt-token`, Punkt's token stage over the `punkt` case's text with a capital after each full stop and a number for every eleventh token, folded, its result read and the text's 14,286 full stops marked (§6.40); `align`, two sequences of 1,000 tokens of 97 and 89 types: their least edit script, dropped, then their least script of deletions and insertions only (§6.41); `span`, the unit index of a text of 1 MiB at a stride of 64, and the cover and the nesting of 100,000 spans, 50,000 nested pairs along a line of 1,000,000 positions (§6.42); `strict`, rows with strict ones decided and the answer checked: 64 rows of 8 numbers, every third strict (§6.43); `collection-bytes`, a collection of one document of 65,536 terms written as ledger fields and read back, held under the figure §6.44 gives for it; after it Rust's run holds the other figures of §6.44 for reading (one long type, long lists of terminators and abbreviations, forged fields), with no case printed; `scan-names`, a table of 20,000 names, each `n` and the number `(7919i + 104729) mod 1000003`, and `scan-matcher`, the matcher of that table under the class of `n` and the ten digits, then every name found in a text of the names with a space between each two (§6.45). Each case's inputs are made before it begins, and the two texts are read from `tests/`. A package without what a case uses, such as a release from before blocks, gives no line for it.
- **A line a case**: `memory <library> <version> <case> peak <bytes>`, and in Rust `held <bytes>` after it. Each library gives what it can measure exactly:
  - **Rust** counts the bytes the core allocates, with the test's own global allocator, which passes every call on to the system's. `peak` is the most allocated at once during the case, above what was allocated before it, and `held` what its result still holds. Both are the same on every 64-bit platform.
  - **JavaScript** gives the growth of the WebAssembly module's memory over the case, each case in a fresh Worker. That memory grows by 64 KiB pages and never shrinks, so its growth is what a browser tab keeps until the Worker ends. It is the same on every machine.
  - **Python** gives the growth of the process's peak resident memory over the case, each case in a fresh process. It holds Python's own objects too and depends on the machine.
- **The limits.** `tests/memory-budget.txt` gives each case of Rust and of JavaScript its most bytes: the figure it was set from plus a tenth, rounded up to a KiB for Rust and to a page for JavaScript. A change that lowers a figure lowers its limit with it. A limit is raised only by a decision written here, with its reason: so far one, `forward` in JavaScript, in 0.8.7 (below).
- **The table.** `tools/memory.py --table` sets runs side by side, a row a case and a column a run, in MB, each Rust and JavaScript figure with its share of its limit. It fails where the last run of Rust or of JavaScript is over a limit or has a case without one; an earlier run of either, such as the last release, is set beside it without being judged. Python is never judged: a later Python run of a case that takes more than half as much again as the first marks a GitHub Actions run with a warning, without failing it.
- **Where it runs.** The gate runs it in all three libraries and sets them side by side (`tools/gate.sh`). In CI each wheel platform runs it in Rust, held to the limits, and in Python against the new wheel and against the last release, on the same machine; the npm job runs it in JavaScript, held to the limits, beside the last release on npm. Each table goes to its job's summary, and the lines and tables are kept with the run.
- **What it shows.** An observed table's network grows with its distinct inputs, not their square: its rules never overlap, so from 0.8.0 it is compiled with no priority layer (§6.4, "Rules that never overlap"). That took `table-1000` in Rust from 1.92 MB to 0.81 and `result` from 0.71 to 0.38, and in JavaScript from 2.06 and 0.69 MB to 0.94 and 0.25. Until then a priority layer of r × r weights, held as a byte each, made it grow with the square. A fold's result is such a table, so `result` costs what an observed table of D5's 512 inputs costs, while `stream` stays small however long the stream. `stream-block` takes less than `stream` in Python and JavaScript, because its points cross once, as two blocks, rather than on each of the 1,000 calls. In Rust, where nothing crosses, the two differ only by the 4 KiB list of classes the block is read into. The two-way fold holds a sum a column and three numbers more, so `two-way` takes some 6 KiB in Rust over 2,000 rows; `permutation` holds one arrangement at a time and the statistics, never the arrangements; `lex` holds what it gives, the pieces and a string a stem; and `vectors` holds its codes, a byte a dimension, their scales and the cosines, while the counts it read them from and the digest's hashing come and go: in Rust the peak passes what it holds by little more than the counts, and in JavaScript only the pairs cross. `rank` holds the ten pairs it gives and little else: some 600 bytes in Rust, and in JavaScript no growth, as each document crosses only while it is scored, where Python's list of documents crosses whole. `averaged` holds what the perceptron's run gives, and its sums, a fraction and a step a parameter, come and go. `mcnemar` takes nothing in Rust and no page in JavaScript: its walk holds two doubles and an exponent, however many steps it takes. `punkt` holds two counts a distinct type while it folds, and then its result, a type's word, counts and two intervals for each candidate: its list is sized once, since one grown by doubling left 0.3 MB more at the peak. `likelihood` takes nothing in Rust and no page in JavaScript: a ratio is four logarithms in whole numbers and a few doubles, and nothing of it is kept on the heap. `punkt-token` holds what its fold keeps, two counts and four facts a type and a count a distinct pair, and then the context's facts and a mark for each of the 14,286 full stops, which is most of what it holds at the end. `align` takes a byte for each of the 1,001 × 1,001 cells of one table at a time, two rows of counts and the runs, 1,026,209 bytes in Rust and 16 pages in JavaScript, and nothing of a table is held once its script is read back: the first table is given back before the second is made. `strict` holds the gap program and the tableau that solves it while it decides, 65,376 bytes in Rust for 64 rows of 8 numbers, under the 74,656 that §6.43's bound gives, and one page in JavaScript, and then the point alone, 288 bytes. `scan-names` holds 13 bytes a node and 4 a name, and its making peaks at 2.7 times what it holds; `scan-matcher` holds a table, 8 bytes a node and 4 a name beside it, and the hits, the largest of the three. In 0.8.7 `forward` in JavaScript grew from 7 pages to 9 while it fell in Rust, from 1,274,385 bytes to 1,263,322: `Network.random` no longer draws a layer beside a copy of it (§6.9), which had grown the module's memory by some 260 KB that `scaled` then filled, so now `scaled` grows it itself, by more than it holds. Rust counts what is held: for the first of the five networks the draw's peak fell from 469 KB to 210 KB, under the 460 KB `scaled` reaches. Each figure is what a tab keeps, so the limit was raised to 10 pages, the rule's figure for 9, for draws that take half the memory and a fraction of the time everywhere else.

---

## 10. Open questions

None of these touches a name or a type: 0.5.0 decided the ones that did, below them. Each is research, and an answer that changed the API would wait for a major version.

1. **Edits against stable names.** A grown network prints its stable names, in an optional `layers` clause of the `arch` line (§6.2, "Layer names"). Whether a model writes edits as well against that clause as against renumbered names is not yet measured.
2. **The in-crate exact linear program** (LP-SIMPLEX, §6.32) behind BOUND-BRANCH-AND-BOUND. How large can a problem get before the certificate costs more than enumerating the table?
3. **A wider core class.** Convolution, and NB §1.2's count. Adding it would re-score S for every capability, so it belongs in a major version.
4. **An array backend** for networks beyond a few hundred weights (NB §14.5). It would be a feature with its own crate, never a dependency of the core.
5. **The general reader's candidates.** They are first-layer steps only. A rule over features the network builds deeper would be missed, and that should be measured on grown and shrunk networks.

**Decided in 0.5.0.**
- **Big integers.** The exact type stays `i128`, and an overflow stays refused as `Overflow`, never wrapped or widened. A big integer would lift a limit no realistic network of the core class reaches, at a cost every exact operation would pay.
- **Typing stubs.** The Python package carries a stub beside every module, written from the Rust signatures (§6.10, "Types").
- **A process boundary for the handle.** A process of its own for a programmer is the host's to give, never the library's: the library starts no thread and no process, and a handle kept past its answer refuses every call (§6.10).
- **An output for exclusive rules.** No third output. A truth table's minterms are mutually exclusive, so weights in {0, 1, 2} would decide with margin 1, but only for lists whose rules cannot hold together, which `compile_rules` cannot check for a general list; `Layered` already keeps the weights small.

---

## 11. The documents and their authority

| Document | Its job | What keeps it true |
|---|---|---|
| [lib/rust/src/registry.rs](lib/rust/src/registry.rs) | The index: each capability, its status and its score. It is the authority on what exists. | `lib/rust/tests/registry.rs` |
| [FASTWSP-SPEC-LLD.md](FASTWSP-SPEC-LLD.md) | The design: laws, naming, scoring, the low-level design, the road to 1.0, conformance and CI. | `tests/test_spec.py` for every generated block and the list of tests (§9.2); review for the rest |
| [README.md](README.md) | The public page, on GitHub, crates.io, PyPI and npm. Its index section is generated. | `tests/test_readme.py` |
| [FASTWSP-NOTEBOOK.ipynb](FASTWSP-NOTEBOOK.ipynb) | The mathematics, proven through fastwsp: each check is a cell that runs through the installed package, and each group of checks is ported to Rust (§9.1). | `tests/test_notebook.py`; `tests/test_docs.py` for its links and codes |
| [FASTWSP-SCAFFOLD.ipynb](FASTWSP-SCAFFOLD.ipynb) | How the capabilities rest on one another (§5.9): the composition laws over the registry, and five chains of the mathematics, each with the broken part that breaks it. Each law is a cell that runs through the installed package and names the test that holds it in the gate. | `tests/test_notebook.py`; `tests/test_docs.py` for its links and codes |
| The crate's page on docs.rs: [lib/rust/src/lib.rs](lib/rust/src/lib.rs), with [index.md](lib/rust/doc/index.md) and [levels.md](lib/rust/doc/levels.md) | Where to start, one example from each stratum and the capability index, each code linked to its entry item, whose page carries its example; the levels and the tree on the registry's page. docs.rs builds it with every feature, and marks each item behind a feature. Its index and levels are generated. | `cargo test` for every example; `cargo doc` with warnings denied for every link; `tests/test_rustdoc.py` for the generated pages and the count of examples |
| [CAPABILITIES.csv](CAPABILITIES.csv) | The index as data: one row per capability, with its scores, anchor, status, credit, published method, what it rests on, carries and is checked by, and its level, all generated; then the second, independent scoring: the first and the second scores, the second scorer's reasons, and how each disagreement was settled (§4.5), written once and carried. | `tests/test_index.py`, which renders the first part and checks the second against the registry; `tests/test_spec.py` for the tables §4.5 renders from it |
| [ATTRIBUTIONS.md](ATTRIBUTIONS.md) | Every source the notebook names, and every work a capability's credit names, credited. | `tests/test_docs.py` for the names and years in the credits; review for the rest |
| [CHANGELOG.md](CHANGELOG.md) | What each release changes for code that uses fastwsp, newest first, written with each change under an Unreleased section that `tools/bump.py` names after the version. | `tests/test_docs.py` for its order and its links; the release, which refuses a version without its entry (§9.3); review for the rest |

Four rules hold for all of them:
- No document claims more than the registry's status says.
- A generated block is never edited by hand. Change the registry, then regenerate the README (`python tools/cds.py --readme README.md lib/rust/README.md lib/python/README.md lib/js/README.md`) the CSV (`python tools/cds.py --csv CAPABILITIES.csv`) and the crate's pages (`python tools/cds.py --rustdoc`), and update this document until `--check` passes.
- No document refers to a file outside the repository.
- A change to a law or to the index is recorded in the next version of this document.
