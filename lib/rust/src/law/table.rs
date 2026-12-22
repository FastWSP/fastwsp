//! `table`: exhaustive table; functional equality on a domain; agreement, score, majority floor; support: where the points lie; what a fold keeps, declared.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - TABLE-EXHAUSTIVE exhaustive table: [`tabulate`], [`Row`], implemented
//! - TABLE-SAME-FUNCTION functional equality on a domain: [`same_function`], implemented
//! - TABLE-AGREEMENT agreement, score, majority floor: [`agreement`], [`AgreementFold`], [`score`], [`majority_floor`], [`Point`], implemented
//! - TABLE-SUPPORT support: where the points lie: [`support`], [`SupportFold`], [`Support`], [`Place`], implemented
//! - TABLE-KEEP what a fold keeps, declared: [`Keep`], [`Filter`], [`Role`], [`Form`], [`Outcome`], implemented
//!
//! A domain gives each input a finite list of values. Its points are every combination, in
//! lexicographic order: the first input changes slowest, as in Python's `itertools.product`. Every
//! point is evaluated exactly, so a table has no sampling error (NB §4.1).

use crate::error::amount;
use crate::ground::block::Block;
use crate::ground::net::{decide, forward, grid, to_float, Mode, Network};
use crate::ground::num::Float;
use crate::ground::num::Rational;
use crate::ground::text::{field, hex, joined, render, sha256, Digits, Fields, Layout};
use crate::Error;

fn points(domain: &[Vec<Rational>], inputs: usize) -> Result<Vec<Vec<Rational>>, Error> {
    grid(domain, inputs)
}

/// One row of a table: a point and the network's exact outputs there.
pub type Row = (Vec<Rational>, Vec<Rational>);

/// The whole table of a network on a domain: each point with its exact outputs, first input
/// slowest (NB §4.1).
///
/// # Example
///
/// ```
/// use fastwsp::ground::{num::Rational, text::parse};
/// use fastwsp::law::table::tabulate;
/// let and = parse("arch 2-1-1 relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-1]\nL2.W[:, :] = [1]")?;
/// let bits = vec![vec![Rational::ZERO, Rational::ONE]; 2];
/// let outs: Vec<Rational> = tabulate(&and, &bits)?.into_iter().map(|(_, y)| y[0]).collect();
/// assert_eq!(outs, [0, 0, 0, 1].map(Rational::integer));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn tabulate(net: &Network<Rational>, domain: &[Vec<Rational>]) -> Result<Vec<Row>, Error> {
    let inputs = net.widths()[0];
    points(domain, inputs)?
        .into_iter()
        .map(|x| forward(net, &x).map(|y| (x, y)))
        .collect()
}

/// True when the two networks give exactly the same outputs at every point of the domain
/// (NB P3, §14.3). Networks with different numbers of outputs are different functions.
///
/// This decides equality on the domain only, and exactly. It says nothing about points outside it.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::law::table::same_function;
///
/// let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
///                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
/// let sum = parse("arch 2-1 linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [0]")?;
/// let r = Rational::integer;
/// // On {0, 1}² they differ at (1, 1); on the points with one bit set they agree.
/// assert!(!same_function(&xor, &sum, &[vec![r(0), r(1)], vec![r(0), r(1)]])?);
/// assert!(same_function(&xor, &sum, &[vec![r(1)], vec![r(0)]])?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn same_function(
    a: &Network<Rational>,
    b: &Network<Rational>,
    domain: &[Vec<Rational>],
) -> Result<bool, Error> {
    let (wa, wb) = (a.widths(), b.widths());
    if wa[0] != wb[0] {
        return Err(Error::OutsideDomain {
            operation: "functional equality",
            reason: format!(
                "one network reads {} and the other {}",
                amount(wa[0], "input"),
                wb[0]
            ),
        });
    }
    if wa.last() != wb.last() {
        return Ok(false);
    }
    for x in points(domain, wa[0])? {
        if forward(a, &x)? != forward(b, &x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A labelled point: an input and the class it should be decided as.
pub type Point = (Vec<Rational>, usize);

fn no_points(operation: &'static str) -> Error {
    Error::OutsideDomain {
        operation,
        reason: "there are no points".into(),
    }
}

/// The share of the points the network decides right: `#{(x, y) : decide(net, x) = y} / n`,
/// exactly (NB P1, §14.1). In `Mode::Float` the decisions are taken in `f64`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::Mode;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::law::table::agreement;
///
/// // Two outputs, x and −x: the decision is 0 for x > 0 and 1 for x < 0.
/// let net = parse("arch 1-2 linear\nL1.W[:, :] = [1, -1]\nL1.b[:] = [0, 0]")?;
/// let r = Rational::integer;
/// let points = [(vec![r(1)], 0), (vec![r(2)], 0), (vec![r(-1)], 1), (vec![r(-3)], 0)];
/// assert_eq!(agreement(&net, &points, Mode::Exact)?, Rational::new(3, 4)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn agreement(net: &Network<Rational>, points: &[Point], mode: Mode) -> Result<Rational, Error> {
    if points.is_empty() {
        return Err(no_points("agreement"));
    }
    let right = match mode {
        Mode::Exact => points.iter().try_fold(0usize, |n, (x, y)| {
            Ok::<_, Error>(n + usize::from(decide(net, x)? == *y))
        })?,
        Mode::Float => {
            let f = to_float(net);
            points.iter().try_fold(0usize, |n, (x, y)| {
                let x: Vec<Float> = x.iter().map(|v| Float(v.to_f64())).collect();
                Ok::<_, Error>(n + usize::from(decide(&f, &x)? == *y))
            })?
        }
        Mode::Interval(_) => {
            return Err(Error::OutsideDomain {
                operation: "agreement",
                reason: "intervals decide nothing; use exact or float mode".into(),
            })
        }
    };
    share(right, points.len(), "agreement")
}

/// The score of a network on a table of values: the share of the rows `(x, y)` where its outputs
/// equal `y` exactly (NB §4.1). On the table of a curve a score of 1 is an error of exactly 0.
pub fn score(net: &Network<Rational>, rows: &[Row]) -> Result<Rational, Error> {
    if rows.is_empty() {
        return Err(no_points("a score"));
    }
    let right = rows.iter().try_fold(0usize, |n, (x, y)| {
        Ok::<_, Error>(n + usize::from(forward(net, x)? == *y))
    })?;
    share(right, rows.len(), "a score")
}

/// The majority floor: the share of the commonest label among the points, the score of always
/// answering it (NB P1, §14.1).
pub fn majority_floor(points: &[Point]) -> Result<Rational, Error> {
    if points.is_empty() {
        return Err(no_points("the majority floor"));
    }
    let mut counts: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    for (_, y) in points {
        *counts.entry(*y).or_default() += 1;
    }
    let most = counts.values().copied().max().unwrap_or(0);
    share(most, points.len(), "the majority floor")
}

/// One point of a domain in a [`Support`]: the network's exact outputs there, and how many of the
/// given points fall on it in each part.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// The point of the domain.
    pub point: Vec<Rational>,
    /// The network's exact outputs there, as [`tabulate`] gives them.
    pub outputs: Vec<Rational>,
    /// For each part, in the order given, the number of its points equal to this one.
    pub counts: Vec<usize>,
}

impl Place {
    /// True when the first part, the one aimed at, has a point here. An unsupported place is
    /// answered from no data.
    pub fn supported(&self) -> bool {
        self.counts.first().is_some_and(|&n| n > 0)
    }
}

/// Where a table's points lie on a domain (an extension of NB §4.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Support {
    /// Every point of the domain, first input slowest, as [`tabulate`] orders them.
    pub places: Vec<Place>,
    /// The share of the domain's points that the first part reaches, exactly.
    pub reached: Rational,
}

