//! The capability index: corewsp's plan, held as data in the crate.
//!
//! Each [`Capability`] has a stable code `MODULE-NNN` (never renumbered, never reused), the
//! [`Stratum`] it belongs to, the entry it is planned to have, an anchor in the write-up the
//! design follows, and a [`Status`]. An anchor is a section of that write-up (`"9.4"`), one of
//! its problem statements (`"P2"`), or `"ext 9.4"` for an extension derived from a section.
//!
//! Today every capability is [`Status::Planned`]: the index is a plan, not a claim.
//!
//! # The Core Determinism Score
//!
//! CDS asks of each capability how much of its result is fixed by mathematics inside the crate,
//! and how much is decided by something outside it. It is the sum of four parts, from 0 to 100:
//! [`Guarantee`] (what the output promises), [`Check`] (how a second party confirms one output),
//! [`Cost`] (its cost law) and [`Scope`] (what it covers). Its five [`Band`]s say which kind of
//! test each capability needs. CDS scores determinism, not usefulness.

/// The seven strata, in dependency order. A stratum may use only the strata before it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stratum {
    /// What is a number, a network, a text and an edit, and is a given value admissible?
    Ground,
    /// What holds for every network: its size, its symmetries, its values on a domain?
    Law,
    /// How is a network, a table or a broken network produced from a specification?
    Make,
    /// What does a given network compute, provably, and how small can it be made?
    Know,
    /// What does a score say under a budget, and how is it recorded?
    Measure,
    /// What can be done to a network with nobody reasoning?
    Search,
    /// How is a problem posed to a programmer, and how is the answer judged?
    Host,
}

impl Stratum {
    /// All seven, in dependency order.
    pub const ALL: [Stratum; 7] = [
        Self::Ground,
        Self::Law,
        Self::Make,
        Self::Know,
        Self::Measure,
        Self::Search,
        Self::Host,
    ];

    /// The stratum's one-word name, which is also its path segment in Rust and in Python.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ground => "ground",
            Self::Law => "law",
            Self::Make => "make",
            Self::Know => "know",
            Self::Measure => "measure",
            Self::Search => "search",
            Self::Host => "host",
        }
    }

    /// The question the stratum answers.
    pub const fn question(self) -> &'static str {
        match self {
            Self::Ground => {
                "What is a number, a network, a text and an edit, and is a given value admissible?"
            }
            Self::Law => {
                "What holds for every network: its size, its symmetries, its values on a domain?"
            }
            Self::Make => {
                "How is a network, a table or a broken network produced from a specification?"
            }
            Self::Know => {
                "What does a given network compute, provably, and how small can it be made?"
            }
            Self::Measure => "What does a score say under a budget, and how is it recorded?",
            Self::Search => "What can be done to a network with nobody reasoning?",
            Self::Host => "How is a problem posed to a programmer, and how is the answer judged?",
        }
    }

    /// Its modules. A module name is unique across all strata.
    pub const fn modules(self) -> &'static [&'static str] {
        match self {
            Self::Ground => &["num", "seed", "net", "text", "edit", "gate"],
            Self::Law => &["count", "sym", "table"],
            Self::Make => &["build", "grow", "data", "fault"],
            Self::Know => &["bound", "read", "shrink"],
            Self::Measure => &["oracle", "stat", "ledger"],
            Self::Search => &["arm", "repair", "choose"],
            Self::Host => &["task", "protocol", "socket"],
        }
    }

    /// The release planned to ship it.
    pub const fn release(self) -> &'static str {
        match self {
            Self::Ground => "0.1.0",
            Self::Law => "0.1.0",
            Self::Make => "0.2.0",
            Self::Know => "0.3.0",
            Self::Measure => "0.4.0",
            Self::Search => "0.5.0",
            Self::Host => "0.6.0",
        }
    }

    /// Its place in dependency order, counted from 1.
    pub const fn rank(self) -> u8 {
        self as u8 + 1
    }

    /// The stratum that holds `module`, if any does.
    pub fn of_module(module: &str) -> Option<Stratum> {
        Self::ALL
            .into_iter()
            .find(|s| s.modules().contains(&module))
    }

    /// Its capabilities, in index order.
    pub fn capabilities(self) -> impl Iterator<Item = &'static Capability> {
        CAPABILITIES.iter().filter(move |c| c.stratum == self)
    }
}

