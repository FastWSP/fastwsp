# corewsp

[![crates.io](https://img.shields.io/crates/v/corewsp.svg?logo=rust)](https://crates.io/crates/corewsp)
[![PyPI](https://img.shields.io/pypi/v/corewsp.svg?logo=python&logoColor=white)](https://pypi.org/project/corewsp/)
[![docs.rs](https://img.shields.io/docsrs/corewsp?logo=docsdotrs)](https://docs.rs/corewsp)
[![release](https://github.com/corewsp/corewsp/actions/workflows/release.yml/badge.svg)](https://github.com/corewsp/corewsp/actions/workflows/release.yml)
[![license: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](https://github.com/corewsp/corewsp/blob/main/LICENSE)
[![status: early design](https://img.shields.io/badge/status-early%20design-lightgrey.svg)](https://github.com/corewsp/corewsp#status)

**The core of weight-space programming**, as a Rust library with Python bindings: small feed-forward networks
written, read, grown, repaired and measured directly in their weights, in exact arithmetic, with no training loop.

## Status

**Early.** What exists today is corewsp's structure and its plan: an index of 91 capabilities, each scored for how
deterministic it is meant to be. **None of them is implemented yet.** The releases so far (0.0.x) carry no
functionality, and the API will change without notice until 1.0.0. Please do not depend on it yet.

## What it is

Weight-space programming treats a network's weights as a program. The weights are read to understand what the
network computes, and written or edited directly to change it, without gradient training. It is a young idea: the
evidence so far is a set of demonstrations. Rikiya Takehi, Jayden Teoh, Alex Zhang and Omar Khattab, who named it in
[*Sparks of Weight-Space Programming*](https://rikiyat.github.io/blog/weight-space-programming/) (MIT CSAIL, 2026),
write that it "is not a method", but "the name of an emerging concept".

corewsp does not set out to show that the idea works. It sets out to make it testable. It follows a mathematical
notebook of the subject (laws, symmetries, constructions, datasets defined by rule, problem statements and a
measurement harness) and turns it into a library in which:

- a law is a function, together with a test that the law holds;
- a construction is a compiler that refuses inputs outside its domain;
- a problem is a typed value, whose scoring the programmer never sees;
- an experiment is recorded in a ledger that can be replayed and checked by a second party.

corewsp is meant to be **a host, never a programmer**. It poses problems, enforces budgets, scores answers and
records everything. Whoever does the programming (a person, a script or a language model) is plugged in from
outside; corewsp contains no client for a language model.

Two documents in this repository carry the design. [The notebook](https://github.com/corewsp/corewsp/blob/main/NOTEBOOK.COREWSP.v0.2.ipynb) states the
mathematics, and each of its 125 checks is a cell that runs through corewsp once the capabilities it names are
implemented; until then the cell reports the release it waits for. [The design
specification](https://github.com/corewsp/corewsp/blob/main/SPEC.COREWSP-LLD-1.md) lays out the crate, the index, the tests and the release plan. The index
below cites the notebook by section.

## Aims

- **Exact first.** Networks are computed in exact rationals. Floating point is a declared mode, never a silent
  conversion, and exact mode refuses what it cannot compute exactly rather than approximate it.
- **Deterministic.** One seed fixes every random choice. A run is recorded in an append-only ledger that is meant to
  replay byte for byte, on every platform the wheels are built for.
- **Typed refusals.** No public function is meant to panic. Whatever corewsp refuses comes back as a typed error in
  Rust and as an exception of the same name in Python.
- **Standard library only.** The Rust core has no dependencies and forbids unsafe code. The Python package does no
  work of its own: it carries calls into the crate.
- **Conformance.** The notebook checks its own claims with 125 executable gates. Each is to be ported as a Rust test;
  the release plan below says when each group is meant to turn green.

## What it does not claim

- That networks can, in general, be programmed this way. corewsp is machinery for asking the question.
- That it reaches beyond small networks. Its core class is the feed-forward network with ReLU or tanh units, at the
  scale of tens to a few hundred weights.
- That the Core Determinism Score is more than a design tool. Its scores have not been reviewed independently yet;
  a second, independent scoring is planned before 1.0.0, with the disagreements published.
- That the notebook is settled. Where corewsp goes beyond it, the index marks the capability as an extension.

## corewsp and its Core Determinism Score (CDS)

Every capability corewsp plans has a stable code, a home in one of seven strata, and a score: how much of its result
is fixed by mathematics inside the crate, and how much is decided by something outside it. The scores show where
proofs end and experiments begin, so that each capability can be tested by the right kind of check.

This section is generated from the crate's own registry (`corewsp::registry` in Rust, `corewsp.registry` in Python)
by `tools/cds.py`, and a test fails whenever it drifts from the code.

<!-- corewsp:index:begin (generated by tools/cds.py --readme; do not edit by hand) -->

**91 capabilities** in 7 strata and 25 modules; none is implemented yet. Mean CDS **87.7**. By band: Law 49 · Proof 26 · Bound 7 · Trial 7 · Frontier 2.

### Seven strata

Each stratum answers one question and may use only the strata before it: `ground` → `law` → `make` → `know` → `measure` → `search` → `host`.

| # | Stratum | The question it answers | Modules | Caps | Mean CDS |
|--:|---|---|---|--:|--:|
| 1 | **ground** | What is a number, a network, a text and an edit, and is a given value admissible? | `num` `seed` `net` `text` `edit` `gate` | 13 | 97.0 |
| 2 | **law** | What holds for every network: its size, its symmetries, its values on a domain? | `count` `sym` `table` | 13 | 93.9 |
| 3 | **make** | How is a network, a table or a broken network produced from a specification? | `build` `grow` `data` `fault` | 20 | 94.2 |
| 4 | **know** | What does a given network compute, provably, and how small can it be made? | `bound` `read` `shrink` | 14 | 87.4 |
| 5 | **measure** | What does a score say under a budget, and how is it recorded? | `oracle` `stat` `ledger` | 13 | 94.2 |
| 6 | **search** | What can be done to a network with nobody reasoning? | `arm` `repair` `choose` | 10 | 73.2 |
| 7 | **host** | How is a problem posed to a programmer, and how is the answer judged? | `task` `protocol` `socket` | 8 | 54.4 |

### How a capability is scored

CDS = **G** + **K** + **C** + **S**, from 0 to 100. It asks how much of a capability's result is fixed by mathematics inside the crate, and how much is decided by something outside it.

**G, the guarantee**: what the output promises.

| Class | G | Meaning |
|:-:|--:|---|
| **E** exact | 40 | The output is the mathematical answer: an equality, with no tolerance. |
| **C** certified | 32 | The output is a sound enclosure or a proof. It is never wrong, but it may be loose, or answer "unknown". |
| **B** bounded | 24 | Right within a stated error, or complete only within a declared class. |
| **S** seeded | 12 | A random procedure, reproducible from the seed. Its meaning is a distribution. |
| **O** open | 0 | Decided by a programmer outside the crate. corewsp hosts it, measures it and records it. |

**K, checkability**: how a second party confirms one output.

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
| 15 | The whole core class: every feed-forward network of §1.1, both activations, every architecture. |
| 10 | A declared subclass: ReLU only, tanh only, integer inputs, or a finite domain. |
| 5 | One construction family: the networks the compiler writes, or the four planted faults. |
| 0 | One convention: it relies on a layout that the symmetries destroy. |

Five bands say which kind of test each capability needs: an equality for Law and Proof, a declared error for Bound, a spread across seeds for Trial, a protocol for Frontier.

| Band | CDS | What it means for corewsp | Count |
|---|---|---|--:|
| **Law** | ≥ 95 | Ships as a law: exact, cheap and general. A failure is a bug. | 49 |
| **Proof** | 80–94 | Exact or certified, but costlier or narrower. A failure is a bug in its domain. | 26 |
| **Bound** | 60–79 | Guaranteed within a declared error or class. The declaration is part of the API. | 7 |
| **Trial** | 40–59 | Judged across seeds and repeats. Its result is a distribution with a spread. | 7 |
| **Frontier** | < 40 | An interface. The content belongs to whoever plugs in. | 2 |

Five worked examples. CDS scores determinism, not usefulness: the position reader scores 85 and fails on every symmetric copy, while the programmer interface scores 25 and is the reason corewsp exists.

| Capability | G | K | C | S | CDS | Reading |
|---|--:|--:|--:|--:|--:|---|
| COUNT-001, the parameter-count law | 40 | 25 | 20 | 15 | **100** | Exact. Anyone can recount it. Linear. Holds for every network. |
| BOUND-003, the complete bound | 40 | 25 | 8 | 10 | **83** | Exact, with an independently checkable certificate. Exponential in the number of unstable units. ReLU only. |
| READ-004, the position reader | 40 | 25 | 20 | 0 | **85** | Exact on what it reads, but it relies on the compiler's unit order: it reads none of the symmetric copies (§13, takeaway 4). **It exists as the control the structure reader must beat.** |
| CHOOSE-001, choose among k | 24 | 10 | 20 | 15 | **69** | Its value lies between a random pick and the offer (§8.3), and is known only statistically. |
| SOCKET-001, the programmer interface | 0 | 10 | 0 | 15 | **25** | Open. Statistical across repeats. Its cost is whatever the programmer spends. Fully general. |

### The index

Codes are stable: never renumbered, never reused. An anchor cites a section (§) or problem statement (P1–P6) of [the notebook](https://github.com/corewsp/corewsp/blob/main/NOTEBOOK.COREWSP.v0.2.ipynb); "ext of" marks an extension derived from one.

#### ground: 13 capabilities, mean CDS 97.0, 0 implemented

| Code | Capability | Rust entry (`corewsp::ground::`…) | Class | G·K·C·S | CDS | Anchor |
|---|---|---|:-:|:-:|--:|---|
| NUM-001 | exact rationals | `num::Rational` | E | 40·25·15·15 | **95** | §11.3, §15.2 |
| NUM-002 | outward-rounded intervals | `num::Interval` | C | 32·25·20·15 | **92** | ext of §9.4 |
| NUM-003 | float mode with an error bound | `num::float_error` | B | 24·25·20·15 | **84** | §9.4, §11.3 |
| SEED-001 | one seed, named substreams | `seed::Seed::stream` | E | 40·25·20·15 | **100** | §15.2 |
| NET-001 | network value, architecture, addresses | `net::Network, net::Address` | E | 40·25·20·15 | **100** | §1.1, §2.4 |
| NET-002 | forward pass and decision | `net::forward, net::decide` | E | 40·25·20·10 | **95** | §1.1 |
| TEXT-001 | one strict grammar: parse and render | `text::parse, text::render` | E | 40·25·20·15 | **100** | §10.2, §10.3 |
| TEXT-002 | text-length law | `text::length` | E | 40·25·20·15 | **100** | §9.1, §10 |
| EDIT-001 | edits as short programs | `edit::Edit, edit::apply` | E | 40·25·20·15 | **100** | §7.1, §10.2 |
| EDIT-002 | difference of two networks | `edit::diff` | E | 40·25·20·15 | **100** | §10.4, §1.4 |
| EDIT-003 | projection edit | `edit::project_out` | E | 40·25·15·15 | **95** | §7.1 |
| GATE-001 | four validity gates, total | `gate::check` | E | 40·25·20·15 | **100** | §7.2 |
| GATE-002 | stated-output spot check | `gate::spot_check` | E | 40·25·20·15 | **100** | §7.2 |

#### law: 13 capabilities, mean CDS 93.9, 0 implemented

| Code | Capability | Rust entry (`corewsp::law::`…) | Class | G·K·C·S | CDS | Anchor |
|---|---|---|:-:|:-:|--:|---|
| COUNT-001 | parameter-count law | `count::params` | E | 40·25·20·15 | **100** | §1.2 |
| COUNT-002 | edit size and share | `count::edit_size, count::edit_share` | E | 40·25·20·15 | **100** | §1.4 |
| COUNT-003 | compiled-size law | `count::compiled_size` | E | 40·25·20·15 | **100** | §3.5 |
| COUNT-004 | written-network signature | `count::signature` | E | 40·25·20·15 | **100** | §9.3 |
| COUNT-005 | rounding law | `count::rounding_shift` | C | 32·25·20·15 | **92** | §9.4 |
| SYM-001 | unit permutation | `sym::permute` | E | 40·25·20·15 | **100** | §2.1 |
| SYM-002 | positive rescaling (ReLU) | `sym::rescale` | E | 40·25·20·10 | **95** | §2.2 |
| SYM-003 | sign flip (tanh) | `sym::flip` | E | 40·25·20·10 | **95** | §2.3 |
| SYM-004 | canonical form under the symmetries | `sym::canonical` | E | 40·25·15·10 | **90** | §2, §13.4 |
| SYM-005 | symmetric copy | `sym::symmetric_copy` | E | 40·25·20·15 | **100** | §2.4, §14.2 |
| TABLE-001 | exhaustive table | `table::tabulate` | E | 40·25·8·10 | **83** | §4.1 |
| TABLE-002 | functional equality on a domain | `table::same_function` | E | 40·25·8·10 | **83** | P3, §14.3 |
| TABLE-003 | agreement, score, majority floor | `table::agreement, table::majority_floor` | E | 40·25·8·10 | **83** | P1, §14.1 |

#### make: 20 capabilities, mean CDS 94.2, 0 implemented

| Code | Capability | Rust entry (`corewsp::make::`…) | Class | G·K·C·S | CDS | Anchor |
|---|---|---|:-:|:-:|--:|---|
| BUILD-001 | step on an integer form | `build::step` | E | 40·25·20·15 | **100** | §3.1 |
| BUILD-002 | AND, OR, NOT, XOR | `build::conj, disj, neg, xor` | E | 40·25·20·15 | **100** | §3.2 |
| BUILD-003 | parity with n units | `build::parity` | E | 40·25·20·15 | **100** | §3.3 |
| BUILD-004 | priority weights and priority layer | `build::priority, build::priority_layer` | E | 40·25·20·15 | **100** | §3.4 |
| BUILD-005 | rule-list compiler | `build::compile_rules` | E | 40·25·20·15 | **100** | §3.5 |
| BUILD-006 | piecewise-linear curves | `build::curve` | E | 40·25·20·15 | **100** | §3.6 |
| BUILD-007 | saturating soft steps | `build::soft_step` | B | 24·18·20·10 | **72** | §3.7 |
| BUILD-008 | symmetric-function compiler | `build::compile_symmetric` | E | 40·25·20·10 | **95** | ext of §3.3, §3.6 |
| BUILD-009 | truth-table compiler | `build::compile_truth_table` | E | 40·18·8·15 | **81** | ext of §3.2, §13.3 |
| BUILD-010 | recipes: networks written by code | `build::Recipe, build::realize` | E | 40·25·20·15 | **100** | §9.2 |
| GROW-001 | wider: a unit nobody listens to | `grow::add_silent_unit` | E | 40·25·20·15 | **100** | §6.1 |
| GROW-002 | wider: a unit split in two | `grow::split_unit` | E | 40·25·20·15 | **100** | §6.2 |
| GROW-003 | deeper with ReLU | `grow::add_identity_layer` | E | 40·25·20·10 | **95** | §6.3 |
| GROW-004 | deeper with tanh | `grow::add_near_identity_layer` | B | 24·18·20·10 | **72** | §6.4 |
| DATA-001 | rule tables with reference networks | `data::from_rule` | E | 40·25·15·10 | **90** | §4.1 |
| DATA-002 | every allowed parameter checked | `data::check_every_draw` | E | 40·25·8·10 | **83** | §4.1 |
| DATA-003 | relabelled and feature twins | `data::relabel_twin, data::feature_twin` | E | 40·25·20·15 | **100** | §4.2 |
| DATA-004 | aim, select, report split | `data::split` | E | 40·25·20·15 | **100** | §4.3 |
| FAULT-001 | the four planted faults | `fault::plant` | E | 40·25·20·15 | **100** | P2 |
| FAULT-002 | invisibility check | `fault::is_invisible` | E | 40·25·15·15 | **95** | §15.1 |

#### know: 14 capabilities, mean CDS 87.4, 0 implemented

| Code | Capability | Rust entry (`corewsp::know::`…) | Class | G·K·C·S | CDS | Anchor |
|---|---|---|:-:|:-:|--:|---|
| BOUND-001 | interval propagation | `bound::interval` | C | 32·25·20·15 | **92** | ext of §9.4 |
| BOUND-002 | linear relaxation, back-substituted | `bound::linear` | C | 32·25·15·10 | **82** | ext of §9.4 |
| BOUND-003 | complete bound by branch and bound | `bound::complete` | E | 40·25·8·10 | **83** | ext of §4.1 |
| BOUND-004 | decision safety under rounding | `bound::decision_safe` | C | 32·25·20·15 | **92** | §9.4 |
| BOUND-005 | unit status: dead, active, unstable | `bound::unit_status` | C | 32·25·20·10 | **87** | ext of §6.1 |
| READ-001 | the form of a reading | `read::RuleList` | E | 40·25·20·15 | **100** | §13.2 |
| READ-002 | grader: agreement and size | `read::grade` | E | 40·25·8·10 | **83** | §13.3 |
| READ-003 | structure reader | `read::by_structure` | E | 40·25·15·5 | **85** | §13.4 |
| READ-004 | position reader (the control) | `read::by_position` | E | 40·25·20·0 | **85** | §13.4 |
| READ-005 | general reader | `read::general` | B | 24·25·8·10 | **67** | ext of P4 |
| SHRINK-001 | remove dead units | `shrink::drop_dead` | C | 32·25·15·10 | **82** | ext of §6.1 |
| SHRINK-002 | merge proportional duplicates | `shrink::merge_duplicates` | E | 40·25·15·10 | **90** | ext of §6.2, §2.2 |
| SHRINK-003 | remove units nobody listens to | `shrink::drop_unheard` | E | 40·25·20·15 | **100** | ext of §6.1 |
| SHRINK-004 | remove identity layers | `shrink::drop_identity_layers` | E | 40·25·20·10 | **95** | ext of §6.3 |

#### measure: 13 capabilities, mean CDS 94.2, 0 implemented

| Code | Capability | Rust entry (`corewsp::measure::`…) | Class | G·K·C·S | CDS | Anchor |
|---|---|---|:-:|:-:|--:|---|
| ORACLE-001 | budget | `oracle::Budget` | E | 40·25·20·15 | **100** | §11.1 |
| ORACLE-002 | free gates | `oracle::Aim::evaluate (refusals)` | E | 40·25·20·15 | **100** | §11.1, §7.3 |
| ORACLE-003 | evaluate, keeps, report | `oracle::Aim::evaluate, Host::keeps, Host::report` | E | 40·25·20·15 | **100** | §11.2 |
| ORACLE-004 | fresh batches with replacement | `oracle::Batch` | E | 40·25·20·15 | **100** | §11.1, §11.2 |
| ORACLE-005 | two modes, exact re-score | `oracle::rescore_exact` | B | 24·25·20·15 | **84** | §11.3 |
| STAT-001 | standard error and paired SE | `stat::se, stat::se_paired` | E | 40·10·20·15 | **85** | §8.1 |
| STAT-002 | false gain from choosing | `stat::selection_gain` | E | 40·10·20·15 | **85** | §8.2 |
| STAT-003 | offer and choice | `stat::offer, stat::random_pick` | E | 40·10·20·15 | **85** | §8.3 |
| STAT-004 | width against depth | `stat::width, stat::depth` | E | 40·10·20·15 | **85** | §8.4 |
| STAT-005 | four gains | `stat::gains` | E | 40·25·20·15 | **100** | §12.2 |
| STAT-006 | success rules fixed before a run | `stat::SuccessRule, stat::judge` | E | 40·25·20·15 | **100** | §14.3 |
| LEDGER-001 | append-only chained record | `ledger::Ledger::append` | E | 40·25·20·15 | **100** | §15.2 |
| LEDGER-002 | replay to identical bytes | `ledger::replay` | E | 40·25·20·15 | **100** | §15.2 |

#### search: 10 capabilities, mean CDS 73.2, 0 implemented

| Code | Capability | Rust entry (`corewsp::search::`…) | Class | G·K·C·S | CDS | Anchor |
|---|---|---|:-:|:-:|--:|---|
| ARM-001 | no edit | `arm::no_edit` | E | 40·25·20·15 | **100** | §12.1 |
| ARM-002 | reference repair | `arm::reference` | E | 40·25·20·15 | **100** | §12.1 |
| ARM-003 | placebo | `arm::placebo` | S | 12·10·20·15 | **57** | §12.1, §8.5 |
| ARM-004 | random search under a budget | `arm::random_search` | S | 12·10·20·15 | **57** | §12.1, §8.5 |
| ARM-005 | majority floor | `arm::majority` | E | 40·25·20·15 | **100** | §14.1 |
| ARM-006 | trained arm (optional) | `arm::trained (feature)` | S | 12·10·15·10 | **47** | §14.1, §14.5 |
| REPAIR-001 | visible faults by structure | `repair::visible` | B | 24·18·15·5 | **62** | ext of P2 |
| REPAIR-002 | invisible faults by class enumeration | `repair::invisible` | E | 40·18·15·5 | **78** | ext of P2, §12 |
| REPAIR-003 | repair guided by a reading | `repair::from_reading` | B | 24·18·15·5 | **62** | ext of §15.1 |
| CHOOSE-001 | choose among k candidates | `choose::pick` | B | 24·10·20·15 | **69** | P6, §8.3 |

#### host: 8 capabilities, mean CDS 54.4, 0 implemented

| Code | Capability | Rust entry (`corewsp::host::`…) | Class | G·K·C·S | CDS | Anchor |
|---|---|---|:-:|:-:|--:|---|
| TASK-001 | problems P1-P6 as typed values | `task::Task` | E | 40·25·20·15 | **100** | §5 |
| PROTOCOL-001 | arms x controls x repeats | `protocol::run` | E | 40·10·20·15 | **85** | §14.1, §14.2 |
| SOCKET-001 | the programmer interface | `socket::Programmer` | O | 0·10·0·15 | **25** | §1.3 |
| SOCKET-002 | zero-feedback programmer (B = 0) | `socket::once` | O | 0·18·20·15 | **53** | §1.5, §14.1 |
| SOCKET-003 | budgeted programmer (B > 0) | `socket::budgeted` | O | 0·10·0·15 | **25** | §14.1 |
| SOCKET-004 | recipe programmer | `socket::recipe` | O | 0·18·20·15 | **53** | §9.2, §14.5 |
| SOCKET-005 | reader programmer with controls | `socket::reader` | O | 0·18·8·15 | **41** | P4, §13 |
| SOCKET-006 | healthy-network control | `socket::healthy` | O | 0·18·20·15 | **53** | P5, §12.3 |

### Release plan

Each release ships whole strata. The notebook's checks are to be ported one for one as Rust tests; a check group turns green in the release that ships the last module it touches.

| Release | Ships | Capabilities (cumulative) | Notebook check groups turned green | Checks green (cumulative) |
|---|---|--:|---|--:|
| **0.1.0** | ground + law | 26 | nb01_count (10), nb02_symmetry (7) | **17 / 125** |
| **0.2.0** | make | 46 | nb03_vocabulary (17), nb04_datasets (21), nb05_faults (5), nb06_growth (7), nb07_gates (9), nb09_cost (4), nb10_text (9) | **89 / 125** |
| **0.3.0** | know | 60 | nb13_reading (12) | **101 / 125** |
| **0.4.0** | measure | 73 | nb08_measurement (7), nb11_oracle (7) | **115 / 125** |
| **0.5.0** | search | 83 | nb12_arms (10) | **125 / 125** |
| **0.6.0** | host | 91 | (none; the protocol and socket tests are corewsp's own) | **125 / 125** |
| **1.0.0** | the API frozen | 91 | all 125 green on every wheel platform and under 100 seeds | **125 / 125** |

<!-- corewsp:index:end -->

## Trying it

Nothing computes yet, but the structure and the index can be read from either language. The index is new: the
0.0.x releases on crates.io and PyPI predate it, so for now build from this repository.

```python
from corewsp import registry

for c in registry.capabilities()[:3]:
    print(c.code, c.name, c.cds, c.band, c.status)
# NUM-001 exact rationals 95 Law planned
# NUM-002 outward-rounded intervals 92 Proof planned
# NUM-003 float mode with an error bound 84 Proof planned
```

```rust
use corewsp::registry::{Status, CAPABILITIES};

let first = &CAPABILITIES[0];
assert_eq!((first.code, first.cds()), ("NUM-001", 95));
assert!(CAPABILITIES.iter().all(|c| c.status == Status::Planned));
```

Releases ship wheels for Linux (glibc and musl, x86_64 and aarch64), macOS (x86_64 and arm64) and Windows (x64), for
CPython 3.9 and later. Each wheel carries the compiled Rust core, so installing it needs no Rust toolchain.

## Repository layout

```text
lib/rust/                     the crate corewsp (crates.io): standard library only, unsafe code forbidden
lib/python/                   the crate corewsp-py, which maturin builds into the PyPI package corewsp
tests/                        cross-library tests: both halves keep one shape, one version and one README
tools/                        cds.py renders the index, notebook.py runs the notebook, gate.sh runs the whole
                              local gate, bump.py moves both versions
NOTEBOOK.COREWSP.v0.2.ipynb   the mathematics, proven through corewsp as its capabilities ship
SPEC.COREWSP-LLD-1.md         the design: strata, modules, the index, the tests and the release plan
ATTRIBUTIONS.md               the work corewsp builds on
```

`lib/rust` and `lib/python` are standalone crates, each with its own lockfile and build folder; there is no Cargo
workspace. Inside the crate, a Rust path `corewsp::<stratum>::<module>::<name>` has the Python twin
`corewsp.<stratum>.<module>.<name>`.

## Development

```sh
pyenv virtualenv 3.13.15 corewsp && pyenv local corewsp   # any CPython 3.9 or later
python -m pip install 'maturin>=1.16,<2'
tools/gate.sh                                              # both crates, the build, tests/, the README index
```

## Releases

A release is a tag `v<version>` on a commit of `main`. The release workflow checks that both crate versions equal the
tag, runs the gate, builds the wheels and an sdist, and publishes to crates.io and PyPI by Trusted Publishing, with
build provenance attestations. `tools/bump.py <version>` moves both crates and their lockfiles together.

## Acknowledgments

corewsp exists because of the people who opened the subject: Rikiya Takehi, Jayden Teoh, Alex Zhang and Omar Khattab,
who named weight-space programming; Josh Reini, Nazmus Sakib Ahmed, Dennis Gross, the Charité team of Lindholz et al.
and the EPFL team of Varam, Aminosharieh Najafi and Atienza, whose studies the notebook checks and builds on.
[ATTRIBUTIONS.md](https://github.com/corewsp/corewsp/blob/main/ATTRIBUTIONS.md) credits
every source, dataset and tool by name.

## License

Apache-2.0. See [LICENSE](https://github.com/corewsp/corewsp/blob/main/LICENSE).