/// Where the points of each part lie on the domain: every point of the domain with the network's
/// exact outputs there and the number of each part's points at it, and the share of the domain
/// the first part reaches. The parts are given as their inputs, the part aimed at first, as a
/// split orders them (NB §1.5, §4.3).
///
/// A table built from a rule holds every point of its domain, so its answer is known everywhere
/// (NB §4.1). Support says where that holds for the points actually given: a place no point of
/// the first part reaches is answered from no data.
///
/// **Law.** For each part, the counts over all places add up to its number of points.
///
/// Refused: what [`tabulate`] refuses; no parts at all; a domain that lists a value twice for one
/// input; and a point that does not lie on the domain, either for its number of values or for a
/// value its input does not list.
///
/// # Example
///
/// ```
/// use fastwsp::ground::{num::Rational, text::parse};
/// use fastwsp::law::table::support;
/// let net = parse("arch 1-1 linear\nL1.W[:, :] = [2]")?;
/// let i = |n| Rational::integer(n);
/// let s = support(&net, &[vec![i(0), i(1), i(2)]], &[vec![vec![i(0)], vec![i(0)]], vec![vec![i(2)]]])?;
/// let counts: Vec<Vec<usize>> = s.places.iter().map(|p| p.counts.clone()).collect();
/// assert_eq!(counts, [[2, 0], [0, 0], [0, 1]]);
/// assert_eq!(s.reached, Rational::new(1, 3)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn support(
    net: &Network<Rational>,
    domain: &[Vec<Rational>],
    parts: &[Vec<Vec<Rational>>],
) -> Result<Support, Error> {
    const OP: &str = "a support";
    let refuse = |reason: String| Error::OutsideDomain {
        operation: OP,
        reason,
    };
    if parts.is_empty() {
        return Err(refuse("there are no parts".into()));
    }
    let grid = points(domain, net.widths()[0])?;
    let mut at: Vec<std::collections::BTreeMap<Rational, usize>> = Vec::new();
    for (i, values) in domain.iter().enumerate() {
        let mut place = std::collections::BTreeMap::new();
        for (k, v) in values.iter().enumerate() {
            if place.insert(*v, k).is_some() {
                return Err(refuse(format!("input {i} lists {v} twice")));
            }
        }
        at.push(place);
    }
    let mut counts = vec![vec![0usize; parts.len()]; grid.len()];
    for (p, part) in parts.iter().enumerate() {
        for (j, x) in part.iter().enumerate() {
            if x.len() != domain.len() {
                return Err(refuse(format!(
                    "point {j} of part {p} gives {} and the domain has {}",
                    amount(x.len(), "value"),
                    amount(domain.len(), "input")
                )));
            }
            let mut index = 0usize;
            for (i, (v, place)) in x.iter().zip(&at).enumerate() {
                let Some(k) = place.get(v) else {
                    return Err(refuse(format!(
                        "point {j} of part {p} has {v} at input {i}, which the domain does not list"
                    )));
                };
                index = index * domain[i].len() + k;
            }
            counts[index][p] += 1;
        }
    }
    assemble(net, grid, counts, OP)
}

/// The support of `counts`, one list of part counts for each point of `grid`.
fn assemble(
    net: &Network<Rational>,
    grid: Vec<Vec<Rational>>,
    counts: Vec<Vec<usize>>,
    operation: &'static str,
) -> Result<Support, Error> {
    let total = grid.len();
    let reached = counts.iter().filter(|c| c[0] > 0).count();
    let places = grid
        .into_iter()
        .zip(counts)
        .map(|(point, counts)| {
            forward(net, &point).map(|outputs| Place {
                point,
                outputs,
                counts,
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(Support {
        places,
        reached: share(reached, total, operation)?,
    })
}

fn share(k: usize, n: usize, operation: &'static str) -> Result<Rational, Error> {
    let to = |v: usize| i128::try_from(v).map_err(|_| Error::Overflow { operation });
    Rational::new(to(k)?, to(n)?)
}

// ---- What a fold keeps (an extension of NB §4.3) -------------------------------------------

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// A word of a closed set, read from its name.
fn word<T: Copy>(
    set: &[(T, &'static str)],
    name: &str,
    noun: &str,
    plural: &str,
) -> Result<T, Error> {
    if let Some((t, _)) = set.iter().find(|(_, n)| *n == name) {
        return Ok(*t);
    }
    let names: Vec<&str> = set.iter().map(|(_, n)| *n).collect();
    Err(refuse(
        "a keep policy",
        format!(
            "{name:?} is no {noun}; the {plural} are {}",
            listed(&names, "and")
        ),
    ))
}

/// `a`, `a and b`, `a, b and c`.
fn listed(names: &[&str], and: &str) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} {and} {last}", rest.join(", ")),
    }
}

/// The role of a point in a split (NB §1.5, §4.3).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Role {
    /// The part a candidate aims at.
    Aim,
    /// The part candidates are chosen on.
    Select,
    /// The part read once, to report.
    Report,
}

const ROLES: [(Role, &str); 3] = [
    (Role::Aim, "aim"),
    (Role::Select, "select"),
    (Role::Report, "report"),
];

impl Role {
    /// `aim`, `select` or `report`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Aim => "aim",
            Self::Select => "select",
            Self::Report => "report",
        }
    }
}

impl std::str::FromStr for Role {
    type Err = Error;

    /// The role named `aim`, `select` or `report`. Anything else is refused with `OutsideDomain`.
    fn from_str(name: &str) -> Result<Self, Error> {
        word(&ROLES, name, "role", "roles")
    }
}

/// The form of a reply: an answer, an ask, or nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Form {
    /// A class was chosen.
    Answer,
    /// The classifier abstained.
    Ask,
    /// No reply came.
    Nothing,
}

const FORMS: [(Form, &str); 3] = [
    (Form::Answer, "answer"),
    (Form::Ask, "ask"),
    (Form::Nothing, "nothing"),
];

impl Form {
    /// `answer`, `ask` or `nothing`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Answer => "answer",
            Self::Ask => "ask",
            Self::Nothing => "nothing",
        }
    }
}

impl std::str::FromStr for Form {
    type Err = Error;

    /// The form named `answer`, `ask` or `nothing`. Anything else is refused with `OutsideDomain`.
    fn from_str(name: &str) -> Result<Self, Error> {
        word(&FORMS, name, "form", "forms")
    }
}

/// The outcome of an answer against its key. An ask, or nothing, has none.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Outcome {
    /// The answer is the key.
    Right,
    /// The answer is another class.
    Wrong,
}

const OUTCOMES: [(Outcome, &str); 2] = [(Outcome::Right, "right"), (Outcome::Wrong, "wrong")];

impl Outcome {
    /// `right` or `wrong`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Right => "right",
            Self::Wrong => "wrong",
        }
    }
}

impl std::str::FromStr for Outcome {
    type Err = Error;

    /// The outcome named `right` or `wrong`. Anything else is refused with `OutsideDomain`.
    fn from_str(name: &str) -> Result<Self, Error> {
        word(&OUTCOMES, name, "outcome", "outcomes")
    }
}

/// A closed filter on what an item carries. An item matches when it carries each criterion
/// given, with the value given; an item that carries no value for a criterion does not match it,
/// as an ask matches no outcome.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct Filter {
    /// The item's role.
    pub role: Option<Role>,
    /// The form of the item's reply.
    pub form: Option<Form>,
    /// The outcome of the item's answer.
    pub outcome: Option<Outcome>,
    /// The item's class: its key, or the class it is labelled with.
    pub class: Option<usize>,
}

/// What an item carries, for a filter to match.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Carried {
    pub(crate) role: Option<Role>,
    pub(crate) form: Option<Form>,
    pub(crate) outcome: Option<Outcome>,
    pub(crate) class: Option<usize>,
}

impl Filter {
    fn matches(&self, item: &Carried) -> bool {
        fn one<T: PartialEq>(want: Option<T>, has: Option<T>) -> bool {
            want.is_none() || (has.is_some() && want == has)
        }
        one(self.role, item.role)
            && one(self.form, item.form)
            && one(self.outcome, item.outcome)
            && one(self.class, item.class)
    }

    const fn is_empty(&self) -> bool {
        self.role.is_none() && self.form.is_none() && self.outcome.is_none() && self.class.is_none()
    }
}

