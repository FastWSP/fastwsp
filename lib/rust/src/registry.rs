//! The capability index, held as data in the crate.
//!
//! Each [`Capability`] has a stable code `MODULE-NAME` (never reused), the [`Stratum`] it belongs
//! to, its entry, an anchor in the notebook (`FASTWSP-NOTEBOOK.ipynb`),
//! a credit to the work it rests on, the published method it implements with its [`Relation`] to
//! it, and a [`Status`]. An anchor is a section of the notebook (`"9.4"`), one of its problem
//! statements (`"P2"`), or `"ext 9.4"` for an extension derived from a section.
//!
//! # The Core Determinism Score
//!
//! CDS asks of each capability how much of its result is fixed by mathematics inside the crate,
//! and how much is decided by something outside it. It is the sum of four parts, from 0 to 100:
//! [`Guarantee`] (what the output promises), [`Check`] (how a second party confirms one output),
//! [`Cost`] (its cost law) and [`Scope`] (what it covers). Its five [`Band`]s say which kind of
//! test each capability needs. CDS scores determinism, not usefulness.
#![doc = include_str!("../doc/levels.md")]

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
            Self::Ground => &[
                "num", "seed", "net", "text", "edit", "gate", "block", "lex", "vec", "lp", "graph",
                "bits", "align", "span", "scan", "pick", "tally", "wide", "token", "logic", "fact",
                "pattern", "assign",
            ],
            Self::Law => &["count", "sym", "table"],
            Self::Make => &["build", "grow", "data", "fault", "concept"],
            Self::Know => &["bound", "read", "shrink", "infer"],
            Self::Measure => &["oracle", "stat", "rank", "ledger", "score", "sample"],
            Self::Search => &["arm", "repair", "choose"],
            Self::Host => &["task", "protocol", "socket"],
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
    /// O, 0 points: decided by a programmer outside the crate. fastwsp hosts it, measures it and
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

/// How a capability relates to the published method it implements.
///
/// A method is published when its source defines what the capability computes: an algorithm, a
/// construction, a language or a measure. A practice of a study, such as how it ran its
/// experiments, a figure the capability is checked against, or a fact it rests on, is credited and
/// is not a method.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Relation {
    /// It computes the method as its source publishes it.
    AsPublished,
    /// It computes the method with a departure, named here. Not to be confused with an extension
    /// of the notebook ([`Capability::is_extension`]), which is about the anchor.
    Extended(&'static str),
    /// fastwsp's own: it implements no published method. Its credit, if any, names the practice,
    /// figure or fact it rests on.
    Own,
}

impl Relation {
    /// Its name: `as published`, `extended` or `own`.
    pub const fn word(self) -> &'static str {
        match self {
            Self::AsPublished => "as published",
            Self::Extended(_) => "extended",
            Self::Own => "own",
        }
    }

    /// The departure from the published method; empty unless it is [`Relation::Extended`].
    pub const fn departure(self) -> &'static str {
        match self {
            Self::Extended(departure) => departure,
            Self::AsPublished | Self::Own => "",
        }
    }
}

/// One capability of fastwsp.
///
/// It is non-exhaustive: a later attribute is an addition, so a caller reads the fields and never
/// builds or matches a whole one.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Capability {
    /// Its stable code, `MODULE-NAME`: its module in capitals, a dash, and the name of the method in capital words
    /// joined by dashes, for example `GROW-NET2WIDER`.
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
    /// Where it is stated in the notebook: a section (`3.7`), a problem statement (`P2`), or `ext ` and the
    /// section an extension is derived from.
    pub anchor: &'static str,
    /// Its entry: the paths, relative to its stratum, of the public items that implement it,
    /// each `module::name` or `module::Type::method`, all in its own module.
    pub entry: &'static [&'static str],
    /// Whose work it rests on, as authors and year, for example `Chen, Goodfellow & Shlens 2015`; empty when the
    /// method has no attributable origin. Each name is credited in full in `ATTRIBUTIONS.md`.
    pub credit: &'static str,
    /// The published method it implements, by the name its source gives it, for example
    /// `Net2WiderNet`; empty when it is fastwsp's own.
    pub method: &'static str,
    /// How it relates to that method: as published, extended with its departure named, or
    /// fastwsp's own.
    pub relation: Relation,
    /// Whether it exists yet.
    pub status: Status,
    /// The codes of the capabilities whose laws its own law cites, in index order: a wrong one of
    /// them could make it wrong. This is what Parnas calls *uses* (Proc. 3rd ICSE, 1978, p. 268),
    /// which a call need not be. None is of a later stratum, and none rests on it, directly or
    /// through others.
    pub rests_on: &'static [&'static str],
    /// The codes of the capabilities whose types, values or calls its code holds or passes on
    /// without relying on their laws, in index order: a number held, a seed passed on, a value
    /// recorded as it came. None is of a later stratum. What its code reaches is the two lists
    /// together.
    pub carries: &'static [&'static str],
    /// The codes of the capabilities a second party runs to confirm one of its outputs, as its
    /// check says, in index order; empty when the check needs none, as a recount by hand. None
    /// rests on it.
    pub checked_by: &'static [&'static str],
}

impl Capability {
    /// Its module: the first segment of its entry's paths.
    pub fn module(&self) -> &'static str {
        let first = self.entry.first().copied().unwrap_or_default();
        first.split_once("::").map_or(first, |(module, _)| module)
    }

    /// Its Core Determinism Score, G + K + C + S, from 0 to 100.
    pub const fn cds(&self) -> u8 {
        self.guarantee.points() + self.check.points() + self.cost.points() + self.scope.points()
    }

    /// The band its score falls in.
    pub const fn band(&self) -> Band {
        Band::of(self.cds())
    }

    /// Whether it is an extension derived from the notebook rather than stated in it.
    pub fn is_extension(&self) -> bool {
        self.anchor.starts_with("ext ")
    }
    /// It computes `method` as its source publishes it.
    const fn published(self, method: &'static str) -> Self {
        Self {
            method,
            relation: Relation::AsPublished,
            ..self
        }
    }

    /// It computes `method` with the departure named.
    const fn extended(self, method: &'static str, departure: &'static str) -> Self {
        Self {
            method,
            relation: Relation::Extended(departure),
            ..self
        }
    }

    /// Its law cites the laws of `codes`.
    const fn rests_on(self, codes: &'static [&'static str]) -> Self {
        Self {
            rests_on: codes,
            ..self
        }
    }

    /// Its code holds or passes on what `codes` give, relying on none of their laws.
    const fn carries(self, codes: &'static [&'static str]) -> Self {
        Self {
            carries: codes,
            ..self
        }
    }

    /// A second party confirms its outputs by running `codes`.
    const fn checked_by(self, codes: &'static [&'static str]) -> Self {
        Self {
            checked_by: codes,
            ..self
        }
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
    entry: &'static [&'static str],
    credit: &'static str,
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
        credit,
        method: "",
        relation: Relation::Own,
        status: Status::Planned,
        rests_on: &[],
        carries: &[],
        checked_by: &[],
    }
}

#[allow(clippy::too_many_arguments)]
const fn implemented(
    code: &'static str,
    stratum: Stratum,
    name: &'static str,
    guarantee: Guarantee,
    check: Check,
    cost: Cost,
    scope: Scope,
    anchor: &'static str,
    entry: &'static [&'static str],
    credit: &'static str,
) -> Capability {
    Capability {
        status: Status::Implemented,
        ..planned(
            code, stratum, name, guarantee, check, cost, scope, anchor, entry, credit,
        )
    }
}