/// G, the guarantee: what the output promises.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Guarantee {
    /// E, 40 points: the output is the mathematical answer, an equality with no tolerance.
    Exact,
    /// C, 32 points: a sound enclosure or a proof. Never wrong, but it may be loose or answer
    /// "unknown".
    Certified,
    /// B, 24 points: right within a stated error, or complete only within a declared class.
    Bounded,
    /// S, 12 points: a random procedure, reproducible from the seed. Its meaning is a
    /// distribution.
    Seeded,
    /// O, 0 points: decided by a programmer outside the crate. corewsp hosts it, measures it and
    /// records it.
    Open,
}

impl Guarantee {
    /// All five, from most to least determined.
    pub const ALL: [Guarantee; 5] = [
        Self::Exact,
        Self::Certified,
        Self::Bounded,
        Self::Seeded,
        Self::Open,
    ];

    /// Its share of CDS.
    pub const fn points(self) -> u8 {
        match self {
            Self::Exact => 40,
            Self::Certified => 32,
            Self::Bounded => 24,
            Self::Seeded => 12,
            Self::Open => 0,
        }
    }

    /// Its one-letter class: E, C, B, S or O.
    pub const fn letter(self) -> &'static str {
        match self {
            Self::Exact => "E",
            Self::Certified => "C",
            Self::Bounded => "B",
            Self::Seeded => "S",
            Self::Open => "O",
        }
    }

    /// Its name in one lowercase word.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Exact => "exact",
            Self::Certified => "certified",
            Self::Bounded => "bounded",
            Self::Seeded => "seeded",
            Self::Open => "open",
        }
    }
}

/// K, checkability: how a second party confirms one output.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Check {
    /// 25 points: an independent check, cheaper than producing the output and trusting nothing
    /// of the producer, such as a recount, a re-evaluation or a certificate check.
    Independent,
    /// 18 points: only by enumerating a finite domain or a finite class.
    Exhaustive,
    /// 10 points: only across repeats or seeds, with a standard error.
    Statistical,
    /// 0 points: no check.
    Unchecked,
}

impl Check {
    /// All four, from most to least checkable.
    pub const ALL: [Check; 4] = [
        Self::Independent,
        Self::Exhaustive,
        Self::Statistical,
        Self::Unchecked,
    ];

    /// Its share of CDS.
    pub const fn points(self) -> u8 {
        match self {
            Self::Independent => 25,
            Self::Exhaustive => 18,
            Self::Statistical => 10,
            Self::Unchecked => 0,
        }
    }
}

/// C, the cost law.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cost {
    /// 20 points: linear in the size of the input: weights, characters or table points.
    Linear,
    /// 15 points: polynomial.
    Polynomial,
    /// 8 points: exponential in one declared small parameter (input bits, unstable units, a size
    /// cap), and polynomial otherwise.
    Exponential,
    /// 0 points: no law. The cost is whatever a programmer spends within the budget.
    Open,
}

impl Cost {
    /// All four, from cheapest to least lawful.
    pub const ALL: [Cost; 4] = [
        Self::Linear,
        Self::Polynomial,
        Self::Exponential,
        Self::Open,
    ];

    /// Its share of CDS.
    pub const fn points(self) -> u8 {
        match self {
            Self::Linear => 20,
            Self::Polynomial => 15,
            Self::Exponential => 8,
            Self::Open => 0,
        }
    }
}

/// S, the scope.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Scope {
    /// 15 points: the whole core class: every feed-forward network, both activations, every
    /// architecture.
    Core,
    /// 10 points: a declared subclass: ReLU only, tanh only, integer inputs, or a finite domain.
    Subclass,
    /// 5 points: one construction family: the networks the compiler writes, or the four planted
    /// faults.
    Family,
    /// 0 points: one convention: it relies on a layout that the symmetries destroy.
    Convention,
}

impl Scope {
    /// All four, from widest to narrowest.
    pub const ALL: [Scope; 4] = [Self::Core, Self::Subclass, Self::Family, Self::Convention];

    /// Its share of CDS.
    pub const fn points(self) -> u8 {
        match self {
            Self::Core => 15,
            Self::Subclass => 10,
            Self::Family => 5,
            Self::Convention => 0,
        }
    }
}