/// What a fold keeps of the items it is given (an extension of NB §4.3), declared when the fold
/// is made, written in its bytes, and never changed inside it. Its text is `all`,
/// `commonest k`, `last w`, or `only` followed by a filter's criteria, each once, in the order
/// role, form, outcome, class: `only role aim`, `only form ask outcome wrong class 2`.
///
/// Every fold reports the items it saw and the items it kept: a discarded item is counted, never
/// silent. Each fold takes the policies that keep its memory bounded and mean something for its
/// items, and refuses the rest.
///
/// # Example
///
/// ```
/// use fastwsp::law::table::Keep;
///
/// assert_eq!("commonest 3".parse::<Keep>()?, Keep::Commonest(3));
/// assert_eq!(Keep::Last(5).to_string(), "last 5");
/// assert_eq!("only class 1".parse::<Keep>()?.to_string(), "only class 1");
/// assert!("only".parse::<Keep>().is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Keep {
    /// Every item: the result is the list form's, exactly. The default.
    #[default]
    All,
    /// At most k counts, k ≥ 1, kept by a summary: an item with a counter adds to it, a new one
    /// takes a free counter, and with none free every counter drops by one, the item with them.
    /// This is the k-reduced bag of Misra & Gries (1982, algorithm (3)) with k + 1 for their k,
    /// so by their Theorem 1 an item seen more than seen / (k + 1) times still holds a counter.
    /// The result is bounded, not exact, and says by how much.
    Commonest(usize),
    /// The last w items, w ≥ 1: the result is the list form's over them, exactly, and depends on
    /// the order the items came in.
    Last(usize),
    /// Only the items the filter matches: the result is the list form's over them, exactly.
    Only(Filter),
}

const NO_FILTER: &str = "a filter names at least one of role, form, outcome and class";

impl Keep {
    /// Whether an item carrying this is kept by a filter; every other policy takes every item.
    pub(crate) fn admits(&self, item: &Carried) -> bool {
        match self {
            Self::Only(f) => f.matches(item),
            _ => true,
        }
    }

    /// Refused when the policy keeps nothing: a k or a w of 0, or a filter with no criterion.
    fn valid(&self) -> Result<(), String> {
        match self {
            Self::Commonest(0) | Self::Last(0) => {
                Err(format!("{self} keeps nothing; it is at least 1"))
            }
            Self::Only(f) if f.is_empty() => Err(NO_FILTER.into()),
            _ => Ok(()),
        }
    }

    /// Refused, in the fold's own operation, when the fold does not take the policy.
    pub(crate) fn check(&self, takes: &Takes) -> Result<(), Error> {
        let fail = |reason: String| refuse(takes.fold, reason);
        self.valid().map_err(fail)?;
        let taken = match self {
            Self::All => true,
            Self::Commonest(_) => takes.commonest,
            Self::Last(_) => takes.last,
            Self::Only(_) => takes.only,
        };
        if !taken {
            let mut names = vec!["all"];
            for (yes, name) in [
                (takes.commonest, "the k commonest"),
                (takes.last, "the last w"),
                (takes.only, "only what matches"),
            ] {
                if yes {
                    names.push(name);
                }
            }
            return Err(fail(format!(
                "it keeps {}, not {self}",
                listed(&names, "or")
            )));
        }
        if let Self::Only(f) = self {
            let [role, form, outcome, class] = takes.carries;
            for (given, carried, name) in [
                (f.role.is_some(), role, "role"),
                (f.form.is_some(), form, "form"),
                (f.outcome.is_some(), outcome, "outcome"),
                (f.class.is_some(), class, "class"),
            ] {
                if given && !carried {
                    return Err(fail(format!("its items carry no {name}")));
                }
            }
        }
        Ok(())
    }
}

/// What a fold takes, beside keeping all: its operation, the policies, and what its items carry
/// (role, form, outcome, class).
pub(crate) struct Takes {
    pub(crate) fold: &'static str,
    pub(crate) commonest: bool,
    pub(crate) last: bool,
    pub(crate) only: bool,
    pub(crate) carries: [bool; 4],
}

impl std::fmt::Display for Keep {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::All => write!(f, "all"),
            Self::Commonest(k) => write!(f, "commonest {k}"),
            Self::Last(w) => write!(f, "last {w}"),
            Self::Only(filter) => {
                write!(f, "only")?;
                if let Some(r) = filter.role {
                    write!(f, " role {}", r.name())?;
                }
                if let Some(v) = filter.form {
                    write!(f, " form {}", v.name())?;
                }
                if let Some(o) = filter.outcome {
                    write!(f, " outcome {}", o.name())?;
                }
                if let Some(c) = filter.class {
                    write!(f, " class {c}")?;
                }
                Ok(())
            }
        }
    }
}

impl std::str::FromStr for Keep {
    type Err = Error;

    /// The policy this text names, as [`Keep`]'s `Display` writes it. Anything else is refused
    /// with `OutsideDomain`, in the words of the first thing that does not read.
    fn from_str(text: &str) -> Result<Self, Error> {
        let fail = |reason: String| refuse("a keep policy", reason);
        let at_least_one = |v: &str| match v.parse::<usize>() {
            Ok(n) if n > 0 && n.to_string() == v => Ok(n),
            _ => Err(fail(format!(
                "in {text:?}, {v:?} is not a whole number of at least 1"
            ))),
        };
        let words: Vec<&str> = text.split(' ').collect();
        match words.as_slice() {
            ["all"] => Ok(Self::All),
            ["commonest", k] => Ok(Self::Commonest(at_least_one(k)?)),
            ["last", w] => Ok(Self::Last(at_least_one(w)?)),
            ["only", criteria @ ..] => {
                if criteria.is_empty() {
                    return Err(fail(NO_FILTER.into()));
                }
                let order = ["role", "form", "outcome", "class"];
                let (mut filter, mut next) = (Filter::default(), 0);
                for pair in criteria.chunks(2) {
                    let [name, value] = pair else {
                        return Err(fail(format!("in {text:?}, {} has no value", pair[0])));
                    };
                    let Some(at) = order.iter().position(|o| o == name) else {
                        return Err(fail(format!(
                            "in {text:?}, {name:?} is none of role, form, outcome and class"
                        )));
                    };
                    if at < next {
                        return Err(fail(format!(
                            "in {text:?}, the criteria are written once each, in the order role, form, outcome, class"
                        )));
                    }
                    next = at + 1;
                    match at {
                        0 => filter.role = Some(value.parse()?),
                        1 => filter.form = Some(value.parse()?),
                        2 => filter.outcome = Some(value.parse()?),
                        _ => match value.parse::<usize>() {
                            Ok(c) if c.to_string() == *value => filter.class = Some(c),
                            _ => {
                                return Err(fail(format!(
                                    "in {text:?}, {value:?} is not a whole number"
                                )))
                            }
                        },
                    }
                }
                Ok(Self::Only(filter))
            }
            _ => Err(fail(format!(
                "{text:?} is no keep policy; a policy is all, commonest k, last w, or only and a filter"
            ))),
        }
    }
}

/// Adds one to a count, refused with `Overflow` past 2⁶⁴ − 1.
pub(crate) fn one_more(n: &mut u64, operation: &'static str) -> Result<(), Error> {
    *n = n.checked_add(1).ok_or(Error::Overflow { operation })?;
    Ok(())
}

/// The sum of two counts, refused with `Overflow` past 2⁶⁴ − 1.
pub(crate) fn sum(a: u64, b: u64, operation: &'static str) -> Result<u64, Error> {
    a.checked_add(b).ok_or(Error::Overflow { operation })
}

/// A count as a `usize`, refused with `Overflow` where it does not fit.
fn size(n: u64, operation: &'static str) -> Result<usize, Error> {
    usize::try_from(n).map_err(|_| Error::Overflow { operation })
}

/// The share `k / n` of two counts, exactly.
fn ratio(k: u64, n: u64) -> Result<Rational, Error> {
    Rational::new(i128::from(k), i128::from(n))
}

// ---- Agreement as a fold ---------------------------------------------------------------------

const AGREEMENT_FOLD: &str = "an agreement fold";
const AGREEMENT_BYTES: &str = "an agreement fold read from bytes";
const DECLARED: &str = "the folds are declared differently";

/// [`agreement`] as a fold that the caller holds: points are added one at a time or as a list,
/// and the share decided right can be read at any point. Its result over the points it kept is
/// [`agreement`] over them, however they were split, merged, written and read back.
///
/// It keeps all, or only what matches a filter on an item's outcome (whether the network decides
/// it right) or its class. Its memory is a few numbers and the network, whatever the stream's
/// length.
#[derive(Clone, Debug)]
pub struct AgreementFold {
    net: Network<Rational>,
    float: Option<Network<Float>>,
    mode: Mode,
    keep: Keep,
    right: u64,
    kept: u64,
    seen: u64,
}