/// The index: every capability, grouped by stratum, in a fixed order.
#[rustfmt::skip]
pub static CAPABILITIES: &[Capability] = {
    use Stratum::*;
    use {Check as K, Cost as C, Guarantee as G, Scope as S};
    &[
        // ground
        implemented("NUM-RATIONAL", Ground, "exact rationals", G::Exact, K::Independent, C::Linear, S::Subclass, "11.3, 15.2", &["num::Rational"], ""),
        implemented("NUM-INTERVAL", Ground, "outward-rounded intervals", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 9.4", &["num::Interval"], "Young 1931; Sunaga 1958; Moore 1966").published("interval arithmetic").rests_on(&["NUM-RATIONAL"]),
        implemented("NUM-FLOAT", Ground, "float mode with an error bound", G::Certified, K::Exhaustive, C::Exponential, S::Subclass, "9.4, 11.3", &["num::float_error"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE", "NET-FORWARD"]).checked_by(&["NET-FORWARD"]),
        implemented("NUM-LOG2-FIXED", Ground, "binary logarithm in fixed point, by squaring", G::Bounded, K::Independent, C::Linear, S::Subclass, "ext 11.3", &["num::log2_fixed"], "Majithia & Levan 1973").extended("the binary logarithm by repeated squaring", "a fixed number of squarings of a 62-bit fixed-point value, each truncated, so the result is never above the floor and at most one unit below it").carries(&["NUM-RATIONAL"]),
        implemented("NUM-COS-FIXED", Ground, "cosine in fixed point, exact", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 11.3", &["num::cos_fixed"], ""),
        implemented("NUM-SHOWN", Ground, "a decimal as shown, read as every value that rounds to it", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 11.3", &["num::Shown", "num::Side", "num::verify_reading", "num::MAX_SHOWN_DIGITS"], "").rests_on(&["NUM-RATIONAL"]),
        implemented("NUM-EXP-FIXED", Ground, "exp of a fraction between two bounds in fixed point, and exp(x) < q decided or left undecided", G::Certified, K::Independent, C::Polynomial, S::Subclass, "ext 11.3", &["num::ExpFixed", "num::exp_fixed", "num::verify_exp_fixed", "num::ExpBelow", "num::exp_below", "num::verify_exp_below", "num::ExpVerdict", "num::BudgetEnd", "num::MAX_EXP_ARGUMENT", "num::MAX_EXP_PLACES", "num::MAX_EXP_EVALUATIONS"], "Brent & Zimmermann 2010").extended("exp(x) by halving the argument, summing its Taylor series forward with a bound on the remainder and squaring back, with exp(x) = 1/exp(-x) below zero (their §4.3 and §4.4, equations (4.18) and (4.21)), and a comparison refined until it is decided, the algorithm they name after Ziv (§3.1.8)", "every term, sum, square and quotient is a whole number rounded down for the lower end and up for the upper, so the two ends hold the true value and are the same on every platform; the remainder after the last term is bounded by a geometric tail of two units; the work is done at the places asked and a guard fixed beforehand from the argument; the ends are given at the places asked, at most two units apart; exp(x) < q is decided by an enclosure that clears q, at 64, 128 and more places up to a stated budget of evaluations, and exactly, with no evaluation, where x is 0 or q is not above 0; past the budget the call is refused or, at the caller's choice, answers undecided with the last enclosure; a checker evaluates again from the value's halvings, guard and terms with code of its own").rests_on(&["NUM-RATIONAL", "WIDE-INTEGER"]),
        implemented("SEED-STREAMS", Ground, "one seed, named substreams", G::Exact, K::Independent, C::Linear, S::Core, "15.2", &["seed::Seed::stream"], "Fowler, Noll & Vo 1991; Stafford 2011; Steele, Lea & Flood 2014").extended("SplitMix, with the Mix13 finalizer and FNV-1a", "a stream is keyed by the seed and its name hashed with FNV-1a, in place of a split"),
        implemented("SEED-ROUND", Ground, "a fraction rounded onto a grid, up with the chance of its remainder", G::Seeded, K::Statistical, C::Linear, S::Core, "ext 15.2", &["seed::round_onto", "seed::verify_rounded", "seed::Rounded"], "Croci, Fasi, Higham, Mary & Mikaitis 2022").extended("stochastic rounding", "onto a grid of exact fractions, where the record read rounds within a finite precision number system; the chance of going up is the exact fraction (x mod g)/g, decided by one uniform draw below its denominator; a pure function of a stream and a position, with a checker that replays it from the words").rests_on(&["NUM-RATIONAL", "SEED-STREAMS"]),
        implemented("SEED-CHOICE", Ground, "one option drawn in proportion to its weight, or to exp of it, with no float", G::Seeded, K::Statistical, C::Linear, S::Core, "ext 15.2", &["seed::choose", "seed::verify_choice", "seed::Choice", "seed::Scale", "seed::MAX_CHOICES"], "Canonne, Kamath & Steinke 2020").extended("the coin of bias exp(-γ) from uniform draws, their Algorithm 1", "each coin of bias γ/K is two uniform draws, one below the denominator of γ and one below K; the coin accepts a uniformly picked option or refuses it, rejection sampling as the source uses it, which gives a draw in proportion to exp of each weight with no exponential computed; a budget of draws, a record of the words read, and a checker that replays it").rests_on(&["NUM-RATIONAL", "SEED-STREAMS"]),
        implemented("NET-VALUE", Ground, "network value, architecture, addresses", G::Exact, K::Independent, C::Linear, S::Core, "1.1, 2.4", &["net::Network", "net::Address"], "").rests_on(&["NUM-RATIONAL", "SEED-STREAMS"]).carries(&["NUM-FLOAT"]),
        implemented("NET-FORWARD", Ground, "forward pass and decision", G::Exact, K::Independent, C::Linear, S::Subclass, "1.1", &["net::forward", "net::decide"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).carries(&["NUM-INTERVAL", "NUM-FLOAT"]),
        implemented("NET-REJECT-OPTION", Ground, "decide, or abstain within a margin", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 1.1", &["net::decide_or_abstain", "net::decide_or_abstain_among"], "Chow 1957; LeCun et al. 1990").extended("the decision to reject", "the margin is the gap between the two largest outputs, one of LeCun et al.'s three conditions, in place of Chow's fraction of the largest; a tie always abstains; the decision may be among the outputs legal at the point, and then the others count for nothing").rests_on(&["NUM-RATIONAL", "NET-VALUE", "NET-FORWARD"]).carries(&["NUM-INTERVAL", "NUM-FLOAT"]),
        implemented("NET-SCALED", Ground, "exact fractions at integer speed", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 2.2", &["net::scaled", "net::Scaled"], "Jacob et al. 2018; Neyshabur, Salakhutdinov & Srebro 2015").extended("integer-arithmetic-only inference", "exact: nothing is quantized; each layer is scaled by the lcm of its denominators, relu's positive rescaling carrying the scale through, so whole numbers carry the rational network itself, and they run in f64 only where a bound over the domain proves that no sum or product is rounded").rests_on(&["NUM-RATIONAL", "NET-VALUE", "NET-FORWARD"]).carries(&["NUM-FLOAT"]),
        implemented("TEXT-GRAMMAR", Ground, "one strict grammar: parse and render", G::Exact, K::Independent, C::Linear, S::Core, "10.2, 10.3", &["text::parse", "text::render"], "Reini 2026").extended("the edit language of the car-policy replication", "fractions added, so a text is exact; a network is written in it from all zeros; one unreadable line refuses the whole text, where the source's parser skips it").rests_on(&["NUM-RATIONAL", "NET-VALUE"]),
        implemented("TEXT-LENGTH", Ground, "text-length law", G::Exact, K::Independent, C::Linear, S::Core, "9.1, 10", &["text::length"], "Reini 2026; Farnschläder 2026").rests_on(&["TEXT-GRAMMAR"]).carries(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["TEXT-GRAMMAR"]),
        implemented("EDIT-PROGRAM", Ground, "edits as short programs", G::Exact, K::Independent, C::Linear, S::Core, "7.1, 10.2", &["edit::Edit", "edit::apply"], "Reini 2026").extended("the edit language of the car-policy replication", "fractions added, so an edit is exact").rests_on(&["NET-VALUE", "TEXT-GRAMMAR"]).carries(&["NUM-RATIONAL"]),
        implemented("EDIT-DIFF", Ground, "difference of two networks", G::Exact, K::Independent, C::Linear, S::Core, "10.4, 1.4", &["edit::diff"], "").rests_on(&["NET-VALUE", "TEXT-GRAMMAR", "EDIT-PROGRAM"]).carries(&["NUM-RATIONAL"]).checked_by(&["EDIT-PROGRAM"]),
        implemented("EDIT-PROJECT", Ground, "projection edit", G::Exact, K::Independent, C::Linear, S::Core, "7.1", &["edit::project_out"], "Takehi, Teoh, Zhang & Khattab 2026").extended("a direction removed from a matrix's columns", "computed exactly as d d^T / (d^T d), so d need not have length 1").rests_on(&["NUM-RATIONAL", "NET-VALUE", "EDIT-PROGRAM"]).carries(&["TEXT-GRAMMAR"]).checked_by(&["EDIT-PROGRAM"]),
        implemented("GATE-VALIDITY", Ground, "four validity gates, total", G::Exact, K::Independent, C::Linear, S::Core, "7.2", &["gate::check"], "Gross 2026; Reini 2026").rests_on(&["NUM-RATIONAL", "NET-VALUE", "TEXT-GRAMMAR"]),
        implemented("GATE-SPOT-CHECK", Ground, "stated-output spot check", G::Exact, K::Independent, C::Linear, S::Subclass, "7.2", &["gate::spot_check"], "Gross 2026").rests_on(&["NET-VALUE", "NET-FORWARD"]).carries(&["NUM-RATIONAL"]),
        implemented("BLOCK-VALUE", Ground, "stacked exact numbers in one canonical array", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["block::Block", "block::Kind"], "").rests_on(&["NUM-RATIONAL"]),
        implemented("LEX-SPLIT", Ground, "sentences and words by fixed rules over delivered lists", G::Exact, K::Independent, C::Linear, S::Core, "ext 4.1", &["lex::Splitter", "lex::Pieces"], ""),
        implemented("LEX-PORTER", Ground, "suffix stripping by rules in Porter's notation", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 4.1", &["lex::SuffixRules", "lex::TermMap"], "Lovins 1968; Porter 1980").extended("the Porter stemmer", "the suffix rules, their alphabet and the shortest word stemmed are a value the caller hands in, in Porter's notation; his English rules of 1980 are one such value"),
        implemented("LEX-HASHING", Ground, "the hashing trick, on FNV-1a", G::Exact, K::Independent, C::Linear, S::Core, "ext 4.1", &["lex::hashed_counts", "lex::fnv1a64", "lex::Vocabulary"], "Fowler, Noll & Vo 1991; Weinberger et al. 2009").extended("feature hashing", "one 64-bit FNV-1a hash gives both the slot and the sign, where Weinberger and others use two"),
        implemented("LEX-TEXTTILING", Ground, "TextTiling's block comparison: gap scores in fixed point", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["lex::block_scores"], "Hearst 1997").extended("TextTiling's lexical score by block comparison", "the cosine of the blocks' counts is exact in fixed point, by integers alone, and a gap whose block holds no term scores 0; the stop words and the terms are the caller's, as tokens left out and term indices").rests_on(&["NUM-COS-FIXED"]),
        implemented("LEX-TEXTTILING-DEPTH", Ground, "TextTiling's depths and boundaries, on any exact gap scores", G::Exact, K::Independent, C::Polynomial, S::Core, "ext 4.1", &["lex::tile", "lex::Tiling", "lex::Cutoff"], "Hearst 1997").extended("TextTiling's smoothing, depth scores and cutoff", "on any exact gap scores, every step exact: a boundary is a gap the scores climb from on both sides (on its one side at an end), the cutoff s̄ − σ or s̄ − σ/2 is decided by comparing squares or is a fixed depth, and the spacing takes the deepest first, the earlier among equals").rests_on(&["NUM-RATIONAL"]),
        implemented("LEX-PUNKT", Ground, "Punkt's type stage: abbreviation types learnt from a text's counts", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["lex::PunktFold", "lex::PunktTypes", "lex::PunktType", "lex::PunktVerdict", "lex::punkt_types"], "Kiss & Strunk 2006").extended("Punkt's type-based classification of abbreviations", "the revised log-likelihood ratio and its three factors as printed, each score an interval that holds the real value, by the fixed-point binary logarithm with ln 2 and 1/e each between two adjacent doubles, the same on every platform; the verdict against the threshold is proved, or given as undecided where the interval holds the threshold; a token's core runs from its first alphanumeric character to its last with the full stops directly after, the full stop being the splitter's first terminator, which is the crate's reading where the paper takes tokens as given, and the counts of any other tokens are taken as counts; the alternative probability and the threshold are the paper's 99/100 and 3/10 or the caller's; the learnt list joins a splitter's delivered one; the counts are a fold that merges").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL", "NUM-LOG2-FIXED", "LEX-SPLIT"]),
        implemented("LEX-DUNNING", Ground, "Dunning's log-likelihood ratio of two binomials, enclosed", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["lex::log_likelihood", "lex::pair_likelihood", "lex::LogLikelihood"], "Dunning 1993; Kiss & Strunk 2006").extended("the log-likelihood ratio of two binomials", "−2 log λ as an interval of doubles that holds the real value, by the fixed-point binary logarithm with ln 2 between two adjacent doubles, the same on every platform, and exactly 0 where the two proportions are equal; which proportion is the larger is given exactly, by whole numbers, since the ratio is as large either way; a threshold is read only where the interval's ends clear it; a pair of words is taken by the four counts Kiss & Strunk write, the pair's, each word's and the tokens', mapped onto the two binomials, the second word after the first against it after any other token, and their one-sidedness condition is that ordering; refused where a quotient of two proportions passes i128, which counts below 2^63 never do").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL", "NUM-LOG2-FIXED"]),
        implemented("LEX-PUNKT-TOKEN", Ground, "Punkt's token stage: each full stop decided from the token after it", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["lex::PunktContextFold", "lex::PunktContext", "lex::PunktMark", "lex::PunktTag", "lex::PunktReason", "lex::punkt_marks"], "Kiss & Strunk 2006").extended("Punkt's token-based classification of full stops", "the counts and the four facts the orthographic heuristic reads are exact; a collocation and a frequent sentence starter are each tied by the enclosed log-likelihood ratio of a pair, taken only where its interval clears the threshold, and a ratio whose interval holds its threshold is counted and not taken; every mark names the heuristic that set it; a pair is counted wherever its two types meet, a token after a question mark is in doubt, and an ellipsis standing alone is tagged, which are the crate's readings where the paper takes tokens as given; the thresholds are the paper's 7.88 and 30 or the caller's, and numbers are treated as possible ordinals or not; the abbreviations are a list handed in, the type stage's or another; the counts are a fold that merges").rests_on(&["NUM-RATIONAL", "LEX-SPLIT", "LEX-PUNKT", "LEX-DUNNING"]),
        implemented("VEC-INT8", Ground, "int8 codes of vectors, with an exact similarity and a certified bound", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["vec::Int8Vectors"], "Dettmers et al. 2022").extended("absmax quantization into [-127, 127], a scale a vector", "the scale is the least 24-bit dyadic number that holds the peak, so the codes, the similarity and its bound are exact numbers, the same on every platform").rests_on(&["NUM-RATIONAL", "NUM-COS-FIXED"]),
        implemented("VEC-INT16", Ground, "int16 codes of vectors, with an exact similarity and a certified bound", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["vec::Int16Vectors"], "Dettmers et al. 2022").extended("absmax quantization into [-127, 127], a scale a vector", "the codes are 16 bits wide, in [-32767, 32767], where the paper's are 8 bits wide; the scale is the least 24-bit dyadic number that holds the peak, as in VEC-INT8, so the codes, the similarity and its bound are exact numbers, the same on every platform").rests_on(&["NUM-RATIONAL", "NUM-COS-FIXED", "VEC-INT8"]),
        implemented("VEC-SPACE", Ground, "a space as a value: vectors of different spaces refuse to meet, and no shared slot is told from a scored zero", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["vec::Space", "vec::Family", "vec::Coding", "vec::Meeting", "vec::meet", "vec::verify_meeting"], "").rests_on(&["LEX-HASHING", "VEC-INT8", "VEC-INT16"]),
        implemented("LP-SIMPLEX", Ground, "linear programs, exact and certified", G::Exact, K::Independent, C::Exponential, S::Core, "ext 9.4", &["lp::maximize", "lp::verify"], "Dantzig 1951; Dantzig 1963; Bland 1977").extended("the simplex method", "two phases as Dantzig 1963 sets them out and the pivot by Bland's Rule I, solved on the dual in exact rationals, every answer, optimal, unbounded or infeasible, given with its certificate").rests_on(&["NUM-RATIONAL"]),
        implemented("LP-STRICT", Ground, "rows, strict ones included: a point, or multipliers that refute them", G::Exact, K::Independent, C::Exponential, S::Subclass, "ext 9.4", &["lp::feasible", "lp::verify_feasible", "lp::Feasible"], "Dantzig 1963").extended("the theorems of the alternative for linear rows, as the account in his §6-4 states them, which is not their origin", "rows marked strict are decided with the rest by one linear program in exact rationals that widens a common gap; the answer is a point with its gap, or multipliers that combine the rows to 0 ≤ a negative number or to 0 < 0, and a checker reads it against the rows alone").rests_on(&["NUM-RATIONAL", "LP-SIMPLEX", "WIDE-INTEGER", "WIDE-RATIONAL"]),
        implemented("GRAPH-ROWS", Ground, "weighted rows, held exactly and compactly", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 1.1", &["graph::Rows"], "").rests_on(&["NUM-RATIONAL"]),
        implemented("GRAPH-PROPAGATE", Ground, "a fixed number of propagation steps in integers, every floor counted", G::Certified, K::Independent, C::Polynomial, S::Subclass, "ext 9.4", &["graph::propagate", "graph::Propagated"], "Page, Brin, Motwani & Winograd 1998; Haveliwala 2002").extended("the iteration that computes PageRank", "a fixed number of steps from the restart distribution v, in integers at 2^62: each split by d, each share and the restart floored and every floor counted, so each value lies exactly in [lower, lower + slack]; a row of no weight passes nothing on, where the draft re-injects the lost mass through E").rests_on(&["NUM-RATIONAL", "GRAPH-ROWS"]),
        implemented("BITS-SET", Ground, "sets as bitsets, counted exactly", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.3", &["bits::Bits"], ""),
        implemented("ALIGN-EDIT", Ground, "the fewest substitutions, deletions and insertions between two token sequences, with the script", G::Exact, K::Exhaustive, C::Polynomial, S::Subclass, "ext 4.1", &["align::edit_distance", "align::edit_script", "align::error_rate", "align::Script", "align::Step", "align::Kind", "align::MAX_CELLS"], "Wagner & Fischer 1974").extended("the string-to-string correction problem: the edit distance by the table of Theorems 2 and 3 (p. 171), filled by Algorithm X (pp. 171–172)", "every change, deletion and insertion costs 1, where the paper's cost of an edit is any nonnegative number (its §2, p. 169); tokens are compared whole and never hashed; the distance is computed in two rows along the shorter sequence, where Algorithm X fills the whole table; of several least scripts the one read back from the end of a table of one step a cell, a kept token before a substitution before a deletion before an insertion, where Algorithm Y (p. 172) reads its trace back trying a deletion first and then an insertion, so that one a against two is insert 1, keep 1 here and keep 1, insert 1 by Algorithm Y; a script is checked against the two sequences in one pass, which proves its cost is reached, and that none is cheaper is shown by a second method's agreement; the work is the product of the two lengths, refused past a stated product").rests_on(&["NUM-RATIONAL"]),
        implemented("ALIGN-DIFF", Ground, "the longest common subsequence's length and a shortest script of deletions and insertions only", G::Exact, K::Exhaustive, C::Polynomial, S::Subclass, "ext 4.1", &["align::common_length", "align::diff_script"], "Wagner & Fischer 1974").extended("the longest common subsequence by the same table, the paper's §5 (p. 173)", "as the paper's §5 (p. 173) gives it, an insertion or a deletion costs 1 and a change of two unequal symbols 2, so that a least trace costs the two lengths less twice the common length, which is read from it; added here: a script of deletions and insertions only, its kind saying so, read back from the end of the table by ALIGN-EDIT's order with no substitution, where the paper reads the subsequence from Algorithm Y's trace; the common length is also computed directly in two rows, each cell the greater of its two neighbours or one more than the cell before both, where the paper takes it from the distance; the script is held in the product of the two lengths, refused past a stated product").rests_on(&["ALIGN-EDIT"]),
        implemented("ALIGN-COMMON-RUN", Ground, "every maximal shared run of at least a stated number of tokens between two sequences, with positions", G::Exact, K::Exhaustive, C::Polynomial, S::Subclass, "ext 4.1", &["align::common_runs", "align::SharedRuns", "align::MAX_RUNS"], ""),
        implemented("ALIGN-RESEMBLANCE", Ground, "the exact overlap of two sequences' sets of windows of a stated width, as counts and fractions", G::Exact, K::Exhaustive, C::Polynomial, S::Subclass, "ext 4.1", &["align::overlap", "align::Overlap", "align::MAX_WINDOWS"], "Broder, Glassman, Manasse & Zweig 1997").extended("the resemblance and containment of two documents over their sets of shingles, as their account states them, the earliest record of the two measures that has been read", "counted exactly from the whole of both sequences and never from a sketch: the distinct windows of each sequence and those in both, by comparing whole tokens, with no fingerprint and no sample; the tokens are the caller's, where the account first analyses a document into canonical tokens; a ratio over no window is refused; the count of matching window positions is tied to the shared runs by an identity that a checker reads").rests_on(&["NUM-RATIONAL", "ALIGN-COMMON-RUN"]),
        implemented("SPAN-UNITS", Ground, "an offset converted among bytes, scalar values and UTF-16 units, exactly", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["span::Unit", "span::UnitIndex", "span::check_index"], "Hoffman & Yergeau 2000; Yergeau 2003").extended("the encoding forms UTF-8 and UTF-16", "no text is encoded or decoded: the three counts of a well-formed text are read from the lead byte of each character, kept at a sparse set of marks, and an offset inside a character is refused with the two boundaries beside it"),
        implemented("SPAN-COVER", Ground, "labelled intervals as the ordered partition into maximal runs, gaps included", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 4.1", &["span::Span", "span::Run", "span::Cover", "span::cover", "span::check_cover"], ""),
        implemented("SPAN-NEST", Ground, "whether intervals nest, with the forest or a crossing pair", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["span::Nesting", "span::Forest", "span::nest", "span::check_nesting"], "").carries(&["SPAN-COVER"]),
        implemented("LEX-FOLD-BYTES", Ground, "the two Punkt folds as ledger fields", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["lex::PunktFold::bytes", "lex::PunktFold::read", "lex::PunktContextFold::bytes", "lex::PunktContextFold::read"], "").rests_on(&["NUM-RATIONAL", "LEX-SPLIT"]).carries(&["LEX-PUNKT", "LEX-PUNKT-TOKEN"]),
        implemented("GRAPH-ROWS-BYTES", Ground, "weighted rows as ledger fields", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 1.1", &["graph::Rows::record", "graph::Rows::read"], "").rests_on(&["GRAPH-ROWS"]),
        implemented("SCAN-TRIE", Ground, "a static table of names with shared prefixes: both lookups and the longest prefix", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.3", &["scan::Names", "scan::MAX_NODES"], "Fredkin 1960").extended("trie memory: a register for each beginning of a stored word, a word read by following its path from the portal register (pp. 490–492)", "made once from all its names and static, where trie memory is written and deleted one word at a time (pp. 491–493); a node holds only the children it has, in byte order, found by binary search, where a register holds a cell for every character of the alphabet (p. 490); a name is marked at the node where it ends, where the end-of-word cell of its last register points back to the portal register (pp. 490–491); the names numbered in increasing byte order; the longest name that begins a text; canonical bytes with a digest, each name written as the count of bytes it shares with the name before and the rest; refused past a stated number of nodes"),
        implemented("SCAN-AHO-CORASICK", Ground, "every occurrence of every name of a table in a text, in one pass, across chunks", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.3", &["scan::Matcher", "scan::ScanState", "scan::Hit", "scan::hits_bytes", "scan::hits_digest", "scan::verify"], "Aho & Corasick 1975").extended("Aho and Corasick's pattern matching machine: the goto, failure and output functions (p. 334) made by Algorithms 2 and 3 (p. 336) and run by Algorithm 1 (p. 334)", "the goto function is the names' tree, a node's children in byte order and found by binary search; the failure function is Algorithm 3's, the nodes taken in their breadth-first numbering where the paper keeps a queue; each output set is held as a linked list (Theorem 4, p. 338), a link from each node to the nearest proper suffix that is a name, so that every name ending at a position is given, those inside longer ones included; the next-move function of Algorithm 4 (p. 339) is not made; added here: a boundary rule read from a class of bytes handed in, an occurrence standing where neither the byte before it nor the byte after it is in the class, applied to the hits, where the paper's §7 (p. 339) tells of a class of punctuation characters written into the keyword syntax; under a class each output link goes to the nearest name that stands; the state carried across chunks as bytes with a digest; each scan under a budget of hits; a separate checker compares each hit with the text and counts against a plain search").rests_on(&["SCAN-TRIE"]),
        implemented("PICK-DECIDE", Ground, "a decision that can say nothing, or these tie", G::Exact, K::Independent, C::Linear, S::Core, "ext 1.1", &["pick::Rule", "pick::Decision", "pick::Verdict", "pick::decide", "pick::verify_decision"], "Chow 1957; LeCun et al. 1990").extended("the decision to reject", "over any exact scores in place of a network's outputs, with the comparison of NET-REJECT-OPTION: an option is chosen only where it leads every other by more than the margin; the floor the best must pass, the options within the margin named as a tie with none picked, the gap to the rest and the checker are the crate's own").rests_on(&["NUM-RATIONAL"]),
        implemented("PICK-APPORTION", Ground, "whole seats from claims, a tie as the set of fair answers", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 1.1", &["pick::Method", "pick::Shares", "pick::apportion", "pick::verify_shares"], "Balinski & Young 1980; Huntington 1928; U.S. Census Bureau 2021").extended("largest remainders; the divisor methods of Jefferson and Webster, and of Adams, Dean and Huntington, each with its divisor as Balinski and Young give it and compared as Huntington's working rules compare it", "the seats are given and an answer is fair when some ratio gives it, where the record read selects a ratio; a tie is given whole, as the seats every fair answer gives, the claims that tie and the seats left open among them, with a checker that reads the claims and that value alone; claims are exact fractions; the divisor of no seats is 0 for the last three, where a claim above 0 stands above every finite value and the larger claim first, as Balinski and Young's convention orders p/0; a claim of 0 stands at 0; the geometric mean is compared by squares and every comparison is exact past 128 bits; a tie is never broken, where Huntington gives it to the larger claim").rests_on(&["NUM-RATIONAL", "WIDE-INTEGER"]),
        implemented("TALLY-PAIRS", Ground, "ordered pairs of tokens within a reach, as a fold that merges", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 4.1", &["tally::PairFold", "tally::check_pairs"], "Church & Hanks 1990").extended("the count of one word followed by another within a window of w words, with each word's own count", "the counts alone, as exact whole numbers: the association ratio they feed, its estimates of probability and its threshold on small counts are not computed; their window of w words is a reach of w − 1; a cut is a place no pair crosses, where the paper names no boundary; the counts are a fold that merges, a text cut anywhere and merged giving the fold of the whole to the byte; held under a budget of entries; canonical bytes, a digest and a check that counts again from the marks"),
        implemented("TALLY-HEAVY", Ground, "the frequent tokens under a fixed number of counters, each count with its bound", G::Bounded, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["tally::HeavyFold", "tally::check_heavy"], "Misra & Gries 1982; Agarwal et al. 2012").extended("the k-reduced bag, Misra and Gries's algorithm (3), merged as Agarwal and others' Theorem 1", "k + 1 for their k; over the tokens of a text; every count given with the whole-number bound ⌊(seen − kept) / (k + 1)⌋ of Agarwal and others' Lemma 1; canonical bytes and a digest; merging is commutative and has an identity, and is not associative"),
        implemented("TALLY-ASSOCIATION", Ground, "the association ratio of two words from their counts: the order exact, the logarithm enclosed", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["tally::Association", "tally::order", "tally::check_association", "tally::check_enclosure"], "Church & Hanks 1990").extended("the association ratio", "held as its four counts and the reach they were counted at, their window of w words being a reach of w − 1; the order of two associations, by the ratio divided by the reach, and a threshold in whole bits on the ratio are decided exactly by whole numbers, with no logarithm; the logarithm is two fractions with the value between them, at most 2^−44 apart, the same on every platform, and one exact number where the ratio is a power of two; the ratio divided by the reach, their own adjustment, is given beside the form their tables print; a pair never seen has no logarithm and is refused; a checker reads the counts against the tokens and another the two fractions against the counts").rests_on(&["NUM-RATIONAL", "NUM-LOG2-FIXED", "LEX-DUNNING", "TALLY-PAIRS"]),
        implemented("WIDE-INTEGER", Ground, "whole numbers of any size, under a stated budget of 64-bit limbs", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 11.3", &["wide::WideInteger", "wide::Division", "wide::check_division", "wide::DigitDivision", "wide::divide_digits", "wide::Root", "wide::check_root"], "Brent & Zimmermann 2010; Knuth 1998").extended("addition, schoolbook multiplication, division with remainder, Euclid's algorithm and the floor of a square root by Newton's iteration on whole numbers of several words, and decimal text read and written (Brent & Zimmermann's Algorithms 1.1, 1.2, 1.6, 1.13, 1.16, 1.23 and 1.24), with the estimated digit lowered against the divisor's second digit (step D3 of Knuth's Algorithm D, not yet read here)", "the digit size is a parameter of the one division kernel, from 1 bit to 64, so the lowering of the estimate and the rare add-back are run on every dividend and divisor of a few digits in a small base, by the code that divides 64-bit limbs; the divisor is scaled by the whole part of b/(v + 1), for its top digit v in the base b, where the book multiplies by a power of two; the quotient's top digit comes from the same loop on a dividend given one digit more, where the book's step 1 compares; the add-back is the book's loop, and both rare steps are counted; a divisor of one digit is divided apart, without scaling; each of Euclid's steps takes its remainder by that division, and the greatest common divisor of zero and zero is given as zero; every value carries a budget of limbs, and a result past it is refused, never cut short; division is Euclidean, the remainder never negative; decimal text goes 19 digits at a time; the square root starts from two to the power of half the bit length, rounded up, where the book starts from the number itself, gives its remainder with it, and takes the root of zero as zero; and a quotient with its remainder, and a root with its remainder, are each checked by multiplication alone"),
        implemented("WIDE-RATIONAL", Ground, "fractions of two wide whole numbers, in lowest terms, under the same budget", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 11.3", &["wide::WideRational", "wide::check_fraction", "wide::check_nearest"], "Brent & Zimmermann 2010").extended("Euclid's algorithm for the greatest common divisor (Brent & Zimmermann's Algorithm 1.16, EuclidGcd), and rounding to the nearest 64-bit float with a tie broken to the even significand, the mode of IEEE 754 as their §3.1.9 states it, the standard not read here", "the chapter treats whole numbers only: here each result of a fraction is formed by cross-multiplication and divided once by the greatest common divisor of its two parts, every step's remainder taken by the one long division, so a fraction is always held in lowest terms with a positive denominator; a denominator of zero is refused; the budget of limbs holds for each part of the reduced result, and a result past it is refused; a fraction is checked against a numerator and a denominator by cross-multiplication alone; the nearest float is found by one division of whole numbers scaled by a power of two and rounded by the book's round and sticky bits; below the normal range it rounds to the subnormal floats, where the book's three steps give zero; a fraction whose nearest float would pass the largest finite one is refused where the book says the standard gives an infinity, and a claimed float is checked against the midpoints to its two neighbours").rests_on(&["NUM-RATIONAL", "WIDE-INTEGER"]),
        implemented("TOKEN-SPAN", Ground, "words and sentences as offsets that tile the text", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["token::Tokens", "token::words", "token::sentences", "token::check_words", "token::check_sentences"], "").rests_on(&["LEX-SPLIT", "SPAN-UNITS"]).carries(&["SPAN-COVER"]),
        implemented("TOKEN-NAMES", Ground, "an identifier cut into words by a delivered rule table", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["token::NameRules", "token::name", "token::name_words", "token::check_name"], "").rests_on(&["TOKEN-SPAN"]).carries(&["SPAN-UNITS"]),
        implemented("LOGIC-FORMULA", Ground, "formulas over linear comparisons: one text, one normal form of rows, clauses", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 9.4", &["logic::parse", "logic::render", "logic::clauses", "logic::Claims", "logic::Formula", "logic::Kind", "logic::Relation", "logic::Clauses"], "Wikipedia 2026").extended("the clause form that gives each joined part of a formula a new variable, as the encyclopedia's account states it, which is not its origin", "the parts are declared statements and the base rows of linear comparisons, each comparison first brought to one normal form; and and or take any number of parts, and the clauses of implies, iff, = and ≠ are derived; every definition is given both ways, so that in each truth of the statements and the rows exactly one truth of the definitions satisfies the clauses, and in it each claim's literal is the claim").rests_on(&["NUM-RATIONAL"]),
        implemented("GRAPH-COMPONENTS", Ground, "connected parts, online, each node with a parent edge and a depth", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 1.1", &["graph::Components", "graph::ComponentsFold", "graph::components", "graph::components_check"], "Galler & Fisher 1964; McConnell, Mehlhorn, Näher & Schweitzer 2011; Alkassar, Böhme, Mehlhorn & Rizkallah 2014").extended("a tree for each equivalence class, built in one pass over the pairs; a witness of the connected parts, and the witness of connectedness, a parent edge and a number for each node", "the smaller tree hung under the larger, where Galler & Fisher hang the later root under the earlier; the edges that joined two trees kept, so each part's tree in the witness is made of edges of the graph, rooted at the part's least node, which names the part, with a parent edge and a depth for each node where McConnell and others number the nodes within a part; edges are read without direction and may arrive one at a time into a fold that keeps only the edges that joined two parts, so two folds merge and the parts do not depend on the order or the cut; the check tests first that every parent edge is an edge of the graph, then the depths, then that no edge leaves a part").rests_on(&["GRAPH-ROWS"]),
        implemented("GRAPH-STRONG", Ground, "strongly connected parts in an order where every other edge goes forward, and a named cycle where there is one", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 1.1", &["graph::StrongComponents", "graph::strong_components", "graph::strong_check"], "Tarjan 1972; McConnell, Mehlhorn, Näher & Schweitzer 2011").extended("the depth-first search for strongly connected components, its LOWLINK and its stack of points; an order of the nodes in which every edge goes forward, the certificate that a directed graph has no cycle", "run with a stack of its own in place of recursion, nodes and edges taken in increasing order; the parts numbered in the reverse of the order the search completes them, so every edge between two parts goes from a lower number to a higher, which is that order for the parts of any graph; each part given with a tree out of its least node and a tree into it, by shortest paths inside the part; a cycle named where the graph has one; the check reads the rows and the result only").rests_on(&["GRAPH-ROWS"]),
        implemented("FACT-STORE", Ground, "a set of typed statements over numbers, each with its source and sureness: one order, one digest", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 4.3", &["fact::Store", "fact::Fact", "fact::Value", "fact::MAX_FACTS"], "").rests_on(&["NUM-RATIONAL", "SCAN-TRIE"]),
        implemented("FACT-MERGE", Ground, "two sets of statements joined, nothing overwritten: agreements and clashes with both witnesses", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 4.3", &["fact::merge", "fact::Store::count", "fact::Store::findings", "fact::Finding", "fact::Found", "fact::MAX_PAGE", "fact::findings_bytes", "fact::findings_digest", "fact::verify", "fact::verify_merge"], "").rests_on(&["FACT-STORE"]),
        implemented("PATTERN-DERIVATIVE", Ground, "regular patterns with intersection and complement, matched by derivatives under a budget of states", G::Exact, K::Exhaustive, C::Exponential, S::Subclass, "ext 4.1", &["pattern::Pattern", "pattern::Kind", "pattern::Automaton", "pattern::Automaton::compile", "pattern::simulate", "pattern::check_spans", "pattern::MAX_NODES", "pattern::MAX_RANGES", "pattern::MAX_LETTERS", "pattern::MAX_STATES", "pattern::MAX_CELLS"], "Brzozowski 1964; Owens, Reppy & Turon 2009").extended("the derivative of a regular expression with any Boolean operators by Theorem 3.1 (p. 483), whether it contains the empty sequence by Definition 3.2 and (3.1) to (3.3) (pp. 482–483), and the state diagram of one state for each characteristic derivative, the sequences taken in order of increasing length (§4, p. 484; §5, p. 486)", "a symbol is any 32-bit number and a class a set of ranges, where the paper's symbols are the k values of one input (p. 481); a product, a union and an intersection take any number of parts; a pattern is kept in one normal form with canonical bytes, which holds the paper's similarity (Definition 5.2, pp. 487–488), its identities (5.1) to (5.3) and I + X = I and I & X = X (p. 488), and, as its diagram of p. 489 shows of similarity, does not give the fewest states; the table has a column for each letter, a stretch of symbols that no class of the pattern tells apart, which answers what Owens, Reppy and Turon's abstract says they did for large character sets, their paper not read here; the automaton is built under a stated budget of states and refused past it, and ends by that budget, not by Theorem 5.2 (p. 488); added here: whether each state can still accept, the longest match at a position, leftmost-longest spans under a budget of steps, and a second matcher that fills tables from the operators' definitions, takes no derivative, must agree, and checks every span"),
        implemented("ASSIGN-MATCHING", Ground, "a largest pairing of a two-sided relation, proved by a cover of its size", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 9.4", &["assign::matching", "assign::verify_matching", "assign::Matching", "assign::MAX_NODES", "assign::MAX_PAIRS"], "Edmonds 1965; Hopcroft & Karp 1973; McConnell, Mehlhorn, Näher & Schweitzer 2011").extended("a maximum matching in a bipartite graph, certified by a node cover of equal size", "the pairing is found by augmenting paths, derived in the design and proved by the cover, Hopcroft and Karp's paper being known by its abstract, so its step bound is not claimed; the cover is the one that holds every left node a smallest cover can hold, so it is the same whichever largest pairing was found; a checker reads the relation and the answer alone, and tests that every pair of the answer is a pair of the relation before it counts; refused past stated sizes"),
        implemented("ASSIGN-COST", Ground, "a cheapest one-to-one assignment with its prices, and whether it is the only one", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 9.4", &["assign::cheapest", "assign::verify_cheapest", "assign::Cheapest", "assign::Assignment", "assign::Only", "assign::MAX_SIDE", "assign::MAX_COST", "assign::MAX_PRICE"], "Kuhn 1955; Munkres 1957; Tomizawa 1971; Edmonds & Karp 1972").extended("the assignment problem, solved by shortest paths over costs that prices keep from going negative", "the least total, where Kuhn's and Munkres's abstracts ask for the largest sum; the method is derived in the design and proved by its prices, all four papers being known by their abstracts; a pair may be forbidden and then takes part in no sum, and where the allowed pairs cannot seat every row the answer is a largest pairing of them with its cover; of several cheapest assignments the least in order is given, with the prices that put every row's as high as zero allows; whether it is the only one is proved either way, by an order of the rows or by a second assignment; costs are whole numbers within a stated bound, so no sum leaves 128 bits; a checker reads the table and the answer alone").rests_on(&["ASSIGN-MATCHING"]),
        implemented("WIDE-FLOAT", Ground, "a wide fraction as a double in a chosen direction, a double as a wide fraction, each checked", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 11.3", &["wide::Rounding", "wide::Edge", "wide::f64_of", "wide::nearest_f64_of", "wide::check_f64", "wide::check_f64_exact", "wide::check_nearest_exact", "wide::check_enclosure"], "Brent & Zimmermann 2010; Goldberg 1991").extended("the four rounding modes of IEEE 754, towards zero, towards +∞, towards −∞ and to nearest with ties broken to even, and rounding first as if the exponent range were unbounded, as their §3.1.9 states them, the standard not read here; rounding away from zero, the mode they name beside the four (p. 87); and to nearest with a tie rounded up, the school Goldberg sets against round to even and gives as the VAX's, read in the edited reprint", "the subnormal floats are kept where the book's three steps give zero, and a zero result has the sign of the value; past the largest double the caller's edge: refused, the directions read on the doubles with the two infinities added, or the largest double with the sign of the value, where the book's step 3 returns ±0 or ±∞ without saying which a directed mode gives; a value's magnitude is rounded to nearest with a tie to the even one or away from zero, towards zero or away from zero by its sign, as the book says each mode may be converted, a tie going up read as away from zero in either sign, by the round and sticky bits of its Table 3.1 read from one long division of whole numbers; a double is read as its exact fraction from its bits; a claim is checked by its bits or by its value, against the midpoints or the neighbours at its own scale, by checkers that call nothing of the methods").rests_on(&["NUM-RATIONAL", "WIDE-INTEGER", "WIDE-RATIONAL"]),
        implemented("WIDE-ROUND", Ground, "an exact number to a whole number or a decimal place in a chosen direction, and a quotient by a chosen rounding, each checked", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 11.3", &["wide::whole_of", "wide::round_of", "wide::check_whole", "wide::check_rounded", "wide::check_division_rounded"], "Boute 1992; Brent & Zimmermann 2010; Goldberg 1991").extended("the four div-dominant definitions of a quotient and its remainder, the quotient the floor, the truncation, the ceiling or the nearest whole number of D/d with a tie to the even one and the remainder D − d·q, as Boute summarises Common Lisp's four functions, which are not read here, with the three conditions he asks of every definition; and the two more roundings of WIDE-FLOAT, away from zero as Brent and Zimmermann name it and to nearest with a tie away from zero as Goldberg gives it, which meet the same three conditions", "the definitions are applied to a fraction p/q as the quotient of p by q, and to a decimal place as the whole number of v·10^d over 10^d, a negative d rounding to tens, hundreds and so on; the six directions are those of WIDE-FLOAT's Rounding, the released tie to the even one of Rational::round the default; each is found by one long division of whole numbers, rounded by its remainder; the released Euclidean division stays the default; every value carries a budget of limbs, and a power, a scaled value or a result past it is refused; and a whole number, a decimal place and a quotient with its remainder are each checked by checkers that call nothing of the methods, by the order of fractions and the side of the remainder, with no budget on their products").rests_on(&["NUM-RATIONAL", "WIDE-INTEGER", "WIDE-RATIONAL", "WIDE-FLOAT"]),
        implemented("WIDE-ULPS", Ground, "the doubles between two doubles, and a double's exact error against an exact value, as a fraction or in units in the last place, each checked", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 11.3", &["wide::Zeros", "wide::ErrorUnit", "wide::float_steps", "wide::check_float_steps", "wide::float_error", "wide::check_float_error"], "Brent & Zimmermann 2010; Goldberg 1991").extended("the order of the doubles by their 64-bit encoding, in which adding one gives the next double away from zero (their §3.1.5, p. 84), and the unit in the last place of a double, 2^e for a significand of n bits read as a whole number (§3.1, p. 80); the error of a double in units in the last place, as Goldberg measures it, read in the edited reprint", "the count is signed and runs over the doubles with the two infinities one place past the largest, and the two zeros one place or, at the caller's choice, two; a NaN has no place and is refused; the error is the claim less the value, signed, an exact fraction, in units of the claim's own last place or of the value's, the value's unit that of its binade with the exponent unbounded above and floored at the subnormals' 2^-1074 below; a checker counts the doubles binade by binade from their significands and exponents, and another holds the error times its unit to the claim's exact value less the value, each with code of its own").rests_on(&["WIDE-INTEGER", "WIDE-RATIONAL", "WIDE-FLOAT"]),
        implemented("WIDE-BAREISS", Ground, "the rank, the null space and the determinant of a matrix of wide fractions, and a solution of A x = b or its refutation", G::Certified, K::Independent, C::Polynomial, S::Subclass, "ext 11.3", &["wide::Matrix", "wide::Elimination", "wide::Pivot", "wide::eliminate", "wide::verify_elimination", "wide::Solution", "wide::solve", "wide::verify_solution", "wide::MAX_ORDER", "wide::MAX_WORK_LIMBS", "wide::MAX_MATRIX_LIMBS"], "Dantzig 1963; McConnell, Mehlhorn, Näher & Schweitzer 2011").extended("elimination, which gives a solution of a system of linear equations or a combination of its equations of the form 0 = d with d not 0 (Dantzig's §4-1, pp. 71–72, the process the book credits to Gauss, 1826, not read here), and the same as a certifying solver, a combination c with c A = 0 and c b not 0 its witness (McConnell and others' §9.2); neither is its origin", "the elimination is free of fractions: each row is cleared of its denominators, and each step multiplies by the pivot and divides exactly by the pivot of the step before, so that every whole number held is a minor of the cleared rows, set beside the right-hand side and the identity where a system is solved, the algorithm a history read in part calls Bareiss's, whose report of 1966 and paper of 1968 have not been read here; the pivot column is the first that has an entry not zero in a row not yet taken, and its row the first such row or, at the caller's choice, the one whose entry has the fewest bits, the first of those on a tie, so each answer is one for each rule; the rank, the pivot columns, the reduced rows, the null space and the determinant do not depend on the rule, and a refusal past the budget does; the rank, the pivot rows and columns, the two factors of the pivot rows, lower and upper, and the reduced rows are one value, which a checker reads against the matrix alone, and the null space is read from it; the determinant of a square matrix is zero exactly where the rank falls short and is otherwise the product of the diagonal of upper with the sign of the order of the pivot rows, so the checker proves it too; a whole number past the budget is refused, never cut short, and a matrix's budget is at most a quarter of the most limbs, so that no checker refuses a value the elimination gives").rests_on(&["WIDE-INTEGER", "WIDE-RATIONAL"]),
        // law
        implemented("COUNT-PARAMS", Law, "parameter-count law", G::Exact, K::Independent, C::Linear, S::Core, "1.2", &["count::params"], ""),
        implemented("COUNT-EDIT", Law, "edit size and share", G::Exact, K::Independent, C::Linear, S::Core, "1.4", &["count::edit_size", "count::edit_share"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE"]),
        implemented("COUNT-COMPILED", Law, "compiled-size law", G::Exact, K::Independent, C::Linear, S::Family, "3.5", &["count::compiled_size"], "").rests_on(&["COUNT-PARAMS"]),
        implemented("COUNT-SIGNATURE", Law, "written-network signature", G::Exact, K::Independent, C::Linear, S::Core, "9.3", &["count::signature"], "Lindholz et al. 2026").published("the share of exact zeros and the number of distinct values").rests_on(&["NUM-RATIONAL", "NET-VALUE"]),
        implemented("COUNT-ROUNDING", Law, "rounding law", G::Certified, K::Independent, C::Linear, S::Core, "9.4", &["count::rounding_shift"], "").rests_on(&["NUM-RATIONAL"]),
        implemented("SYM-PERMUTE", Law, "unit permutation", G::Exact, K::Independent, C::Linear, S::Core, "2.1", &["sym::permute"], "Hecht-Nielsen 1990; Chen, Lu & Hecht-Nielsen 1993").published("the permutation of a hidden layer's units").rests_on(&["NET-VALUE"]).carries(&["NUM-RATIONAL"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("SYM-RESCALE", Law, "positive rescaling (ReLU)", G::Exact, K::Independent, C::Linear, S::Subclass, "2.2", &["sym::rescale"], "Neyshabur, Salakhutdinov & Srebro 2015; Dinh, Pascanu, Bengio & Bengio 2017").published("the positive rescaling of a ReLU unit").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("SYM-SIGN-FLIP", Law, "sign flip (tanh)", G::Exact, K::Independent, C::Linear, S::Subclass, "2.3", &["sym::flip"], "Sussmann 1992; Chen, Lu & Hecht-Nielsen 1993").published("the sign flip of a tanh unit").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("SYM-CANONICAL", Law, "canonical form under the symmetries", G::Exact, K::Independent, C::Linear, S::Subclass, "2, 13.4", &["sym::canonical"], "Chen, Lu & Hecht-Nielsen 1993; Rüger & Ossen 1997").extended("a representative of the copies in a fundamental domain", "the representative is chosen by fastwsp's rule: each unit normalized for its activation, then the units ordered by their rows").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["SYM-PERMUTE", "SYM-RESCALE", "SYM-SIGN-FLIP"]),
        implemented("SYM-COPY", Law, "symmetric copy", G::Exact, K::Independent, C::Polynomial, S::Core, "2.4, 14.2", &["sym::symmetric_copy"], "").rests_on(&["NUM-RATIONAL", "SEED-STREAMS", "NET-VALUE", "SYM-PERMUTE", "SYM-RESCALE", "SYM-SIGN-FLIP"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("TABLE-EXHAUSTIVE", Law, "exhaustive table", G::Exact, K::Independent, C::Exponential, S::Subclass, "4.1", &["table::tabulate"], "").rests_on(&["NET-VALUE", "NET-FORWARD"]).carries(&["NUM-RATIONAL"]),
        implemented("TABLE-SAME-FUNCTION", Law, "functional equality on a domain", G::Exact, K::Exhaustive, C::Exponential, S::Subclass, "P3, 14.3", &["table::same_function"], "").rests_on(&["NET-VALUE", "NET-FORWARD"]).carries(&["NUM-RATIONAL"]).checked_by(&["TABLE-EXHAUSTIVE"]),
        implemented("TABLE-AGREEMENT", Law, "agreement, score, majority floor", G::Exact, K::Independent, C::Linear, S::Subclass, "P1, 14.1", &["table::agreement", "table::AgreementFold", "table::score", "table::majority_floor"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE", "NET-FORWARD", "TEXT-GRAMMAR", "BLOCK-VALUE", "TABLE-KEEP"]).carries(&["NUM-FLOAT", "TABLE-EXHAUSTIVE"]),
        implemented("TABLE-SUPPORT", Law, "support: where the points lie", G::Exact, K::Independent, C::Exponential, S::Subclass, "ext 4.1", &["table::support", "table::SupportFold"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE", "NET-FORWARD", "TEXT-GRAMMAR", "TABLE-KEEP"]),
        implemented("TABLE-KEEP", Law, "what a fold keeps, declared", G::Bounded, K::Independent, C::Linear, S::Core, "ext 4.3", &["table::Keep", "table::Filter", "table::Role", "table::Form", "table::Outcome"], "Misra & Gries 1982; Agarwal et al. 2012").extended("the k-reduced bag, Misra and Gries's algorithm (3)", "k + 1 for their k, as one policy a fold may declare"),
        // make
        implemented("BUILD-STEP", Make, "step on an integer form", G::Exact, K::Independent, C::Linear, S::Subclass, "3.1", &["build::step"], "Gross 2026").published("the step construction").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["NET-FORWARD"]),
        implemented("BUILD-MCCULLOCH-PITTS", Make, "AND, OR, NOT, XOR", G::Exact, K::Independent, C::Linear, S::Subclass, "3.2", &["build::conj", "build::disj", "build::neg", "build::xor"], "McCulloch & Pitts 1943; Minsky & Papert 1969").extended("threshold units for conjunction, disjunction and negation", "written with ReLU; NOT as a negative weight and a bias, the later relative form of their absolute inhibition").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["TABLE-EXHAUSTIVE"]),
        implemented("BUILD-PARITY", Make, "parity with n units", G::Exact, K::Independent, C::Linear, S::Subclass, "3.3", &["build::parity"], "Rumelhart, Hinton & Williams 1986").extended("the staircase solution for parity", "written down exactly, where theirs was found by learning").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["TABLE-EXHAUSTIVE"]),
        implemented("BUILD-PRIORITY", Make, "priority weights and priority layer", G::Exact, K::Independent, C::Linear, S::Subclass, "3.4", &["build::priority", "build::priority_layer"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE"]),
        implemented("BUILD-DECISION-LIST", Make, "rule-list compiler", G::Exact, K::Independent, C::Polynomial, S::Subclass, "3.5", &["build::compile_rules"], "Rivest 1987").extended("the decision list", "its tests are conjunctions of comparisons of integer features, not of Boolean literals, and it is compiled into a network").rests_on(&["NUM-RATIONAL", "NET-VALUE", "BUILD-PRIORITY"]).carries(&["COUNT-COMPILED"]).checked_by(&["TABLE-EXHAUSTIVE"]),
        implemented("BUILD-PIECEWISE", Make, "piecewise-linear curves", G::Exact, K::Independent, C::Linear, S::Subclass, "3.6", &["build::curve"], "Wang & Sun 2005; Arora, Basu, Mianjy & Mukherjee 2018").published("a piecewise-linear function as a two-layer ReLU network").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["NET-FORWARD"]),
        implemented("BUILD-SOFT-STEP", Make, "saturating soft steps", G::Bounded, K::Independent, C::Linear, S::Subclass, "3.7", &["build::soft_step"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE"]),
        implemented("BUILD-SYMMETRIC", Make, "symmetric-function compiler", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 3.3, 3.6", &["build::compile_symmetric"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["TABLE-EXHAUSTIVE"]),
        implemented("BUILD-TRUTH-TABLE", Make, "truth-table compiler", G::Exact, K::Independent, C::Exponential, S::Subclass, "ext 3.2, 13.3", &["build::compile_truth_table"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE", "BUILD-DECISION-LIST"]).carries(&["COUNT-COMPILED"]).checked_by(&["TABLE-EXHAUSTIVE"]),
        implemented("BUILD-RECIPE", Make, "recipes: networks written by code", G::Exact, K::Independent, C::Polynomial, S::Subclass, "9.2", &["build::Recipe", "build::realize"], "Takehi, Teoh, Zhang & Khattab 2026").rests_on(&["NUM-RATIONAL", "NET-VALUE", "BUILD-STEP", "BUILD-MCCULLOCH-PITTS", "BUILD-PARITY", "BUILD-DECISION-LIST", "BUILD-PIECEWISE", "BUILD-SYMMETRIC", "BUILD-TRUTH-TABLE"]).carries(&["COUNT-COMPILED"]),
        implemented("GROW-SILENT-UNIT", Make, "wider: a unit nobody listens to", G::Exact, K::Independent, C::Linear, S::Core, "6.1", &["grow::add_silent_unit"], "").rests_on(&["NET-VALUE"]).carries(&["NUM-RATIONAL"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("GROW-NET2WIDER", Make, "wider: a unit split in two", G::Exact, K::Independent, C::Linear, S::Core, "6.2", &["grow::split_unit"], "Chen, Goodfellow & Shlens 2015").published("Net2WiderNet").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("GROW-NET2DEEPER", Make, "deeper with ReLU", G::Exact, K::Independent, C::Linear, S::Core, "6.3", &["grow::add_identity_layer"], "Chen, Goodfellow & Shlens 2015").extended("Net2DeeperNet", "a paired form, x = relu(x) - relu(-x), makes it exact after any layer").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("GROW-DEEPER-TANH", Make, "deeper with tanh", G::Bounded, K::Independent, C::Linear, S::Core, "6.4", &["grow::add_near_identity_layer"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE"]),
        implemented("GROW-SILENT-INPUT", Make, "an input nobody listens to", G::Exact, K::Independent, C::Linear, S::Core, "ext 6.1", &["grow::add_silent_input"], "").rests_on(&["NET-VALUE"]).carries(&["NUM-RATIONAL"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("DATA-RULE-TABLE", Make, "rule tables with reference networks", G::Exact, K::Independent, C::Exponential, S::Subclass, "4.1", &["data::from_rule", "data::from_rules"], "").rests_on(&["NUM-RATIONAL", "SEED-STREAMS", "NET-VALUE", "NET-FORWARD", "BUILD-PARITY", "BUILD-DECISION-LIST", "BUILD-PIECEWISE"]).carries(&["COUNT-COMPILED"]).checked_by(&["TABLE-AGREEMENT"]),
        implemented("DATA-OBSERVED-TABLE", Make, "observed tables with their ceiling and conflicts", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 4.1", &["data::from_points", "data::Observed", "data::split_given", "data::SplitGiven"], "").rests_on(&["NUM-RATIONAL", "SEED-STREAMS", "NET-VALUE"]).carries(&["TABLE-AGREEMENT", "BUILD-DECISION-LIST", "DATA-RULE-TABLE", "DATA-SPLIT"]).checked_by(&["TABLE-AGREEMENT"]),
        implemented("DATA-COUNT-THEN-COMPILE", Make, "teaching by counting, then compiling", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 4.1", &["data::ObservedFold", "data::Lookup"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE", "BLOCK-VALUE", "TABLE-KEEP"]).carries(&["TABLE-AGREEMENT", "BUILD-DECISION-LIST"]),
        implemented("DATA-EVERY-DRAW", Make, "every allowed parameter checked", G::Exact, K::Exhaustive, C::Exponential, S::Family, "4.1", &["data::check_every_draw"], "").rests_on(&["NUM-RATIONAL", "NET-FORWARD", "TABLE-AGREEMENT", "BUILD-DECISION-LIST"]).carries(&["COUNT-COMPILED", "DATA-RULE-TABLE"]),
        implemented("DATA-TWINS", Make, "relabelled and feature twins", G::Exact, K::Independent, C::Linear, S::Subclass, "4.2", &["data::relabel_twin", "data::feature_twin"], "Ahmed 2026").extended("relabelled outputs as a test", "a feature twin added, which exchanges two input columns").rests_on(&["NET-VALUE", "NET-FORWARD", "DATA-RULE-TABLE"]).carries(&["NUM-RATIONAL", "BUILD-DECISION-LIST"]),
        implemented("DATA-SPLIT", Make, "aim, select, report split", G::Exact, K::Independent, C::Linear, S::Subclass, "4.3", &["data::split"], "").rests_on(&["SEED-STREAMS"]).carries(&["NUM-RATIONAL", "DATA-RULE-TABLE"]),
        implemented("DATA-TABLE-BYTES", Make, "a table and its parts as ledger fields", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 4.1", &["data::Table::bytes", "data::Table::read", "data::Split::bytes", "data::Split::read", "data::Observed::bytes", "data::Observed::read", "data::SplitGiven::bytes", "data::SplitGiven::read"], "").rests_on(&["NUM-RATIONAL", "TEXT-GRAMMAR", "DATA-OBSERVED-TABLE"]).carries(&["NET-VALUE", "TABLE-AGREEMENT", "BUILD-DECISION-LIST", "DATA-RULE-TABLE", "DATA-SPLIT"]),
        implemented("DATA-NAIVE-BAYES", Make, "multinomial naive Bayes, counted, then compiled to a network", G::Bounded, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["data::NaiveBayesFold"], "McCallum & Nigam 1998").extended("the multinomial event model with the Laplacean prior", "labelled documents only, so each P(c|d) is 0 or 1; the logarithm in base 2 by log2_fixed at 2^f, so a class's score lies within 2(1 + n) units below the real one for a document of n tokens in the vocabulary, and the choice by the scores, a tie to the lowest class, is the exact posterior's largest where it leads by 2(1 + n), in any base; compiled into a one-layer linear network read by decide; a token outside the vocabulary is counted aside and adds nothing to a score; a class with no documents is refused, where eq. 7 would never choose it; the counts are a fold").rests_on(&["NUM-RATIONAL", "NUM-LOG2-FIXED", "NET-VALUE"]),
        implemented("DATA-BAYES-PREFIX", Make, "the fewest words that prove naive Bayes's leading class past given odds, or that none do", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["data::BayesPrefix", "data::bayes_prefix", "data::verify_bayes_prefix", "data::BAYES_PREFIX_MAX_CLASSES", "data::BAYES_PREFIX_MAX_WORK"], "Encyclopedia of Mathematics 2026").extended("the sequential probability ratio test", "the stopping rule alone, on the posterior odds of multinomial naive Bayes with the class priors in them: after each word the leading class against every other class, where the record read tests one hypothesis against one other, and one bar in place of two constants; each score is an enclosure by log2_fixed at 2^f, and a prefix counts only where the leader's lower end, less the runner-up's upper end, reaches the bar, which proves odds above the given ones; the least such prefix, or that no prefix of the document is one; a token outside the vocabulary counts as a word and moves no score; no error probability is claimed; a checker reads the fold, the document and the value alone").rests_on(&["NUM-RATIONAL", "NUM-LOG2-FIXED", "DATA-NAIVE-BAYES"]),
        implemented("FAULT-VARAM", Make, "the four planted faults", G::Exact, K::Independent, C::Linear, S::Core, "P2", &["fault::plant"], "Varam, Aminosharieh Najafi & Atienza 2026").extended("four planted faults", "on a feed-forward network: a first-layer unit in place of a spatial filter, and two input columns in place of the left and right electrodes").rests_on(&["NUM-RATIONAL", "NET-VALUE"]),
        implemented("FAULT-INVISIBLE", Make, "invisibility check", G::Exact, K::Independent, C::Linear, S::Core, "15.1", &["fault::is_invisible"], "").rests_on(&["NET-VALUE"]).carries(&["NUM-RATIONAL", "FAULT-VARAM"]),
        implemented("CONCEPT-CLOSURE", Make, "every group that is all the items sharing some attributes, each named by what it shares, in one order", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 4.3", &["concept::Context", "concept::Listing", "concept::next_intent", "concept::concepts", "concept::verify_listing", "concept::MAX_OBJECTS", "concept::MAX_ATTRIBUTES", "concept::MAX_CELLS", "concept::MAX_LISTED"], "Borchmann 2012").extended("the closed attribute sets of a table of objects and attributes, taken in the lectic order, as the account of 2012 states them, which is not their origin", "the step from one closed set to the next is derived in the crate from the order's definition, the algorithm the record names for it not having been read; a listing stops at a stated count and goes on from any set; a checker reads the table and the listing alone").rests_on(&["BITS-SET"]),
        implemented("CONCEPT-IMPLICATIONS", Make, "the fewest rules that hold in a table and entail every other", G::Exact, K::Independent, C::Exponential, S::Subclass, "ext 4.3", &["concept::Basis", "concept::implications", "concept::verify_basis", "concept::MAX_RULES"], "Guigues & Duquenne 1986; Borchmann 2012").extended("the minimal family of implications of a table, one rule for each minimal node, none smaller that entails as much; as the account of 2012 states it, the canonical base, one rule for each pseudo-closed set", "each premise is the pseudo-closed set itself, as the account of 2012 defines it, and each rule gives only what its premise does not already hold; the work is cut by a stated budget and a stated count of rules and refused past either; a checker proves from the table and the whole listing of its closed sets that the list is the canonical base").rests_on(&["BITS-SET", "CONCEPT-CLOSURE"]),
        // know
        implemented("BOUND-INTERVAL", Know, "interval propagation", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 9.4", &["bound::interval"], "Moore 1966; Gowal et al. 2018").extended("interval bound propagation", "exact rational endpoints, never rounded").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL", "NET-VALUE"]),
        implemented("BOUND-LINEAR-RELAXATION", Know, "linear relaxation, back-substituted", G::Certified, K::Independent, C::Polynomial, S::Subclass, "ext 9.4", &["bound::linear"], "Weng et al. 2018; Wong & Kolter 2018; Zhang et al. 2018; Singh et al. 2019").extended("DeepPoly", "exact rational bounds, each layer's intersected with the interval step, so never looser than intervals").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL", "NET-VALUE"]).carries(&["BOUND-INTERVAL"]),
        implemented("BOUND-BRANCH-AND-BOUND", Know, "complete bound by branch and bound", G::Exact, K::Independent, C::Exponential, S::Subclass, "ext 4.1", &["bound::complete", "bound::query", "bound::verify"], "Land & Doig 1960; Bunel et al. 2018").extended("branch and bound", "every ReLU unit decided in a fixed order, each leaf an exact rational linear program, and the maximum certified").rests_on(&["NUM-RATIONAL", "NET-VALUE", "NET-FORWARD", "LP-SIMPLEX"]).carries(&["BOUND-INTERVAL"]),
        implemented("BOUND-SAFE-DECISION", Know, "decision safety under rounding", G::Certified, K::Independent, C::Linear, S::Subclass, "9.4", &["bound::decision_safe"], "Ahmed 2026").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL", "NET-VALUE", "NET-FORWARD"]).carries(&["BOUND-INTERVAL"]),
        implemented("BOUND-UNIT-STATUS", Know, "unit status: dead, active, unstable", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 6.1", &["bound::unit_status"], "Katz et al. 2017; Tjeng, Xiao & Tedrake 2019").published("stably active, stably inactive and unstable units").rests_on(&["NET-VALUE", "BOUND-INTERVAL"]).carries(&["NUM-RATIONAL"]),
        implemented("READ-DECISION-LIST", Know, "the form of a reading", G::Exact, K::Independent, C::Linear, S::Subclass, "13.2", &["read::RuleList"], "Rivest 1987").extended("the decision list", "its tests are conjunctions of comparisons of integer features, not of Boolean literals").rests_on(&["NUM-RATIONAL"]).carries(&["TABLE-AGREEMENT", "BUILD-DECISION-LIST"]),
        implemented("READ-GRADE", Know, "grader: agreement and size", G::Exact, K::Independent, C::Exponential, S::Subclass, "13.3", &["read::grade"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE", "NET-FORWARD", "READ-DECISION-LIST"]),
        implemented("READ-STRUCTURE", Know, "structure reader", G::Exact, K::Independent, C::Exponential, S::Family, "13.4", &["read::by_structure"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE", "READ-DECISION-LIST"]).carries(&["BUILD-DECISION-LIST"]).checked_by(&["READ-GRADE"]),
        implemented("READ-POSITION", Know, "position reader (the control)", G::Exact, K::Independent, C::Linear, S::Convention, "13.4", &["read::by_position"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE", "READ-DECISION-LIST"]).carries(&["BUILD-DECISION-LIST"]).checked_by(&["READ-GRADE"]),
        implemented("READ-GENERAL", Know, "general reader", G::Bounded, K::Exhaustive, C::Exponential, S::Subclass, "ext P4", &["read::general", "read::smallest"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE", "NET-FORWARD", "READ-DECISION-LIST", "READ-STRUCTURE", "SHRINK-DEAD", "SHRINK-MERGE", "SHRINK-SILENT", "SHRINK-IDENTITY"]).carries(&["BUILD-DECISION-LIST"]).checked_by(&["READ-GRADE"]),
        implemented("SHRINK-DEAD", Know, "remove dead units", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 6.1", &["shrink::drop_dead"], "").rests_on(&["NET-VALUE", "BOUND-UNIT-STATUS"]).carries(&["NUM-RATIONAL", "BOUND-INTERVAL"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("SHRINK-MERGE", Know, "merge proportional duplicates", G::Exact, K::Independent, C::Polynomial, S::Core, "ext 6.2, 2.2", &["shrink::merge_duplicates"], "Chen, Goodfellow & Shlens 2015, run backwards").extended("Net2WiderNet", "run backwards: two units with proportional rows merge into one").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("SHRINK-SILENT", Know, "remove units nobody listens to", G::Exact, K::Independent, C::Linear, S::Core, "ext 6.1", &["shrink::drop_unheard"], "").rests_on(&["NET-VALUE"]).carries(&["NUM-RATIONAL"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("SHRINK-IDENTITY", Know, "remove identity layers", G::Exact, K::Independent, C::Linear, S::Core, "ext 6.3", &["shrink::drop_identity_layers"], "Chen, Goodfellow & Shlens 2015, run backwards").extended("Net2DeeperNet", "run backwards: an identity layer is removed").rests_on(&["NUM-RATIONAL", "NET-VALUE"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("SHRINK-UNHEARD-INPUT", Know, "remove an input nobody listens to", G::Exact, K::Independent, C::Linear, S::Core, "ext 6.1", &["shrink::drop_unheard_input"], "").rests_on(&["NET-VALUE"]).carries(&["NUM-RATIONAL"]).checked_by(&["TABLE-SAME-FUNCTION"]),
        implemented("INFER-HORN", Know, "what follows from if-then rules over atoms: the least model, each atom with its stage and the rule that gave it", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 13.2", &["infer::HornRules", "infer::HornClosure", "infer::horn_closure", "infer::horn_check"], "Wikipedia 2026").extended("unit propagation over Horn clauses", "definite rules only, over numbered atoms; run level by level with a counter a rule, so every atom carries the least round in which it follows and the least rule, in the canonical order, that gives it there; the result is its own certificate, a derivation for every atom that follows and a closed set for every atom that does not, and a separate check accepts that one result and no other"),
        // measure
        implemented("ORACLE-BUDGET", Measure, "budget", G::Exact, K::Independent, C::Linear, S::Core, "11.1", &["oracle::Budget"], ""),
        implemented("ORACLE-FREE-GATES", Measure, "free gates", G::Exact, K::Independent, C::Linear, S::Core, "11.1, 7.3", &["oracle::Aim::evaluate"], "Gross 2026").rests_on(&["GATE-VALIDITY"]).carries(&["NUM-RATIONAL", "ORACLE-HOST"]),
        implemented("ORACLE-HOST", Measure, "evaluate, keeps, report", G::Exact, K::Independent, C::Linear, S::Subclass, "11.2", &["oracle::Aim::evaluate", "oracle::Host::offer", "oracle::Host::score", "oracle::Host::keeps", "oracle::Host::report", "oracle::Host::record"], "").rests_on(&["SEED-STREAMS", "NET-VALUE", "GATE-VALIDITY", "COUNT-PARAMS", "TABLE-AGREEMENT", "ORACLE-BATCH"]).carries(&["NUM-RATIONAL", "NET-FORWARD", "TABLE-EXHAUSTIVE", "DATA-RULE-TABLE", "DATA-SPLIT", "ORACLE-BUDGET"]),
        implemented("ORACLE-BATCH", Measure, "fresh batches with replacement", G::Seeded, K::Statistical, C::Linear, S::Core, "11.1, 11.2", &["oracle::Batch", "oracle::Batch::draw"], "Varam, Aminosharieh Najafi & Atienza 2026").rests_on(&["SEED-STREAMS"]).checked_by(&["STAT-STANDARD-ERROR"]),
        implemented("ORACLE-RESCORE", Measure, "two modes, exact re-score", G::Exact, K::Independent, C::Linear, S::Subclass, "11.3", &["oracle::rescore_exact"], "").rests_on(&["TABLE-AGREEMENT"]).carries(&["NUM-RATIONAL", "NET-VALUE", "NET-FORWARD"]),
        implemented("ORACLE-RUN-BYTES", Measure, "an arm's run as ledger fields", G::Exact, K::Independent, C::Linear, S::Core, "ext 12.2", &["oracle::Run::bytes", "oracle::Run::read"], "").rests_on(&["TEXT-GRAMMAR"]).carries(&["NUM-RATIONAL", "NET-VALUE", "ORACLE-HOST"]),
        implemented("STAT-STANDARD-ERROR", Measure, "standard error and paired SE", G::Exact, K::Independent, C::Linear, S::Core, "8.1", &["stat::se", "stat::se_paired", "stat::se_variance", "stat::se_paired_variance"], "").rests_on(&["NUM-RATIONAL"]),
        implemented("STAT-OPTIMIZERS-CURSE", Measure, "false gain from choosing", G::Seeded, K::Statistical, C::Polynomial, S::Core, "8.2", &["stat::selection_gain"], "Smith & Winkler 2006").extended("the optimizer's curse", "measured, not corrected: simulated from the seed for k candidates of equal quality, with the bound sqrt(2 ln k) SE").rests_on(&["NUM-RATIONAL", "SEED-STREAMS", "STAT-STANDARD-ERROR"]).checked_by(&["STAT-STANDARD-ERROR"]),
        implemented("STAT-OFFER", Measure, "offer and choice", G::Exact, K::Independent, C::Linear, S::Core, "8.3", &["stat::offer", "stat::random_pick", "stat::random_pick_cases"], "").rests_on(&["NUM-RATIONAL"]),
        implemented("STAT-WIDTH-DEPTH", Measure, "width against depth", G::Exact, K::Independent, C::Linear, S::Core, "8.4", &["stat::width", "stat::depth"], "").rests_on(&["NUM-RATIONAL", "STAT-OFFER"]),
        implemented("STAT-GAINS", Measure, "four gains", G::Exact, K::Independent, C::Linear, S::Core, "12.2", &["stat::gains", "stat::Gains"], "").rests_on(&["NUM-RATIONAL"]).carries(&["ORACLE-HOST"]),
        implemented("STAT-PREREGISTERED", Measure, "success rules fixed before a run", G::Exact, K::Independent, C::Linear, S::Subclass, "14.3", &["stat::SuccessRule", "stat::judge"], "Varam, Aminosharieh Najafi & Atienza 2026").rests_on(&["NUM-RATIONAL", "LEDGER-HASH-CHAIN"]),
        implemented("STAT-SELECTIVE", Measure, "coverage and risk of a classifier that may abstain", G::Exact, K::Independent, C::Linear, S::Core, "ext 8.1", &["stat::selective", "stat::Selective", "stat::SelectiveFold", "stat::selective_paired", "stat::SelectivePairedFold"], "Chow 1970; El-Yaniv & Wiener 2010").extended("coverage and risk", "two classifiers compared item by item, right beating asked and asked beating wrong, under the paired standard error").rests_on(&["NUM-RATIONAL", "TABLE-KEEP"]),
        implemented("STAT-SELECTIVE-LEAN", Measure, "the lean of a classifier that may abstain, and answers that never came", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 8.1", &["stat::selective_lean", "stat::SelectiveLean", "stat::SelectiveLeanFold", "stat::selective_lean_paired", "stat::SelectiveLeanPaired", "stat::Reply", "stat::reply"], "Chow 1957; Chow 1970; LeCun et al. 1990; El-Yaniv & Wiener 2010").extended("coverage and risk, with the class each rejection turned down", "a fourth case, nothing: an answer that never came, which neither source has").rests_on(&["NUM-RATIONAL", "NET-FORWARD", "NET-REJECT-OPTION", "TABLE-KEEP"]).carries(&["NET-VALUE"]),
        implemented("STAT-TWO-WAY-ANOVA", Measure, "the two-way analysis of variance, one value a cell", G::Exact, K::Independent, C::Linear, S::Core, "ext 8.1", &["stat::two_way", "stat::TwoWay", "stat::TwoWayFold"], "Fisher 1925").extended("the analysis of variance into more than two portions", "the ratio of each mean square to the remainder's given exactly, where Fisher takes z, half its natural logarithm, against his table; no ratio where the remainder is 0; folded a row at a time over running sums, so its memory is in the columns; fewer than two rows or two columns refused").rests_on(&["NUM-RATIONAL"]),
        implemented("STAT-PERMUTATION-TEST", Measure, "the permutation test within blocks, dealt and judged without a call", G::Seeded, K::Statistical, C::Polynomial, S::Core, "ext 8.1", &["stat::Permutations", "stat::PValue"], "Phipson & Smyth 2010").extended("the permutation p-value (b + 1)/(m + 1)", "arrangements within blocks: every one but the identity where they number at most the draws, the p-value then exact, else drawn with replacement, each dealt alone from a named seed stream; the caller computes each statistic and is never called; the larger statistic is the more extreme and a tie counts; arrangements are counted, not distinct values").rests_on(&["NUM-RATIONAL", "SEED-STREAMS"]).checked_by(&["STAT-STANDARD-ERROR"]),
        implemented("STAT-COHEN-KAPPA", Measure, "two coders' agreement beyond chance, each coder's own distribution", G::Exact, K::Independent, C::Linear, S::Core, "ext 8.1", &["stat::inter_coder", "stat::InterCoder", "stat::InterCoderFold"], "Cohen 1960; Artstein & Poesio 2008").extended("the coefficient of agreement kappa", "the coefficient alone, exact, with the shares it rests on, folded an item at a time over each coder's count of each category; no standard error or test; where both coders put every item in one category it is 0/0, and refused").rests_on(&["NUM-RATIONAL"]),
        implemented("STAT-SCOTT-PI", Measure, "two coders' agreement beyond chance, one distribution for both", G::Exact, K::Independent, C::Linear, S::Core, "ext 8.1", &["stat::inter_coder", "stat::InterCoder", "stat::InterCoderFold"], "Scott 1955; Artstein & Poesio 2008").extended("the index pi", "the coefficient alone, exact, with the shares it rests on, folded an item at a time over each coder's count of each category; no standard error or test; where both coders put every item in one category it is 0/0, and refused").rests_on(&["NUM-RATIONAL"]),
        implemented("STAT-PK", Measure, "Pk: a segmentation against a reference, by a probe of k units", G::Exact, K::Independent, C::Linear, S::Core, "ext 8.1", &["stat::segment_probes", "stat::SegmentProbes"], "Pevzner & Hearst 2002").extended("the error metric Pk", "exact, as shares of whole counts; the probe's length k is the caller's, where Pevzner & Hearst take half the mean reference segment and give no rounding; counted from change to change, so the cost is in the boundaries, not the units; the same counts either way round").rests_on(&["NUM-RATIONAL"]),
        implemented("STAT-WINDOWDIFF", Measure, "WindowDiff: boundaries counted against a reference's in a probe of k units", G::Exact, K::Independent, C::Linear, S::Core, "ext 8.1", &["stat::segment_probes", "stat::SegmentProbes"], "Pevzner & Hearst 2002").extended("WindowDiff", "exact, as shares of whole counts; the probe's length k is the caller's, where Pevzner & Hearst take half the mean reference segment and give no rounding; counted from change to change, so the cost is in the boundaries, not the units; the same counts either way round").rests_on(&["NUM-RATIONAL"]),
        implemented("STAT-INFORMATION-GAIN", Measure, "information gain, chosen exactly, a tie given whole", G::Certified, K::Independent, C::Polynomial, S::Subclass, "ext 8.1", &["stat::information_gain", "stat::split_gain", "stat::InformationGain", "stat::choose", "stat::Choice", "stat::ChoiceFold"], "Shannon 1948; Quinlan 1986").extended("ID3's information gain", "over any number of classes by Shannon's entropy, where Quinlan's §4 takes two; N · gain held exactly as a sum of k · log₂ k terms, so two gains compare exactly, in fixed point where that settles it, else over a coprime base of the counts, else by multiplying out whole numbers of at most 2^20 bits, and refused beyond; a gain of 0 is known as 0 and never chosen; a tie is given whole; the choice is also a fold that holds only the best gain; the values in bits are enclosures; the split of each item its own class is his §7 split information IV(A)").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL", "NUM-LOG2-FIXED"]),
        implemented("STAT-MCNEMAR", Measure, "the exact McNemar test, exact where it fits and always enclosed", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 8.1", &["stat::mcnemar", "stat::McNemar"], "Fagerland, Lydersen & Laake 2013").extended("the exact conditional McNemar test", "two-sided, twice the smaller binomial tail and at most 1, from the wins and losses the paired comparisons count; the exact fraction where it and the binomials summed to it fit 128 bits, and always an interval of doubles, from a walk in doubles whose rounding is bounded by γ and widened once at the end; refused past 2^28 steps of the walk").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL"]),
        implemented("STAT-MCNEMAR-MID-P", Measure, "the McNemar test's mid-p, exact where it fits and always enclosed", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 8.1", &["stat::mcnemar", "stat::McNemar"], "Fagerland, Lydersen & Laake 2013").extended("the McNemar mid-p test", "the exact p less the chance of the count seen, or 1 less half of it when the counts are equal, so 1/2 with no discordant pair, as their eq. 6 gives; given with the exact p by one function; the exact fraction where it fits 128 bits, and always an interval of doubles from the same walk; refused past 2^28 steps of the walk").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL"]),
        implemented("STAT-FLEISS", Measure, "many coders' agreement beyond chance, one distribution for all", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 8.1", &["stat::many_coders", "stat::ManyCoders", "stat::ManyCodersFold", "stat::verify_many_coders"], "Artstein & Poesio 2008").extended("multi-pi, the agreement of more than two coders", "the coefficient alone, exact, with the counts it rests on, folded an item at a time over the count of each category; every item judged by the same number of coders, an item with a gap refused and never filled; no standard error or test; where every judgement is in one category it is 0/0, and refused; the value is checked against the table by a recount written apart").rests_on(&["NUM-RATIONAL"]).checked_by(&["STAT-SCOTT-PI"]),
        implemented("STAT-PERMUTATION-BLOCK", Measure, "a weighted sum judged against its arrangements within blocks, as a value that replays", G::Seeded, K::Statistical, C::Polynomial, S::Subclass, "ext 8.1", &["stat::block_test", "stat::BlockTest", "stat::Tail", "stat::verify_block_test"], "Phipson & Smyth 2010").extended("the permutation p-value (b + 1)/(m + 1)", "the statistic is a weighted sum declared as data, each place's weight times the value of the unit put there, computed at every arrangement of the test within blocks, so nothing is handed back; the upper tail, the lower, or both by magnitude about zero, a tie counted in the tail; the answer is a value with its key, the blocks, the tail, the draws, the seed, the stream's name and the digest of the data, in canonical bytes; a checker written apart recounts every arrangement where all are taken and deals them again from the key where they are drawn; refused past 2^16 units or 2^26 steps").rests_on(&["NUM-RATIONAL", "SEED-STREAMS", "STAT-PERMUTATION-TEST"]),
        implemented("RANK-BM25", Measure, "BM25 relevance in fixed point, from a collection folded by its counts", G::Bounded, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["rank::Collection"], "Robertson & Zaragoza 2009").extended("BM25 with the weight of no relevance information", "eq. 3.15 as printed, without (k1 + 1), summed over the query's terms, a repeated one again; the logarithm is in base 2 by log2_fixed and each term's weight floored at 2^f, so a score lies within 3 units a query term below the real one and a lead of that much orders the real scores in any base; a term the document lacks adds 0; a collection of no terms is refused where k1·b > 0; the collection is a fold of its counts; rank orders documents by their scores, highest first, a tie to the lower index, and keeps as many as asked").rests_on(&["NUM-RATIONAL", "NUM-LOG2-FIXED"]),
        implemented("RANK-PAGERANK", Measure, "personalised PageRank's top k, its order proved or given as groups", G::Certified, K::Independent, C::Polynomial, S::Subclass, "ext 9.4", &["rank::pagerank", "rank::PageRank"], "Page, Brin, Motwani & Winograd 1998; Brin & Page 1998; Haveliwala 2002").extended("personalized PageRank", "an edge's share is its weight over its row's total, not one over the row's length; a row of no weight passes nothing on, with no self-link and nothing re-injected, so the ranks sum to at most 1; iterated in doubles from v until the order of the top k is proved, a step no longer falls, or max_steps are taken, the bound ‖r‖₁/(1 − d) then computed in outward-rounded intervals for the exact shares and d; neighbours not apart by twice that radius are given as one group, so an exact tie is never broken").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL", "GRAPH-ROWS"]),
        implemented("RANK-PRECISION-AT-K", Measure, "the share of a ranking's first k places that hold a relevant document", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 8.1", &["rank::precision_at_k"], "Harman 1994; NIST 2007").extended("precision at a document cut-off", "a document is relevant when its gain is above 0, and places past a ranking shorter than k hold none, so the share is always over k; an exact fraction").rests_on(&["NUM-RATIONAL"]),
        implemented("RANK-AVERAGE-PRECISION", Measure, "average precision, exact where it fits and always enclosed", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 8.1", &["rank::average_precision", "rank::AveragePrecision"], "Harman 1994; NIST 2007").extended("non-interpolated average precision", "one sum over two denominators: the relevant retrieved when no recall base is given, as Harman 1994 gives it, and all R relevant when it is, as the TREC appendix does; the exact fraction where the sum fits 128 bits, and always an interval of doubles that holds it, from each precision taken in fixed point at 2^s, s = 125 less the bits of the relevant count, floored and the floors counted; a document is relevant when its gain is above 0").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL"]),
        implemented("RANK-DCG", Measure, "cumulated gain, and discounted cumulated gain enclosed", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 8.1", &["rank::cumulated_gain", "rank::discounted_cumulated_gain"], "Järvelin & Kekäläinen 2000; Järvelin & Kekäläinen 2002").extended("cumulated gain and discounted cumulated gain", "the discount of their 2002 paper, ranks below the base undiscounted, which at base 2 is their 2000 rule; the base a whole number of at least 2; the cumulated gain exact, and the discounted one an interval at every rank from a fixed-point sum at 2^s, s from 62 down only as the sum needs, a term at a power of the base exact and any other between ends from log2_fixed at 48 places").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL", "NUM-LOG2-FIXED"]),
        implemented("RANK-NDCG", Measure, "cumulated gains over the ideal's, from a recall base", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 8.1", &["rank::normalized_cumulated_gain", "rank::normalized_discounted_cumulated_gain"], "Järvelin & Kekäläinen 2002").extended("normalized cumulated gain and normalized discounted cumulated gain", "the ideal vector is the caller's recall base, its gains highest first then zeros, to the ranking's length; the normalized cumulated gain an exact fraction at every rank, and the discounted one an interval holding the quotient of the two discounted vectors; refused when the recall base holds no gain above 0").rests_on(&["NUM-RATIONAL", "NUM-INTERVAL", "NUM-LOG2-FIXED"]),
        implemented("LEDGER-HASH-CHAIN", Measure, "append-only chained record", G::Exact, K::Independent, C::Linear, S::Core, "15.2", &["ledger::Ledger::append", "ledger::Chain", "ledger::Record", "ledger::sha256", "ledger::first_break"], "Haber & Stornetta 1991").extended("the linking scheme", "no time-stamping service and no signature: each record of an append-only ledger carries the hash of the one before"),
        implemented("SCORE-CONFUSION", Measure, "the table of true against given classes, and precision, recall and F1 from its counts", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 8.1", &["score::Confusion", "score::ClassCounts", "score::ClassMean", "score::confusion", "score::check_confusion", "score::MAX_CLASSES"], "Van Rijsbergen 1979; Opitz & Burst 2019").extended("precision, recall and the effectiveness measure at equal weight", "F1 is one less van Rijsbergen's E where precision and recall weigh the same, taken from the three counts of a class, so it is defined wherever the class occurs on either side; a share whose denominator is 0 is given as none, never as 0; the mean over classes is given both ways, over the classes where the share is defined and over all with none counted as 0, which is the convention of Opitz & Burst, with the count of each; the mean of the per-class F1 is given, their averaged F1, and their F1 of averages is not; pooled over classes with one class an item, precision, recall and F1 are one number, the share agreed; the table is a fold that merges, with one byte form; a weight other than equal is not given").rests_on(&["NUM-RATIONAL"]),
        implemented("SCORE-PAIRS-IN-ORDER", Measure, "the share of (high, low) pairs a score puts in order, a tied pair one half", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 8.1", &["score::PairsFold", "score::PairsInOrder", "score::pairs_in_order", "score::check_pairs", "score::MAX_SCORES"], "Mann & Whitney 1947").extended("the statistic U", "U counts, for samples from continuous distributions, the times a y precedes an x in their order, ties being left out as of probability 0; here the x's are the high side, so U is greater where no score is tied; a tied pair counts one half, twice = 2 greater + tied is U doubled so extended, and the share is twice over twice the pairs, which is U over nm where nothing is tied; the three counts and the two sides are given, every number exact; the scores are folded by their counts, a fold that merges, and the pairs counted in one walk over the scores in order; no distribution, table or test of U is given").rests_on(&["NUM-RATIONAL"]),
        implemented("LEDGER-REPLAY", Measure, "replay to identical bytes", G::Exact, K::Independent, C::Linear, S::Subclass, "15.2", &["ledger::replay", "ledger::Session"], "").rests_on(&["GATE-VALIDITY", "DATA-RULE-TABLE", "DATA-SPLIT", "ORACLE-HOST", "ORACLE-BATCH", "STAT-PREREGISTERED", "LEDGER-HASH-CHAIN"]).carries(&["NUM-RATIONAL", "SEED-STREAMS", "NET-FORWARD", "ORACLE-BUDGET"]),
        implemented("LEDGER-CLAIM", Measure, "a claim, its certificate and its checker's verdict as one chained record", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 15.2", &["ledger::Claim", "ledger::Verdict", "ledger::verify_claim", "ledger::MAX_REASONS", "ledger::MAX_REASON_BYTES"], "").rests_on(&["LEDGER-HASH-CHAIN"]),
        implemented("LEDGER-SUPERSEDE", Measure, "the ruling in force for a key, or that its chain forks", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 15.2", &["ledger::Ruling", "ledger::Succession", "ledger::Standing", "ledger::in_force", "ledger::verify_in_force", "ledger::MAX_RULINGS"], "").rests_on(&["LEDGER-HASH-CHAIN"]),
        implemented("LEDGER-EXPOSURE", Measure, "the share of calls that fall where two routes can differ, or that the set is blind there", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 15.2", &["ledger::Exposure", "ledger::Sight", "ledger::exposure", "ledger::verify_exposure", "ledger::MAX_DIFFER", "ledger::MAX_RECOUNT"], "DeMillo, Lipton & Sayward 1978").extended("test data that distinguishes a program from its mutants", "the two routes and the arguments where they differ are given, not made by mutation, and nothing is run: a call distinguishes them exactly when it falls on such an argument, so the calls are counted against each one, and a set that meets none is blind there").rests_on(&["NUM-RATIONAL", "LEDGER-HASH-CHAIN"]),
        implemented("RANK-COLLECTION-BYTES", Measure, "a collection's counts as ledger fields", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["rank::Collection::bytes", "rank::Collection::read"], "").carries(&["RANK-BM25"]),
        implemented("RANK-MATCH", Measure, "the best match as one tie group or none, its lead proved", G::Certified, K::Independent, C::Linear, S::Subclass, "ext 4.1", &["rank::Match", "rank::best_match", "rank::match_terms", "rank::match_slack", "rank::verify_match"], "Robertson & Zaragoza 2009").extended("BM25 with the weight of no relevance information", "the score of RANK-BM25 with each term's part floored at 0, so a term in half the collection or more adds nothing and never takes away; every document scored, the decision PICK-DECIDE's under the caller's rule with its margin widened by 3 units a query term that can add, which is how far a computed score may lie below the real one, so a document outside the tie group is proved below the best by more than the caller's margin; the group is given with the sum each term carried, and a checker recomputes it from the collection's counts").rests_on(&["NUM-RATIONAL", "NUM-LOG2-FIXED", "PICK-DECIDE", "RANK-BM25"]),
        implemented("SAMPLE-QUANTILE", Measure, "a sample quantile by one of nine rules, the rule named by its number", G::Exact, K::Independent, C::Linear, S::Subclass, "ext 8.1", &["sample::quantile", "sample::Quantile", "sample::check_quantile"], "Hyndman & Fan 1996").extended("the nine sample quantile definitions", "exact fractions with no tolerance; an index below 1 is the first value and one above n the last, an end rule that is the library's own; the rule is named by its number and none is a default; the two order statistics, their places and the weight are given with the value and checked by counting; the sample is taken in order and never sorted").rests_on(&["NUM-RATIONAL", "WIDE-INTEGER", "WIDE-RATIONAL"]),
        implemented("SAMPLE-PROPORTION", Measure, "exact limits for a share of an endless pool, each limit enclosed between two fractions", G::Certified, K::Independent, C::Polynomial, S::Subclass, "ext 8.1", &["sample::proportion", "sample::Proportion", "sample::proportion_at_least", "sample::check_proportion"], "Brown, Cai & DasGupta 2001").extended("the Clopper–Pearson interval", "each limit, the root of a polynomial, is enclosed between two neighbours of a grid 2^-bits by comparisons of whole numbers under a stated budget of limbs, and never rounded; the grid reached is part of the value, lower than asked where the budget ends first; a stated share is decided against the lower limit exactly; an enclosure is checked by the other side of the sum; half of alpha to each side only").rests_on(&["NUM-RATIONAL", "WIDE-INTEGER"]),
        // search
        implemented("ARM-NO-EDIT", Search, "no edit", G::Exact, K::Independent, C::Linear, S::Subclass, "12.1", &["arm::no_edit"], "").rests_on(&["ORACLE-HOST"]).carries(&["NUM-RATIONAL", "NET-VALUE"]),
        implemented("ARM-REFERENCE", Search, "reference repair", G::Exact, K::Independent, C::Linear, S::Subclass, "12.1", &["arm::reference"], "").rests_on(&["NET-VALUE", "ORACLE-HOST"]).carries(&["NUM-RATIONAL"]),
        implemented("ARM-PLACEBO", Search, "placebo", G::Seeded, K::Statistical, C::Polynomial, S::Subclass, "12.1, 8.5", &["arm::placebo"], "Varam, Aminosharieh Najafi & Atienza 2026").rests_on(&["SEED-STREAMS", "NET-VALUE", "ORACLE-HOST"]).carries(&["NUM-RATIONAL"]).checked_by(&["STAT-STANDARD-ERROR"]),
        implemented("ARM-RANDOM-SEARCH", Search, "random search under a budget", G::Seeded, K::Statistical, C::Polynomial, S::Subclass, "12.1, 8.5", &["arm::random_search"], "Anderson 1953; Brooks 1958").published("random search").rests_on(&["SEED-STREAMS", "NET-VALUE", "GATE-VALIDITY", "ORACLE-HOST"]).carries(&["NUM-RATIONAL"]).checked_by(&["STAT-STANDARD-ERROR"]),
        implemented("ARM-MAJORITY", Search, "majority floor", G::Exact, K::Independent, C::Linear, S::Subclass, "14.1", &["arm::majority"], "").rests_on(&["NET-VALUE", "ORACLE-HOST"]).carries(&["NUM-RATIONAL"]),
        implemented("ARM-TRAINED", Search, "trained arm (optional)", G::Seeded, K::Statistical, C::Polynomial, S::Subclass, "14.1, 14.5", &["arm::trained"], "").rests_on(&["NUM-RATIONAL", "NUM-FLOAT", "SEED-STREAMS", "NET-VALUE", "ORACLE-HOST"]).carries(&["DATA-RULE-TABLE"]).checked_by(&["STAT-STANDARD-ERROR"]),
        implemented("REPAIR-VISIBLE", Search, "visible faults by structure", G::Certified, K::Exhaustive, C::Exponential, S::Family, "ext P2", &["repair::visible"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE", "READ-GRADE"]).carries(&["READ-DECISION-LIST"]).checked_by(&["TABLE-EXHAUSTIVE"]),
        implemented("REPAIR-INVISIBLE", Search, "invisible faults by class enumeration", G::Certified, K::Exhaustive, C::Exponential, S::Subclass, "ext P2, 12", &["repair::invisible", "repair::invisible_candidates"], "").rests_on(&["NET-VALUE", "READ-GRADE"]).carries(&["NUM-RATIONAL", "READ-DECISION-LIST", "REPAIR-VISIBLE"]).checked_by(&["TABLE-EXHAUSTIVE"]),
        implemented("REPAIR-BY-READING", Search, "repair guided by a reading", G::Certified, K::Exhaustive, C::Exponential, S::Family, "ext 15.1", &["repair::from_reading"], "").rests_on(&["NET-VALUE", "READ-DECISION-LIST", "READ-GRADE", "READ-STRUCTURE", "REPAIR-INVISIBLE"]).carries(&["NUM-RATIONAL", "BUILD-DECISION-LIST", "REPAIR-VISIBLE"]).checked_by(&["TABLE-EXHAUSTIVE"]),
        implemented("REPAIR-PERCEPTRON", Search, "the perceptron, as edits from any one-layer linear network", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 12", &["repair::perceptron", "repair::Learned", "repair::Mistake", "repair::averaged_perceptron"], "Collins 2002").extended("the perceptron variant of Figure 2 and the averaged parameters of section 2.5", "on one linear layer, each class's row and bias its features, from any start where the paper starts from 0, so it repairs a network such as naive Bayes's; a tie, which the paper leaves open, goes to the lowest class, as decide's, and counts as a mistake; the weights exact rationals, Overflow past i128; a pass with no mistake ends the run where the paper runs a fixed number; no points or no passes refused; gives the edit from the start and every mistake; the averaged parameters are the exact mean over every point of every pass, a run that ends early holding its last weights through the passes it does not run, Overflow where the points times the passes pass 2^64").rests_on(&["NUM-RATIONAL", "NET-VALUE", "EDIT-DIFF"]).carries(&["TABLE-AGREEMENT"]),
        implemented("REPAIR-WINNOW", Search, "Winnow, its weights exact, as a two-output network", G::Exact, K::Independent, C::Polynomial, S::Subclass, "ext 12", &["repair::winnow", "repair::Winnow"], "Littlestone 1988").extended("WINNOW1 and WINNOW2", "the weights exact rationals, Overflow past i128; a sum equal to θ, which the paper leaves open, chooses 0, as its proofs take it; θ any exact number, the bounds holding where their conditions do; the points taken in passes where the paper learns online, a pass with no mistake ending the run; compiled into one linear layer of two outputs [0, s − θ], read by decide; gives the edit from the weights all 1 and every mistake").rests_on(&["NUM-RATIONAL", "NET-VALUE", "EDIT-DIFF"]).carries(&["TABLE-AGREEMENT", "REPAIR-PERCEPTRON"]),
        implemented("CHOOSE-BEST-OF-K", Search, "choose among k candidates", G::Exact, K::Independent, C::Linear, S::Subclass, "P6, 8.3", &["choose::pick"], "").rests_on(&["ORACLE-HOST"]).carries(&["NUM-RATIONAL", "GATE-VALIDITY"]),
        // host
        implemented("TASK-PROBLEMS", Host, "problems P1-P6 as typed values", G::Exact, K::Independent, C::Linear, S::Subclass, "5", &["task::Task"], "").rests_on(&["NUM-RATIONAL", "NET-VALUE", "TEXT-GRAMMAR", "EDIT-PROGRAM", "COUNT-PARAMS", "COUNT-EDIT", "TABLE-SAME-FUNCTION", "TABLE-AGREEMENT", "READ-DECISION-LIST", "READ-GRADE", "LEDGER-HASH-CHAIN"]).carries(&["NET-FORWARD", "DATA-RULE-TABLE", "DATA-SPLIT"]),
        implemented("PROTOCOL-RUN", Host, "arms x controls x repeats", G::Exact, K::Independent, C::Polynomial, S::Subclass, "14.1, 14.2", &["protocol::plan", "protocol::judge"], "Gross 2026").rests_on(&["NUM-RATIONAL", "SEED-STREAMS", "NET-VALUE", "NET-FORWARD", "TEXT-GRAMMAR", "EDIT-PROGRAM", "COUNT-PARAMS", "COUNT-EDIT", "SYM-COPY", "TABLE-EXHAUSTIVE", "DATA-TWINS", "DATA-SPLIT", "READ-DECISION-LIST", "ORACLE-HOST", "STAT-PREREGISTERED", "LEDGER-HASH-CHAIN", "TASK-PROBLEMS"]).carries(&["TABLE-AGREEMENT", "BUILD-DECISION-LIST", "DATA-RULE-TABLE", "ORACLE-BUDGET", "ARM-PLACEBO", "ARM-RANDOM-SEARCH", "SOCKET-PROGRAMMER"]),
        implemented("SOCKET-PROGRAMMER", Host, "the programmer interface", G::Open, K::Independent, C::Open, S::Subclass, "1.3", &["socket::Session", "socket::Setting"], "Takehi, Teoh, Zhang & Khattab 2026").rests_on(&["TEXT-GRAMMAR", "BUILD-RECIPE", "ORACLE-HOST", "TASK-PROBLEMS"]).carries(&["NUM-RATIONAL", "NET-VALUE", "GATE-VALIDITY", "SOCKET-ZERO-FEEDBACK", "SOCKET-BUDGETED", "SOCKET-RECIPE", "SOCKET-HEALTHY"]).checked_by(&["TASK-PROBLEMS"]),
        implemented("SOCKET-ZERO-FEEDBACK", Host, "zero-feedback programmer (B = 0)", G::Open, K::Independent, C::Open, S::Subclass, "1.5, 14.1", &["socket::Setting::Once"], "Takehi, Teoh, Zhang & Khattab 2026").checked_by(&["TASK-PROBLEMS"]),
        implemented("SOCKET-BUDGETED", Host, "budgeted programmer (B > 0)", G::Open, K::Independent, C::Open, S::Subclass, "14.1", &["socket::Setting::Budgeted"], "").checked_by(&["TASK-PROBLEMS"]),
        implemented("SOCKET-RECIPE", Host, "recipe programmer", G::Open, K::Independent, C::Open, S::Family, "9.2, 14.5", &["socket::Setting::Recipe"], "Takehi, Teoh, Zhang & Khattab 2026").checked_by(&["TASK-PROBLEMS"]),
        implemented("SOCKET-READER", Host, "reader programmer with controls", G::Open, K::Independent, C::Open, S::Subclass, "P4, 13", &["socket::Reader"], "Ahmed 2026").rests_on(&["SEED-STREAMS", "NET-VALUE", "SYM-COPY", "DATA-TWINS", "READ-DECISION-LIST", "READ-GENERAL", "TASK-PROBLEMS", "SOCKET-PROGRAMMER"]).carries(&["NUM-RATIONAL"]).checked_by(&["TASK-PROBLEMS"]),
        implemented("SOCKET-HEALTHY", Host, "healthy-network control", G::Open, K::Independent, C::Open, S::Subclass, "P5, 12.3", &["socket::Setting::Healthy"], "Varam, Aminosharieh Najafi & Atienza 2026; Takehi, Teoh, Zhang & Khattab 2026").checked_by(&["TASK-PROBLEMS"]),
    ]
};

/// One group of the notebook's checks, ported one for one as the conformance test file
/// `tests/nb<chapter>_<name>.rs`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct CheckGroup {
    /// The chapter whose checks the group ports.
    pub chapter: u8,
    /// The group's name.
    pub name: &'static str,
    /// The number of checks in each of the chapter's checking cells.
    pub checks: &'static [u16],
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
}

const fn group(chapter: u8, name: &'static str, checks: &'static [u16]) -> CheckGroup {
    CheckGroup {
        chapter,
        name,
        checks,
    }
}

/// The notebook's checks, one group per chapter, each ported one for one as a Rust test file.
#[rustfmt::skip]
pub static CONFORMANCE: &[CheckGroup] = &[
    group(1, "count", &[13]),
    group(2, "symmetry", &[9]),
    group(3, "vocabulary", &[18]),
    group(4, "datasets", &[17, 9]),
    group(5, "faults", &[7]),
    group(6, "growth", &[12]),
    group(7, "gates", &[10]),
    group(8, "measurement", &[9]),
    group(9, "cost", &[8]),
    group(10, "text", &[9]),
    group(11, "oracle", &[8]),
    group(12, "arms", &[13]),
    group(13, "reading", &[14]),
    group(14, "protocol", &[7]),
    group(15, "ledger", &[2]),
];

/// The number of checks in the notebook, as its last cell reports them.
pub const NOTEBOOK_CHECKS: u16 = 165;