/// The five bands of CDS, from most determined to most open.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Band {
    /// CDS of 95 or more. Ships as a law: exact, cheap and general. A failure is a bug.
    Law,
    /// CDS 80 to 94. Exact or certified, but costlier or narrower. A failure is a bug in its
    /// domain.
    Proof,
    /// CDS 60 to 79. Guaranteed within a declared error or class. The declaration is part of the
    /// API.
    Bound,
    /// CDS 40 to 59. Judged across seeds and repeats. Its result is a distribution with a spread.
    Trial,
    /// CDS below 40. An interface. The content belongs to whoever plugs in.
    Frontier,
}

impl Band {
    /// All five, from most determined to most open.
    pub const ALL: [Band; 5] = [
        Self::Law,
        Self::Proof,
        Self::Bound,
        Self::Trial,
        Self::Frontier,
    ];

    /// Its name.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Law => "Law",
            Self::Proof => "Proof",
            Self::Bound => "Bound",
            Self::Trial => "Trial",
            Self::Frontier => "Frontier",
        }
    }

    /// The lowest CDS in the band.
    pub const fn low(self) -> u8 {
        match self {
            Self::Law => 95,
            Self::Proof => 80,
            Self::Bound => 60,
            Self::Trial => 40,
            Self::Frontier => 0,
        }
    }

    /// The band a score falls in.
    pub const fn of(score: u8) -> Band {
        if score >= 95 {
            Self::Law
        } else if score >= 80 {
            Self::Proof
        } else if score >= 60 {
            Self::Bound
        } else if score >= 40 {
            Self::Trial
        } else {
            Self::Frontier
        }
    }
}

/// Whether a capability exists yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    /// Designed and indexed, not implemented.
    Planned,
    /// Implemented, with its law, its refusals and at least one test.
    Implemented,
}

impl Status {
    /// Its name in one lowercase word.
    pub const fn word(self) -> &'static str {
        match self {
            Self::Planned => "planned",
            Self::Implemented => "implemented",
        }
    }
}

/// One capability of corewsp.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Capability {
    /// Its stable code, `MODULE-NNN`.
    pub code: &'static str,
    /// What it is, in a few words.
    pub name: &'static str,
    /// The stratum it belongs to.
    pub stratum: Stratum,
    /// G: what its output promises.
    pub guarantee: Guarantee,
    /// K: how a second party confirms one output.
    pub check: Check,
    /// C: its cost law.
    pub cost: Cost,
    /// S: what it covers.
    pub scope: Scope,
    /// Where it comes from in the write-up the design follows.
    pub anchor: &'static str,
    /// Its planned entry, relative to its stratum: `module::name`.
    pub entry: &'static str,
    /// Whether it exists yet.
    pub status: Status,
}

impl Capability {
    /// Its module: the first segment of its entry.
    pub fn module(&self) -> &'static str {
        match self.entry.split_once("::") {
            Some((module, _)) => module,
            None => self.entry,
        }
    }

    /// Its Core Determinism Score, G + K + C + S, from 0 to 100.
    pub const fn cds(&self) -> u8 {
        self.guarantee.points() + self.check.points() + self.cost.points() + self.scope.points()
    }

    /// The band its score falls in.
    pub const fn band(&self) -> Band {
        Band::of(self.cds())
    }

    /// Whether it is an extension derived from the write-up rather than taken from it.
    pub fn is_extension(&self) -> bool {
        self.anchor.starts_with("ext ")
    }
}

/// The capability with this code, if there is one.
pub fn find(code: &str) -> Option<&'static Capability> {
    CAPABILITIES.iter().find(|c| c.code == code)
}

#[allow(clippy::too_many_arguments)]
const fn planned(
    code: &'static str,
    stratum: Stratum,
    name: &'static str,
    guarantee: Guarantee,
    check: Check,
    cost: Cost,
    scope: Scope,
    anchor: &'static str,
    entry: &'static str,
) -> Capability {
    Capability {
        code,
        name,
        stratum,
        guarantee,
        check,
        cost,
        scope,
        anchor,
        entry,
        status: Status::Planned,
    }
}