impl AgreementFold {
    /// A fold with no points, deciding with `net` in `mode` and keeping by `keep`. Refused with
    /// `OutsideDomain`: interval mode, which decides nothing, and a policy it does not take.
    pub fn new(net: Network<Rational>, mode: Mode, keep: Keep) -> Result<Self, Error> {
        if let Mode::Interval(_) = mode {
            return Err(refuse(
                AGREEMENT_FOLD,
                "intervals decide nothing; use exact or float mode",
            ));
        }
        keep.check(&Takes {
            fold: AGREEMENT_FOLD,
            commonest: false,
            last: false,
            only: true,
            carries: [false, false, true, true],
        })?;
        let float = (mode == Mode::Float).then(|| to_float(&net));
        Ok(Self {
            net,
            float,
            mode,
            keep,
            right: 0,
            kept: 0,
            seen: 0,
        })
    }

    fn decide(&self, x: &[Rational]) -> Result<usize, Error> {
        match &self.float {
            Some(f) => {
                let x: Vec<Float> = x.iter().map(|v| Float(v.to_f64())).collect();
                decide(f, &x)
            }
            None => decide(&self.net, x),
        }
    }

    fn count(&mut self, right: bool, y: usize) -> Result<(), Error> {
        let item = Carried {
            outcome: Some(if right {
                Outcome::Right
            } else {
                Outcome::Wrong
            }),
            class: Some(y),
            ..Carried::default()
        };
        one_more(&mut self.seen, AGREEMENT_FOLD)?;
        if self.keep.admits(&item) {
            self.kept += 1;
            self.right += u64::from(right);
        }
        Ok(())
    }

    /// Adds one point: its input and its class. Refused as [`decide`] refuses the input, and
    /// with `Overflow` past 2⁶⁴ − 1 points.
    pub fn add(&mut self, x: &[Rational], y: usize) -> Result<(), Error> {
        let right = self.decide(x)? == y;
        self.count(right, y)
    }

    /// Adds every point of the list, in order: the same as adding them one by one. A point
    /// refused leaves the fold as it was.
    pub fn add_all(&mut self, points: &[Point]) -> Result<(), Error> {
        let decided = points
            .iter()
            .map(|(x, y)| Ok((self.decide(x)? == *y, *y)))
            .collect::<Result<Vec<_>, Error>>()?;
        sum(self.seen, decided.len() as u64, AGREEMENT_FOLD)?;
        for (right, y) in decided {
            self.count(right, y)?;
        }
        Ok(())
    }

    /// Adds the points of two blocks: `x` of shape `[n, inputs]`, a point a row, and `y` of shape
    /// `[n]`, their classes, whole numbers from 0. The same as [`AgreementFold::add_all`] of those
    /// points, all or nothing; no list of points is made. Refused as `add_all` refuses, and with
    /// `OutsideDomain` for blocks of other shapes or a class that is not a whole number from 0.
    pub fn add_block(&mut self, x: &Block, y: &Block) -> Result<(), Error> {
        let (rows, ys) = x.points(y, None, "class")?;
        let decided = rows
            .zip(&ys)
            .map(|(x, &y)| Ok((self.decide(&x)? == y, y)))
            .collect::<Result<Vec<_>, Error>>()?;
        sum(self.seen, decided.len() as u64, AGREEMENT_FOLD)?;
        for (right, y) in decided {
            self.count(right, y)?;
        }
        Ok(())
    }

    /// Adds every point of `other`, a fold of the same network, mode and policy. Refused with
    /// `OutsideDomain` for a fold declared otherwise.
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        if (&self.net, self.mode, self.keep) != (&other.net, other.mode, other.keep) {
            return Err(refuse(AGREEMENT_FOLD, DECLARED));
        }
        let seen = sum(self.seen, other.seen, AGREEMENT_FOLD)?;
        self.right += other.right;
        self.kept += other.kept;
        self.seen = seen;
        Ok(())
    }

    /// The share of the points kept that the network decides right, exactly: [`agreement`] over
    /// them. Refused with `OutsideDomain` when none is kept.
    pub fn result(&self) -> Result<Rational, Error> {
        if self.kept == 0 {
            return Err(refuse(AGREEMENT_FOLD, "there are no points"));
        }
        ratio(self.right, self.kept)
    }

    /// The points added.
    pub const fn seen(&self) -> u64 {
        self.seen
    }

    /// The points kept: the ones its result is over.
    pub const fn kept(&self) -> u64 {
        self.kept
    }

    /// The policy it was made with.
    pub const fn keep(&self) -> &Keep {
        &self.keep
    }

    /// The fold as ledger fields: `record agreement-fold`; `keep`, the policy's text; `mode`,
    /// `exact` or `float`; `network`, in its grammar; then `right`, `kept` and `seen`.
    /// [`AgreementFold::read`] reads them back, and goes on as the fold would.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "agreement-fold");
        out.extend(field("keep", &self.keep.to_string()));
        out.extend(field(
            "mode",
            if self.float.is_some() {
                "float"
            } else {
                "exact"
            },
        ));
        out.extend(field(
            "network",
            &render(&self.net, Layout::Dense, Digits::Exact),
        ));
        out.extend(field("right", &self.right.to_string()));
        out.extend(field("kept", &self.kept.to_string()));
        out.extend(field("seen", &self.seen.to_string()));
        out
    }

    /// The SHA-256 of [`AgreementFold::bytes`], in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A fold read back from [`AgreementFold::bytes`]. Refused with `OutsideDomain`, naming the
    /// first field that does not read: what is not ledger fields, a field missing or out of
    /// place, a policy, mode, network or count that does not read, a policy the fold does not
    /// take, counts that do not hold together, and bytes that do not write back the same.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, AGREEMENT_BYTES)?;
        f.header("agreement-fold")?;
        let keep = read_keep(&mut f)?;
        let mode = match f.take("mode")?.as_str() {
            "exact" => Mode::Exact,
            "float" => Mode::Float,
            v => return Err(f.unread(format!("`mode` is not exact or float: {v:?}"))),
        };
        let net = f.network("network")?;
        let (right, kept, seen) = (f.number("right")?, f.number("kept")?, f.number("seen")?);
        f.end()?;
        if right > kept || kept > seen || (keep == Keep::All && kept != seen) {
            return Err(f.unread(format!(
                "it counts {right} right of {kept} kept and {seen} seen"
            )));
        }
        let mut fold = Self::new(net, mode, keep).map_err(|e| f.unread(reason(e)))?;
        (fold.right, fold.kept, fold.seen) = (right, kept, seen);
        f.written_back(&fold.bytes(), bytes)?;
        Ok(fold)
    }
}

/// The reason a refusal gives.
pub(crate) fn reason(e: Error) -> String {
    match e {
        Error::OutsideDomain { reason, .. } => reason,
        other => other.to_string(),
    }
}

/// The `keep` field, read as a policy.
pub(crate) fn read_keep(f: &mut Fields) -> Result<Keep, Error> {
    let v = f.take("keep")?;
    v.parse()
        .map_err(|_| f.unread(format!("`keep` is not a keep policy: {v:?}")))
}

// ---- Support as a fold -----------------------------------------------------------------------

const SUPPORT_FOLD: &str = "a support fold";
const SUPPORT_BYTES: &str = "a support fold read from bytes";

/// [`support`] as a fold that the caller holds: points are added one at a time or as a list,
/// each with the index of its part, the part aimed at first, and where they lie can be read at
/// any point. Its result over the points it kept is [`support`] over them.
///
/// It keeps all, or the last w points. It holds one count for each place of the domain and
/// part, whatever the stream's length, and the last w points when it keeps them.
#[derive(Clone, Debug)]
pub struct SupportFold {
    net: Network<Rational>,
    domain: Vec<Vec<Rational>>,
    at: Vec<std::collections::BTreeMap<Rational, usize>>,
    places: usize,
    parts: usize,
    keep: Keep,
    counts: Vec<Vec<u64>>,
    window: std::collections::VecDeque<(usize, usize)>,
    seen: u64,
}

impl SupportFold {
    /// A fold with no points, of `parts` parts on `domain`, with `net`'s outputs at each place.
    /// Refused with `OutsideDomain`: no parts, a domain that lists a value twice for one input,
    /// a policy it does not take, and what [`tabulate`] refuses.
    pub fn new(
        net: Network<Rational>,
        domain: Vec<Vec<Rational>>,
        parts: usize,
        keep: Keep,
    ) -> Result<Self, Error> {
        if parts == 0 {
            return Err(refuse(SUPPORT_FOLD, "there are no parts"));
        }
        keep.check(&Takes {
            fold: SUPPORT_FOLD,
            commonest: false,
            last: true,
            only: false,
            carries: [false; 4],
        })?;
        let mut at = Vec::with_capacity(domain.len());
        for (i, values) in domain.iter().enumerate() {
            let mut place = std::collections::BTreeMap::new();
            for (k, v) in values.iter().enumerate() {
                if place.insert(*v, k).is_some() {
                    return Err(refuse(SUPPORT_FOLD, format!("input {i} lists {v} twice")));
                }
            }
            at.push(place);
        }
        let places = points(&domain, net.widths()[0])?.len();
        Ok(Self {
            net,
            domain,
            at,
            places,
            parts,
            keep,
            counts: vec![vec![0; parts]; places],
            window: std::collections::VecDeque::new(),
            seen: 0,
        })
    }

    /// The index of `x`'s place, first input slowest. `noun` names it in a refusal.
    fn place(&self, x: &[Rational], noun: &str) -> Result<usize, Error> {
        if x.len() != self.domain.len() {
            return Err(refuse(
                SUPPORT_FOLD,
                format!(
                    "{noun} gives {} and the domain has {}",
                    amount(x.len(), "value"),
                    amount(self.domain.len(), "input")
                ),
            ));
        }
        let mut index = 0usize;
        for (i, (v, place)) in x.iter().zip(&self.at).enumerate() {
            let Some(k) = place.get(v) else {
                return Err(refuse(
                    SUPPORT_FOLD,
                    format!("{noun} has {v} at input {i}, which the domain does not list"),
                ));
            };
            index = index * self.domain[i].len() + k;
        }
        Ok(index)
    }

    fn part(&self, part: usize) -> Result<(), Error> {
        if part >= self.parts {
            return Err(refuse(
                SUPPORT_FOLD,
                format!(
                    "part {part} is given to a fold of {}",
                    amount(self.parts, "part")
                ),
            ));
        }
        Ok(())
    }

    fn count(&mut self, place: usize, part: usize) -> Result<(), Error> {
        one_more(&mut self.seen, SUPPORT_FOLD)?;
        self.counts[place][part] += 1;
        if let Keep::Last(w) = self.keep {
            self.window.push_back((place, part));
            if self.window.len() > w {
                if let Some((p, q)) = self.window.pop_front() {
                    self.counts[p][q] -= 1;
                }
            }
        }
        Ok(())
    }

    /// Adds one point of part `part`. Refused with `OutsideDomain`: a part past the fold's
    /// parts, and a point with the wrong number of values or a value its input does not list.
    pub fn add(&mut self, x: &[Rational], part: usize) -> Result<(), Error> {
        self.part(part)?;
        let place = self.place(x, "the point")?;
        self.count(place, part)
    }

    /// Adds every point of the list to part `part`, in order: the same as adding them one by
    /// one. A point refused, named by its place in the list, leaves the fold as it was.
    pub fn add_all(&mut self, points: &[Vec<Rational>], part: usize) -> Result<(), Error> {
        self.part(part)?;
        let places = points
            .iter()
            .enumerate()
            .map(|(j, x)| self.place(x, &format!("point {j}")))
            .collect::<Result<Vec<_>, _>>()?;
        sum(self.seen, places.len() as u64, SUPPORT_FOLD)?;
        for p in places {
            self.count(p, part)?;
        }
        Ok(())
    }