/// The index: every capability, grouped by stratum, in a fixed order.
#[rustfmt::skip]
pub static CAPABILITIES: &[Capability] = {
    use Stratum::*;
    use {Check as K, Cost as C, Guarantee as G, Scope as S};
    &[
        // ground
        planned("NUM-001", Ground, "exact rationals", G::Exact, K::Independent, C::Polynomial, S::Core, "11.3, 15.2", "num::Rational"),
        planned("NUM-002", Ground, "outward-rounded intervals", G::Certified, K::Independent, C::Linear, S::Core, "ext 9.4", "num::Interval"),
        planned("NUM-003", Ground, "float mode with an error bound", G::Bounded, K::Independent, C::Linear, S::Core, "9.4, 11.3", "num::float_error"),
        planned("SEED-001", Ground, "one seed, named substreams", G::Exact, K::Independent, C::Linear, S::Core, "15.2", "seed::Seed::stream"),
        planned("NET-001", Ground, "network value, architecture, addresses", G::Exact, K::Independent, C::Linear, S::Core, "1.1, 2.4", "net::Network, net::Address"),
        planned("NET-002", Ground, "forward pass and decision", G::Exact, K::Independent, C::Linear, S::Subclass, "1.1", "net::forward, net::decide"),
        planned("TEXT-001", Ground, "one strict grammar: parse and render", G::Exact, K::Independent, C::Linear, S::Core, "10.2, 10.3", "text::parse, text::render"),
        planned("TEXT-002", Ground, "text-length law", G::Exact, K::Independent, C::Linear, S::Core, "9.1, 10", "text::length"),
        planned("EDIT-001", Ground, "edits as short programs", G::Exact, K::Independent, C::Linear, S::Core, "7.1, 10.2", "edit::Edit, edit::apply"),
        planned("EDIT-002", Ground, "difference of two networks", G::Exact, K::Independent, C::Linear, S::Core, "10.4, 1.4", "edit::diff"),
        planned("EDIT-003", Ground, "projection edit", G::Exact, K::Independent, C::Polynomial, S::Core, "7.1", "edit::project_out"),
        planned("GATE-001", Ground, "four validity gates, total", G::Exact, K::Independent, C::Linear, S::Core, "7.2", "gate::check"),
        planned("GATE-002", Ground, "stated-output spot check", G::Exact, K::Independent, C::Linear, S::Core, "7.2", "gate::spot_check"),
        // law
        planned("COUNT-001", Law, "parameter-count law", G::Exact, K::Independent, C::Linear, S::Core, "1.2", "count::params"),
        planned("COUNT-002", Law, "edit size and share", G::Exact, K::Independent, C::Linear, S::Core, "1.4", "count::edit_size, count::edit_share"),
        planned("COUNT-003", Law, "compiled-size law", G::Exact, K::Independent, C::Linear, S::Core, "3.5", "count::compiled_size"),
        planned("COUNT-004", Law, "written-network signature", G::Exact, K::Independent, C::Linear, S::Core, "9.3", "count::signature"),
        planned("COUNT-005", Law, "rounding law", G::Certified, K::Independent, C::Linear, S::Core, "9.4", "count::rounding_shift"),
        planned("SYM-001", Law, "unit permutation", G::Exact, K::Independent, C::Linear, S::Core, "2.1", "sym::permute"),
        planned("SYM-002", Law, "positive rescaling (ReLU)", G::Exact, K::Independent, C::Linear, S::Subclass, "2.2", "sym::rescale"),
        planned("SYM-003", Law, "sign flip (tanh)", G::Exact, K::Independent, C::Linear, S::Subclass, "2.3", "sym::flip"),
        planned("SYM-004", Law, "canonical form under the symmetries", G::Exact, K::Independent, C::Polynomial, S::Subclass, "2, 13.4", "sym::canonical"),
        planned("SYM-005", Law, "symmetric copy", G::Exact, K::Independent, C::Linear, S::Core, "2.4, 14.2", "sym::symmetric_copy"),
        planned("TABLE-001", Law, "exhaustive table", G::Exact, K::Independent, C::Exponential, S::Subclass, "4.1", "table::tabulate"),
        planned("TABLE-002", Law, "functional equality on a domain", G::Exact, K::Independent, C::Exponential, S::Subclass, "P3, 14.3", "table::same_function"),
        planned("TABLE-003", Law, "agreement, score, majority floor", G::Exact, K::Independent, C::Exponential, S::Subclass, "P1, 14.1", "table::agreement, table::majority_floor"),
        // make
        planned("BUILD-001", Make, "step on an integer form", G::Exact, K::Independent, C::Linear, S::Core, "3.1", "build::step"),
        planned("BUILD-002", Make, "AND, OR, NOT, XOR", G::Exact, K::Independent, C::Linear, S::Core, "3.2", "build::conj, disj, neg, xor"),
        planned("BUILD-003", Make, "parity with n units", G::Exact, K::Independent, C::Linear, S::Core, "3.3", "build::parity"),
        planned("BUILD-004", Make, "priority weights and priority layer", G::Exact, K::Independent, C::Linear, S::Core, "3.4", "build::priority, build::priority_layer"),
        planned("BUILD-005", Make, "rule-list compiler", G::Exact, K::Independent, C::Linear, S::Core, "3.5", "build::compile_rules"),
        planned("BUILD-006", Make, "piecewise-linear curves", G::Exact, K::Independent, C::Linear, S::Core, "3.6", "build::curve"),
        planned("BUILD-007", Make, "saturating soft steps", G::Bounded, K::Exhaustive, C::Linear, S::Subclass, "3.7", "build::soft_step"),
        planned("BUILD-008", Make, "symmetric-function compiler", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 3.3, 3.6", "build::compile_symmetric"),
        planned("BUILD-009", Make, "truth-table compiler", G::Exact, K::Exhaustive, C::Exponential, S::Core, "ext 3.2, 13.3", "build::compile_truth_table"),
        planned("BUILD-010", Make, "recipes: networks written by code", G::Exact, K::Independent, C::Linear, S::Core, "9.2", "build::Recipe, build::realize"),
        planned("GROW-001", Make, "wider: a unit nobody listens to", G::Exact, K::Independent, C::Linear, S::Core, "6.1", "grow::add_silent_unit"),
        planned("GROW-002", Make, "wider: a unit split in two", G::Exact, K::Independent, C::Linear, S::Core, "6.2", "grow::split_unit"),
        planned("GROW-003", Make, "deeper with ReLU", G::Exact, K::Independent, C::Linear, S::Subclass, "6.3", "grow::add_identity_layer"),
        planned("GROW-004", Make, "deeper with tanh", G::Bounded, K::Exhaustive, C::Linear, S::Subclass, "6.4", "grow::add_near_identity_layer"),
        planned("DATA-001", Make, "rule tables with reference networks", G::Exact, K::Independent, C::Polynomial, S::Subclass, "4.1", "data::from_rule"),
        planned("DATA-002", Make, "every allowed parameter checked", G::Exact, K::Independent, C::Exponential, S::Subclass, "4.1", "data::check_every_draw"),
        planned("DATA-003", Make, "relabelled and feature twins", G::Exact, K::Independent, C::Linear, S::Core, "4.2", "data::relabel_twin, data::feature_twin"),
        planned("DATA-004", Make, "aim, select, report split", G::Exact, K::Independent, C::Linear, S::Core, "4.3", "data::split"),
        planned("FAULT-001", Make, "the four planted faults", G::Exact, K::Independent, C::Linear, S::Core, "P2", "fault::plant"),
        planned("FAULT-002", Make, "invisibility check", G::Exact, K::Independent, C::Polynomial, S::Core, "15.1", "fault::is_invisible"),
        // know
        planned("BOUND-001", Know, "interval propagation", G::Certified, K::Independent, C::Linear, S::Core, "ext 9.4", "bound::interval"),
        planned("BOUND-002", Know, "linear relaxation, back-substituted", G::Certified, K::Independent, C::Polynomial, S::Subclass, "ext 9.4", "bound::linear"),
        planned("BOUND-003", Know, "complete bound by branch and bound", G::Exact, K::Independent, C::Exponential, S::Subclass, "ext 4.1", "bound::complete"),
        planned("BOUND-004", Know, "decision safety under rounding", G::Certified, K::Independent, C::Linear, S::Core, "9.4", "bound::decision_safe"),
        planned("BOUND-005", Know, "unit status: dead, active, unstable", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 6.1", "bound::unit_status"),
        planned("READ-001", Know, "the form of a reading", G::Exact, K::Independent, C::Linear, S::Core, "13.2", "read::RuleList"),
        planned("READ-002", Know, "grader: agreement and size", G::Exact, K::Independent, C::Exponential, S::Subclass, "13.3", "read::grade"),
        planned("READ-003", Know, "structure reader", G::Exact, K::Independent, C::Polynomial, S::Family, "13.4", "read::by_structure"),
        planned("READ-004", Know, "position reader (the control)", G::Exact, K::Independent, C::Linear, S::Convention, "13.4", "read::by_position"),
        planned("READ-005", Know, "general reader", G::Bounded, K::Independent, C::Exponential, S::Subclass, "ext P4", "read::general"),
        planned("SHRINK-001", Know, "remove dead units", G::Certified, K::Independent, C::Polynomial, S::Subclass, "ext 6.1", "shrink::drop_dead"),
        planned("SHRINK-002", Know, "merge proportional duplicates", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 6.2, 2.2", "shrink::merge_duplicates"),
        planned("SHRINK-003", Know, "remove units nobody listens to", G::Exact, K::Independent, C::Linear, S::Core, "ext 6.1", "shrink::drop_unheard"),
        planned("SHRINK-004", Know, "remove identity layers", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 6.3", "shrink::drop_identity_layers"),
        // measure
        planned("ORACLE-001", Measure, "budget", G::Exact, K::Independent, C::Linear, S::Core, "11.1", "oracle::Budget"),
        planned("ORACLE-002", Measure, "free gates", G::Exact, K::Independent, C::Linear, S::Core, "11.1, 7.3", "oracle::Aim::evaluate (refusals)"),
        planned("ORACLE-003", Measure, "evaluate, keeps, report", G::Exact, K::Independent, C::Linear, S::Core, "11.2", "oracle::Aim::evaluate, Host::keeps, Host::report"),
        planned("ORACLE-004", Measure, "fresh batches with replacement", G::Exact, K::Independent, C::Linear, S::Core, "11.1, 11.2", "oracle::Batch"),
        planned("ORACLE-005", Measure, "two modes, exact re-score", G::Bounded, K::Independent, C::Linear, S::Core, "11.3", "oracle::rescore_exact"),
        planned("STAT-001", Measure, "standard error and paired SE", G::Exact, K::Statistical, C::Linear, S::Core, "8.1", "stat::se, stat::se_paired"),
        planned("STAT-002", Measure, "false gain from choosing", G::Exact, K::Statistical, C::Linear, S::Core, "8.2", "stat::selection_gain"),
        planned("STAT-003", Measure, "offer and choice", G::Exact, K::Statistical, C::Linear, S::Core, "8.3", "stat::offer, stat::random_pick"),
        planned("STAT-004", Measure, "width against depth", G::Exact, K::Statistical, C::Linear, S::Core, "8.4", "stat::width, stat::depth"),
        planned("STAT-005", Measure, "four gains", G::Exact, K::Independent, C::Linear, S::Core, "12.2", "stat::gains"),
        planned("STAT-006", Measure, "success rules fixed before a run", G::Exact, K::Independent, C::Linear, S::Core, "14.3", "stat::SuccessRule, stat::judge"),
        planned("LEDGER-001", Measure, "append-only chained record", G::Exact, K::Independent, C::Linear, S::Core, "15.2", "ledger::Ledger::append"),
        planned("LEDGER-002", Measure, "replay to identical bytes", G::Exact, K::Independent, C::Linear, S::Core, "15.2", "ledger::replay"),
        // search
        planned("ARM-001", Search, "no edit", G::Exact, K::Independent, C::Linear, S::Core, "12.1", "arm::no_edit"),
        planned("ARM-002", Search, "reference repair", G::Exact, K::Independent, C::Linear, S::Core, "12.1", "arm::reference"),
        planned("ARM-003", Search, "placebo", G::Seeded, K::Statistical, C::Linear, S::Core, "12.1, 8.5", "arm::placebo"),
        planned("ARM-004", Search, "random search under a budget", G::Seeded, K::Statistical, C::Linear, S::Core, "12.1, 8.5", "arm::random_search"),
        planned("ARM-005", Search, "majority floor", G::Exact, K::Independent, C::Linear, S::Core, "14.1", "arm::majority"),
        planned("ARM-006", Search, "trained arm (optional)", G::Seeded, K::Statistical, C::Polynomial, S::Subclass, "14.1, 14.5", "arm::trained (feature)"),
        planned("REPAIR-001", Search, "visible faults by structure", G::Bounded, K::Exhaustive, C::Polynomial, S::Family, "ext P2", "repair::visible"),
        planned("REPAIR-002", Search, "invisible faults by class enumeration", G::Exact, K::Exhaustive, C::Polynomial, S::Family, "ext P2, 12", "repair::invisible"),
        planned("REPAIR-003", Search, "repair guided by a reading", G::Bounded, K::Exhaustive, C::Polynomial, S::Family, "ext 15.1", "repair::from_reading"),
        planned("CHOOSE-001", Search, "choose among k candidates", G::Bounded, K::Statistical, C::Linear, S::Core, "P6, 8.3", "choose::pick"),
        // host
        planned("TASK-001", Host, "problems P1-P6 as typed values", G::Exact, K::Independent, C::Linear, S::Core, "5", "task::Task"),
        planned("PROTOCOL-001", Host, "arms x controls x repeats", G::Exact, K::Statistical, C::Linear, S::Core, "14.1, 14.2", "protocol::run"),
        planned("SOCKET-001", Host, "the programmer interface", G::Open, K::Statistical, C::Open, S::Core, "1.3", "socket::Programmer"),
        planned("SOCKET-002", Host, "zero-feedback programmer (B = 0)", G::Open, K::Exhaustive, C::Linear, S::Core, "1.5, 14.1", "socket::once"),
        planned("SOCKET-003", Host, "budgeted programmer (B > 0)", G::Open, K::Statistical, C::Open, S::Core, "14.1", "socket::budgeted"),
        planned("SOCKET-004", Host, "recipe programmer", G::Open, K::Exhaustive, C::Linear, S::Core, "9.2, 14.5", "socket::recipe"),
        planned("SOCKET-005", Host, "reader programmer with controls", G::Open, K::Exhaustive, C::Exponential, S::Core, "P4, 13", "socket::reader"),
        planned("SOCKET-006", Host, "healthy-network control", G::Open, K::Exhaustive, C::Linear, S::Core, "P5, 12.3", "socket::healthy"),
    ]
};

/// One group of the write-up's checks. Each group is to be ported as one conformance test file,
/// `tests/nb<chapter>_<name>.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CheckGroup {
    /// The chapter whose checks the group ports.
    pub chapter: u8,
    /// The group's name.
    pub name: &'static str,
    /// The number of checks in each of the chapter's checking cells.
    pub checks: &'static [u16],
    /// The modules its checks touch.
    pub modules: &'static [&'static str],
}

impl CheckGroup {
    /// The number of checks it holds.
    pub fn total(&self) -> u16 {
        self.checks.iter().sum()
    }

    /// The name of its test file, without the extension.
    pub fn file(&self) -> String {
        format!("nb{:02}_{}", self.chapter, self.name)
    }

    /// The stratum whose release can turn the group green: the last stratum among the modules
    /// it touches. `None` if it names a module no stratum holds.
    pub fn stratum(&self) -> Option<Stratum> {
        let mut last = None;
        for module in self.modules {
            last = last.max(Some(Stratum::of_module(module)?));
        }
        last
    }
}

const fn group(
    chapter: u8,
    name: &'static str,
    checks: &'static [u16],
    modules: &'static [&'static str],
) -> CheckGroup {
    CheckGroup {
        chapter,
        name,
        checks,
        modules,
    }
}

/// The write-up's checks, one group per chapter, to be ported one for one as Rust tests.
#[rustfmt::skip]
pub static CONFORMANCE: &[CheckGroup] = &[
    group(1, "count", &[10], &["count"]),
    group(2, "symmetry", &[7], &["seed", "num", "net", "sym", "table"]),
    group(3, "vocabulary", &[17], &["build", "table"]),
    group(4, "datasets", &[13, 8], &["data", "build", "table"]),
    group(5, "faults", &[5], &["fault", "data"]),
    group(6, "growth", &[7], &["grow", "data", "table"]),
    group(7, "gates", &[9], &["gate", "edit", "data", "fault", "build"]),
    group(8, "measurement", &[7], &["stat", "seed"]),
    group(9, "cost", &[4], &["count", "data", "build"]),
    group(10, "text", &[9], &["text", "edit", "data", "fault"]),
    group(11, "oracle", &[7], &["oracle", "data", "fault"]),
    group(12, "arms", &[10], &["arm", "oracle", "stat"]),
    group(13, "reading", &[12], &["read", "sym", "data", "fault"]),
];

/// The number of checks the write-up's last cell reports.
pub const NOTEBOOK_CHECKS: u16 = 125;