    /// Adds every point of `other`, a fold of the same network, domain, parts and policy: for
    /// the last w, the points of this fold's stream, then of `other`'s. Refused with
    /// `OutsideDomain` for a fold declared otherwise.
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        if (&self.net, &self.domain, self.parts, self.keep)
            != (&other.net, &other.domain, other.parts, other.keep)
        {
            return Err(refuse(SUPPORT_FOLD, DECLARED));
        }
        let seen = sum(self.seen, other.seen, SUPPORT_FOLD)?;
        if let Keep::Last(_) = self.keep {
            for &(p, q) in &other.window {
                self.count(p, q)?;
            }
        } else {
            for (mine, theirs) in self.counts.iter_mut().zip(&other.counts) {
                for (m, t) in mine.iter_mut().zip(theirs) {
                    *m += t;
                }
            }
        }
        self.seen = seen;
        Ok(())
    }

    /// Where the points kept lie: [`support`] over them, each part's points in the part given.
    pub fn result(&self) -> Result<Support, Error> {
        let grid = points(&self.domain, self.net.widths()[0])?;
        let counts = self
            .counts
            .iter()
            .map(|c| c.iter().map(|&n| size(n, SUPPORT_FOLD)).collect())
            .collect::<Result<Vec<_>, _>>()?;
        assemble(&self.net, grid, counts, SUPPORT_FOLD)
    }

    /// The points added.
    pub const fn seen(&self) -> u64 {
        self.seen
    }

    /// The points kept: every point, or the last w.
    pub fn kept(&self) -> u64 {
        match self.keep {
            Keep::Last(_) => self.window.len() as u64,
            _ => self.seen,
        }
    }

    /// The policy it was made with.
    pub const fn keep(&self) -> &Keep {
        &self.keep
    }

    /// The fold as ledger fields: `record support-fold`; `keep`; `network`, in its grammar; one
    /// `values` for each input; `parts`; then, keeping all, one `place` for each place with a
    /// point, its index and its count in each part, or, keeping the last w, one `item` for each
    /// point kept, oldest first, its place and its part; and `seen`. [`SupportFold::read`] reads
    /// them back.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "support-fold");
        out.extend(field("keep", &self.keep.to_string()));
        out.extend(field(
            "network",
            &render(&self.net, Layout::Dense, Digits::Exact),
        ));
        for values in &self.domain {
            out.extend(field("values", &joined(values)));
        }
        out.extend(field("parts", &self.parts.to_string()));
        if let Keep::Last(_) = self.keep {
            for (p, q) in &self.window {
                out.extend(field("item", &format!("{p} {q}")));
            }
        } else {
            for (p, c) in self.counts.iter().enumerate() {
                if c.iter().any(|&n| n > 0) {
                    let counts: Vec<String> = c.iter().map(u64::to_string).collect();
                    out.extend(field("place", &format!("{p} {}", counts.join(" "))));
                }
            }
        }
        out.extend(field("seen", &self.seen.to_string()));
        out
    }

    /// The SHA-256 of [`SupportFold::bytes`], in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A fold read back from [`SupportFold::bytes`]. Refused with `OutsideDomain`, naming the
    /// first field that does not read, as [`AgreementFold::read`] refuses, and for a place or
    /// a part past the fold's, and points that do not add up to those seen.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, SUPPORT_BYTES)?;
        f.header("support-fold")?;
        let keep = read_keep(&mut f)?;
        let net = f.network("network")?;
        let mut domain = Vec::new();
        while let Some(v) = f.maybe("values") {
            domain.push(f.rationals("values", &v)?);
        }
        let parts: usize = f.number("parts")?;
        let mut fold = Self::new(net, domain, parts, keep).map_err(|e| f.unread(reason(e)))?;
        let whole = |f: &Fields, name: &str, v: &str| -> Result<Vec<u64>, Error> {
            v.split(' ')
                .map(|n| match n.parse::<u64>() {
                    Ok(k) if k.to_string() == n => Ok(k),
                    _ => Err(f.unread(format!("`{name}` is not whole numbers: {v:?}"))),
                })
                .collect()
        };
        let (name, width) = if let Keep::Last(_) = keep {
            ("item", 2)
        } else {
            ("place", 1 + parts)
        };
        let mut added = 0u64;
        while let Some(v) = f.maybe(name) {
            let n = whole(&f, name, &v)?;
            let place = size(n[0], SUPPORT_BYTES)?;
            if n.len() != width || place >= fold.places {
                return Err(f.unread(format!(
                    "`{name}` {v:?} is not a place of the domain and its {}",
                    if width == 2 { "part" } else { "counts" }
                )));
            }
            if width == 2 {
                let part = size(n[1], SUPPORT_BYTES)?;
                fold.part(part).map_err(|e| f.unread(reason(e)))?;
                fold.window.push_back((place, part));
                fold.counts[place][part] += 1;
                added += 1;
            } else {
                for (c, k) in fold.counts[place].iter_mut().zip(&n[1..]) {
                    *c += k;
                    added = sum(added, *k, SUPPORT_BYTES)?;
                }
            }
        }
        let seen: u64 = f.number("seen")?;
        f.end()?;
        let holds = match keep {
            Keep::Last(w) => {
                added <= w as u64 && added <= seen && (added == w as u64 || added == seen)
            }
            _ => added == seen,
        };
        if !holds {
            return Err(f.unread(format!(
                "it holds {} and counts {seen} seen",
                amount(added, "point")
            )));
        }
        fold.seen = seen;
        f.written_back(&fold.bytes(), bytes)?;
        Ok(fold)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::text::parse;

    fn ints(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|&n| Rational::integer(n)).collect()
    }

    const N0: &str = "arch 3-4-4-2 relu relu linear\n\
        L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n\
        L1.b[:] = [1/2, -1, 1/4, 0]\n\
        L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n\
        L2.b[:] = [-1/4, 1/2, 0, 3/4]\n\
        L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n\
        L3.b[:] = [0, 1/4]";

    #[test]
    fn the_n0_table_and_its_agreement() {
        let n0 = parse(N0).unwrap();
        let cube = vec![ints(&[-2, -1, 0, 1, 2]); 3];
        let t = tabulate(&n0, &cube).unwrap();
        assert_eq!(t.len(), 125);
        let q = |n, d| Rational::new(n, d).unwrap();
        assert_eq!(t[0], (ints(&[-2, -2, -2]), vec![q(-9, 8), q(15, 8)]));
        assert_eq!(t[1], (ints(&[-2, -2, -1]), vec![q(-7, 32), q(3, 4)]));
        let points: Vec<Point> = t
            .iter()
            .map(|(x, _)| (x.clone(), decide(&n0, x).unwrap()))
            .collect();
        assert_eq!(agreement(&n0, &points, Mode::Exact).unwrap(), Rational::ONE);
        assert_eq!(agreement(&n0, &points, Mode::Float).unwrap(), Rational::ONE);
        assert_eq!(majority_floor(&points).unwrap(), q(3, 5));
        let flipped: Vec<Point> = points
            .iter()
            .enumerate()
            .map(|(i, (x, y))| (x.clone(), if i % 5 == 0 { 1 - y } else { *y }))
            .collect();
        assert_eq!(agreement(&n0, &flipped, Mode::Exact).unwrap(), q(4, 5));
        assert_eq!(majority_floor(&flipped).unwrap(), q(69, 125));
        assert_eq!(
            agreement(&n0, &[], Mode::Exact).unwrap_err().name(),
            "OutsideDomain"
        );
        assert_eq!(majority_floor(&[]).unwrap_err().name(), "OutsideDomain");
    }

    #[test]
    fn points_run_first_input_slowest() {
        let net = parse("arch 2-1 linear\nL1.W[:, :] = [10, 1]").unwrap();
        let t = tabulate(&net, &[ints(&[0, 1]), ints(&[0, 1, 2])]).unwrap();
        let xs: Vec<Vec<Rational>> = t.iter().map(|(x, _)| x.clone()).collect();
        let ys: Vec<Rational> = t.iter().map(|(_, y)| y[0]).collect();
        assert_eq!(xs.len(), 6);
        assert_eq!(xs[1], ints(&[0, 1]));
        assert_eq!(xs[3], ints(&[1, 0]));
        assert_eq!(ys, ints(&[0, 1, 2, 10, 11, 12]));
    }

    #[test]
    fn a_domain_must_fit_the_network() {
        let net = parse("arch 2-1 linear").unwrap();
        for d in [vec![ints(&[0])], vec![ints(&[0]), vec![]]] {
            assert_eq!(tabulate(&net, &d).unwrap_err().name(), "OutsideDomain");
        }
    }

    #[test]
    fn same_function_is_exact_on_the_domain() {
        // relu(x) + relu(-x) - |x| ... two writings of |x|, and one of x.
        let abs_a =
            parse("arch 1-2-1 relu linear\nL1.W[:, :] = [1, -1]\nL2.W[:, :] = [1, 1]").unwrap();
        let abs_b =
            parse("arch 1-2-1 relu linear\nL1.W[:, :] = [-2, 2]\nL2.W[:, :] = [1/2, 1/2]").unwrap();
        let ident =
            parse("arch 1-2-1 relu linear\nL1.W[:, :] = [1, -1]\nL2.W[:, :] = [1, -1]").unwrap();
        let d = [ints(&[-3, -2, -1, 0, 1, 2, 3])];
        assert!(same_function(&abs_a, &abs_b, &d).unwrap());
        assert!(!same_function(&abs_a, &ident, &d).unwrap());
        // On the non-negative inputs alone, |x| and x are the same function.
        assert!(same_function(&abs_a, &ident, &[ints(&[0, 1, 2])]).unwrap());
        let two_out = parse("arch 1-2 linear").unwrap();
        assert!(!same_function(&abs_a, &two_out, &d).unwrap());
    }

    #[test]
    fn a_score_counts_the_rows_matched_exactly() {
        let abs =
            parse("arch 1-2-1 relu linear\nL1.W[:, :] = [1, -1]\nL2.W[:, :] = [1, 1]").unwrap();
        let rows: Vec<Row> = [(-2, 2), (-1, 1), (0, 0), (1, 1), (2, 3)]
            .iter()
            .map(|&(x, y)| (ints(&[x]), ints(&[y])))
            .collect();
        assert_eq!(score(&abs, &rows).unwrap(), Rational::new(4, 5).unwrap());
        assert_eq!(score(&abs, &[]).unwrap_err().name(), "OutsideDomain");
    }

    #[test]
    fn networks_that_read_different_inputs_are_not_compared() {
        let (one, two) = (
            parse("arch 1-1 linear").unwrap(),
            parse("arch 2-1 linear").unwrap(),
        );
        match same_function(&one, &two, &[ints(&[0, 1])]) {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, "functional equality");
                assert_eq!(reason, "one network reads 1 input and the other 2");
            }
            other => panic!("{other:?}"),
        }
    }

    fn counts(s: &Support) -> Vec<Vec<usize>> {
        s.places.iter().map(|p| p.counts.clone()).collect()
    }

    fn reason(r: Result<Support, Error>, op: &str) -> String {
        match r {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, op);
                reason
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn support_counts_each_parts_points_where_they_lie() {
        let net = parse("arch 2-1 linear\nL1.W[:, :] = [10, 1]").unwrap();
        let domain = [ints(&[0, 1]), ints(&[0, 1, 2])];
        let parts = [
            vec![ints(&[0, 0]), ints(&[0, 0]), ints(&[1, 2])],
            vec![ints(&[0, 1])],
            vec![ints(&[1, 2]), ints(&[1, 0])],
        ];
        let s = support(&net, &domain, &parts).unwrap();
        let points: Vec<Vec<Rational>> = s.places.iter().map(|p| p.point.clone()).collect();
        let outs: Vec<Rational> = s.places.iter().map(|p| p.outputs[0]).collect();
        let t = tabulate(&net, &domain).unwrap();
        assert_eq!(points, t.iter().map(|(x, _)| x.clone()).collect::<Vec<_>>());
        assert_eq!(outs, ints(&[0, 1, 2, 10, 11, 12]));
        assert_eq!(
            counts(&s),
            [
                [2, 0, 0],
                [0, 1, 0],
                [0, 0, 0],
                [0, 0, 1],
                [0, 0, 0],
                [1, 0, 1]
            ]
        );
        let supported: Vec<bool> = s.places.iter().map(Place::supported).collect();
        assert_eq!(supported, [true, false, false, false, false, true]);
        assert_eq!(s.reached, Rational::new(1, 3).unwrap());
    }

    #[test]
    fn what_support_refuses() {
        let net = parse("arch 2-1 linear").unwrap();
        let domain = [ints(&[0, 1]), ints(&[0, 1, 2])];
        assert_eq!(
            reason(support(&net, &domain, &[]), "a support"),
            "there are no parts"
        );
        assert_eq!(
            reason(
                support(&net, &[ints(&[0, 1, 0]), ints(&[0])], &[vec![]]),
                "a support"
            ),
            "input 0 lists 0 twice"
        );
        assert_eq!(
            reason(support(&net, &domain, &[vec![ints(&[0])]]), "a support"),
            "point 0 of part 0 gives 1 value and the domain has 2 inputs"
        );
        assert_eq!(
            reason(
                support(&net, &domain, &[vec![], vec![ints(&[1, 1]), ints(&[0, 7])]]),
                "a support"
            ),
            "point 1 of part 1 has 7 at input 1, which the domain does not list"
        );
        assert_eq!(
            reason(
                support(&net, &[ints(&[0, 1])], &[vec![ints(&[0])]]),
                "a table"
            ),
            "the domain gives 1 input and the network reads 2"
        );
    }

    #[test]
    fn intervals_give_no_agreement() {
        let net = parse("arch 1-1 linear").unwrap();
        match agreement(&net, &[(ints(&[0]), 0)], Mode::Interval(Rational::ZERO)) {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, "agreement");
                assert_eq!(reason, "intervals decide nothing; use exact or float mode");
            }
            other => panic!("{other:?}"),
        }
    }

    // ---- What a fold keeps, and the folds of this module ------------------------------------

    fn refusal<T: std::fmt::Debug>(r: Result<T, Error>, op: &str) -> String {
        match r {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, op);
                reason
            }
            other => panic!("{other:?}"),
        }
    }

    fn keep(text: &str) -> Keep {
        text.parse().unwrap()
    }

    #[test]
    fn a_keep_policy_reads_from_its_text_and_writes_it_back() {
        for text in [
            "all",
            "commonest 5",
            "last 100",
            "only role aim",
            "only class 0",
            "only form ask outcome wrong class 2",
            "only role select form nothing outcome right class 7",
        ] {
            assert_eq!(keep(text).to_string(), text);
        }
        assert_eq!(keep("commonest 5"), Keep::Commonest(5));
        assert_eq!(
            keep("only form ask class 2"),
            Keep::Only(Filter {
                form: Some(Form::Ask),
                class: Some(2),
                ..Filter::default()
            })
        );
        let op = "a keep policy";
        for (text, why) in [
            ("", "\"\" is no keep policy; a policy is all, commonest k, last w, or only and a filter"),
            ("some", "\"some\" is no keep policy; a policy is all, commonest k, last w, or only and a filter"),
            ("all ", "\"all \" is no keep policy; a policy is all, commonest k, last w, or only and a filter"),
            ("commonest 0", "in \"commonest 0\", \"0\" is not a whole number of at least 1"),
            ("last x", "in \"last x\", \"x\" is not a whole number of at least 1"),
            ("only", "a filter names at least one of role, form, outcome and class"),
            ("only role", "in \"only role\", role has no value"),
            ("only colour red", "in \"only colour red\", \"colour\" is none of role, form, outcome and class"),
            ("only class 2 role aim", "in \"only class 2 role aim\", the criteria are written once each, in the order role, form, outcome, class"),
            ("only role aim role select", "in \"only role aim role select\", the criteria are written once each, in the order role, form, outcome, class"),
            ("only role teacher", "\"teacher\" is no role; the roles are aim, select and report"),
            ("only form maybe", "\"maybe\" is no form; the forms are answer, ask and nothing"),
            ("only outcome close", "\"close\" is no outcome; the outcomes are right and wrong"),
            ("only class two", "in \"only class two\", \"two\" is not a whole number"),
        ] {
            assert_eq!(refusal(text.parse::<Keep>(), op), why, "{text:?}");
        }
    }

    fn xor() -> Network<Rational> {
        parse(
            "arch 2-2-2 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
             L2.W[:, :] = [-1, 2, 1, -2]\nL2.b[:] = [1, 0]",
        )
        .unwrap()
    }

    /// Points on {0, 1}², each class given, some decided wrong on purpose.
    fn stream(n: usize) -> Vec<Point> {
        (0..n)
            .map(|i| {
                let (a, b) = ((i % 2) as i128, (i / 2 % 2) as i128);
                let right = usize::from((a + b) % 2 == 1);
                let y = if i % 5 == 0 { 1 - right } else { right };
                (ints(&[a, b]), y)
            })
            .collect()
    }

    #[test]
    fn an_agreement_fold_is_the_list_form_over_the_points_it_keeps() {
        let net = xor();
        let points = stream(40);
        for mode in [Mode::Exact, Mode::Float] {
            let mut one = AgreementFold::new(net.clone(), mode, Keep::All).unwrap();
            for (x, y) in &points {
                one.add(x, *y).unwrap();
            }
            assert_eq!(
                one.result().unwrap(),
                agreement(&net, &points, mode).unwrap()
            );
            assert_eq!((one.seen(), one.kept()), (40, 40));
            let mut block = AgreementFold::new(net.clone(), mode, Keep::All).unwrap();
            block.add_all(&points).unwrap();
            assert_eq!(block.bytes(), one.bytes());
            let (a, b) = points.split_at(17);
            let mut left = AgreementFold::new(net.clone(), mode, Keep::All).unwrap();
            left.add_all(a).unwrap();
            let mut right = AgreementFold::new(net.clone(), mode, Keep::All).unwrap();
            right.add_all(b).unwrap();
            let mut joined = right.clone();
            joined.merge(&left).unwrap();
            left.merge(&right).unwrap();
            assert_eq!(left.bytes(), one.bytes());
            assert_eq!(joined.bytes(), one.bytes());
            let mut resumed = AgreementFold::read(&block.bytes()).unwrap();
            resumed.add_all(&points).unwrap();
            block.add_all(&points).unwrap();
            assert_eq!(resumed.bytes(), block.bytes());
            assert_eq!(resumed.digest(), block.digest());
            // The same points as two blocks: the same fold, and a refused block changes nothing.
            let xs: Vec<Rational> = points.iter().flat_map(|(x, _)| x.clone()).collect();
            let x = Block::from_rationals(&[40, 2], &xs).unwrap();
            let ys: Vec<i64> = points.iter().map(|&(_, y)| y as i64).collect();
            let y = Block::from_i64(&[40], ys.clone(), 1).unwrap();
            let mut blocks = AgreementFold::new(net.clone(), mode, Keep::All).unwrap();
            blocks.add_block(&x, &y).unwrap();
            assert_eq!(blocks.bytes(), one.bytes());
            let mut negative = ys;
            negative[39] = -1;
            let negative = Block::from_i64(&[40], negative, 1).unwrap();
            assert!(blocks.add_block(&x, &negative).is_err());
            let short = Block::from_i64(&[2], vec![0, 1], 1).unwrap();
            assert!(blocks.add_block(&x, &short).is_err());
            let wide = Block::from_rationals(&[20, 4], &xs).unwrap();
            assert!(blocks.add_block(&wide, &short).is_err());
            assert_eq!(blocks.bytes(), one.bytes());
        }
    }

    #[test]
    fn a_filter_keeps_what_matches_and_counts_the_rest() {
        let net = xor();
        let points = stream(40);
        let ones: Vec<Point> = points.iter().filter(|(_, y)| *y == 1).cloned().collect();
        let mut f = AgreementFold::new(net.clone(), Mode::Exact, keep("only class 1")).unwrap();
        f.add_all(&points).unwrap();
        assert_eq!(
            f.result().unwrap(),
            agreement(&net, &ones, Mode::Exact).unwrap()
        );
        assert_eq!((f.seen(), f.kept()), (40, ones.len() as u64));
        let mut wrong = AgreementFold::new(net, Mode::Exact, keep("only outcome wrong")).unwrap();
        wrong.add_all(&points).unwrap();
        assert_eq!(wrong.result().unwrap(), Rational::ZERO);
        assert_eq!(wrong.kept(), 8);
        assert_eq!(wrong.keep(), &keep("only outcome wrong"));
    }

    #[test]
    fn what_an_agreement_fold_refuses() {
        let op = "an agreement fold";
        let net = xor();
        let interval = Mode::Interval(Rational::ZERO);
        assert_eq!(
            refusal(AgreementFold::new(net.clone(), interval, Keep::All), op),
            "intervals decide nothing; use exact or float mode"
        );
        assert_eq!(
            refusal(
                AgreementFold::new(net.clone(), Mode::Exact, keep("commonest 3")),
                op
            ),
            "it keeps all or only what matches, not commonest 3"
        );
        assert_eq!(
            refusal(
                AgreementFold::new(net.clone(), Mode::Exact, keep("last 3")),
                op
            ),
            "it keeps all or only what matches, not last 3"
        );
        assert_eq!(
            refusal(
                AgreementFold::new(net.clone(), Mode::Exact, keep("only role aim")),
                op
            ),
            "its items carry no role"
        );
        assert_eq!(
            refusal(
                AgreementFold::new(net.clone(), Mode::Exact, keep("only form ask")),
                op
            ),
            "its items carry no form"
        );
        assert_eq!(
            refusal(
                AgreementFold::new(net.clone(), Mode::Exact, Keep::Only(Filter::default())),
                op
            ),
            "a filter names at least one of role, form, outcome and class"
        );
        let mut f = AgreementFold::new(net.clone(), Mode::Exact, Keep::All).unwrap();
        assert_eq!(refusal(f.result(), op), "there are no points");
        let before = f.bytes();
        assert!(f.add_all(&[(ints(&[0, 1]), 1), (ints(&[0]), 0)]).is_err());
        assert_eq!(f.bytes(), before, "a refused list adds nothing");
        let float = AgreementFold::new(net, Mode::Float, Keep::All).unwrap();
        assert_eq!(
            refusal(f.merge(&float), op),
            "the folds are declared differently"
        );
    }

    #[test]
    fn an_agreement_folds_bytes_read_back_and_refuse_what_does_not() {
        let mut f = AgreementFold::new(xor(), Mode::Float, keep("only class 0")).unwrap();
        f.add_all(&stream(9)).unwrap();
        let b = f.bytes();
        let text = String::from_utf8(b.clone()).unwrap();
        assert!(
            text.starts_with("record 14\nagreement-fold\nkeep 12\nonly class 0\nmode 5\nfloat\n")
        );
        assert!(
            text.ends_with("right 1\n4\nkept 1\n5\nseen 1\n9\n"),
            "{text}"
        );
        assert_eq!(AgreementFold::read(&b).unwrap().bytes(), b);
        let op = "an agreement fold read from bytes";
        let swap = |from: &str, to: &str| text.replace(from, to).into_bytes();
        assert_eq!(
            refusal(AgreementFold::read(&swap("kept 1\n5", "kept 1\n1")), op),
            "it counts 4 right of 1 kept and 9 seen"
        );
        assert_eq!(
            refusal(
                AgreementFold::read(&swap("mode 5\nfloat", "mode 5\nfuzzy")),
                op
            ),
            "`mode` is not exact or float: \"fuzzy\""
        );
        assert_eq!(
            refusal(
                AgreementFold::read(&swap("keep 12\nonly class 0", "keep 12\nonly class x")),
                op
            ),
            "`keep` is not a keep policy: \"only class x\""
        );
        assert_eq!(
            refusal(AgreementFold::read(b"record 5\ntable\n"), op),
            "its first field is not `record agreement-fold`"
        );
    }

    #[test]
    fn a_support_fold_is_support_over_the_points_it_keeps() {
        let net = parse("arch 2-1 linear\nL1.W[:, :] = [10, 1]").unwrap();
        let domain = vec![ints(&[0, 1]), ints(&[0, 1, 2])];
        let parts = [
            vec![ints(&[0, 0]), ints(&[0, 0]), ints(&[1, 2])],
            vec![ints(&[0, 1])],
            vec![ints(&[1, 2]), ints(&[1, 0])],
        ];
        let mut f = SupportFold::new(net.clone(), domain.clone(), 3, Keep::All).unwrap();
        for (p, part) in parts.iter().enumerate() {
            for x in part {
                f.add(x, p).unwrap();
            }
        }
        assert_eq!(f.result().unwrap(), support(&net, &domain, &parts).unwrap());
        assert_eq!((f.seen(), f.kept()), (6, 6));
        let mut g = SupportFold::new(net.clone(), domain.clone(), 3, Keep::All).unwrap();
        g.add_all(&parts[2], 2).unwrap();
        let mut h = SupportFold::new(net.clone(), domain.clone(), 3, Keep::All).unwrap();
        h.add_all(&parts[0], 0).unwrap();
        h.add_all(&parts[1], 1).unwrap();
        g.merge(&h).unwrap();
        assert_eq!(g.result().unwrap(), f.result().unwrap());
        let mut resumed = SupportFold::read(&f.bytes()).unwrap();
        assert_eq!(resumed.bytes(), f.bytes());
        resumed.add(&ints(&[1, 1]), 1).unwrap();
        f.add(&ints(&[1, 1]), 1).unwrap();
        assert_eq!(resumed.digest(), f.digest());
    }

    #[test]
    fn a_support_fold_keeps_the_last_w_points() {
        let net = parse("arch 2-1 linear\nL1.W[:, :] = [10, 1]").unwrap();
        let domain = vec![ints(&[0, 1]), ints(&[0, 1, 2])];
        let all: Vec<(Vec<Rational>, usize)> = (0..23)
            .map(|i| (ints(&[i % 2, i % 3]), (i % 2) as usize))
            .collect();
        let mut f = SupportFold::new(net.clone(), domain.clone(), 2, keep("last 5")).unwrap();
        for (x, p) in &all {
            f.add(x, *p).unwrap();
        }
        let last = &all[all.len() - 5..];
        let parts: Vec<Vec<Vec<Rational>>> = (0..2)
            .map(|p| {
                last.iter()
                    .filter(|(_, q)| *q == p)
                    .map(|(x, _)| x.clone())
                    .collect()
            })
            .collect();
        assert_eq!(f.result().unwrap(), support(&net, &domain, &parts).unwrap());
        assert_eq!((f.seen(), f.kept()), (23, 5));
        let (a, b) = all.split_at(20);
        let mut left = SupportFold::new(net.clone(), domain.clone(), 2, keep("last 5")).unwrap();
        let mut right = SupportFold::new(net, domain, 2, keep("last 5")).unwrap();
        for (x, p) in a {
            left.add(x, *p).unwrap();
        }
        for (x, p) in b {
            right.add(x, *p).unwrap();
        }
        left.merge(&right).unwrap();
        assert_eq!(left.bytes(), f.bytes(), "the first stream, then the second");
        assert_eq!(SupportFold::read(&f.bytes()).unwrap().bytes(), f.bytes());
    }

    #[test]
    fn what_a_support_fold_refuses() {
        let op = "a support fold";
        let net = parse("arch 2-1 linear").unwrap();
        let domain = vec![ints(&[0, 1]), ints(&[0, 1, 2])];
        let new = |parts, k: &str| SupportFold::new(net.clone(), domain.clone(), parts, keep(k));
        assert_eq!(refusal(new(0, "all"), op), "there are no parts");
        assert_eq!(
            refusal(new(2, "commonest 2"), op),
            "it keeps all or the last w, not commonest 2"
        );
        assert_eq!(
            refusal(new(2, "only class 1"), op),
            "it keeps all or the last w, not only class 1"
        );
        assert_eq!(
            refusal(
                SupportFold::new(
                    net.clone(),
                    vec![ints(&[0, 1, 0]), ints(&[0])],
                    1,
                    Keep::All
                ),
                op
            ),
            "input 0 lists 0 twice"
        );
        let mut f = new(2, "all").unwrap();
        assert_eq!(
            refusal(f.add(&ints(&[0, 1]), 2), op),
            "part 2 is given to a fold of 2 parts"
        );
        assert_eq!(
            refusal(f.add(&ints(&[0]), 0), op),
            "the point gives 1 value and the domain has 2 inputs"
        );
        assert_eq!(
            refusal(f.add_all(&[ints(&[0, 1]), ints(&[0, 7])], 1), op),
            "point 1 has 7 at input 1, which the domain does not list"
        );
        assert_eq!(f.seen(), 0, "a refused list adds nothing");
        assert_eq!(
            refusal(f.merge(&new(3, "all").unwrap()), op),
            "the folds are declared differently"
        );
    }

    #[test]
    fn a_folds_memory_does_not_grow_with_the_stream() {
        let fields = |b: &[u8], name: &str| {
            crate::ground::text::fields(b)
                .unwrap()
                .iter()
                .filter(|(n, _)| n == name)
                .count()
        };
        let net = xor();
        let domain = vec![ints(&[0, 1]), ints(&[0, 1])];
        let mut agree = AgreementFold::new(net.clone(), Mode::Exact, Keep::All).unwrap();
        let mut all = SupportFold::new(net.clone(), domain.clone(), 2, Keep::All).unwrap();
        let mut last = SupportFold::new(net, domain, 2, keep("last 7")).unwrap();
        let mut sizes = Vec::new();
        for round in 0..50 {
            let block = stream(200);
            agree.add_all(&block).unwrap();
            let xs: Vec<Vec<Rational>> = block.into_iter().map(|(x, _)| x).collect();
            all.add_all(&xs, round % 2).unwrap();
            last.add_all(&xs, round % 2).unwrap();
            sizes.push((
                crate::ground::text::fields(&agree.bytes()).unwrap().len(),
                fields(&all.bytes(), "place"),
                fields(&last.bytes(), "item"),
            ));
        }
        assert!(sizes.iter().all(|s| *s == (7, 4, 7)), "{sizes:?}");
        assert_eq!((all.seen(), last.seen(), last.kept()), (10_000, 10_000, 7));
    }
}
