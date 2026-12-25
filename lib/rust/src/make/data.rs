//! `data`: rule tables with reference networks; observed tables with their ceiling and conflicts; teaching by counting, then compiling; every allowed parameter checked; relabelled and feature twins; aim, select, report split.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - DATA-RULE-TABLE rule tables with reference networks: [`from_rule`], [`from_rules`], [`Table`], [`Points`], [`NAMES`], implemented
//! - DATA-OBSERVED-TABLE observed tables with their ceiling and conflicts: [`from_points`], [`Observed`], [`split_given`], [`SplitGiven`], implemented
//! - DATA-COUNT-THEN-COMPILE teaching by counting, then compiling: [`ObservedFold`], [`Lookup`], implemented
//! - DATA-EVERY-DRAW every allowed parameter checked: [`check_every_draw`], [`Draws`], implemented
//! - DATA-TWINS relabelled and feature twins: [`relabel_twin`], [`feature_twin`], implemented
//! - DATA-SPLIT aim, select, report split: [`split`], [`Split`], [`MINIMUM`], implemented
//! - DATA-TABLE-BYTES a table and its parts as ledger fields: [`Table::bytes`], [`Table::read`], [`Split::bytes`], [`Split::read`], [`Observed::bytes`], [`Observed::read`], [`SplitGiven::bytes`], [`SplitGiven::read`], [`Table::digest`], [`Split::digest`], [`Observed::digest`], [`SplitGiven::digest`], implemented
//! - DATA-NAIVE-BAYES multinomial naive Bayes, counted, then compiled to a network: [`NaiveBayesFold`], implemented
//! - DATA-BAYES-PREFIX the fewest words that prove naive Bayes's leading class past given odds, or that none do: [`BayesPrefix`], [`bayes_prefix`], [`verify_bayes_prefix`], [`BAYES_PREFIX_MAX_CLASSES`], [`BAYES_PREFIX_MAX_WORK`], implemented
//!
//! A table is the whole table of a rule (NB §4.1): every point of its domain, first input
//! slowest, with the answer the **rule** gives there, computed from the rule and never from a
//! network. Beside it stands a reference network built by the compilers, so the ceiling is 100%
//! by construction, and a test of the table is a test of the compiler.
//!
//! | | features | classes | rule | drawn |
//! | --- | --- | --- | --- | --- |
//! | D1 | x in 0..15 | no, yes | `x >= c` | `c = 4 + below(9)` |
//! | D2 | x in 0..31 | no, yes | `x >= lo` and `x < hi + 1` | `lo = 4 + below(9)`, then `hi = lo + 3 + below(8)` |
//! | D3 | a, b in 0..1 | no, yes | `a + b >= 1` and `a + b < 2` | nothing |
//! | D4 | b0 … b5 in 0..1 | even, odd | the sum is odd | nothing |
//! | D5 | fuel, load, dist in 0..7 | wait, refuel, deliver | `fuel < 2`: refuel; `load >= 1` and `fuel − dist >= 1`: deliver; `load >= 1`: refuel; else wait | nothing |
//! | D6 | x1, x2 in 0..15 | no, yes | `x1 >= p` and `x2 >= q` and `x1 + 2 x2 < t` | `p = 1 + below(5)`, `q = 1 + below(5)`, `t = 24 + below(13)` |
//! | D7 | ball, paddle in 0..9 | stay, left, right | `ball − paddle >= 1`: right; `ball − paddle < 0`: left; else stay | nothing |
//! | D8 | x = i/64, i in 0..64 | (a curve) | piecewise linear through `(i/4, y_i)` | `y_i = (below(9) − 4)/2`, `i = 0 … 4` |
//!
//! The rules use only the two basic comparisons, `>=` and `<`, the form a reading stores
//! (NB §13.2), so `x ≤ hi` is written `x < hi + 1` and `a + b = 1` as `a + b ≥ 1` and `a + b < 2`.
//! The compiled networks are the same either way.
//!
//! Each drawn table reads its own stream, `data.D1`, `data.D2`, `data.D6` or `data.D8`, and draws
//! its parameters in the order the table names them. The references are the weighted compiled
//! rule list for D1 to D3 and D5 to D7; for D4 the parity network's hidden layer with the outputs
//! `1 − parity` and `parity`; for D8 the curve through the five knots.

use std::collections::{BTreeMap, HashMap};

use crate::error::amount;
use crate::ground::block::Block;
use crate::ground::net::{grid, Act, Layer, Mode, Network};
use crate::ground::num::{log2_fixed, Rational, LOG2_FRAC_BITS};
use crate::ground::seed::Seed;
use crate::ground::text::{
    field, hex, joined, render, sha256, truth, Digits, Fields, Layout as TextLayout,
};
use crate::law::count::Layout;
use crate::law::table::{
    agreement, one_more, read_keep, reason, sum, Carried, Filter, Keep, Point, Role, Takes,
};
use crate::make::build::{
    compile_disjoint, compile_rules, curve, parity, parse_rules, rules_text, Comparison, Relation,
    Rule,
};
use crate::Error;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

const fn int(n: i128) -> Rational {
    Rational::integer(n)
}

/// The whole numbers `lo ..= hi`.
fn range(lo: i128, hi: i128) -> Vec<Rational> {
    (lo..=hi).map(int).collect()
}

fn names(n: &[&str]) -> Vec<String> {
    n.iter().map(|s| (*s).to_string()).collect()
}

fn cmp(a: &[i128], relation: Relation, rhs: i128) -> Comparison {
    Comparison {
        coefficients: a.iter().map(|&v| int(v)).collect(),
        relation,
        rhs: int(rhs),
    }
}

fn rule(comparisons: Vec<Comparison>, action: usize) -> Rule {
    Rule {
        comparisons,
        action,
    }
}

/// The answers of a table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Points {
    /// Each point with its class, an index into the table's classes.
    Classes(Vec<Point>),
    /// Each point with its value: the table of a curve.
    Values(Vec<(Vec<Rational>, Rational)>),
}

impl Points {
    /// The number of points.
    pub fn len(&self) -> usize {
        match self {
            Self::Classes(p) => p.len(),
            Self::Values(p) => p.len(),
        }
    }

    /// True when there are no points.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The points at the given indices, in that order.
    fn pick(&self, at: &[usize]) -> Self {
        match self {
            Self::Classes(p) => Self::Classes(at.iter().map(|&i| p[i].clone()).collect()),
            Self::Values(p) => Self::Values(at.iter().map(|&i| p[i].clone()).collect()),
        }
    }
}

/// A rule table and its reference network (NB §4.1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Table {
    /// `D1` to `D8`, `rules` for a list of one's own, or `observed`; a twin adds what was done
    /// to it.
    pub name: String,
    /// The name of each input.
    pub features: Vec<String>,
    /// The name of each class; empty for a curve.
    pub classes: Vec<String>,
    /// The values of each input; the points are every combination, first input slowest.
    pub domain: Vec<Vec<Rational>>,
    /// The rule list, when the table is one; empty for D4 and D8.
    pub rules: Vec<Rule>,
    /// The rule list's default, when the table is one.
    pub default: Option<usize>,
    /// Every point with the rule's answer; for an observed table, the points as given.
    pub points: Points,
    /// A network that gives the rule's answer at every point.
    pub reference: Network<Rational>,
}

fn holds(c: &Comparison, x: &[Rational]) -> Result<bool, Error> {
    let mut s = Rational::ZERO;
    for (a, v) in c.coefficients.iter().zip(x) {
        s = s.checked_add(&a.checked_mul(v)?)?;
    }
    Ok(match c.relation {
        Relation::Ge => s >= c.rhs,
        Relation::Lt => s < c.rhs,
        Relation::Le => s <= c.rhs,
        Relation::Gt => s > c.rhs,
        Relation::Eq => s == c.rhs,
    })
}

/// The answer of a rule list at `x`: the first rule whose comparisons all hold, else `default`.
fn answer(rules: &[Rule], default: usize, x: &[Rational]) -> Result<usize, Error> {
    for r in rules {
        let mut all = true;
        for c in &r.comparisons {
            all = all && holds(c, x)?;
        }
        if all {
            return Ok(r.action);
        }
    }
    Ok(default)
}

/// The table of a rule list, with the weighted compiled list as its reference.
fn listed(
    name: &str,
    features: Vec<String>,
    classes: Vec<String>,
    domain: Vec<Vec<Rational>>,
    rules: Vec<Rule>,
    default: usize,
) -> Result<Table, Error> {
    let reference = compile_rules(&rules, default, classes.len(), &domain, Layout::Weighted)?;
    let points = grid(&domain, domain.len())?
        .into_iter()
        .map(|x| answer(&rules, default, &x).map(|y| (x, y)))
        .collect::<Result<Vec<_>, Error>>()?;
    Ok(Table {
        name: name.into(),
        features,
        classes,
        domain,
        rules,
        default: Some(default),
        points: Points::Classes(points),
        reference,
    })
}

fn yes_no() -> Vec<String> {
    names(&["no", "yes"])
}

fn d1(c: i128) -> Result<Table, Error> {
    let rules = vec![rule(vec![cmp(&[1], Relation::Ge, c)], 1)];
    listed("D1", names(&["x"]), yes_no(), vec![range(0, 15)], rules, 0)
}

fn d2(lo: i128, hi: i128) -> Result<Table, Error> {
    let both = vec![cmp(&[1], Relation::Ge, lo), cmp(&[1], Relation::Lt, hi + 1)];
    let rules = vec![rule(both, 1)];
    listed("D2", names(&["x"]), yes_no(), vec![range(0, 31)], rules, 0)
}

fn d3() -> Result<Table, Error> {
    let rules = vec![rule(
        vec![cmp(&[1, 1], Relation::Ge, 1), cmp(&[1, 1], Relation::Lt, 2)],
        1,
    )];
    let domain = vec![range(0, 1); 2];
    listed("D3", names(&["a", "b"]), yes_no(), domain, rules, 0)
}

fn d4() -> Result<Table, Error> {
    let p = parity(6)?;
    let (hidden, out) = (&p.layers()[0], &p.layers()[1]);
    let row: Vec<Rational> = out.w_iter().copied().collect();
    let negated = row
        .iter()
        .map(Rational::checked_neg)
        .collect::<Result<Vec<_>, _>>()?;
    let b = vec![Rational::ONE.checked_sub(out.b(0))?, *out.b(0)];
    let reference = Network::new(vec![
        hidden.clone(),
        Layer::new("L2", 2, 6, [negated, row].concat(), b, Act::Linear)?,
    ])?;
    let domain = vec![range(0, 1); 6];
    let points = grid(&domain, 6)?
        .into_iter()
        .map(|x| {
            let ones = x.iter().filter(|v| **v == Rational::ONE).count();
            (x, ones % 2)
        })
        .collect();
    Ok(Table {
        name: "D4".into(),
        features: (0..6).map(|i| format!("b{i}")).collect(),
        classes: names(&["even", "odd"]),
        domain,
        rules: Vec::new(),
        default: None,
        points: Points::Classes(points),
        reference,
    })
}

fn d5() -> Result<Table, Error> {
    let rules = vec![
        rule(vec![cmp(&[1, 0, 0], Relation::Lt, 2)], 1),
        rule(
            vec![
                cmp(&[0, 1, 0], Relation::Ge, 1),
                cmp(&[1, 0, -1], Relation::Ge, 1),
            ],
            2,
        ),
        rule(vec![cmp(&[0, 1, 0], Relation::Ge, 1)], 1),
    ];
    let features = names(&["fuel", "load", "dist"]);
    let classes = names(&["wait", "refuel", "deliver"]);
    listed("D5", features, classes, vec![range(0, 7); 3], rules, 0)
}

fn d6(p: i128, q: i128, t: i128) -> Result<Table, Error> {
    let all = vec![
        cmp(&[1, 0], Relation::Ge, p),
        cmp(&[0, 1], Relation::Ge, q),
        cmp(&[1, 2], Relation::Lt, t),
    ];
    let domain = vec![range(0, 15); 2];
    listed(
        "D6",
        names(&["x1", "x2"]),
        yes_no(),
        domain,
        vec![rule(all, 1)],
        0,
    )
}

fn d7() -> Result<Table, Error> {
    let rules = vec![
        rule(vec![cmp(&[1, -1], Relation::Ge, 1)], 2),
        rule(vec![cmp(&[1, -1], Relation::Lt, 0)], 1),
    ];
    let features = names(&["ball", "paddle"]);
    let classes = names(&["stay", "left", "right"]);
    listed("D7", features, classes, vec![range(0, 9); 2], rules, 0)
}

fn d8(y: &[Rational]) -> Result<Table, Error> {
    let knots = y
        .iter()
        .enumerate()
        .map(|(i, v)| Ok((Rational::new(i as i128, 4)?, *v)))
        .collect::<Result<Vec<_>, Error>>()?;
    let reference = curve(&knots)?;
    let mut points = Vec::with_capacity(65);
    for i in 0..=64i128 {
        // x = i/64 lies on segment k = ⌊i/16⌋, the last segment holding x = 1.
        let k = (i / 16).min(3);
        let along = Rational::new(i - 16 * k, 16)?;
        let (lo, hi) = (y[k as usize], y[k as usize + 1]);
        let value = lo.checked_add(&hi.checked_sub(&lo)?.checked_mul(&along)?)?;
        points.push((vec![Rational::new(i, 64)?], value));
    }
    Ok(Table {
        name: "D8".into(),
        features: names(&["x"]),
        classes: Vec::new(),
        domain: vec![points.iter().map(|(x, _)| x[0]).collect()],
        rules: Vec::new(),
        default: None,
        points: Points::Values(points),
        reference,
    })
}

/// The tables in the catalogue.
pub const NAMES: [&str; 8] = ["D1", "D2", "D3", "D4", "D5", "D6", "D7", "D8"];

/// The table `name`, `D1` to `D8` (NB §4.1), its parameters drawn from `seed` where it has any.
///
/// D1, D2, D6 and D8 draw from the seed, each from its own stream, and are refused without one.
/// D3, D4, D5 and D7 draw nothing, and a seed given to them changes nothing. Any other name is
/// refused.
///
/// # Example
///
/// ```
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::make::data::from_rule;
///
/// let d7 = from_rule("D7", None)?;
/// assert_eq!(d7.points.len(), 100); // every point of 0..=9 × 0..=9
/// // D1 draws its parameters, so it needs a seed; the same seed draws the same table.
/// assert!(from_rule("D1", None).is_err());
/// assert_eq!(from_rule("D1", Some(Seed(7)))?, from_rule("D1", Some(Seed(7)))?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn from_rule(name: &str, seed: Option<Seed>) -> Result<Table, Error> {
    const OP: &str = "a rule table";
    let stream = |what: &str| {
        seed.map(|s| s.stream(&format!("data.{name}")))
            .ok_or_else(|| refuse(OP, format!("{name} draws {what} from a seed; give one")))
    };
    let at = |s: &mut crate::ground::seed::Stream, lo: i128, n: u64| -> Result<i128, Error> {
        Ok(lo + i128::from(s.below(n)?))
    };
    match name {
        "D1" => {
            let mut s = stream("its threshold")?;
            d1(at(&mut s, 4, 9)?)
        }
        "D2" => {
            let mut s = stream("its interval")?;
            let lo = at(&mut s, 4, 9)?;
            d2(lo, lo + at(&mut s, 3, 8)?)
        }
        "D3" => d3(),
        "D4" => d4(),
        "D5" => d5(),
        "D6" => {
            let mut s = stream("its half-planes")?;
            let (p, q) = (at(&mut s, 1, 5)?, at(&mut s, 1, 5)?);
            d6(p, q, at(&mut s, 24, 13)?)
        }
        "D7" => d7(),
        "D8" => {
            let mut s = stream("its knots")?;
            let y = (0..5)
                .map(|_| Rational::new(at(&mut s, -4, 9)?, 2))
                .collect::<Result<Vec<_>, Error>>()?;
            d8(&y)
        }
        _ => Err(refuse(
            OP,
            format!("there is no table {name:?}; the tables are D1 to D8"),
        )),
    }
}

/// The table of a rule list of one's own: every point of `domain` with the list's answer, and
/// the weighted compiled list as its reference. `actions` is the number of classes, and
/// `domain` lists every value of each input, so `[0, 7]` is the two values 0 and 7. The
/// features are named `x0, x1, …` and the classes `0, 1, …`. Refused as the rule compiler
/// refuses.
pub fn from_rules(
    rules: &[Rule],
    default: usize,
    actions: usize,
    domain: &[Vec<Rational>],
) -> Result<Table, Error> {
    let features = (0..domain.len()).map(|i| format!("x{i}")).collect();
    let classes = (0..actions).map(|j| j.to_string()).collect();
    listed(
        "rules",
        features,
        classes,
        domain.to_vec(),
        rules.to_vec(),
        default,
    )
}

/// What [`check_every_draw`] found.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draws {
    /// The number of tables the ranges allow.
    pub count: usize,
    /// The smallest share any class has in any of them.
    pub smallest_share: Rational,
    /// True when the compiler, weighted and layered, is right on every point of every one.
    pub compiler_exact: bool,
}

/// Builds every table the ranges of `name` allow, not only the one a seed draws (NB §4.1), and
/// reports their number, the smallest share of a class among them, and whether the compiled
/// list, in both layouts, is right on every point of each. Only the drawn tables with classes,
/// D1, D2 and D6, have draws to check; any other name is refused.
///
/// # Example
///
/// ```
/// use fastwsp::make::data::check_every_draw;
///
/// let draws = check_every_draw("D1")?;
/// assert!(draws.count > 1);
/// assert!(draws.compiler_exact); // the compiled list is right on every point of every draw
/// // D7 draws nothing, so it has no draws to check.
/// assert!(check_every_draw("D7").is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_every_draw(name: &str) -> Result<Draws, Error> {
    let tables = match name {
        "D1" => (4..=12).map(d1).collect::<Result<Vec<_>, _>>()?,
        "D2" => (4..=12)
            .flat_map(|lo| (3..=10).map(move |w| d2(lo, lo + w)))
            .collect::<Result<Vec<_>, _>>()?,
        "D6" => (1..=5)
            .flat_map(|p| (1..=5).flat_map(move |q| (24..=36).map(move |t| d6(p, q, t))))
            .collect::<Result<Vec<_>, _>>()?,
        _ => {
            return Err(refuse(
                "every draw",
                format!(
                    "{name} has no drawn classes to check; the drawn tables with classes are D1, \
                     D2 and D6"
                ),
            ))
        }
    };
    let mut smallest: Option<Rational> = None;
    let mut exact = true;
    for t in &tables {
        let Points::Classes(points) = &t.points else {
            continue;
        };
        let mut counts = vec![0i128; t.classes.len()];
        for (_, y) in points {
            counts[*y] += 1;
        }
        let least = counts.iter().copied().min().unwrap_or(0);
        let share = Rational::new(least, points.len() as i128)?;
        smallest = Some(smallest.map_or(share, |s| s.min(share)));
        let default = t.default.unwrap_or(0);
        let layered = compile_rules(
            &t.rules,
            default,
            t.classes.len(),
            &t.domain,
            Layout::Layered,
        )?;
        exact = exact
            && agreement(&t.reference, points, Mode::Exact)? == Rational::ONE
            && agreement(&layered, points, Mode::Exact)? == Rational::ONE;
    }
    Ok(Draws {
        count: tables.len(),
        smallest_share: smallest.unwrap_or(Rational::ZERO),
        compiler_exact: exact,
    })
}

/// The network with the rows of its last layer moved: new row `to[y]` is old row `y`.
pub(crate) fn move_rows(net: &Network<Rational>, to: &[usize]) -> Result<Network<Rational>, Error> {
    let mut layers = net.layers().to_vec();
    let last = layers.len() - 1;
    let l = &layers[last];
    let (rows, cols) = (l.rows(), l.cols());
    let mut w = vec![Rational::ZERO; rows * cols];
    let mut b = vec![Rational::ZERO; rows];
    for (y, &t) in to.iter().enumerate() {
        for (place, v) in w[t * cols..(t + 1) * cols].iter_mut().zip(l.w_row(y)) {
            *place = *v;
        }
        b[t] = *l.b(y);
    }
    layers[last] = Layer::new(l.name(), rows, cols, w, b, l.act())?;
    Network::new(layers)
}

/// The relabelled twin (NB §4.2): every label `y` becomes `permutation[y]`, the classes are
/// renamed to match, and the reference's output rows move the same way, so no number of it
/// changes. Without a permutation every label moves up by one, `y → (y + 1) mod a`, so that no
/// label keeps its index.
///
/// Refused: a curve, which has no labels; a permutation that is not one of `0..a`.
///
/// # Example
///
/// ```
/// use fastwsp::make::data::{from_rule, relabel_twin, Points};
///
/// let d7 = from_rule("D7", None)?;
/// let twin = relabel_twin(&d7, None)?;
/// let (Points::Classes(a), Points::Classes(b)) = (&d7.points, &twin.points) else { unreachable!() };
/// let classes = d7.classes.len();
/// // Every label moves up by one, and the classes are renamed to match.
/// assert!(a.iter().zip(b).all(|((x, y), (u, v))| x == u && *v == (y + 1) % classes));
/// assert_eq!(twin.classes[1], d7.classes[0]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn relabel_twin(table: &Table, permutation: Option<&[usize]>) -> Result<Table, Error> {
    const OP: &str = "a relabelled twin";
    let Points::Classes(points) = &table.points else {
        return Err(refuse(
            OP,
            format!("{} is a curve; it has no labels", table.name),
        ));
    };
    let a = table.classes.len();
    let to: Vec<usize> = match permutation {
        None => (0..a).map(|y| (y + 1) % a).collect(),
        Some(p) => {
            let mut seen = vec![false; a];
            if p.len() != a
                || p.iter()
                    .any(|&v| v >= a || std::mem::replace(&mut seen[v], true))
            {
                return Err(refuse(
                    OP,
                    format!("{p:?} is not a permutation of the {a} classes 0..{a}"),
                ));
            }
            p.to_vec()
        }
    };
    let mut classes = vec![String::new(); a];
    for (y, name) in table.classes.iter().enumerate() {
        classes[to[y]] = name.clone();
    }
    Ok(Table {
        name: format!("{} relabelled", table.name),
        features: table.features.clone(),
        classes,
        domain: table.domain.clone(),
        rules: table
            .rules
            .iter()
            .map(|r| rule(r.comparisons.clone(), to[r.action]))
            .collect(),
        default: table.default.map(|d| to[d]),
        points: Points::Classes(points.iter().map(|(x, y)| (x.clone(), to[*y])).collect()),
        reference: move_rows(&table.reference, &to)?,
    })
}

/// The feature twin (NB §4.2): inputs `i` and `j` exchanged. Its points are the twin domain's,
/// first input slowest, each with the answer of the original at the point with `i` and `j`
/// exchanged back; the reference exchanges the same two columns of its first layer, and each
/// comparison its two coefficients.
///
/// Refused: `i` or `j` not an input, or `i = j`.
pub fn feature_twin(table: &Table, i: usize, j: usize) -> Result<Table, Error> {
    const OP: &str = "a feature twin";
    let d = table.features.len();
    if i >= d || j >= d {
        return Err(refuse(
            OP,
            format!(
                "the table has {}; {i} and {j} must be among 0..{d}",
                amount(d, "feature")
            ),
        ));
    }
    if i == j {
        return Err(refuse(OP, "a twin exchanges two different features"));
    }
    let swap = |v: &[Rational]| {
        let mut v = v.to_vec();
        v.swap(i, j);
        v
    };
    let mut domain = table.domain.clone();
    domain.swap(i, j);
    let order = grid(&domain, d)?;
    let points = match &table.points {
        Points::Classes(p) => {
            let at: HashMap<Vec<Rational>, usize> = p.iter().map(|(x, y)| (swap(x), *y)).collect();
            Points::Classes(
                order
                    .into_iter()
                    .map(|x| {
                        let y = at[&x];
                        (x, y)
                    })
                    .collect(),
            )
        }
        Points::Values(p) => {
            let at: HashMap<Vec<Rational>, Rational> =
                p.iter().map(|(x, y)| (swap(x), *y)).collect();
            Points::Values(
                order
                    .into_iter()
                    .map(|x| {
                        let y = at[&x];
                        (x, y)
                    })
                    .collect(),
            )
        }
    };
    let mut features = table.features.clone();
    features.swap(i, j);
    let mut layers = table.reference.layers().to_vec();
    let first = &layers[0];
    let (rows, cols) = (first.rows(), first.cols());
    let mut w: Vec<Rational> = first.w_iter().copied().collect();
    for r in 0..rows {
        w.swap(r * cols + i, r * cols + j);
    }
    layers[0] = Layer::new(
        first.name(),
        rows,
        cols,
        w,
        first.b_all().to_vec(),
        first.act(),
    )?;
    Ok(Table {
        name: format!("{} with features {i} and {j} exchanged", table.name),
        features,
        classes: table.classes.clone(),
        domain,
        rules: table
            .rules
            .iter()
            .map(|r| {
                let comparisons = r
                    .comparisons
                    .iter()
                    .map(|c| Comparison {
                        coefficients: swap(&c.coefficients),
                        relation: c.relation,
                        rhs: c.rhs,
                    })
                    .collect();
                rule(comparisons, r.action)
            })
            .collect(),
        default: table.default,
        points,
        reference: Network::new(layers)?,
    })
}

/// The smallest part [`split`] makes by default, in points.
pub const MINIMUM: usize = 16;

/// The three roles of a table's points (NB §1.5, §4.3).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Split {
    /// False when the table was too small to split, and the whole table plays every role.
    pub split: bool,
    /// The points the programmer aims at, about one half.
    pub aim: Points,
    /// The points candidates are chosen on, about one quarter.
    pub select: Points,
    /// The points the result is reported on, the rest.
    pub report: Points,
}

/// Splits a table into aim, select and report (NB §4.3), class by class, and input by input:
/// every point of one input goes to the same part, so no input plays two roles (NB §1.5).
///
/// - A table of fewer than `4 · minimum` points is not split: the whole table plays every role.
/// - Otherwise each input belongs to its commonest class, the lowest on a tie (a curve is one
///   class). Each class in turn, in class order, shuffles its `n` inputs, taken in the order
///   first seen, by Fisher–Yates from the top: for `top = n − 1` down to `1`, exchange place
///   `top` with place `below(top + 1)`, all classes drawing from the one stream `data.split`.
///   The first `⌊n/2⌋` inputs go to aim, the next `⌊n/4⌋` to select, the rest to report, each
///   with all its points.
/// - A rule table holds each input once, so there an input is a point.
/// - Each part keeps table order. A class of at least 4 inputs appears in every part, and no
///   point is in two parts or left out.
///
/// Refused: a `minimum` of 0, and a split that would leave a part under `minimum` points, so a
/// table too small for three parts is never split into an empty one.
///
/// # Example
///
/// ```
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::make::data::{from_rule, split};
///
/// let d7 = from_rule("D7", None)?;
/// let parts = split(&d7, Seed(1), 5)?;
/// assert!(parts.split);
/// assert_eq!(parts.aim.len() + parts.select.len() + parts.report.len(), d7.points.len());
/// // Too few points to split into parts of at least 30 each: every role sees the whole table.
/// assert!(!split(&d7, Seed(1), 30)?.split);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn split(table: &Table, seed: Seed, minimum: usize) -> Result<Split, Error> {
    const OP: &str = "a split";
    if minimum == 0 {
        return Err(refuse(OP, "the smallest part must hold at least one point"));
    }
    let n = table.points.len();
    if n < minimum.saturating_mul(4) {
        return Ok(Split {
            split: false,
            aim: table.points.clone(),
            select: table.points.clone(),
            report: table.points.clone(),
        });
    }
    let mut stream = seed.stream("data.split");
    let (mut aim, mut select, mut report) = (Vec::new(), Vec::new(), Vec::new());
    for mut g in by_input(&table.points).into_values() {
        stream.shuffle(&mut g)?;
        let (a, s) = (g.len() / 2, g.len() / 4);
        aim.extend(g[..a].iter().flatten());
        select.extend(g[a..a + s].iter().flatten());
        report.extend(g[a + s..].iter().flatten());
    }
    for (part, name) in [
        (&mut aim, "aim"),
        (&mut select, "select"),
        (&mut report, "report"),
    ] {
        if part.len() < minimum {
            return Err(refuse(
                OP,
                format!(
                    "the {name} part would hold {} points, under the minimum of {minimum}",
                    part.len()
                ),
            ));
        }
        part.sort_unstable();
    }
    Ok(Split {
        split: true,
        aim: table.points.pick(&aim),
        select: table.points.pick(&select),
        report: table.points.pick(&report),
    })
}

/// The commonest class of `counts`, the lowest on a tie (NB §1.1 sends a tie the same way).
fn commonest<N: Copy + Ord + Default>(counts: &BTreeMap<usize, N>) -> usize {
    let mut best = (0, N::default());
    for (&y, &k) in counts {
        if k > best.1 {
            best = (y, k);
        }
    }
    best.0
}

/// The points of each input, by the input's commonest class: for each class in class order, its
/// inputs in the order first seen, each as the indices of its points. A curve is one class.
fn by_input(points: &Points) -> BTreeMap<usize, Vec<Vec<usize>>> {
    let xs: Vec<(&Vec<Rational>, usize)> = match points {
        Points::Classes(p) => p.iter().map(|(x, y)| (x, *y)).collect(),
        Points::Values(p) => p.iter().map(|(x, _)| (x, 0)).collect(),
    };
    let mut first: HashMap<&Vec<Rational>, usize> = HashMap::new();
    let mut inputs: Vec<(Vec<usize>, BTreeMap<usize, usize>)> = Vec::new();
    for (i, (x, y)) in xs.into_iter().enumerate() {
        let k = *first.entry(x).or_insert_with(|| {
            inputs.push((Vec::new(), BTreeMap::new()));
            inputs.len() - 1
        });
        inputs[k].0.push(i);
        *inputs[k].1.entry(y).or_default() += 1;
    }
    let mut groups: BTreeMap<usize, Vec<Vec<usize>>> = BTreeMap::new();
    for (at, counts) in inputs {
        groups.entry(commonest(&counts)).or_default().push(at);
    }
    groups
}

/// Checks that there is a class, and that every point lies on `domain` and has one of `classes`
/// classes. `noun` names a point in the refusal: `point 3`, or `report point 3`.
fn on_domain(
    domain: &[Vec<Rational>],
    classes: usize,
    points: &[Point],
    noun: &str,
    operation: &'static str,
) -> Result<(), Error> {
    if classes == 0 {
        return Err(refuse(operation, "there are no classes"));
    }
    let mut listed = Vec::with_capacity(domain.len());
    for (i, values) in domain.iter().enumerate() {
        let mut set = std::collections::BTreeSet::new();
        for v in values {
            if !set.insert(v) {
                return Err(refuse(operation, format!("input {i} lists {v} twice")));
            }
        }
        listed.push(set);
    }
    for (j, (x, y)) in points.iter().enumerate() {
        if x.len() != domain.len() {
            return Err(refuse(
                operation,
                format!(
                    "{noun} {j} gives {} and the domain has {}",
                    amount(x.len(), "value"),
                    amount(domain.len(), "input")
                ),
            ));
        }
        if let Some((i, v)) = x.iter().enumerate().find(|(i, v)| !listed[*i].contains(v)) {
            return Err(refuse(
                operation,
                format!("{noun} {j} has {v} at input {i}, which the domain does not list"),
            ));
        }
        if *y >= classes {
            return Err(refuse(
                operation,
                format!(
                    "{noun} {j} has class {y}, and the classes run from 0 to {}",
                    classes - 1
                ),
            ));
        }
    }
    Ok(())
}

fn count(n: usize, operation: &'static str) -> Result<i128, Error> {
    i128::try_from(n).map_err(|_| Error::Overflow { operation })
}

/// A table of observed points (an extension of NB §4.1), with its ceiling and its conflicts.
///
/// A rule table holds every point of its domain once, with the rule's answer, so its reference
/// is right everywhere. An observed table holds the points as they were seen: an input may be
/// seen many times, in more than one class, and many inputs not at all. So no guarantee of
/// NB §4.1 holds of it unless it is stated against the ceiling.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observed {
    /// The table, named `observed`: the points as given and in that order, the majority lookup
    /// as its rule list, and that list compiled as its reference.
    pub table: Table,
    /// The share of the points the best possible lookup gets right, exactly: for each input,
    /// the number of its points in its commonest class, summed, over the number of points.
    pub ceiling: Rational,
    /// The inputs seen in more than one class, in increasing order.
    pub conflicts: Vec<Vec<Rational>>,
}

/// The table of observed, labelled points: each point an input on `domain` with the index of
/// its class among `classes`. The features are named `x0, x1, …`.
///
/// - **The reference is the majority lookup.** One rule for each input seen, in increasing order:
///   when every input equals its value there, the answer is the input's commonest class, the
///   lowest on a tie. An input never seen gets the commonest class of all the points, the lowest
///   on a tie. The rules never overlap, since each fixes every input to a different point, so
///   the rule compiler builds it exactly as [`Layout::Layered`] would but with no priority layer:
///   three layers, relu, relu, linear. Its weights after the first layer stay in {−1, 0, 1}
///   however many inputs are seen, each held as a byte, and it grows with the inputs seen, never
///   with their square (from 0.8.0; until then the priority layer took about r² bytes).
/// - **Law.** The reference's agreement on the points is the ceiling, and the ceiling is 1
///   exactly when no input is seen in two classes. The order of the points changes nothing but
///   the order the table keeps them in.
///
/// Conflicts are allowed, and counted. Refused: no points; no classes; a domain that lists a
/// value twice for one input; a point with the wrong number of values, a value its input does
/// not list, or a class out of range; and what the rule compiler refuses, as a value that is
/// not whole.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::data::from_points;
/// let i = |n| vec![Rational::integer(n)];
/// let classes = ["no".to_string(), "yes".to_string()];
/// let points = [(i(0), 0), (i(0), 1), (i(0), 0), (i(1), 1)];
/// let o = from_points(&[vec![Rational::integer(0), Rational::integer(1)]], &classes, &points)?;
/// assert_eq!(o.ceiling, Rational::new(3, 4)?);
/// assert_eq!(o.conflicts, [i(0)]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn from_points(
    domain: &[Vec<Rational>],
    classes: &[String],
    points: &[Point],
) -> Result<Observed, Error> {
    const OP: &str = "an observed table";
    if points.is_empty() {
        return Err(refuse(OP, "there are no points"));
    }
    on_domain(domain, classes.len(), points, "point", OP)?;
    let mut seen: BTreeMap<&Vec<Rational>, BTreeMap<usize, u64>> = BTreeMap::new();
    let mut all: BTreeMap<usize, u64> = BTreeMap::new();
    for (x, y) in points {
        *seen.entry(x).or_default().entry(*y).or_default() += 1;
        *all.entry(*y).or_default() += 1;
    }
    let m = majority(
        domain,
        classes.len(),
        seen.iter().map(|(x, c)| (*x, c)),
        &all,
    )?;
    Ok(Observed {
        table: Table {
            name: "observed".into(),
            features: (0..domain.len()).map(|i| format!("x{i}")).collect(),
            classes: classes.to_vec(),
            domain: domain.to_vec(),
            rules: m.rules,
            default: Some(m.default),
            points: Points::Classes(points.to_vec()),
            reference: m.reference,
        },
        ceiling: Rational::new(i128::from(m.best), count(points.len(), OP)?)?,
        conflicts: m.conflicts,
    })
}

/// The majority lookup of counted points.
struct Majority {
    rules: Vec<Rule>,
    default: usize,
    reference: Network<Rational>,
    best: u64,
    conflicts: Vec<Vec<Rational>>,
}

/// The majority lookup of the counts of each input seen, in increasing order, and of each class
/// over every point: one rule for each input, its commonest class, the lowest on a tie; the
/// commonest class of all as the default; the list compiled with no priority layer, since its
/// rules never overlap (`compile_disjoint`); the number of
/// points in their input's commonest class; and the inputs seen in more than one class.
fn majority<'a>(
    domain: &[Vec<Rational>],
    classes: usize,
    inputs: impl Iterator<Item = (&'a Vec<Rational>, &'a BTreeMap<usize, u64>)>,
    all: &BTreeMap<usize, u64>,
) -> Result<Majority, Error> {
    let (mut best, mut conflicts, mut rules) = (0u64, Vec::new(), Vec::new());
    for (x, counts) in inputs {
        best += counts.values().max().copied().unwrap_or(0);
        if counts.len() > 1 {
            conflicts.push(x.clone());
        }
        let comparisons = (0..x.len())
            .map(|i| Comparison {
                coefficients: (0..x.len()).map(|k| int(i128::from(k == i))).collect(),
                relation: Relation::Eq,
                rhs: x[i],
            })
            .collect();
        rules.push(rule(comparisons, commonest(counts)));
    }
    let default = commonest(all);
    let reference = if rules.is_empty() {
        let mut floor = Network::zeros(&[domain.len(), classes], &[Act::Linear])?;
        floor.set(
            &crate::ground::net::Address {
                layer: "L1".into(),
                place: crate::ground::net::Place::B { row: default },
            },
            Rational::ONE,
        )?;
        floor
    } else {
        compile_disjoint(&rules, default, classes, domain)?
    };
    Ok(Majority {
        rules,
        default,
        reference,
        best,
        conflicts,
    })
}

// ---- Teaching by counting, then compiling (an extension of NB §4.1) ------------------------

const OBSERVED_FOLD: &str = "an observed fold";
const OBSERVED_FOLD_BYTES: &str = "an observed fold read from bytes";
const NO_TEACHING: &str = "the report part never teaches";
const DECLARED: &str = "the folds are declared differently";

/// What a stream teaches by counting, then compiling: the majority lookup of the points an
/// [`ObservedFold`] kept, compiled when it is read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lookup {
    /// One rule for each input kept, in increasing order: its commonest class, the lowest on a
    /// tie.
    pub rules: Vec<Rule>,
    /// The commonest class of all, the lowest on a tie: the answer on every input not kept.
    pub default: usize,
    /// The rule list compiled exactly, as [`from_points`] compiles it, in three layers with no
    /// priority layer, since its rules never overlap; with no rule, which happens only
    /// when the k commonest have dropped every count, the one-layer network whose weights are
    /// all zero but the default's output bias, which is 1, so it answers the default everywhere.
    pub reference: Network<Rational>,
    /// The share of the points kept that the lookup gets right, exactly. Keeping the k
    /// commonest, the share of every point seen that the counts kept show right.
    pub ceiling: Rational,
    /// How far under the ceiling of every point seen `ceiling` may be: 0, unless the k commonest
    /// dropped points, and then the points dropped over those seen. The ceiling of every point
    /// seen lies between `ceiling` and `ceiling + slack`.
    pub slack: Rational,
    /// The inputs kept in more than one class, in increasing order.
    pub conflicts: Vec<Vec<Rational>>,
}

/// Teaching by counting, then compiling: [`from_points`] as a fold that the caller holds.
/// Labelled points are added one at a time or as lists, each with its role, and the majority
/// lookup is compiled from the counts whenever the result is read. Its result over the points it
/// kept is [`from_points`]'s rules, default, reference, ceiling and conflicts over them, however
/// they were split, merged, written and read back. The points themselves are not kept.
///
/// - **The report part never teaches.** A point whose role is `report` is refused.
/// - **What it keeps** ([`Keep`]): all, exactly, in memory bounded by the distinct inputs; the
///   k commonest (input, class) counts, bounded and saying by how much ([`Lookup::slack`]), with
///   the default exact from a count of each class; the last w points, exactly over them; or only
///   what matches a filter on a point's role or class.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::decide;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::law::table::{Keep, Role};
/// use fastwsp::make::data::ObservedFold;
///
/// let r = Rational::integer;
/// let classes = ["no".to_string(), "yes".to_string()];
/// let mut fold = ObservedFold::new(&[vec![r(0), r(1)]], &classes, Keep::All)?;
/// fold.add(&[r(1)], 1, Role::Aim)?;
/// fold.add(&[r(1)], 1, Role::Aim)?;
/// fold.add(&[r(1)], 0, Role::Aim)?;
/// fold.add(&[r(0)], 0, Role::Aim)?;
/// let lookup = fold.result()?;
/// // The commonest class at each input, compiled; 3 of the 4 labels can be met.
/// assert_eq!(decide(&lookup.reference, &[r(1)])?, 1);
/// assert_eq!(decide(&lookup.reference, &[r(0)])?, 0);
/// assert_eq!(lookup.ceiling, Rational::new(3, 4)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObservedFold {
    domain: Vec<Vec<Rational>>,
    classes: Vec<String>,
    keep: Keep,
    counts: BTreeMap<Vec<Rational>, BTreeMap<usize, u64>>,
    totals: Vec<u64>,
    window: std::collections::VecDeque<Point>,
    held: usize,
    drops: u64,
    kept: u64,
    seen: u64,
}

impl ObservedFold {
    /// A fold with no points, on `domain`, of `classes`, keeping by `keep`. Refused with
    /// `OutsideDomain`: no classes, a domain that lists a value twice for one input, a policy it
    /// does not take, and a filter on the report part, which never teaches.
    pub fn new(domain: &[Vec<Rational>], classes: &[String], keep: Keep) -> Result<Self, Error> {
        on_domain(domain, classes.len(), &[], "point", OBSERVED_FOLD)?;
        keep.check(&Takes {
            fold: OBSERVED_FOLD,
            commonest: true,
            last: true,
            only: true,
            carries: [true, false, false, true],
        })?;
        if let Keep::Only(Filter {
            role: Some(Role::Report),
            ..
        }) = keep
        {
            return Err(refuse(OBSERVED_FOLD, NO_TEACHING));
        }
        Ok(Self {
            domain: domain.to_vec(),
            classes: classes.to_vec(),
            keep,
            counts: BTreeMap::new(),
            totals: vec![0; classes.len()],
            window: std::collections::VecDeque::new(),
            held: 0,
            drops: 0,
            kept: 0,
            seen: 0,
        })
    }

    /// Refused when the point does not lie on the domain or its class is out of range; `label`
    /// names it.
    fn check(&self, x: &[Rational], y: usize, label: &str) -> Result<(), Error> {
        on_domain(
            &self.domain,
            self.classes.len(),
            &[(x.to_vec(), y)],
            "point",
            OBSERVED_FOLD,
        )
        .map_err(|e| refuse(OBSERVED_FOLD, reason(e).replacen("point 0", label, 1)))
    }

    fn up(&mut self, x: &[Rational], y: usize) {
        *self
            .counts
            .entry(x.to_vec())
            .or_default()
            .entry(y)
            .or_default() += 1;
        self.kept += 1;
    }

    fn down(&mut self, x: &[Rational], y: usize) {
        if let Some(c) = self.counts.get_mut(x) {
            if let Some(n) = c.get_mut(&y) {
                *n -= 1;
                if *n == 0 {
                    c.remove(&y);
                }
            }
            if c.is_empty() {
                self.counts.remove(x);
            }
        }
        self.kept -= 1;
    }

    /// Counts a point already checked.
    fn count(&mut self, x: &[Rational], y: usize, role: Role) -> Result<(), Error> {
        one_more(&mut self.seen, OBSERVED_FOLD)?;
        let item = Carried {
            role: Some(role),
            class: Some(y),
            ..Carried::default()
        };
        if !self.keep.admits(&item) {
            return Ok(());
        }
        match self.keep {
            Keep::All | Keep::Only(_) => {
                self.up(x, y);
                self.totals[y] += 1;
            }
            Keep::Last(w) => {
                self.up(x, y);
                self.totals[y] += 1;
                self.window.push_back((x.to_vec(), y));
                if self.window.len() > w {
                    if let Some((old, c)) = self.window.pop_front() {
                        self.down(&old, c);
                        self.totals[c] -= 1;
                    }
                }
            }
            Keep::Commonest(k) => {
                self.totals[y] += 1;
                let held = self.counts.get(x).is_some_and(|c| c.contains_key(&y));
                if held || self.held < k {
                    self.held += usize::from(!held);
                    self.up(x, y);
                } else {
                    self.drops += 1;
                    let keys: Vec<(Vec<Rational>, usize)> = self
                        .counts
                        .iter()
                        .flat_map(|(x, c)| c.keys().map(move |y| (x.clone(), *y)))
                        .collect();
                    for (x, y) in keys {
                        self.down(&x, y);
                        if !self.counts.get(&x).is_some_and(|c| c.contains_key(&y)) {
                            self.held -= 1;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    /// Adds one labelled point: its input, its class and its role. Refused with
    /// `OutsideDomain`: a point of the report part, which never teaches; a point with the wrong
    /// number of values or a value its input does not list; and a class out of range.
    pub fn add(&mut self, x: &[Rational], y: usize, role: Role) -> Result<(), Error> {
        if role == Role::Report {
            return Err(refuse(OBSERVED_FOLD, NO_TEACHING));
        }
        self.check(x, y, "the point")?;
        self.count(x, y, role)
    }

    /// Adds every point of the list, all of one role, in order: the same as adding them one by
    /// one. A point refused, named by its place in the list, leaves the fold as it was.
    pub fn add_all(&mut self, points: &[Point], role: Role) -> Result<(), Error> {
        if role == Role::Report {
            return Err(refuse(OBSERVED_FOLD, NO_TEACHING));
        }
        for (j, (x, y)) in points.iter().enumerate() {
            self.check(x, *y, &format!("point {j}"))?;
        }
        sum(self.seen, points.len() as u64, OBSERVED_FOLD)?;
        for (x, y) in points {
            self.count(x, *y, role)?;
        }
        Ok(())
    }

    /// Adds the points of two blocks, all of one role: `x` of shape `[n, inputs]`, a point a row,
    /// and `y` of shape `[n]`, their classes. The same as [`ObservedFold::add_all`] of those
    /// points, all or nothing; no list of points is made. Refused as `add_all` refuses, and with
    /// `OutsideDomain` for blocks of other shapes or a class that is not one of the classes.
    pub fn add_block(&mut self, x: &Block, y: &Block, role: Role) -> Result<(), Error> {
        if role == Role::Report {
            return Err(refuse(OBSERVED_FOLD, NO_TEACHING));
        }
        let (rows, ys) = x.points(y, Some(self.classes.len()), "class")?;
        for (j, (x, &y)) in rows.zip(&ys).enumerate() {
            self.check(&x, y, &format!("point {j}"))?;
        }
        sum(self.seen, ys.len() as u64, OBSERVED_FOLD)?;
        for (x, &y) in x.rows().zip(&ys) {
            self.count(&x, y, role)?;
        }
        Ok(())
    }

    /// Adds every point of `other`, a fold of the same domain, classes and policy: for the last
    /// w, the points of this fold's stream, then of `other`'s.
    ///
    /// Keeping the k commonest, the two are merged as Agarwal, Cormode, Huang, Phillips, Wei & Yi
    /// (2012, §2, Theorem 1) merge two Misra–Gries summaries. The counts are added; when more
    /// than k are then held, the (k + 1)-th largest is taken from every count, the ones not left
    /// positive are dropped, and `drops` grows by it. The totals add exactly, so the default stays
    /// exact. The merged fold keeps the bounds one pass keeps: a count is at most `drops` under
    /// its true count, an (input, class) seen more than seen / (k + 1) times holds a counter, and
    /// at most k are held. What it keeps may differ from one pass over both streams, and with the
    /// order of the merges, as the book allows; while nothing is dropped it is one pass.
    ///
    /// Refused with `OutsideDomain` for a fold declared otherwise, and with `Overflow` when the
    /// points seen pass `u64::MAX`; the fold is then left as it was.
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        if (&self.domain, &self.classes, self.keep) != (&other.domain, &other.classes, other.keep) {
            return Err(refuse(OBSERVED_FOLD, DECLARED));
        }
        let seen = sum(self.seen, other.seen, OBSERVED_FOLD)?;
        if let Keep::Commonest(k) = self.keep {
            return self.merge_commonest(other, k, seen);
        }
        if let Keep::Last(w) = self.keep {
            for (x, y) in &other.window {
                self.up(x, *y);
                self.totals[*y] += 1;
                self.window.push_back((x.clone(), *y));
                if self.window.len() > w {
                    if let Some((old, c)) = self.window.pop_front() {
                        self.down(&old, c);
                        self.totals[c] -= 1;
                    }
                }
            }
        } else {
            for (x, c) in &other.counts {
                for (y, n) in c {
                    *self
                        .counts
                        .entry(x.clone())
                        .or_default()
                        .entry(*y)
                        .or_default() += n;
                }
            }
            for (t, n) in self.totals.iter_mut().zip(&other.totals) {
                *t += n;
            }
            self.kept += other.kept;
        }
        self.seen = seen;
        Ok(())
    }

    /// The book's merge of two k-commonest folds (see [`ObservedFold::merge`]), `seen` their
    /// points together, already checked. Every sum is at most `seen`, so none overflows.
    fn merge_commonest(&mut self, other: &Self, k: usize, seen: u64) -> Result<(), Error> {
        let mut counts = self.counts.clone();
        for (x, c) in &other.counts {
            for (y, n) in c {
                *counts.entry(x.clone()).or_default().entry(*y).or_default() += n;
            }
        }
        let mut drops = sum(self.drops, other.drops, OBSERVED_FOLD)?;
        let mut held: usize = counts.values().map(BTreeMap::len).sum();
        if held > k {
            let mut values: Vec<u64> = counts.values().flat_map(|c| c.values().copied()).collect();
            let (_, &mut cut, _) = values.select_nth_unstable_by(k, |a, b| b.cmp(a));
            for c in counts.values_mut() {
                c.retain(|_, n| {
                    *n = n.saturating_sub(cut);
                    *n > 0
                });
            }
            counts.retain(|_, c| !c.is_empty());
            held = counts.values().map(BTreeMap::len).sum();
            drops = sum(drops, cut, OBSERVED_FOLD)?;
        }
        let kept = counts.values().flat_map(BTreeMap::values).sum();
        for (t, n) in self.totals.iter_mut().zip(&other.totals) {
            *t += n;
        }
        (self.counts, self.held, self.drops, self.kept, self.seen) =
            (counts, held, drops, kept, seen);
        Ok(())
    }

    /// The majority lookup of the points kept, compiled now. Refused with `OutsideDomain` when
    /// none is kept, or, keeping the k commonest, when none is seen; and as the rule compiler
    /// refuses a value that is not whole.
    pub fn result(&self) -> Result<Lookup, Error> {
        let none = match self.keep {
            Keep::Commonest(_) => self.seen == 0,
            _ => self.kept == 0,
        };
        if none {
            return Err(refuse(OBSERVED_FOLD, "there are no points"));
        }
        let all: BTreeMap<usize, u64> = self
            .totals
            .iter()
            .enumerate()
            .filter(|(_, n)| **n > 0)
            .map(|(c, n)| (c, *n))
            .collect();
        let m = majority(&self.domain, self.classes.len(), self.counts.iter(), &all)?;
        let of = if let Keep::Commonest(_) = self.keep {
            self.seen
        } else {
            self.kept
        };
        let whole = |n: u64| Rational::new(i128::from(n), i128::from(of));
        Ok(Lookup {
            rules: m.rules,
            default: m.default,
            reference: m.reference,
            ceiling: whole(m.best)?,
            slack: whole(of - self.kept)?,
            conflicts: m.conflicts,
        })
    }

    /// The points added.
    pub const fn seen(&self) -> u64 {
        self.seen
    }

    /// The points kept: the ones its counts hold.
    pub const fn kept(&self) -> u64 {
        self.kept
    }

    /// The policy it was made with.
    pub const fn keep(&self) -> &Keep {
        &self.keep
    }

    /// The fold as ledger fields: `record observed-fold`; `keep`; one `values` for each input;
    /// one `class` for each class; then, keeping the last w, one `item` for each point kept,
    /// oldest first, its values and its class, and otherwise one `count` for each input and
    /// class kept, in increasing order, its values, its class and its count, with `totals`, the
    /// count of each class over every point seen, and `drops`, for the k commonest; and `seen`.
    /// [`ObservedFold::read`] reads them back, and goes on as the fold would.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "observed-fold");
        out.extend(field("keep", &self.keep.to_string()));
        for values in &self.domain {
            out.extend(field("values", &joined(values)));
        }
        for c in &self.classes {
            out.extend(field("class", c));
        }
        if let Keep::Last(_) = self.keep {
            for (x, y) in &self.window {
                out.extend(field("item", &format!("{} {y}", joined(x))));
            }
        } else {
            for (x, c) in &self.counts {
                for (y, n) in c {
                    out.extend(field("count", &format!("{} {y} {n}", joined(x))));
                }
            }
        }
        if let Keep::Commonest(_) = self.keep {
            let totals: Vec<String> = self.totals.iter().map(u64::to_string).collect();
            out.extend(field("totals", &totals.join(" ")));
            out.extend(field("drops", &self.drops.to_string()));
        }
        out.extend(field("seen", &self.seen.to_string()));
        out
    }

    /// The SHA-256 of [`ObservedFold::bytes`], in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A fold read back from [`ObservedFold::bytes`]. Refused with `OutsideDomain`, naming the
    /// first field that does not read: what is not ledger fields, a field missing or out of
    /// place, a policy, value or count that does not read, a point off the domain or with a class
    /// out of range, in [`ObservedFold::add`]'s words, counts that do not hold together, and bytes
    /// that do not write back the same.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, OBSERVED_FOLD_BYTES)?;
        f.header("observed-fold")?;
        let keep = read_keep(&mut f)?;
        let mut domain = Vec::new();
        while let Some(v) = f.maybe("values") {
            domain.push(f.rationals("values", &v)?);
        }
        if domain.is_empty() {
            return Err(f.unread("a fold has at least one input"));
        }
        let mut classes = Vec::new();
        while let Some(c) = f.maybe("class") {
            classes.push(c);
        }
        let mut fold = Self::new(&domain, &classes, keep).map_err(|e| f.unread(reason(e)))?;
        let (name, extra) = if let Keep::Last(_) = keep {
            ("item", 1)
        } else {
            ("count", 2)
        };
        while let Some(v) = f.maybe(name) {
            let words: Vec<&str> = v.split(' ').collect();
            let unread = |why: String| f.unread(format!("`{name}` {v:?} does not read: {why}"));
            if words.len() != domain.len() + extra {
                return Err(unread(format!(
                    "it gives {} and the fold has {} and a class{}",
                    amount(words.len(), "value"),
                    amount(domain.len(), "input"),
                    if extra == 2 { " and a count" } else { "" }
                )));
            }
            let x = f.rationals(name, &words[..domain.len()].join(" "))?;
            let whole = |w: &str| match w.parse::<u64>() {
                Ok(n) if n.to_string() == w => Ok(n),
                _ => Err(unread(format!("{w:?} is not a whole number"))),
            };
            let y = usize::try_from(whole(words[domain.len()])?).map_err(|_| Error::Overflow {
                operation: OBSERVED_FOLD_BYTES,
            })?;
            fold.check(&x, y, "the point")
                .map_err(|e| unread(reason(e)))?;
            if extra == 1 {
                fold.window.push_back((x.clone(), y));
                fold.up(&x, y);
                fold.totals[y] += 1;
            } else {
                let n = whole(words[domain.len() + 1])?;
                if n == 0 {
                    return Err(unread("a count is at least 1".into()));
                }
                let c = fold.counts.entry(x).or_default().entry(y).or_default();
                *c = c.checked_add(n).ok_or(Error::Overflow {
                    operation: OBSERVED_FOLD_BYTES,
                })?;
                fold.held += 1;
                fold.kept = sum(fold.kept, n, OBSERVED_FOLD_BYTES)?;
                if !matches!(keep, Keep::Commonest(_)) {
                    fold.totals[y] += n;
                }
            }
        }
        if let Keep::Commonest(_) = keep {
            let v = f.take("totals")?;
            let totals: Option<Vec<u64>> = v
                .split(' ')
                .map(|w| w.parse::<u64>().ok().filter(|n| n.to_string() == w))
                .collect();
            match totals {
                Some(t) if t.len() == classes.len() => fold.totals = t,
                _ => {
                    return Err(f.unread(format!(
                        "`totals` is not one whole number for each class: {v:?}"
                    )))
                }
            }
            fold.drops = f.number("drops")?;
        }
        fold.seen = f.number("seen")?;
        f.end()?;
        let (seen, kept) = (fold.seen, fold.kept);
        let holds = match keep {
            Keep::All => kept == seen,
            Keep::Only(_) => kept <= seen,
            Keep::Last(w) => kept <= seen && (kept == w as u64 || kept == seen),
            Keep::Commonest(k) => {
                let total = fold.totals.iter().try_fold(0u64, |t, n| t.checked_add(*n));
                // One pass drops k + 1 points each time, so (k + 1) · drops = seen − kept; a merge
                // drops at least k + 1 for each it counts, so a merged fold may hold less.
                let dropped = fold.drops.checked_mul(k as u64 + 1);
                fold.held <= k
                    && kept <= seen
                    && total == Some(seen)
                    && dropped.is_some_and(|d| d <= seen - kept)
            }
        };
        if !holds {
            return Err(f.unread(format!(
                "it keeps {} of {seen} seen, keeping {keep}",
                amount(kept, "point")
            )));
        }
        f.written_back(&fold.bytes(), bytes)?;
        Ok(fold)
    }
}

/// A split whose report part was given from outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SplitGiven {
    /// Aim and select from the table, and report the part given, as given.
    pub split: Split,
    /// The inputs of the report part that the table also holds, in increasing order. They are
    /// reported, never refused: a report part given from outside may share inputs with the rest.
    pub shared: Vec<Vec<Rational>>,
}

/// Splits a table into aim and select, input by input as [`split`] does, and keeps `report`, a
/// part given from outside, apart as the report part.
///
/// - A table of fewer than `3 · minimum` points is not split: the whole table is aim and select.
/// - Otherwise each class in turn shuffles its inputs as [`split`] does, from the same stream
///   `data.split`. The first `⌊2n/3⌋` inputs go to aim and the rest to select, so aim is about
///   twice select, as in [`split`].
/// - The inputs the report part shares with the table are named in `shared`.
///
/// Refused: a `minimum` of 0; a curve's table, or a table with no classes; a report part with no
/// points, with a point off the table's domain or with a class out of range, or under `minimum`
/// points; and a split that would leave aim or select under `minimum` points.
pub fn split_given(
    table: &Table,
    report: &[Point],
    seed: Seed,
    minimum: usize,
) -> Result<SplitGiven, Error> {
    const OP: &str = "a split with a given report part";
    if minimum == 0 {
        return Err(refuse(OP, "the smallest part must hold at least one point"));
    }
    let Points::Classes(points) = &table.points else {
        return Err(refuse(
            OP,
            format!(
                "{} is a curve; a given report part holds classed points",
                table.name
            ),
        ));
    };
    if report.is_empty() {
        return Err(refuse(OP, "the given report part has no points"));
    }
    on_domain(
        &table.domain,
        table.classes.len(),
        report,
        "report point",
        OP,
    )?;
    if report.len() < minimum {
        return Err(refuse(
            OP,
            format!(
                "the report part holds {}, under the minimum of {minimum}",
                amount(report.len(), "point")
            ),
        ));
    }
    let held: std::collections::BTreeSet<&Vec<Rational>> = points.iter().map(|(x, _)| x).collect();
    let shared: std::collections::BTreeSet<&Vec<Rational>> = report
        .iter()
        .map(|(x, _)| x)
        .filter(|x| held.contains(x))
        .collect();
    let shared = shared.into_iter().cloned().collect();
    let given = Points::Classes(report.to_vec());
    let n = points.len();
    if n < minimum.saturating_mul(3) {
        return Ok(SplitGiven {
            split: Split {
                split: false,
                aim: table.points.clone(),
                select: table.points.clone(),
                report: given,
            },
            shared,
        });
    }
    let mut stream = seed.stream("data.split");
    let (mut aim, mut select) = (Vec::new(), Vec::new());
    for mut g in by_input(&table.points).into_values() {
        stream.shuffle(&mut g)?;
        let a = g.len() * 2 / 3;
        aim.extend(g[..a].iter().flatten());
        select.extend(g[a..].iter().flatten());
    }
    for (part, name) in [(&mut aim, "aim"), (&mut select, "select")] {
        if part.len() < minimum {
            return Err(refuse(
                OP,
                format!(
                    "the {name} part would hold {} points, under the minimum of {minimum}",
                    part.len()
                ),
            ));
        }
        part.sort_unstable();
    }
    Ok(SplitGiven {
        split: Split {
            split: true,
            aim: table.points.pick(&aim),
            select: table.points.pick(&select),
            report: given,
        },
        shared,
    })
}

// ---- Bytes: a table and its parts as ledger fields (DATA-TABLE-BYTES) ---------------------------

const TABLE_BYTES: &str = "a table read from bytes";
const SPLIT_BYTES: &str = "a split read from bytes";
const OBSERVED_BYTES: &str = "an observed table read from bytes";
const GIVEN_BYTES: &str = "a split with a given report part read from bytes";

/// A point as a field writes it: its values, then its answer, joined by spaces.
fn row(x: &[Rational], answer: &str) -> String {
    let mut out = joined(x);
    if !out.is_empty() {
        out.push(' ');
    }
    out.push_str(answer);
    out
}

/// What a part's answers are: `class` or `value`.
const fn answers(points: &Points) -> &'static str {
    match points {
        Points::Classes(_) => "class",
        Points::Values(_) => "value",
    }
}

fn put_rows(out: &mut Vec<u8>, points: &Points) {
    match points {
        Points::Classes(p) => {
            for (x, y) in p {
                out.extend(field("point", &row(x, &y.to_string())));
            }
        }
        Points::Values(p) => {
            for (x, y) in p {
                out.extend(field("point", &row(x, &y.to_string())));
            }
        }
    }
}

fn read_rows(f: &mut Fields, kind: &str) -> Result<Points, Error> {
    let (mut classes, mut values) = (Vec::new(), Vec::new());
    while let Some(text) = f.maybe("point") {
        let bad = || f.unread(format!("`point` is not values and an answer: {text:?}"));
        let (x, answer) = text.rsplit_once(' ').unwrap_or(("", text.as_str()));
        let x = f.rationals("point", x)?;
        if kind == "class" {
            classes.push((x, answer.parse::<usize>().map_err(|_| bad())?));
        } else {
            values.push((x, answer.parse::<Rational>().map_err(|_| bad())?));
        }
    }
    Ok(if kind == "class" {
        Points::Classes(classes)
    } else {
        Points::Values(values)
    })
}

fn read_answers(f: &mut Fields) -> Result<String, Error> {
    let kind = f.take("answers")?;
    if kind == "class" || kind == "value" {
        Ok(kind)
    } else {
        Err(f.unread(format!("`answers` is not class or value: {kind:?}")))
    }
}

fn put_inputs(
    out: &mut Vec<u8>,
    features: &[String],
    domain: &[Vec<Rational>],
    classes: &[String],
) {
    for (name, values) in features.iter().zip(domain) {
        out.extend(field("input", name));
        out.extend(field("values", &joined(values)));
    }
    for c in classes {
        out.extend(field("class", c));
    }
}

/// The names of the inputs, the values each takes, and the names of the classes.
type Inputs = (Vec<String>, Vec<Vec<Rational>>, Vec<String>);

/// The inputs, each its name and its values, then the classes.
fn read_inputs(f: &mut Fields) -> Result<Inputs, Error> {
    let (mut features, mut domain, mut classes) = (Vec::new(), Vec::new(), Vec::new());
    while let Some(name) = f.maybe("input") {
        let values = f.take("values")?;
        domain.push(f.rationals("values", &values)?);
        features.push(name);
    }
    if domain.is_empty() {
        return Err(f.unread("a table has at least one input"));
    }
    while let Some(c) = f.maybe("class") {
        classes.push(c);
    }
    Ok((features, domain, classes))
}

fn put_split(out: &mut Vec<u8>, split: &Split) {
    out.extend(field("split", truth(split.split)));
    out.extend(field("answers", answers(&split.aim)));
    for (name, part) in [
        ("aim", &split.aim),
        ("select", &split.select),
        ("report", &split.report),
    ] {
        out.extend(field("part", name));
        put_rows(out, part);
    }
}

fn read_split(f: &mut Fields) -> Result<Split, Error> {
    let split = f.truth("split")?;
    let kind = read_answers(f)?;
    let mut parts = Vec::with_capacity(3);
    for name in ["aim", "select", "report"] {
        let at = f.at();
        let v = f.take("part")?;
        if v != name {
            return Err(f.unread(format!(
                "field {at} is `part {v}` where `part {name}` belongs"
            )));
        }
        parts.push(read_rows(f, &kind)?);
    }
    let report = parts.pop().unwrap_or(Points::Classes(Vec::new()));
    let select = parts.pop().unwrap_or(Points::Classes(Vec::new()));
    let aim = parts.pop().unwrap_or(Points::Classes(Vec::new()));
    Ok(Split {
        split,
        aim,
        select,
        report,
    })
}

impl Table {
    /// The table as ledger fields, each `<name> SP <byte length> LF <value> LF`, in this order:
    /// `record table`; `name`; for each input, `input` with its name and `values` with the
    /// values it takes; one `class` for each class, none for a curve; `answers`, `class` or
    /// `value`; `rules`, the rule list's text with every comparison as written, or `-` when the
    /// table has none; one `point` for each point, its values and then its answer; and
    /// `reference`, the network in its grammar. Exact numbers are written `p/q` in lowest terms.
    /// [`Table::read`] reads the bytes back.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::make::data::{from_rule, Table};
    ///
    /// let d7 = from_rule("D7", None)?;
    /// let bytes = d7.bytes();
    /// assert!(bytes.starts_with(b"record 5\ntable\n"));
    /// assert_eq!(Table::read(&bytes)?, d7);
    /// assert_eq!(d7.digest().len(), 64);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "table");
        out.extend(field("name", &self.name));
        put_inputs(&mut out, &self.features, &self.domain, &self.classes);
        out.extend(field("answers", answers(&self.points)));
        let rules = match self.default {
            Some(d) => rules_text(&self.rules, d),
            None => "-".into(),
        };
        out.extend(field("rules", &rules));
        put_rows(&mut out, &self.points);
        out.extend(field(
            "reference",
            &render(&self.reference, TextLayout::Dense, Digits::Exact),
        ));
        out
    }

    /// The SHA-256 of [`Table::bytes`], in hex: the table's name in a record.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A table read back from [`Table::bytes`]: the same table, which writes the same bytes.
    ///
    /// Refused with `OutsideDomain`, naming the first field that does not read: bytes that are
    /// not ledger fields; a field missing or out of place; a number, a rule list or a network
    /// that does not read; no input; a point off the domain or with a class out of range, as
    /// [`from_points`] words it; a curve that names classes; a reference whose inputs or outputs
    /// are not the table's; and a table that does not write back to the same bytes.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, TABLE_BYTES)?;
        f.header("table")?;
        let name = f.take("name")?;
        let (features, domain, classes) = read_inputs(&mut f)?;
        let kind = read_answers(&mut f)?;
        let rules = f.take("rules")?;
        let points = read_rows(&mut f, &kind)?;
        let reference = f.network("reference")?;
        f.end()?;
        match &points {
            Points::Classes(p) => on_domain(&domain, classes.len(), p, "point", TABLE_BYTES)?,
            Points::Values(p) => {
                if !classes.is_empty() {
                    return Err(f.unread("a curve's table names no classes"));
                }
                let at: Vec<Point> = p.iter().map(|(x, _)| (x.clone(), 0)).collect();
                on_domain(&domain, 1, &at, "point", TABLE_BYTES)?;
            }
        }
        let (rules, default) = if rules == "-" {
            (Vec::new(), None)
        } else {
            let (r, d) = parse_rules(&rules, domain.len(), classes.len()).map_err(|_| {
                f.unread("`rules` is not a rule list of the table's inputs and classes")
            })?;
            (r, Some(d))
        };
        let w = reference.widths();
        let outputs = if classes.is_empty() { 1 } else { classes.len() };
        if w[0] != domain.len() || w[w.len() - 1] != outputs {
            return Err(f.unread(format!(
                "the reference has {} and {}; the table has {} and {}",
                amount(w[0], "input"),
                amount(w[w.len() - 1], "output"),
                amount(domain.len(), "input"),
                amount(outputs, "output")
            )));
        }
        let table = Self {
            name,
            features,
            classes,
            domain,
            rules,
            default,
            points,
            reference,
        };
        f.written_back(&table.bytes(), bytes)?;
        Ok(table)
    }
}

impl Split {
    /// The split as ledger fields: `record split`; `split`, `yes` or `no`; `answers`, `class`
    /// or `value`; then `part aim`, `part select` and `part report`, each followed by one `point`
    /// for each of its points, as [`Table::bytes`] writes them. [`Split::read`] reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "split");
        put_split(&mut out, self);
        out
    }

    /// The SHA-256 of [`Split::bytes`], in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A split read back from [`Split::bytes`]. Refused as [`Table::read`] refuses what does
    /// not read, a part out of its place, and a split that does not write back to the same bytes.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, SPLIT_BYTES)?;
        f.header("split")?;
        let split = read_split(&mut f)?;
        f.end()?;
        f.written_back(&split.bytes(), bytes)?;
        Ok(split)
    }
}

impl SplitGiven {
    /// The split as ledger fields: `record split-given`; one `shared` for each input the report
    /// part shares with the table, its values joined by spaces; then the split's fields, as
    /// [`Split::bytes`] writes them after its first. [`SplitGiven::read`] reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "split-given");
        for x in &self.shared {
            out.extend(field("shared", &joined(x)));
        }
        put_split(&mut out, &self.split);
        out
    }

    /// The SHA-256 of [`SplitGiven::bytes`], in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A split read back from [`SplitGiven::bytes`], refused as [`Split::read`] refuses.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, GIVEN_BYTES)?;
        f.header("split-given")?;
        let mut shared = Vec::new();
        while let Some(x) = f.maybe("shared") {
            shared.push(f.rationals("shared", &x)?);
        }
        let split = read_split(&mut f)?;
        f.end()?;
        let given = Self { split, shared };
        f.written_back(&given.bytes(), bytes)?;
        Ok(given)
    }
}

impl Observed {
    fn write(&self, features: &[String]) -> Vec<u8> {
        let t = &self.table;
        let mut out = field("record", "observed");
        put_inputs(&mut out, features, &t.domain, &t.classes);
        put_rows(&mut out, &t.points);
        out.extend(field("ceiling", &self.ceiling.to_string()));
        for x in &self.conflicts {
            out.extend(field("conflict", &joined(x)));
        }
        out
    }

    /// The observed table as ledger fields: `record observed`; for each input, `input` with its
    /// name and `values`; one `class` for each class; one `point` for each point as given, its
    /// values and then its class; `ceiling`; and one `conflict` for each input seen in more than
    /// one class. The rule list and the reference are what [`from_points`] makes of the points, so
    /// they are not written.
    ///
    /// The inputs are written with `features` when given, one name for each input, and with the
    /// table's own names otherwise, so names are written beside the table and [`from_points`]
    /// keeps its `x0, x1, …`. Refused with `OutsideDomain`: a number of names that is not the
    /// number of inputs.
    pub fn bytes(&self, features: Option<&[String]>) -> Result<Vec<u8>, Error> {
        let names = features.unwrap_or(&self.table.features);
        if names.len() != self.table.domain.len() {
            return Err(refuse(
                "an observed table's bytes",
                format!(
                    "the table has {}, and {} are given",
                    amount(self.table.domain.len(), "input"),
                    amount(names.len(), "name")
                ),
            ));
        }
        Ok(self.write(names))
    }

    /// The SHA-256 of the bytes written with the table's own names, in hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.write(&self.table.features)))
    }

    /// An observed table read back from [`Observed::bytes`], with the names written there. The
    /// points are read into [`from_points`], so its checks run on them in its own words, and the
    /// ceiling and conflicts it finds must be the ones written. Refused also as [`Table::read`]
    /// refuses what does not read, and when the table does not write back to the same bytes.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, OBSERVED_BYTES)?;
        f.header("observed")?;
        let (features, domain, classes) = read_inputs(&mut f)?;
        let Points::Classes(points) = read_rows(&mut f, "class")? else {
            return Err(f.unread("an observed table's points have classes"));
        };
        f.rational("ceiling")?;
        while let Some(x) = f.maybe("conflict") {
            f.rationals("conflict", &x)?;
        }
        f.end()?;
        let mut observed = from_points(&domain, &classes, &points)?;
        observed.table.features = features;
        f.written_back(&observed.write(&observed.table.features), bytes)?;
        Ok(observed)
    }
}

// ---------------------------------------------------------------------------------------------
// Naive Bayes over term counts (DATA-NAIVE-BAYES), after McCallum & Nigam (1998): the
// multinomial event model, counted as a fold and compiled to a one-layer network.
//
// **Documents arrive as term indices**, each index once for each time its term occurs, as in
// `measure::rank`. The vocabulary is the indices `0 .. terms`; which words are terms and how a
// word finds its index is the caller's (`ground::lex`). A token whose index lies outside the
// vocabulary is counted aside when it is added ([`NaiveBayesFold::outside`]), and a score leaves
// it out.
//
// **The model** is McCallum & Nigam's multinomial one with labelled documents, so each
// `P(c | d_i)` of their equations is 0 or 1. Their equation 4 gives the class prior and their
// equation 6 the word estimate with the Laplacean prior:
//
// ```text
// θ_c     = D_c / D
// θ_{t|c} = (1 + N_ct) / (|V| + N_c)
// ```
//
// where `D_c` counts the documents of class `c` and `D` all of them, `N_ct` the occurrences of
// term `t` in class `c`'s documents, `N_c` all their occurrences in the vocabulary, and `|V|` the
// vocabulary's size. By their equation 7 a document goes to the class of the largest posterior;
// its length and multinomial coefficient are the same for every class, so the class of the
// largest `log θ_c + Σ_t N_t log θ_{t|c}`, with `N_t` the document's count of term `t`.
// ---------------------------------------------------------------------------------------------
const BAYES: &str = "naive Bayes";

fn bayes_overflow() -> Error {
    Error::Overflow { operation: BAYES }
}

/// The counts of multinomial naive Bayes (DATA-NAIVE-BAYES), a fold: labelled documents are added
/// one at a time, and two folds of the same vocabulary and classes merge into the fold of all
/// their documents, so any order of the same documents gives the same fold. Its memory is in the
/// distinct pairs of a class and a term seen in it.
///
/// [`NaiveBayesFold::scores`] scores a document for every class at `2^f`, and
/// [`NaiveBayesFold::network`] compiles the same scores into a one-layer network, read by
/// `ground::net::decide`.
///
/// # Example
///
/// ```
/// use fastwsp::make::data::NaiveBayesFold;
///
/// // 3 terms, 2 classes; a document is its list of term indices.
/// let mut a = NaiveBayesFold::new(3, 2)?;
/// a.add(&[0, 0, 1], 0)?;
/// let mut b = NaiveBayesFold::new(3, 2)?;
/// b.add(&[2, 2, 1], 1)?;
/// a.merge(&b)?;
/// assert_eq!(a.count(0, 0), 2);
/// assert_eq!(a.documents(), [1, 1]);
/// let scores = a.scores(&[0, 0], 16)?;
/// assert!(scores[0] > scores[1]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct NaiveBayesFold {
    terms: usize,
    documents: Vec<u64>,
    tokens: Vec<u64>,
    counts: BTreeMap<(usize, usize), u64>,
    outside: u64,
}

/// A document's counts: each term of the vocabulary it holds, with its count, inserted one token
/// at a time so the memory is in its distinct terms; then the tokens in the vocabulary and the
/// tokens outside it.
fn bayes_counts(document: &[usize], terms: usize) -> (BTreeMap<usize, u64>, u64, u64) {
    let mut counts: BTreeMap<usize, u64> = BTreeMap::new();
    let (mut known, mut outside) = (0u64, 0u64);
    for &t in document {
        if t < terms {
            *counts.entry(t).or_insert(0) += 1;
            known += 1;
        } else {
            outside += 1;
        }
    }
    (counts, known, outside)
}

impl NaiveBayesFold {
    /// The empty fold over a vocabulary of `terms` terms (`|V|`) and `classes` classes. Refused
    /// with [`Error::OutsideDomain`] where either is 0.
    pub fn new(terms: usize, classes: usize) -> Result<Self, Error> {
        if terms == 0 {
            return Err(refuse(BAYES, "a vocabulary of no terms"));
        }
        if classes == 0 {
            return Err(refuse(BAYES, "no classes"));
        }
        Ok(Self {
            terms,
            documents: vec![0; classes],
            tokens: vec![0; classes],
            counts: BTreeMap::new(),
            outside: 0,
        })
    }

    /// Add a document of class `class`, given as its term indices. Refused with
    /// [`Error::OutsideDomain`] where the class is not one of the fold's, and with
    /// [`Error::Overflow`] where a count leaves `u64`; then the fold is unchanged.
    pub fn add(&mut self, document: &[usize], class: usize) -> Result<(), Error> {
        let classes = self.documents.len();
        if class >= classes {
            return Err(refuse(
                BAYES,
                format!(
                    "class {class}; the fold has {classes} class{}",
                    if classes == 1 { "" } else { "es" }
                ),
            ));
        }
        let (counts, known, outside) = bayes_counts(document, self.terms);
        let documents = self.documents[class]
            .checked_add(1)
            .ok_or_else(bayes_overflow)?;
        let tokens = self.tokens[class]
            .checked_add(known)
            .ok_or_else(bayes_overflow)?;
        let outside = self
            .outside
            .checked_add(outside)
            .ok_or_else(bayes_overflow)?;
        for (t, k) in &counts {
            let have = self.counts.get(&(class, *t)).copied().unwrap_or(0);
            have.checked_add(*k).ok_or_else(bayes_overflow)?;
        }
        for (t, k) in counts {
            *self.counts.entry((class, t)).or_insert(0) += k;
        }
        self.documents[class] = documents;
        self.tokens[class] = tokens;
        self.outside = outside;
        Ok(())
    }

    /// Merge another fold into this one: the fold of both's documents. Refused with
    /// [`Error::OutsideDomain`] where the two differ in vocabulary or classes, and with
    /// [`Error::Overflow`] where a count leaves `u64`; then this one is unchanged.
    pub fn merge(&mut self, other: &NaiveBayesFold) -> Result<(), Error> {
        if other.terms != self.terms || other.documents.len() != self.documents.len() {
            let kinds = |n: usize| format!("{n} class{}", if n == 1 { "" } else { "es" });
            return Err(refuse(
                BAYES,
                format!(
                    "a fold of {} and {} merged into one of {} and {}",
                    amount(other.terms, "term"),
                    kinds(other.documents.len()),
                    amount(self.terms, "term"),
                    kinds(self.documents.len())
                ),
            ));
        }
        let summed = |a: &[u64], b: &[u64]| -> Result<Vec<u64>, Error> {
            a.iter()
                .zip(b)
                .map(|(x, y)| x.checked_add(*y).ok_or_else(bayes_overflow))
                .collect()
        };
        let documents = summed(&self.documents, &other.documents)?;
        let tokens = summed(&self.tokens, &other.tokens)?;
        let outside = self
            .outside
            .checked_add(other.outside)
            .ok_or_else(bayes_overflow)?;
        for (key, k) in &other.counts {
            let have = self.counts.get(key).copied().unwrap_or(0);
            have.checked_add(*k).ok_or_else(bayes_overflow)?;
        }
        for (key, k) in &other.counts {
            *self.counts.entry(*key).or_insert(0) += k;
        }
        (self.documents, self.tokens, self.outside) = (documents, tokens, outside);
        Ok(())
    }

    /// The vocabulary's size, `|V|`.
    pub fn terms(&self) -> usize {
        self.terms
    }

    /// The number of classes.
    pub fn classes(&self) -> usize {
        self.documents.len()
    }

    /// The number of documents of each class, `D_c`.
    pub fn documents(&self) -> &[u64] {
        &self.documents
    }

    /// The number of tokens in the vocabulary in each class's documents, `N_c`.
    pub fn tokens(&self) -> &[u64] {
        &self.tokens
    }

    /// The occurrences of `term` in the documents of `class`, `N_ct`; 0 for a class or term
    /// outside the fold.
    pub fn count(&self, class: usize, term: usize) -> u64 {
        self.counts.get(&(class, term)).copied().unwrap_or(0)
    }

    /// The number of tokens added whose index lay outside the vocabulary.
    pub fn outside(&self) -> u64 {
        self.outside
    }

    /// The number of distinct pairs of a class and a term seen in it: what the fold's memory is
    /// in.
    pub fn distinct(&self) -> usize {
        self.counts.len()
    }

    /// The class priors and the checks every score needs: refused where `frac_bits` passes
    /// [`LOG2_FRAC_BITS`], the fold holds no documents, or a class holds none.
    fn priors(&self, frac_bits: u32) -> Result<Vec<i128>, Error> {
        if frac_bits > LOG2_FRAC_BITS {
            return Err(refuse(
                BAYES,
                format!("{frac_bits} binary places; at most {LOG2_FRAC_BITS}"),
            ));
        }
        let mut all: i128 = 0;
        for d in &self.documents {
            all += i128::from(*d);
        }
        if all == 0 {
            return Err(refuse(BAYES, "a fold of no documents"));
        }
        let mut priors = Vec::with_capacity(self.documents.len());
        for (c, d) in self.documents.iter().enumerate() {
            if *d == 0 {
                return Err(refuse(
                    BAYES,
                    format!("class {c} has no documents, so its prior is 0 and has no logarithm"),
                ));
            }
            priors.push(log2_fixed(&Rational::new(i128::from(*d), all)?, frac_bits)?);
        }
        Ok(priors)
    }

    /// `log2_fixed((1 + N_ct) / (|V| + N_c), f)`, the weight of term `t` in class `c`.
    fn weight(&self, class: usize, count: u64, frac_bits: u32) -> Result<i128, Error> {
        let size = i128::try_from(self.terms).map_err(|_| bayes_overflow())?;
        let estimate = Rational::new(1 + i128::from(count), size + i128::from(self.tokens[class]))?;
        log2_fixed(&estimate, frac_bits)
    }

    /// The score of `document`, given as its term indices, for each class, at `2^frac_bits`:
    ///
    /// ```text
    /// S_c = log2_fixed(D_c / D, f) + Σ_t N_t · log2_fixed((1 + N_ct) / (|V| + N_c), f)
    /// ```
    ///
    /// over the terms of the vocabulary the document holds, `N_t` times each. A token outside the
    /// vocabulary adds nothing, as it has no input in [`NaiveBayesFold::network`], which gives the
    /// same scores.
    ///
    /// **What the floors keep.** With `R_c` the real `log₂θ_c + Σ_t N_t log₂θ_{t|c}` at `2^f`,
    /// [`log2_fixed`] is within 2 units below each logarithm, so for a document of `n` tokens in
    /// the vocabulary `S_c` lies in `(R_c − 2(1 + n), R_c]`. So where one class's score leads
    /// another's by at least `2(1 + n)`, its real posterior is the larger, in any base of
    /// logarithm. A lead under that leaves the real order undecided, so the largest score is naive
    /// Bayes's choice only where it leads every other by `2(1 + n)`. For a fold of two classes or
    /// more, `decide_or_abstain` on the network in exact mode with the margin `2n + 1` answers only
    /// such a class: the exact posterior's largest, or an abstention.
    ///
    /// Refused with [`Error::OutsideDomain`] where `frac_bits` passes [`LOG2_FRAC_BITS`], the fold
    /// holds no documents, or a class holds none, whose prior 0 has no logarithm; and with
    /// [`Error::Overflow`] where a score leaves `i128`.
    pub fn scores(&self, document: &[usize], frac_bits: u32) -> Result<Vec<i128>, Error> {
        let mut scores = self.priors(frac_bits)?;
        let (counts, _, _) = bayes_counts(document, self.terms);
        for (c, score) in scores.iter_mut().enumerate() {
            for (t, k) in &counts {
                let w = self.weight(c, self.count(c, *t), frac_bits)?;
                let add = w.checked_mul(i128::from(*k)).ok_or_else(bayes_overflow)?;
                *score = score.checked_add(add).ok_or_else(bayes_overflow)?;
            }
        }
        Ok(scores)
    }

    /// The fold compiled into a one-layer linear network, `L1`, of `|V|` inputs, the document's
    /// count of each term, and one output a class: weight `log2_fixed((1 + N_ct) / (|V| + N_c),
    /// f)` from term `t` to class `c`, and bias `log2_fixed(D_c / D, f)`. Its outputs at a
    /// document's counts are [`NaiveBayesFold::scores`], so `decide`, ties to the lowest index,
    /// chooses by the scores: naive Bayes's choice wherever the largest leads every other by
    /// `2(1 + n)`. It holds `classes × |V|` weights; the fold holds only the pairs it has seen.
    /// Refused as [`NaiveBayesFold::scores`] is, and with [`Error::Overflow`] where `classes × |V|`
    /// leaves `usize`.
    pub fn network(&self, frac_bits: u32) -> Result<Network<Rational>, Error> {
        let priors = self.priors(frac_bits)?;
        let classes = self.documents.len();
        let places = classes.checked_mul(self.terms).ok_or_else(bayes_overflow)?;
        let mut w = Vec::with_capacity(places);
        for c in 0..classes {
            // The weight of a term the class never saw, the same for all of them.
            let unseen = Rational::integer(self.weight(c, 0, frac_bits)?);
            let mut seen = self.counts.range((c, 0)..(c + 1, 0)).peekable();
            for t in 0..self.terms {
                match seen.peek() {
                    Some(((_, s), k)) if *s == t => {
                        w.push(Rational::integer(self.weight(c, **k, frac_bits)?));
                        seen.next();
                    }
                    _ => w.push(unseen),
                }
            }
        }
        let b = priors.into_iter().map(Rational::integer).collect();
        let layer = Layer::new("L1", classes, self.terms, w, b, Act::Linear)?;
        Network::new(vec![layer])
    }
}

// ---------------------------------------------------------------------------------------------
// The fewest words that prove naive Bayes's leading class past given odds (DATA-BAYES-PREFIX).
//
// The stopping rule of the sequential probability ratio test, read on the posterior odds of a
// naive Bayes fold: after each word of a document the leading class is held against every other,
// and the reading stops at the first word after which the leader's lower end, less the
// runner-up's upper end, reaches a bar. Each score `S_c` is a sum of `log2_fixed` values at `2^f`,
// so the real `R_c` lies in `[S_c, S_c + 2(1 + m))` for `m` tokens of the vocabulary; a lead of
// `bar = log2_fixed(odds, f) + slack` beyond that width proves `P_leader > odds · P_c` for every
// other class `c`, the `P` being the numerators of McCallum & Nigam's equation 7.
// ---------------------------------------------------------------------------------------------
const PREFIX: &str = "a naive Bayes prefix";

/// The most classes a fold may have for [`bayes_prefix`] and [`verify_bayes_prefix`].
pub const BAYES_PREFIX_MAX_CLASSES: usize = 1 << 16;

/// The most words of a document times classes of the fold that [`bayes_prefix`] and
/// [`verify_bayes_prefix`] read.
pub const BAYES_PREFIX_MAX_WORK: u64 = 1 << 24;

/// The largest size of the bar or of a score a [`BayesPrefix`] holds: `2^100`.
const PREFIX_BOUND: i128 = 1 << 100;

fn prefix_overflow() -> Error {
    Error::Overflow { operation: PREFIX }
}

/// The least prefix of a document that proves naive Bayes's leading class past given odds, or
/// that no prefix does (DATA-BAYES-PREFIX): what [`bayes_prefix`] returns and
/// [`verify_bayes_prefix`] checks.
///
/// At position `at()` (the prefix where there is one, else the whole document) it names the
/// leading class and the best of the others, with the lower end of each one's score; each
/// enclosure is `[score, score + width())`, so `proved_lead() >= bar()` shows the clearing by one
/// subtraction. Fields are read by their readers; [`BayesPrefix::new`] builds one from its fields.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::data::{bayes_prefix, verify_bayes_prefix, NaiveBayesFold};
///
/// // 4 terms, 2 classes: class 0 holds term 0 three times, class 1 term 2.
/// let mut fold = NaiveBayesFold::new(4, 2)?;
/// fold.add(&[0, 0, 0, 1], 0)?;
/// fold.add(&[2, 2, 2, 3], 1)?;
/// let odds = Rational::integer(8);
/// let p = bayes_prefix(&fold, &[0, 0, 0, 0], &odds, 16)?;
/// assert_eq!(p.words(), Some(2)); // two words prove class 0 past odds of 8
/// assert_eq!((p.leader(), p.runner_up()), (0, 1));
/// assert!(p.proved_lead() >= p.bar());
/// assert!(verify_bayes_prefix(&fold, &[0, 0, 0, 0], &p)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct BayesPrefix {
    odds: Rational,
    frac_bits: u32,
    bar: i128,
    total: usize,
    words: Option<usize>,
    known: usize,
    leader: usize,
    runner_up: usize,
    leader_score: i128,
    runner_up_score: i128,
}

impl BayesPrefix {
    /// A value from its fields, in the order of its text. Refused with [`Error::OutsideDomain`]
    /// where the odds are below 1, `frac_bits` passes [`LOG2_FRAC_BITS`], `bar` is negative or
    /// past `2^100`, `total` passes [`BAYES_PREFIX_MAX_WORK`], `words` passes `total`, `known`
    /// passes `at()`, the leader is the runner-up, a score lies outside `-2^100 ..= 2^100`, the
    /// leader's score is below the runner-up's, or the two are equal and the leader is the higher
    /// class.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        odds: Rational,
        frac_bits: u32,
        bar: i128,
        total: usize,
        words: Option<usize>,
        known: usize,
        leader: usize,
        runner_up: usize,
        leader_score: i128,
        runner_up_score: i128,
    ) -> Result<Self, Error> {
        if odds < Rational::ONE {
            return Err(refuse(PREFIX, format!("odds of {odds}; at least 1")));
        }
        if frac_bits > LOG2_FRAC_BITS {
            return Err(refuse(
                PREFIX,
                format!("{frac_bits} binary places; at most {LOG2_FRAC_BITS}"),
            ));
        }
        if !(0..=PREFIX_BOUND).contains(&bar) {
            return Err(refuse(PREFIX, format!("a bar of {bar}; 0 to 2^100")));
        }
        if u64::try_from(total).map_or(true, |t| t > BAYES_PREFIX_MAX_WORK) {
            return Err(refuse(
                PREFIX,
                format!("{total} words; at most {BAYES_PREFIX_MAX_WORK}"),
            ));
        }
        if let Some(n) = words {
            if n > total {
                return Err(refuse(
                    PREFIX,
                    format!("a prefix of {n} words in a document of {total}"),
                ));
            }
        }
        let at = words.unwrap_or(total);
        if known > at {
            return Err(refuse(
                PREFIX,
                format!("{known} tokens of the vocabulary among {at} words"),
            ));
        }
        if leader == runner_up {
            return Err(refuse(
                PREFIX,
                format!("class {leader} both the leader and the runner-up"),
            ));
        }
        for score in [leader_score, runner_up_score] {
            if !(-PREFIX_BOUND..=PREFIX_BOUND).contains(&score) {
                return Err(refuse(
                    PREFIX,
                    format!("a score of {score}; -2^100 to 2^100"),
                ));
            }
        }
        if leader_score < runner_up_score || (leader_score == runner_up_score && leader > runner_up)
        {
            return Err(refuse(
                PREFIX,
                format!(
                    "class {leader} at {leader_score} leading class {runner_up} at {runner_up_score}"
                ),
            ));
        }
        Ok(Self {
            odds,
            frac_bits,
            bar,
            total,
            words,
            known,
            leader,
            runner_up,
            leader_score,
            runner_up_score,
        })
    }

    /// The odds asked for, at least 1.
    pub fn odds(&self) -> &Rational {
        &self.odds
    }

    /// `f`: a unit is `2^-f` of a bit.
    pub fn frac_bits(&self) -> u32 {
        self.frac_bits
    }

    /// The odds as a lead in units: `log2_fixed(odds, f)`, plus 2 where the odds are not a whole
    /// power of two.
    pub fn bar(&self) -> i128 {
        self.bar
    }

    /// The words of the document: all of them were read.
    pub fn total(&self) -> usize {
        self.total
    }

    /// The least prefix that clears, from 0 to `total()`; `None` where no prefix does.
    pub fn words(&self) -> Option<usize> {
        self.words
    }

    /// The tokens inside the vocabulary among the first `at()` words.
    pub fn known(&self) -> usize {
        self.known
    }

    /// The leading class after `at()` words: the lowest class of the largest score.
    pub fn leader(&self) -> usize {
        self.leader
    }

    /// The best of the other classes there, the lowest on a tie.
    pub fn runner_up(&self) -> usize {
        self.runner_up
    }

    /// The lower end of the leader's enclosure, in units.
    pub fn leader_score(&self) -> i128 {
        self.leader_score
    }

    /// The lower end of the runner-up's enclosure, in units.
    pub fn runner_up_score(&self) -> i128 {
        self.runner_up_score
    }

    /// `words()` where it is given, else `total()`.
    pub fn at(&self) -> usize {
        self.words.unwrap_or(self.total)
    }

    /// `2(1 + known())`: each enclosure is `[score, score + width())`.
    pub fn width(&self) -> i128 {
        // `known` is at most 2^24 by the constructor, so this cannot overflow.
        2 * (1 + self.known as i128)
    }

    /// `leader_score() - runner_up_score() - width()`, the lead proved for the real scores.
    pub fn proved_lead(&self) -> i128 {
        self.leader_score - self.runner_up_score - self.width()
    }

    /// Its text, in the one canonical form: the word `bayes-prefix`, then one line a field.
    pub fn text(&self) -> String {
        let words = match self.words {
            Some(n) => n.to_string(),
            None => "none".to_string(),
        };
        format!(
            "bayes-prefix\nodds {}\nplaces {}\nbar {}\ntotal {}\nwords {}\nknown {}\nleader {}\nrunner-up {}\nleader-score {}\nrunner-up-score {}\n",
            self.odds,
            self.frac_bits,
            self.bar,
            self.total,
            words,
            self.known,
            self.leader,
            self.runner_up,
            self.leader_score,
            self.runner_up_score
        )
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// Refusals 3 to 6 of [`bayes_prefix`]: a fold of one class or of more than
/// [`BAYES_PREFIX_MAX_CLASSES`], a document past [`BAYES_PREFIX_MAX_WORK`] words times classes, a
/// fold of no documents or a class of none. The checker forms its own.
fn prefix_admit(fold: &NaiveBayesFold, document: &[usize]) -> Result<(), Error> {
    let classes = fold.classes();
    if classes < 2 {
        return Err(refuse(PREFIX, "a fold of one class: nothing to lead"));
    }
    // Here a fold has two classes or more, and a document past the cap more than 256 words.
    if classes > BAYES_PREFIX_MAX_CLASSES {
        return Err(refuse(
            PREFIX,
            format!("{classes} classes; at most {BAYES_PREFIX_MAX_CLASSES}"),
        ));
    }
    if (document.len() as u128) * (classes as u128) > u128::from(BAYES_PREFIX_MAX_WORK) {
        return Err(refuse(
            PREFIX,
            format!(
                "{} words times {classes} classes; at most {BAYES_PREFIX_MAX_WORK}",
                document.len()
            ),
        ));
    }
    if fold.documents().iter().all(|d| *d == 0) {
        return Err(refuse(PREFIX, "a fold of no documents"));
    }
    if let Some(c) = fold.documents().iter().position(|d| *d == 0) {
        return Err(refuse(
            PREFIX,
            format!("class {c} has no documents, so its prior is 0 and has no logarithm"),
        ));
    }
    Ok(())
}

/// The least prefix of `document` that proves naive Bayes's leading class past `odds`, or that
/// none does (DATA-BAYES-PREFIX).
///
/// After each word `j`, from 0, the scores `S_c(j)` of [`NaiveBayesFold::scores`] on the first
/// `j` words are held: the leader is the lowest class of the largest, the runner-up the lowest of
/// the largest of the rest, and with `m` the tokens of the vocabulary among them the position
/// clears where `S_leader - S_runner_up - 2(1 + m) >= bar`, `bar` being `log2_fixed(odds, f)`, plus
/// 2 where the odds are not a whole power of two. Clearing proves the leader's real posterior above
/// `odds` times every other class's, so above `odds / (odds + K - 1)` for `K` classes. The value
/// gives the least position that clears, or none and the scores after the whole document. A token
/// outside the vocabulary counts as a word and moves no score. No error probability is claimed:
/// the odds are a bar on the model's own posterior.
///
/// Refused with [`Error::OutsideDomain`] where `frac_bits` passes [`LOG2_FRAC_BITS`], the odds
/// are below 1, the fold has one class or more than [`BAYES_PREFIX_MAX_CLASSES`], the words times
/// the classes pass [`BAYES_PREFIX_MAX_WORK`], or the fold holds no documents or a class holds
/// none; checked in that order.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::data::{bayes_prefix, NaiveBayesFold};
///
/// let mut fold = NaiveBayesFold::new(3, 2)?;
/// fold.add(&[0, 0, 1], 0)?;
/// fold.add(&[2, 2, 1], 1)?;
/// let p = bayes_prefix(&fold, &[0, 0, 0, 0], &Rational::integer(19), 16)?;
/// assert_eq!(p.words(), Some(3));
/// // No prefix of a document of term 1 alone leads, at any odds.
/// let none = bayes_prefix(&fold, &[1, 1, 1, 1], &Rational::ONE, 16)?;
/// assert_eq!(none.words(), None);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn bayes_prefix(
    fold: &NaiveBayesFold,
    document: &[usize],
    odds: &Rational,
    frac_bits: u32,
) -> Result<BayesPrefix, Error> {
    if frac_bits > LOG2_FRAC_BITS {
        return Err(refuse(
            PREFIX,
            format!("{frac_bits} binary places; at most {LOG2_FRAC_BITS}"),
        ));
    }
    if *odds < Rational::ONE {
        return Err(refuse(PREFIX, format!("odds of {odds}; at least 1")));
    }
    prefix_admit(fold, document)?;
    let power = odds.is_integer() && (odds.numerator() as u128).is_power_of_two();
    let bar = log2_fixed(odds, frac_bits)?
        .checked_add(if power { 0 } else { 2 })
        .ok_or_else(prefix_overflow)?;
    let mut scores = fold.priors(frac_bits)?;
    // The weight of a term a class never saw, the same for all of them.
    let unseen = (0..fold.classes())
        .map(|c| fold.weight(c, 0, frac_bits))
        .collect::<Result<Vec<i128>, Error>>()?;
    let (mut known, mut j) = (0usize, 0usize);
    let (leader, runner_up, clears) = loop {
        let (mut a, mut b) = (0usize, usize::MAX);
        for c in 1..scores.len() {
            if scores[c] > scores[a] {
                a = c;
            }
        }
        for c in 0..scores.len() {
            if c != a && (b == usize::MAX || scores[c] > scores[b]) {
                b = c;
            }
        }
        let width = 2 * (1 + known as i128);
        let lead = scores[a]
            .checked_sub(scores[b])
            .and_then(|l| l.checked_sub(width))
            .ok_or_else(prefix_overflow)?;
        if lead >= bar || j == document.len() {
            break (a, b, lead >= bar);
        }
        let t = document[j];
        if t < fold.terms() {
            for (c, score) in scores.iter_mut().enumerate() {
                let n = fold.count(c, t);
                let w = if n == 0 {
                    unseen[c]
                } else {
                    fold.weight(c, n, frac_bits)?
                };
                *score = score.checked_add(w).ok_or_else(prefix_overflow)?;
            }
            known += 1;
        }
        j += 1;
    };
    BayesPrefix::new(
        *odds,
        frac_bits,
        bar,
        document.len(),
        clears.then_some(j),
        known,
        leader,
        runner_up,
        scores[leader],
        scores[runner_up],
    )
}

/// The reasons `prefix` is not exactly [`bayes_prefix`]'s answer on `fold` and `document` at its
/// own odds and places; empty where it is (DATA-BAYES-PREFIX).
///
/// It reads the fold through its counts alone and forms every score again from the first word,
/// with exact fractions and [`log2_fixed`]: no position below `at()` clears; at `at()` the tokens
/// of the vocabulary, the leader, the runner-up and both scores are the value's, and the position
/// clears exactly where `words()` is given. It calls neither [`bayes_prefix`] nor
/// [`NaiveBayesFold::scores`]. A caller who asked for given odds and places also compares
/// `odds()` and `frac_bits()` with them.
///
/// Refused as [`bayes_prefix`] is on the fold and the document (one class or too many, too many
/// words, no documents or a class of none); anything else it finds is a reason.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::data::{bayes_prefix, verify_bayes_prefix, BayesPrefix, NaiveBayesFold};
///
/// let mut fold = NaiveBayesFold::new(3, 2)?;
/// fold.add(&[0, 0, 1], 0)?;
/// fold.add(&[2, 2, 1], 1)?;
/// let p = bayes_prefix(&fold, &[0, 0, 0, 0], &Rational::integer(19), 16)?;
/// assert!(verify_bayes_prefix(&fold, &[0, 0, 0, 0], &p)?.is_empty());
/// // The same value claiming one word fewer is refused with a reason.
/// let forged = BayesPrefix::new(*p.odds(), 16, p.bar(), 4, Some(2), 2, 0, 1,
///     p.leader_score(), p.runner_up_score())?;
/// assert!(!verify_bayes_prefix(&fold, &[0, 0, 0, 0], &forged)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_bayes_prefix(
    fold: &NaiveBayesFold,
    document: &[usize],
    prefix: &BayesPrefix,
) -> Result<Vec<String>, Error> {
    let (k, f, v, at) = (fold.classes(), prefix.frac_bits, fold.terms(), prefix.at());
    let work = (document.len() as u128) * (k as u128);
    let refused = match fold.documents().iter().position(|d| *d == 0) {
        _ if k < 2 => Some("a fold of one class: nothing to lead".to_string()),
        _ if k > BAYES_PREFIX_MAX_CLASSES => Some(format!("{k} classes; at most 65536")),
        _ if work > u128::from(BAYES_PREFIX_MAX_WORK) => Some(format!("{work} word-classes")),
        _ if fold.documents().iter().all(|d| *d == 0) => Some("a fold of no documents".into()),
        empty => empty.map(|c| format!("class {c} has no documents")),
    };
    if let Some(reason) = refused {
        return Err(refuse(PREFIX, reason));
    }
    let overflow = || Error::Overflow { operation: PREFIX };
    let odds = &prefix.odds;
    let whole = odds.is_integer() && (odds.numerator() as u128).is_power_of_two();
    let bar = log2_fixed(odds, f).map(|l| l.checked_add(if whole { 0 } else { 2 }));
    let (a, b, n) = (prefix.leader, prefix.runner_up, document.len());
    let mut reasons = Vec::new();
    if prefix.total != n {
        reasons.push(format!("{} words read of {n}", prefix.total));
    }
    if a.max(b) >= k {
        reasons.push(format!("classes {a} and {b} are not both of {k}"));
    }
    if bar != Ok(Some(prefix.bar)) {
        let given = bar.ok().flatten().map_or("none".into(), |l| l.to_string());
        reasons.push(format!(
            "a bar of {}, where the odds give {given}",
            prefix.bar
        ));
    }
    if !reasons.is_empty() {
        return Ok(reasons);
    }
    let all: i128 = fold.documents().iter().map(|d| i128::from(*d)).sum();
    let size = i128::try_from(v).map_err(|_| overflow())?;
    let mut s = Vec::with_capacity(k);
    for d in fold.documents() {
        s.push(log2_fixed(&Rational::new(i128::from(*d), all)?, f)?);
    }
    let mut m = 0usize;
    for j in 0..=at {
        let a = (0..k).fold(0, |a, c| if s[c] > s[a] { c } else { a });
        let rest = (0..k).filter(|c| *c != a);
        let b = rest
            .reduce(|b, c| if s[c] > s[b] { c } else { b })
            .unwrap_or(0);
        let width = 2 * (1 + m as i128);
        let lead = s[a].checked_sub(s[b]).and_then(|l| l.checked_sub(width));
        let clears = lead.ok_or_else(overflow)? >= prefix.bar;
        if j < at && clears {
            reasons.push(format!("position {j}, below {at}, already clears"));
            return Ok(reasons);
        }
        if j == at {
            let found = [
                ("known", m as i128, prefix.known as i128),
                ("leader", a as i128, prefix.leader as i128),
                ("runner-up", b as i128, prefix.runner_up as i128),
                ("leader-score", s[a], prefix.leader_score),
                ("runner-up-score", s[b], prefix.runner_up_score),
            ];
            for (name, seen, held) in found {
                if seen != held {
                    reasons.push(format!("{name} is {seen} at {j} words, not {held}"));
                }
            }
            if clears != prefix.words.is_some() {
                reasons.push(format!("position {j} clears: {clears}"));
            }
            break;
        }
        let Some(&t) = document.get(j) else { break };
        if t < v {
            for (c, score) in s.iter_mut().enumerate() {
                let n = i128::from(fold.count(c, t));
                let estimate = Rational::new(1 + n, size + i128::from(fold.tokens()[c]))?;
                let w = log2_fixed(&estimate, f)?;
                *score = score.checked_add(w).ok_or_else(overflow)?;
            }
            m += 1;
        }
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::text::{render, Digits, Layout as TextLayout};

    fn params(net: &Network<Rational>) -> u128 {
        let widths: Vec<u64> = net.widths().iter().map(|&w| w as u64).collect();
        crate::law::count::params(&widths).unwrap()
    }

    const SEED: Seed = Seed(20_261_204);

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn table(name: &str) -> Table {
        from_rule(name, Some(SEED)).unwrap()
    }

    fn classes(t: &Table) -> &[Point] {
        match &t.points {
            Points::Classes(p) => p,
            Points::Values(_) => panic!("{} has classes", t.name),
        }
    }

    fn share(t: &Table) -> Rational {
        agreement(&t.reference, classes(t), Mode::Exact).unwrap()
    }

    #[test]
    fn every_reference_is_right_on_every_point_and_has_the_stated_size() {
        let sizes = [
            (16, 11),
            (32, 17),
            (4, 21),
            (64, 56),
            (512, 57),
            (256, 29),
            (100, 31),
        ];
        for (name, (points, weights)) in NAMES.iter().zip(sizes) {
            let t = table(name);
            assert_eq!(t.points.len(), points, "{name}");
            assert_eq!(share(&t), Rational::ONE, "{name}");
            assert_eq!(params(&t.reference), weights, "{name}");
        }
        let widths: Vec<Vec<usize>> = NAMES.iter().map(|n| table(n).reference.widths()).collect();
        assert_eq!(
            widths,
            [
                vec![1, 2, 1, 2],
                vec![1, 4, 1, 2],
                vec![2, 4, 1, 2],
                vec![6, 6, 2],
                vec![3, 6, 3, 3],
                vec![2, 6, 1, 2],
                vec![2, 4, 2, 3],
                vec![1, 4, 1]
            ]
        );
        let d8 = table("D8");
        let Points::Values(p) = &d8.points else {
            panic!("D8 is a curve")
        };
        assert_eq!((p.len(), params(&d8.reference)), (65, 13));
        for (x, y) in p {
            assert_eq!(crate::ground::net::forward(&d8.reference, x).unwrap(), [*y]);
        }
    }

    #[test]
    fn the_seed_draws_each_tables_parameters_from_its_own_stream() {
        // At seed 20261204: D1 c = 10; D2 (lo, hi) = (4, 7), written x >= 4 and x < 8; D6 (5, 2, 35); D8 y = [-3/2, -1/2, -2, 3/2, -3/2].
        let rhs =
            |t: &Table| -> Vec<Rational> { t.rules[0].comparisons.iter().map(|c| c.rhs).collect() };
        assert_eq!(rhs(&table("D1")), [int(10)]);
        assert_eq!(rhs(&table("D2")), [int(4), int(8)]);
        assert_eq!(rhs(&table("D6")), [int(5), int(2), int(35)]);
        let Points::Values(p) = table("D8").points else {
            panic!("D8 is a curve")
        };
        let knots: Vec<Rational> = [0, 16, 32, 48, 64].iter().map(|&i| p[i].1).collect();
        assert_eq!(knots, [q(-3, 2), q(-1, 2), int(-2), q(3, 2), q(-3, 2)]);
        for name in ["D1", "D2", "D6", "D8"] {
            assert!(matches!(
                from_rule(name, None),
                Err(Error::OutsideDomain { .. })
            ));
        }
        assert!(matches!(
            from_rule("D9", Some(SEED)),
            Err(Error::OutsideDomain { .. })
        ));
        assert_eq!(from_rule("D5", None).unwrap(), table("D5"));
    }

    #[test]
    fn d5_is_the_dispatch_list_with_its_class_counts() {
        let t = table("D5");
        let mut counts = [0; 3];
        for (_, y) in classes(&t) {
            counts[*y] += 1;
        }
        assert_eq!(counts, [48, 275, 189]);
        assert_eq!(
            crate::law::table::majority_floor(classes(&t)).unwrap(),
            q(275, 512)
        );
        assert_eq!(
            render(&t.reference, TextLayout::Dense, Digits::Exact),
            "arch 3-6-3-3 relu relu linear\n\
             L1.W[:, :] = [1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 1, 0, 1, 0, -1, 1, 0, -1]\n\
             L1.b[:] = [-1, -2, 0, -1, 0, -1]\n\
             L2.W[:, :] = [-1, 1, 0, 0, 0, 0, 0, 0, 1, -1, 1, -1, 0, 0, 1, -1, 0, 0]\n\
             L2.b[:] = [1, -1, 0]\n\
             L3.W[:, :] = [0, 0, 0, 8, 0, 2, 0, 4, 0]\n\
             L3.b[:] = [1, 0, 0]"
        );
        assert_eq!(
            crate::law::table::majority_floor(classes(&table("D7"))).unwrap(),
            q(45, 100)
        );
    }

    #[test]
    fn every_draw_is_built_and_checked() {
        let d: Vec<Draws> = ["D1", "D2", "D6"]
            .iter()
            .map(|n| check_every_draw(n).unwrap())
            .collect();
        assert_eq!(d.iter().map(|d| d.count).collect::<Vec<_>>(), [9, 72, 325]);
        assert_eq!(
            d.iter().map(|d| d.smallest_share).collect::<Vec<_>>(),
            [q(1, 4), q(1, 8), q(25, 256)]
        );
        assert!(d.iter().all(|d| d.compiler_exact));
        for name in ["D3", "D8", "X"] {
            assert!(matches!(
                check_every_draw(name),
                Err(Error::OutsideDomain { .. })
            ));
        }
    }

    #[test]
    fn a_rule_list_of_ones_own_is_a_table() {
        let rules = vec![rule(vec![cmp(&[1], Relation::Ge, 3)], 2)];
        let t = from_rules(&rules, 0, 3, &[range(0, 5)]).unwrap();
        assert_eq!(
            (t.features.clone(), t.classes.clone()),
            (names(&["x0"]), names(&["0", "1", "2"]))
        );
        let labels: Vec<usize> = classes(&t).iter().map(|(_, y)| *y).collect();
        assert_eq!(labels, [0, 0, 0, 2, 2, 2]);
        assert_eq!(share(&t), Rational::ONE);
        assert!(matches!(
            from_rules(&rules, 0, 2, &[range(0, 5)]),
            Err(Error::OutsideDomain { .. })
        ));
    }

    #[test]
    fn the_twins_move_labels_and_columns_and_no_number() {
        for name in ["D1", "D2", "D3", "D4", "D5", "D6", "D7"] {
            let t = table(name);
            let twin = relabel_twin(&t, None).unwrap();
            assert_eq!(
                agreement(&t.reference, classes(&twin), Mode::Exact).unwrap(),
                Rational::ZERO,
                "{name}"
            );
            assert_eq!(share(&twin), Rational::ONE, "{name}");
            let mut a = t.reference.weights();
            let mut b = twin.reference.weights();
            a.sort();
            b.sort();
            assert_eq!(a, b, "{name}");
            if !twin.rules.is_empty() {
                let again = from_rules(
                    &twin.rules,
                    twin.default.unwrap(),
                    twin.classes.len(),
                    &twin.domain,
                )
                .unwrap();
                assert_eq!(again.points, twin.points, "{name}");
            }
        }
        let d5 = table("D5");
        let twin = feature_twin(&d5, 0, 2).unwrap();
        assert_eq!(
            agreement(&d5.reference, classes(&twin), Mode::Exact).unwrap(),
            q(55, 256)
        );
        assert_eq!(share(&twin), Rational::ONE);
        assert_eq!(twin.features, names(&["dist", "load", "fuel"]));
        let again = from_rules(&twin.rules, 0, 3, &twin.domain).unwrap();
        assert_eq!(again.points, twin.points);
        // A permutation of one's own; twice the shift by one is the shift by two.
        let shift2 = relabel_twin(&d5, Some(&[2, 0, 1])).unwrap();
        assert_eq!(
            shift2.points,
            relabel_twin(&relabel_twin(&d5, None).unwrap(), None)
                .unwrap()
                .points
        );
        assert_eq!(shift2.classes, names(&["refuel", "deliver", "wait"]));
        for bad in [&[0, 0, 1][..], &[0, 1], &[0, 1, 3]] {
            assert!(matches!(
                relabel_twin(&d5, Some(bad)),
                Err(Error::OutsideDomain { .. })
            ));
        }
        assert!(matches!(
            relabel_twin(&table("D8"), None),
            Err(Error::OutsideDomain { .. })
        ));
        for (i, j) in [(0, 0), (0, 3)] {
            assert!(matches!(
                feature_twin(&d5, i, j),
                Err(Error::OutsideDomain { .. })
            ));
        }
    }

    #[test]
    fn the_split_follows_the_stated_shuffle() {
        let sizes: Vec<(usize, usize, usize)> = ["D4", "D5", "D6", "D7", "D8"]
            .iter()
            .map(|n| {
                let s = split(&table(n), SEED, MINIMUM).unwrap();
                assert!(s.split, "{n}");
                (s.aim.len(), s.select.len(), s.report.len())
            })
            .collect();
        assert_eq!(
            sizes,
            [
                (32, 16, 16),
                (255, 127, 130),
                (128, 63, 65),
                (49, 24, 27),
                (32, 16, 17)
            ]
        );
        let d5 = table("D5");
        let s = split(&d5, SEED, MINIMUM).unwrap();
        let Points::Classes(aim) = &s.aim else {
            panic!("D5 has classes")
        };
        let start: Vec<(Vec<Rational>, usize)> =
            [[0, 0, 0], [0, 0, 1], [0, 0, 3], [0, 0, 4], [0, 0, 5]]
                .iter()
                .map(|x| (x.iter().map(|&v| int(v)).collect(), 1))
                .collect();
        assert_eq!(aim[..5], start[..]);
        let mut all: Vec<Point> = [&s.aim, &s.select, &s.report]
            .iter()
            .flat_map(|p| match p {
                Points::Classes(p) => p.clone(),
                Points::Values(_) => panic!("D5 has classes"),
            })
            .collect();
        all.sort();
        let mut whole = classes(&d5).to_vec();
        whole.sort();
        assert_eq!(all, whole);
        for name in ["D1", "D2", "D3"] {
            let t = table(name);
            let s = split(&t, SEED, MINIMUM).unwrap();
            assert!(!s.split && s.aim == t.points && s.select == t.points && s.report == t.points);
        }
        assert!(matches!(
            split(&table("D3"), SEED, 1),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            split(&d5, SEED, 0),
            Err(Error::OutsideDomain { .. })
        ));
    }

    #[test]
    fn a_rule_list_of_ones_own_holds_every_relation() {
        let rules = [
            rule(vec![cmp(&[1], Relation::Le, 3)], 1),
            rule(vec![cmp(&[1], Relation::Gt, 5)], 2),
            rule(vec![cmp(&[1], Relation::Eq, 4)], 3),
        ];
        let t = from_rules(&rules, 0, 4, &[range(0, 7)]).unwrap();
        let answers: Vec<usize> = classes(&t).iter().map(|(_, y)| *y).collect();
        assert_eq!(answers, [1, 1, 1, 1, 3, 0, 2, 2]);
        assert_eq!(
            agreement(&t.reference, classes(&t), Mode::Exact).unwrap(),
            Rational::ONE
        );
        assert!(!t.points.is_empty());
        assert!(Points::Classes(Vec::new()).is_empty());
        assert!(Points::Values(Vec::new()).is_empty());
    }

    #[test]
    fn a_curves_feature_twin_keeps_each_value_at_its_exchanged_point() {
        // A curve of two inputs, y = a + 2b, held by one linear layer.
        let domain = vec![range(0, 2), range(0, 3)];
        let plane = |a: &Rational, b: &Rational| a.checked_add(&b.checked_mul(&int(2)).unwrap());
        let points = grid(&domain, 2)
            .unwrap()
            .into_iter()
            .map(|x| {
                let y = plane(&x[0], &x[1]).unwrap();
                (x, y)
            })
            .collect();
        let line = Layer::new("L1", 1, 2, vec![int(1), int(2)], vec![int(0)], Act::Linear);
        let curve = Table {
            name: "plane".into(),
            features: names(&["a", "b"]),
            classes: Vec::new(),
            domain,
            rules: Vec::new(),
            default: None,
            points: Points::Values(points),
            reference: Network::new(vec![line.unwrap()]).unwrap(),
        };
        let twin = feature_twin(&curve, 0, 1).unwrap();
        assert_eq!(twin.features, ["b", "a"]);
        let Points::Values(p) = &twin.points else {
            panic!("the twin of a curve is a curve")
        };
        assert_eq!(p.len(), 12);
        // First input slowest: b = 0 with a = 0, 1, 2, then b = 1.
        assert_eq!(p[1].0, [int(0), int(1)]);
        assert_eq!(p[3].0, [int(1), int(0)]);
        for (x, y) in p {
            assert_eq!(*y, plane(&x[1], &x[0]).unwrap());
            assert_eq!(
                crate::ground::net::forward(&twin.reference, x).unwrap(),
                [*y]
            );
        }
    }

    #[test]
    fn support_adds_up_to_each_part_of_a_split_table() {
        let table = from_rule("D5", None).unwrap();
        let split = split(&table, Seed(7), MINIMUM).unwrap();
        let inputs = |p: &Points| -> Vec<Vec<Rational>> {
            match p {
                Points::Classes(p) => p.iter().map(|(x, _)| x.clone()).collect(),
                Points::Values(p) => p.iter().map(|(x, _)| x.clone()).collect(),
            }
        };
        let parts = [
            inputs(&split.aim),
            inputs(&split.select),
            inputs(&split.report),
        ];
        let s = crate::law::table::support(&table.reference, &table.domain, &parts).unwrap();
        assert_eq!(s.places.len(), 512);
        for (k, part) in parts.iter().enumerate() {
            let total: usize = s.places.iter().map(|p| p.counts[k]).sum();
            assert_eq!(total, part.len());
        }
        // A rule table holds each point once, so each place is in exactly one part.
        assert!(s.places.iter().all(|p| p.counts.iter().sum::<usize>() == 1));
        let aim = i128::try_from(parts[0].len()).unwrap();
        assert_eq!(s.reached, Rational::new(aim, 512).unwrap());
        for p in &s.places {
            assert_eq!(
                p.outputs,
                crate::ground::net::forward(&table.reference, &p.point).unwrap()
            );
        }
    }

    #[test]
    fn a_feature_twin_counts_the_features_in_the_right_number() {
        let one = from_points(
            &[ints(&[0, 1])],
            &names_of(2),
            &obs(&[(&[0], 0), (&[1], 1)]),
        )
        .unwrap()
        .table;
        assert_eq!(
            reason(feature_twin(&one, 0, 1), "a feature twin"),
            "the table has 1 feature; 0 and 1 must be among 0..1"
        );
        let d5 = from_rule("D5", None).unwrap();
        assert_eq!(
            reason(feature_twin(&d5, 0, 3), "a feature twin"),
            "the table has 3 features; 0 and 3 must be among 0..3"
        );
    }

    fn ints(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|&n| int(n)).collect()
    }

    fn obs(v: &[(&[i128], usize)]) -> Vec<Point> {
        v.iter().map(|(x, y)| (ints(x), *y)).collect()
    }

    fn reason<T: std::fmt::Debug>(r: Result<T, Error>, op: &str) -> String {
        match r {
            Err(Error::OutsideDomain { operation, reason }) if operation == op => reason,
            other => panic!("expected a refusal of {op}, got {other:?}"),
        }
    }

    fn inputs_of(p: &Points) -> Vec<Vec<Rational>> {
        match p {
            Points::Classes(p) => p.iter().map(|(x, _)| x.clone()).collect(),
            Points::Values(p) => p.iter().map(|(x, _)| x.clone()).collect(),
        }
    }

    #[test]
    fn an_observed_table_has_its_ceiling_and_its_conflicts() {
        let domain = vec![ints(&[0, 1, 2, 3])];
        let names = names(&["no", "yes"]);
        // Input 0 is seen twice as no and once as yes, input 1 once each, input 2 once.
        let points = obs(&[
            (&[0], 0),
            (&[1], 1),
            (&[0], 0),
            (&[2], 1),
            (&[0], 1),
            (&[1], 0),
        ]);
        let o = from_points(&domain, &names, &points).unwrap();
        assert_eq!(o.ceiling, q(2, 3));
        assert_eq!(o.conflicts, [ints(&[0]), ints(&[1])]);
        assert_eq!(o.table.name, "observed");
        assert_eq!(o.table.features, ["x0"]);
        assert_eq!(o.table.classes, names);
        assert_eq!(o.table.domain, domain);
        assert_eq!(o.table.points, Points::Classes(points.clone()));
        // The reference is the majority lookup: a tie goes to the lowest class, and an input
        // never seen to the commonest class of the points, here a tie of three each, so 0.
        let answers: Vec<usize> = (0..4)
            .map(|x| crate::ground::net::decide(&o.table.reference, &ints(&[x])).unwrap())
            .collect();
        assert_eq!(answers, [0, 0, 1, 0]);
        assert_eq!(o.table.default, Some(0));
        assert_eq!(share(&o.table), o.ceiling);
        // The order of the points changes nothing but the order they are kept in.
        let mut back = points.clone();
        back.reverse();
        let r = from_points(&domain, &names, &back).unwrap();
        assert_eq!(
            (&r.ceiling, &r.conflicts, &r.table.reference, &r.table.rules),
            (&o.ceiling, &o.conflicts, &o.table.reference, &o.table.rules)
        );
        // Two inputs and three classes, with no input seen twice in two classes.
        let domain = vec![ints(&[0, 1]), ints(&[0, 1, 2])];
        let points = obs(&[(&[1, 2], 1), (&[0, 0], 0), (&[1, 2], 1), (&[0, 1], 2)]);
        let o = from_points(&domain, &names_of(3), &points).unwrap();
        assert_eq!(o.ceiling, Rational::ONE);
        assert!(o.conflicts.is_empty());
        assert_eq!(share(&o.table), Rational::ONE);
    }

    fn names_of(n: usize) -> Vec<String> {
        (0..n).map(|j| j.to_string()).collect()
    }

    #[test]
    fn a_recount_gives_the_ceiling_and_the_conflicts_again() {
        let domain = vec![ints(&[0, 1, 2, 3, 4]), ints(&[0, 1, 2])];
        for s in 0..20u64 {
            let mut stream = Seed(s).stream("test.observed");
            let n = 1 + stream.below(40).unwrap() as usize;
            let points: Vec<Point> = (0..n)
                .map(|_| {
                    let x = vec![
                        int(i128::from(stream.below(5).unwrap())),
                        int(i128::from(stream.below(3).unwrap())),
                    ];
                    (x, stream.below(3).unwrap() as usize)
                })
                .collect();
            let o = from_points(&domain, &names_of(3), &points).unwrap();
            let mut seen: HashMap<Vec<Rational>, [usize; 3]> = HashMap::new();
            for (x, y) in &points {
                seen.entry(x.clone()).or_default()[*y] += 1;
            }
            let best: usize = seen.values().map(|c| *c.iter().max().unwrap()).sum();
            let mut conflicts: Vec<Vec<Rational>> = seen
                .iter()
                .filter(|(_, c)| c.iter().filter(|&&k| k > 0).count() > 1)
                .map(|(x, _)| x.clone())
                .collect();
            conflicts.sort();
            let ceiling = q(best as i128, n as i128);
            assert_eq!(o.ceiling, ceiling, "seed {s}");
            assert_eq!(o.conflicts, conflicts, "seed {s}");
            // The law: the reference agrees with the points exactly as often as the ceiling
            // says, and the ceiling is 1 exactly when nothing conflicts.
            assert_eq!(share(&o.table), o.ceiling, "seed {s}");
            assert_eq!(
                o.ceiling == Rational::ONE,
                o.conflicts.is_empty(),
                "seed {s}"
            );
        }
    }

    #[test]
    fn what_an_observed_table_refuses() {
        const OP: &str = "an observed table";
        let domain = vec![ints(&[0, 1])];
        let two = names_of(2);
        let one = obs(&[(&[0], 0)]);
        assert_eq!(
            reason(from_points(&domain, &two, &[]), OP),
            "there are no points"
        );
        assert_eq!(
            reason(from_points(&domain, &[], &one), OP),
            "there are no classes"
        );
        assert_eq!(
            reason(from_points(&[ints(&[0, 1, 0])], &two, &one), OP),
            "input 0 lists 0 twice"
        );
        assert_eq!(
            reason(
                from_points(&domain, &two, &obs(&[(&[0], 0), (&[0, 1], 1)])),
                OP
            ),
            "point 1 gives 2 values and the domain has 1 input"
        );
        assert_eq!(
            reason(from_points(&domain, &two, &obs(&[(&[5], 0)])), OP),
            "point 0 has 5 at input 0, which the domain does not list"
        );
        assert_eq!(
            reason(
                from_points(&domain, &two, &obs(&[(&[0], 0), (&[1], 1), (&[1], 2)])),
                OP
            ),
            "point 2 has class 2, and the classes run from 0 to 1"
        );
        // A value that is not whole is refused as the rule compiler refuses it.
        let half = vec![vec![q(1, 2), int(1)]];
        assert_eq!(
            reason(
                from_points(&half, &two, &[(vec![int(1)], 0)]),
                "the rule compiler"
            ),
            "input 0 has the value 1/2; the steps are exact only on whole numbers"
        );
    }

    /// 64 inputs, each seen twice: `x >= 32` says yes, and every eighth input is also seen once
    /// the other way.
    fn twice_seen() -> Observed {
        let mut points = Vec::new();
        for x in 0..64 {
            let y = usize::from(x >= 32);
            points.push((ints(&[x]), y));
            points.push((ints(&[x]), if x % 8 == 0 { 1 - y } else { y }));
        }
        from_points(
            &[ints(&(0..64).collect::<Vec<_>>())],
            &names(&["no", "yes"]),
            &points,
        )
        .unwrap()
    }

    #[test]
    fn a_split_keeps_every_observation_of_an_input_in_one_part() {
        let o = twice_seen();
        assert_eq!(o.conflicts.len(), 8);
        let s = split(&o.table, SEED, MINIMUM).unwrap();
        assert!(s.split);
        let parts = [
            inputs_of(&s.aim),
            inputs_of(&s.select),
            inputs_of(&s.report),
        ];
        // No has 36 inputs and yes 28: 18 and 14 to aim, 9 and 7 to select, and the rest to
        // report, each input with both of its points.
        assert_eq!(parts.each_ref().map(Vec::len), [64, 32, 32]);
        for x in 0..64 {
            let x = ints(&[x]);
            let homes: Vec<usize> = parts
                .iter()
                .map(|p| p.iter().filter(|v| **v == x).count())
                .collect();
            assert!(
                homes.iter().filter(|&&k| k > 0).count() == 1 && homes.iter().sum::<usize>() == 2,
                "{x:?}"
            );
        }
    }

    #[test]
    fn a_given_report_part_is_kept_apart_and_its_shared_inputs_are_named() {
        let o = twice_seen();
        // The report part given from outside: inputs 48 to 63, every one also in the table.
        let report: Vec<Point> = (48..64).map(|x| (ints(&[x]), 1)).collect();
        let g = split_given(&o.table, &report, SEED, MINIMUM).unwrap();
        assert!(g.split.split);
        assert_eq!(g.split.report, Points::Classes(report.clone()));
        let (aim, select) = (inputs_of(&g.split.aim), inputs_of(&g.split.select));
        // An input seen once each way counts as no, so no has 36 inputs and yes 28. Two thirds
        // of each, rounded down, go to aim: 24 and 18, then 12 and 10 to select, two points each.
        assert_eq!((aim.len(), select.len()), (84, 44));
        let mut all = [aim.clone(), select.clone()].concat();
        all.sort();
        let mut whole = inputs_of(&o.table.points);
        whole.sort();
        assert_eq!(all, whole);
        assert!(aim.iter().all(|x| !select.contains(x)));
        let shared: Vec<Vec<Rational>> = (48..64).map(|x| ints(&[x])).collect();
        assert_eq!(g.shared, shared);
        // A table under three times the minimum is not split: it is aim and select both.
        let small = from_points(
            &[ints(&[0, 1, 2])],
            &names_of(2),
            &obs(&[(&[0], 0), (&[1], 1)]),
        )
        .unwrap();
        let g = split_given(&small.table, &obs(&[(&[2], 1)]), SEED, 1).unwrap();
        assert!(!g.split.split);
        assert_eq!(
            (&g.split.aim, &g.split.select),
            (&small.table.points, &small.table.points)
        );
        assert_eq!(g.split.report, Points::Classes(obs(&[(&[2], 1)])));
        assert!(g.shared.is_empty());
    }

    #[test]
    fn what_a_given_split_refuses() {
        const OP: &str = "a split with a given report part";
        let o = twice_seen();
        let r =
            |report: &[Point], minimum| reason(split_given(&o.table, report, SEED, minimum), OP);
        let ok = obs(&[(&[0], 0)]);
        assert_eq!(r(&ok, 0), "the smallest part must hold at least one point");
        assert_eq!(r(&[], 1), "the given report part has no points");
        let mut bare = o.table.clone();
        bare.classes.clear();
        assert_eq!(
            reason(split_given(&bare, &ok, SEED, 1), OP),
            "there are no classes"
        );
        assert_eq!(
            r(&obs(&[(&[0], 0), (&[64], 1)]), 1),
            "report point 1 has 64 at input 0, which the domain does not list"
        );
        assert_eq!(
            r(&obs(&[(&[0], 2)]), 1),
            "report point 0 has class 2, and the classes run from 0 to 1"
        );
        assert_eq!(
            r(&ok, 2),
            "the report part holds 1 point, under the minimum of 2"
        );
        assert_eq!(
            reason(split_given(&table("D8"), &ok, SEED, 1), OP),
            format!(
                "{} is a curve; a given report part holds classed points",
                table("D8").name
            )
        );
        // Enough points to split, but in too few inputs: no is one input seen 60 times, and its
        // one input goes to select; yes is three inputs, two of them to aim.
        let mut heavy = vec![(ints(&[0]), 0); 60];
        heavy.extend(obs(&[(&[1], 1), (&[2], 1), (&[3], 1)]));
        let heavy = from_points(&[ints(&[0, 1, 2, 3])], &names_of(2), &heavy).unwrap();
        assert_eq!(
            reason(split_given(&heavy.table, &ok, SEED, MINIMUM), OP),
            "the report part holds 1 point, under the minimum of 16"
        );
        let report = vec![(ints(&[0]), 0); 16];
        assert_eq!(
            reason(split_given(&heavy.table, &report, SEED, MINIMUM), OP),
            "the aim part would hold 2 points, under the minimum of 16"
        );
    }

    /// Bytes rebuilt from fields, one of them changed by `edit`.
    fn edited(bytes: &[u8], edit: impl Fn(&mut Vec<(String, String)>)) -> Vec<u8> {
        let mut list = crate::ground::text::fields(bytes).unwrap();
        edit(&mut list);
        list.iter().flat_map(|(n, v)| field(n, v)).collect()
    }

    fn set(list: &mut [(String, String)], name: &str, nth: usize, value: &str) {
        let at = list
            .iter()
            .enumerate()
            .filter(|(_, (n, _))| n == name)
            .nth(nth)
            .map(|(i, _)| i)
            .unwrap();
        list[at].1 = value.into();
    }

    /// Every table fastwsp builds reads back from its bytes to the same table, which writes the
    /// same bytes, and its digest is the SHA-256 of those bytes.
    #[test]
    fn every_table_reads_back_from_its_bytes() {
        let mut tables: Vec<Table> = NAMES.iter().map(|n| table(n)).collect();
        tables.push(relabel_twin(&table("D5"), None).unwrap());
        tables.push(feature_twin(&table("D5"), 0, 2).unwrap());
        let rules = [
            rule(vec![cmp(&[1, -2], Relation::Le, 3)], 1),
            rule(
                vec![cmp(&[2, 1], Relation::Gt, 4), cmp(&[0, 1], Relation::Eq, 1)],
                2,
            ),
        ];
        tables.push(from_rules(&rules, 0, 3, &[range(0, 3), range(0, 3)]).unwrap());
        let seen = obs(&[(&[0, 1], 1), (&[0, 1], 0), (&[2, 0], 1), (&[1, 1], 0)]);
        tables.push(
            from_points(&[range(0, 2), range(0, 1)], &names(&["no", "yes"]), &seen)
                .unwrap()
                .table,
        );
        for t in tables {
            let bytes = t.bytes();
            let back = Table::read(&bytes).unwrap();
            assert_eq!(back, t, "{}", t.name);
            assert_eq!(back.bytes(), bytes, "{}", t.name);
            assert_eq!(t.digest(), hex(&sha256(&bytes)));
        }
        // The comparisons keep the relations they were written with.
        let own = Table::read(
            &from_rules(&rules, 0, 3, &[range(0, 3), range(0, 3)])
                .unwrap()
                .bytes(),
        )
        .unwrap();
        assert_eq!(own.rules, rules);
    }

    /// Bytes that are not a table's are refused, naming the first field that does not read.
    #[test]
    fn a_table_that_does_not_read_back_is_refused_naming_what_fails() {
        let bytes = table("D3").bytes();
        let refused = |b: &[u8]| reason(Table::read(b), TABLE_BYTES);
        assert_eq!(refused(b"not fields"), "its bytes are not ledger fields");
        assert_eq!(
            refused(&Split::bytes(&split(&table("D3"), SEED, 16).unwrap())),
            "its first field is not `record table`"
        );
        assert_eq!(
            refused(&edited(&bytes, |l| {
                l.remove(1);
            })),
            "field 1 is `input` where `name` belongs"
        );
        assert_eq!(
            refused(&edited(&bytes, |l| set(l, "point", 3, "1 1 2"))),
            "point 3 has class 2, and the classes run from 0 to 1"
        );
        assert_eq!(
            refused(&edited(&bytes, |l| set(l, "point", 0, "0 9 0"))),
            "point 0 has 9 at input 1, which the domain does not list"
        );
        assert_eq!(
            refused(&edited(&bytes, |l| set(l, "point", 0, "0 x 0"))),
            "`point` is not exact numbers: \"0 x\""
        );
        assert_eq!(
            refused(&edited(&bytes, |l| set(l, "values", 0, "0 2/2"))),
            "it does not write back to the same bytes"
        );
        assert_eq!(
            refused(&edited(&bytes, |l| set(
                l,
                "rules",
                0,
                "if x7 >= 1: 1\nelse: 0"
            ))),
            "`rules` is not a rule list of the table's inputs and classes"
        );
        let d5 = render(&table("D5").reference, TextLayout::Dense, Digits::Exact);
        assert_eq!(
            refused(&edited(&bytes, |l| set(l, "reference", 0, &d5))),
            "the reference has 3 inputs and 3 outputs; the table has 2 inputs and 2 outputs"
        );
        assert_eq!(
            refused(&edited(&bytes, |l| l.push(("note".into(), "x".into())))),
            "field 15 is `note` where the end belongs"
        );
        assert_eq!(
            refused(&edited(&bytes, |l| set(l, "answers", 0, "value"))),
            "a curve's table names no classes"
        );
    }

    /// An observed table reads back through `from_points`, with the names written beside it.
    #[test]
    fn an_observed_table_reads_back_with_the_names_written_beside_it() {
        let classes = names(&["no", "yes"]);
        let seen = obs(&[
            (&[0, 1], 1),
            (&[0, 1], 0),
            (&[2, 0], 1),
            (&[0, 1], 1),
            (&[1, 1], 0),
        ]);
        let o = from_points(&[range(0, 2), range(0, 1)], &classes, &seen).unwrap();
        let bytes = o.bytes(None).unwrap();
        let back = Observed::read(&bytes).unwrap();
        assert_eq!(back, o);
        assert_eq!(back.bytes(None).unwrap(), bytes);
        assert_eq!(o.digest(), hex(&sha256(&bytes)));
        let fields = crate::ground::text::fields(&bytes).unwrap();
        assert_eq!(fields.iter().filter(|(n, _)| n == "conflict").count(), 1);
        assert!(!fields.iter().any(|(n, _)| n == "reference" || n == "rules"));
        let named = o.bytes(Some(&names(&["fuel", "load"]))).unwrap();
        let back = Observed::read(&named).unwrap();
        assert_eq!(back.table.features, names(&["fuel", "load"]));
        assert_eq!(back.bytes(None).unwrap(), named);
        assert_eq!(
            (back.ceiling, back.conflicts.clone()),
            (o.ceiling, o.conflicts.clone())
        );
        assert_eq!(
            reason(
                o.bytes(Some(&names(&["fuel"]))),
                "an observed table's bytes"
            ),
            "the table has 2 inputs, and 1 name are given"
        );
        // The points are checked by from_points, in its words.
        assert_eq!(
            reason(
                Observed::read(&edited(&bytes, |l| set(l, "point", 4, "1 1 2"))),
                "an observed table"
            ),
            "point 4 has class 2, and the classes run from 0 to 1"
        );
        // A ceiling or a conflict that is not the points' does not write back.
        for (name, value) in [("ceiling", "1"), ("conflict", "2 0")] {
            assert_eq!(
                reason(
                    Observed::read(&edited(&bytes, |l| set(l, name, 0, value))),
                    OBSERVED_BYTES
                ),
                "it does not write back to the same bytes"
            );
        }
    }

    /// A split, of classes or of a curve, split or not, and a split with a given report part read
    /// back from their bytes.
    #[test]
    fn a_split_and_a_given_report_part_read_back_from_their_bytes() {
        let splits = [
            split(&table("D5"), SEED, MINIMUM).unwrap(),
            split(&table("D3"), SEED, MINIMUM).unwrap(),
            split(&table("D8"), SEED, MINIMUM).unwrap(),
        ];
        assert_eq!(
            splits.iter().map(|s| s.split).collect::<Vec<_>>(),
            [true, false, true]
        );
        for s in splits {
            let bytes = s.bytes();
            let back = Split::read(&bytes).unwrap();
            assert_eq!(back, s);
            assert_eq!(back.bytes(), bytes);
            assert_eq!(s.digest(), hex(&sha256(&bytes)));
        }
        let t = table("D5");
        let report: Vec<Point> = classes(&t)[..20].to_vec();
        let given = split_given(&t, &report, SEED, MINIMUM).unwrap();
        assert_eq!(given.shared.len(), 20);
        let bytes = given.bytes();
        let back = SplitGiven::read(&bytes).unwrap();
        assert_eq!(back, given);
        assert_eq!(back.bytes(), bytes);
        assert_eq!(given.digest(), hex(&sha256(&bytes)));
        let d5 = split(&table("D5"), SEED, MINIMUM).unwrap();
        let parts = d5.bytes();
        // record, split, answers and `part aim`, then the aim part's points.
        let at = 4 + d5.aim.len();
        assert_eq!(
            reason(
                Split::read(&edited(&parts, |l| set(l, "part", 1, "report"))),
                SPLIT_BYTES
            ),
            format!("field {at} is `part report` where `part select` belongs")
        );
        assert_eq!(
            reason(
                Split::read(&edited(&parts, |l| set(l, "split", 0, "maybe"))),
                SPLIT_BYTES
            ),
            "`split` is not yes or no: \"maybe\""
        );
        assert_eq!(
            reason(SplitGiven::read(&parts), GIVEN_BYTES),
            "its first field is not `record split-given`"
        );
    }

    // ---- Teaching by counting, then compiling ----

    use crate::law::table::{Keep, Role};

    fn keep(text: &str) -> Keep {
        text.parse().unwrap()
    }

    /// A stream on two inputs of 0..3 and three classes, with conflicts, labelled by role.
    type Taught = (Vec<Vec<Rational>>, Vec<String>, Vec<(Point, Role)>);

    fn taught(n: usize) -> Taught {
        let items = (0..n)
            .map(|i| {
                let x = ints(&[(i % 4) as i128, (i / 4 % 4) as i128]);
                let y = (i % 4 + i / 4 % 4 + usize::from(i % 7 == 0)) % 3;
                let role = if i % 3 == 2 { Role::Select } else { Role::Aim };
                ((x, y), role)
            })
            .collect();
        (vec![ints(&[0, 1, 2, 3]); 2], names(&["a", "b", "c"]), items)
    }

    fn lookup_of(o: &Observed) -> Lookup {
        Lookup {
            rules: o.table.rules.clone(),
            default: o.table.default.unwrap(),
            reference: o.table.reference.clone(),
            ceiling: o.ceiling,
            slack: Rational::ZERO,
            conflicts: o.conflicts.clone(),
        }
    }

    fn fold_of(
        d: &[Vec<Rational>],
        c: &[String],
        k: Keep,
        items: &[(Point, Role)],
    ) -> ObservedFold {
        let mut f = ObservedFold::new(d, c, k).unwrap();
        for ((x, y), role) in items {
            f.add(x, *y, *role).unwrap();
        }
        f
    }

    #[test]
    fn counting_then_compiling_gives_the_observed_tables_lookup() {
        let (domain, classes, items) = taught(100);
        let points: Vec<Point> = items.iter().map(|(p, _)| p.clone()).collect();
        let want = lookup_of(&from_points(&domain, &classes, &points).unwrap());
        assert!(!want.conflicts.is_empty());
        let f = fold_of(&domain, &classes, Keep::All, &items);
        assert_eq!(f.result().unwrap(), want);
        assert_eq!((f.seen(), f.kept()), (100, 100));
        let mut block = ObservedFold::new(&domain, &classes, Keep::All).unwrap();
        block.add_all(&points[..60], Role::Aim).unwrap();
        block.add_all(&points[60..], Role::Select).unwrap();
        assert_eq!(block.bytes(), f.bytes());
        // The same points as blocks: the same fold; a refused block changes nothing.
        let inputs = domain.len();
        let rows = |p: &[Point]| {
            let xs: Vec<Rational> = p.iter().flat_map(|(x, _)| x.clone()).collect();
            let ys: Vec<i64> = p.iter().map(|&(_, y)| y as i64).collect();
            (
                Block::from_rationals(&[p.len(), inputs], &xs).unwrap(),
                Block::from_i64(&[p.len()], ys, 1).unwrap(),
            )
        };
        let mut blocks = ObservedFold::new(&domain, &classes, Keep::All).unwrap();
        let (x, y) = rows(&points[..60]);
        blocks.add_block(&x, &y, Role::Aim).unwrap();
        let (x, y) = rows(&points[60..]);
        blocks.add_block(&x, &y, Role::Select).unwrap();
        assert_eq!(blocks.bytes(), f.bytes());
        let op = "a block";
        let past =
            Block::from_i64(&[40], vec![i64::try_from(classes.len()).unwrap(); 40], 1).unwrap();
        assert!(reason(blocks.add_block(&x, &past, Role::Aim), op).starts_with("class 0 is"));
        assert_eq!(
            reason(blocks.add_block(&x, &y, Role::Report), "an observed fold"),
            "the report part never teaches"
        );
        let off = Block::from_i64(&[40, inputs], vec![99; 40 * inputs], 1).unwrap();
        assert!(
            reason(blocks.add_block(&off, &y, Role::Aim), "an observed fold")
                .starts_with("point 0")
        );
        assert_eq!(blocks.bytes(), f.bytes());
        for cut in [0, 37, 100] {
            let mut left = fold_of(&domain, &classes, Keep::All, &items[..cut]);
            let right = fold_of(&domain, &classes, Keep::All, &items[cut..]);
            let mut back = right.clone();
            back.merge(&left).unwrap();
            left.merge(&right).unwrap();
            assert_eq!(left.bytes(), f.bytes(), "cut at {cut}");
            assert_eq!(back.bytes(), f.bytes(), "cut at {cut}");
        }
        let mut resumed = ObservedFold::read(&f.bytes()).unwrap();
        let mut going = f.clone();
        resumed.add_all(&points, Role::Aim).unwrap();
        going.add_all(&points, Role::Aim).unwrap();
        assert_eq!(resumed.digest(), going.digest());
        assert_eq!(resumed.result().unwrap(), going.result().unwrap());
    }

    #[test]
    fn the_report_part_never_teaches() {
        let (domain, classes, items) = taught(10);
        let op = "an observed fold";
        let mut f = fold_of(&domain, &classes, Keep::All, &items);
        let before = f.bytes();
        assert_eq!(
            reason(f.add(&ints(&[0, 0]), 0, Role::Report), op),
            "the report part never teaches"
        );
        assert_eq!(
            reason(f.add_all(&[(ints(&[0, 0]), 0)], Role::Report), op),
            "the report part never teaches"
        );
        assert_eq!(f.bytes(), before);
        assert_eq!(
            reason(
                ObservedFold::new(&domain, &classes, keep("only role report")),
                op
            ),
            "the report part never teaches"
        );
    }

    #[test]
    fn a_filter_and_a_window_give_the_lookup_of_what_they_keep() {
        let (domain, classes, items) = taught(90);
        let lookup = |pick: Vec<Point>| lookup_of(&from_points(&domain, &classes, &pick).unwrap());
        let aim = fold_of(&domain, &classes, keep("only role aim"), &items);
        let aimed: Vec<Point> = items
            .iter()
            .filter(|(_, r)| *r == Role::Aim)
            .map(|(p, _)| p.clone())
            .collect();
        assert_eq!(aim.result().unwrap(), lookup(aimed.clone()));
        assert_eq!((aim.seen(), aim.kept()), (90, aimed.len() as u64));
        let two = fold_of(&domain, &classes, keep("only class 2"), &items);
        let r = two.result().unwrap();
        assert_eq!(
            (r.ceiling, r.default, r.conflicts.len()),
            (Rational::ONE, 2, 0)
        );
        let last = fold_of(&domain, &classes, keep("last 25"), &items);
        let tail: Vec<Point> = items[65..].iter().map(|(p, _)| p.clone()).collect();
        assert_eq!(last.result().unwrap(), lookup(tail));
        assert_eq!((last.seen(), last.kept()), (90, 25));
        let mut left = fold_of(&domain, &classes, keep("last 25"), &items[..70]);
        left.merge(&fold_of(&domain, &classes, keep("last 25"), &items[70..]))
            .unwrap();
        assert_eq!(
            left.bytes(),
            last.bytes(),
            "the first stream, then the second"
        );
        for f in [&aim, &two, &last] {
            assert_eq!(ObservedFold::read(&f.bytes()).unwrap().bytes(), f.bytes());
        }
    }

    #[test]
    fn the_k_commonest_are_exact_while_they_fit_and_bounded_after() {
        let (domain, classes, items) = taught(200);
        let points: Vec<Point> = items.iter().map(|(p, _)| p.clone()).collect();
        let all = fold_of(&domain, &classes, Keep::All, &items);
        let distinct = all
            .bytes()
            .split(|&b| b == b'\n')
            .filter(|l| l.starts_with(b"count "))
            .count();
        let fits = fold_of(&domain, &classes, Keep::Commonest(distinct), &items);
        assert_eq!(fits.result().unwrap(), all.result().unwrap());
        assert_eq!((fits.seen(), fits.kept()), (200, 200));
        let truth = from_points(&domain, &classes, &points).unwrap();
        for k in [1, 2, 5, 9, distinct - 1] {
            let f = fold_of(&domain, &classes, Keep::Commonest(k), &items);
            let r = f.result().unwrap();
            let discarded = f.seen() - f.kept();
            assert!(discarded > 0, "k = {k}");
            assert_eq!(
                discarded % (k as u64 + 1),
                0,
                "each drop discards k + 1 items"
            );
            assert_eq!(r.slack, Rational::new(i128::from(discarded), 200).unwrap());
            assert!(r.ceiling <= truth.ceiling, "k = {k}");
            assert!(
                truth.ceiling <= r.ceiling.checked_add(&r.slack).unwrap(),
                "k = {k}"
            );
            assert_eq!(
                r.default,
                truth.table.default.unwrap(),
                "the default is exact"
            );
            assert!(r.rules.len() <= k);
            assert_eq!(ObservedFold::read(&f.bytes()).unwrap().bytes(), f.bytes());
        }
        let mut empty = ObservedFold::new(&domain, &classes, keep("commonest 1")).unwrap();
        empty.add(&ints(&[0, 0]), 1, Role::Aim).unwrap();
        empty.add(&ints(&[3, 3]), 2, Role::Select).unwrap();
        let r = empty.result().unwrap();
        assert_eq!((empty.seen(), empty.kept()), (2, 0));
        assert_eq!(
            (r.rules.len(), r.default, r.ceiling, r.slack),
            (0, 1, Rational::ZERO, Rational::ONE)
        );
        for x in crate::ground::net::grid(&domain, 2).unwrap() {
            assert_eq!(crate::ground::net::decide(&r.reference, &x).unwrap(), 1);
        }
        let mut f = fold_of(&domain, &classes, keep("commonest 3"), &items[..9]);
        let twice = f.seen() * 2;
        f.merge(&f.clone()).unwrap();
        assert_eq!(f.seen(), twice, "a fold merges with its own copy");
    }

    /// Agarwal, Cormode, Huang, Phillips, Wei & Yi (2012), §2, Theorem 1, on a hand example:
    /// k = 2, the counts {a: 5, b: 3} and {a: 2, c: 4} add to {a: 7, b: 3, c: 4}; three are held,
    /// so the third largest, 3, comes off every count, b goes, and `drops` grows by 3.
    #[test]
    fn two_k_commonest_folds_merge_as_the_book_merges_them() {
        let domain = vec![ints(&[0, 1, 2])];
        let classes = names(&["n", "y"]);
        let (a, b, c) = ((ints(&[0]), 0), (ints(&[1]), 0), (ints(&[2]), 1));
        let of = |points: &[(&Point, usize)]| {
            let mut f = ObservedFold::new(&domain, &classes, Keep::Commonest(2)).unwrap();
            for (p, n) in points {
                for _ in 0..*n {
                    f.add(&p.0, p.1, Role::Aim).unwrap();
                }
            }
            f
        };
        let mut left = of(&[(&a, 5), (&b, 3)]);
        let right = of(&[(&a, 2), (&c, 4)]);
        assert_eq!((left.drops, right.drops), (0, 0));
        left.merge(&right).unwrap();
        let counts: Vec<(Vec<Rational>, usize, u64)> = left
            .counts
            .iter()
            .flat_map(|(x, m)| m.iter().map(move |(y, n)| (x.clone(), *y, *n)))
            .collect();
        assert_eq!(counts, [(a.0.clone(), 0, 4), (c.0.clone(), 1, 1)]);
        assert_eq!(
            (left.seen(), left.kept(), left.drops, left.held),
            (14, 5, 3, 2)
        );
        assert_eq!(left.totals, [10, 4], "the totals stay exact");
        let r = left.result().unwrap();
        assert_eq!(
            (r.default, r.ceiling, r.slack),
            (
                0,
                Rational::new(5, 14).unwrap(),
                Rational::new(9, 14).unwrap()
            )
        );
        assert_eq!(ObservedFold::read(&left.bytes()).unwrap(), left);

        // A tie at the (k + 1)-th largest takes every count it ties with: k = 1, {a: 3} and
        // {c: 3} leave nothing held, and the default still answers.
        let one = |p: &Point| {
            let mut f = ObservedFold::new(&domain, &classes, Keep::Commonest(1)).unwrap();
            f.add_all(&[p.clone(), p.clone(), p.clone()], Role::Aim)
                .unwrap();
            f
        };
        let mut tie = one(&a);
        tie.merge(&one(&c)).unwrap();
        assert_eq!((tie.seen(), tie.kept(), tie.drops, tie.held), (6, 0, 3, 0));
        let r = tie.result().unwrap();
        assert_eq!((r.rules.len(), r.default, r.slack), (0, 0, Rational::ONE));
        assert_eq!(ObservedFold::read(&tie.bytes()).unwrap(), tie);

        // While nothing is dropped, a merge is one pass over both streams.
        let (mut x, y) = (of(&[(&a, 2), (&b, 1)]), of(&[(&b, 2)]));
        x.merge(&y).unwrap();
        assert_eq!(x.bytes(), of(&[(&a, 2), (&b, 3)]).bytes());
    }

    /// Over random streams cut into parts and merged in random trees, every fold built keeps
    /// the bounds one pass keeps (Agarwal et al. 2012, Lemma 1 and Theorem 1, in this fold's
    /// form): each count kept is at most `drops` under its true count, an (input, class) seen more
    /// than seen / (k + 1) times holds a counter, at most k are held, and (k + 1) · drops ≤
    /// seen − kept. The totals, and with them the default, stay exact, and the bytes read back.
    #[test]
    fn the_k_commonest_merged_in_any_tree_keep_their_bounds() {
        let domain = vec![ints(&[0, 1, 2, 3]); 2];
        let classes = names(&["a", "b", "c"]);
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move |n: u64| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state % n
        };
        let check = |f: &ObservedFold, truth: &BTreeMap<Point, u64>, k: usize| {
            let held: usize = f.counts.values().map(BTreeMap::len).sum();
            assert!(held <= k && held == f.held, "{held} held, k = {k}");
            let kept: u64 = f.counts.values().flat_map(BTreeMap::values).sum();
            assert_eq!((f.kept, f.seen), (kept, truth.values().sum::<u64>()));
            assert!(f.drops * (k as u64 + 1) <= f.seen - f.kept);
            for ((x, y), &n) in truth {
                let c = f.counts.get(x).and_then(|m| m.get(y)).copied().unwrap_or(0);
                assert!(
                    c <= n && n - c <= f.drops,
                    "{c} kept of {n}, {} drops",
                    f.drops
                );
                assert!(
                    n * (k as u64 + 1) <= f.seen || c > 0,
                    "{n} seen, no counter"
                );
            }
            for (y, t) in f.totals.iter().enumerate() {
                let n: u64 = truth
                    .iter()
                    .filter(|((_, c), _)| *c == y)
                    .map(|(_, n)| n)
                    .sum();
                assert_eq!(*t, n);
            }
            assert_eq!(ObservedFold::read(&f.bytes()).unwrap().bytes(), f.bytes());
        };
        let (mut merges, mut cut) = (0, 0);
        for _ in 0..400 {
            let k = 1 + next(8) as usize;
            let len = 1 + next(150) as usize;
            let skew = next(4);
            let stream: Vec<Point> = (0..len)
                .map(|_| {
                    let mut i = next(48);
                    for _ in 0..skew {
                        i = i.min(next(48));
                    }
                    (
                        ints(&[(i % 4) as i128, (i / 4 % 4) as i128]),
                        (i / 16) as usize,
                    )
                })
                .collect();
            let mut ends: Vec<usize> = (0..next(6))
                .map(|_| next(len as u64 + 1) as usize)
                .collect();
            ends.extend([0, len]);
            ends.sort_unstable();
            let mut folds: Vec<(ObservedFold, BTreeMap<Point, u64>)> = ends
                .windows(2)
                .map(|w| {
                    let part = &stream[w[0]..w[1]];
                    let mut f = ObservedFold::new(&domain, &classes, Keep::Commonest(k)).unwrap();
                    f.add_all(part, Role::Aim).unwrap();
                    let mut t = BTreeMap::new();
                    for p in part {
                        *t.entry(p.clone()).or_default() += 1;
                    }
                    (f, t)
                })
                .collect();
            while folds.len() > 1 {
                let (b, tb) = folds.swap_remove(next(folds.len() as u64) as usize);
                let j = next(folds.len() as u64) as usize;
                let (a, ta) = &mut folds[j];
                let before = a.drops + b.drops;
                a.merge(&b).unwrap();
                cut += u64::from(a.drops > before);
                for (p, n) in tb {
                    *ta.entry(p).or_default() += n;
                }
                merges += 1;
                check(a, ta, k);
            }
            check(&folds[0].0, &folds[0].1, k);
        }
        assert!(merges > 500 && cut > 100, "{merges} merges, {cut} cut");
    }

    /// The reader takes a merged fold, whose (k + 1) · drops may fall short of seen − kept, and
    /// still refuses one whose drops are more than seen − kept allows. Two folds whose points
    /// together pass `u64::MAX` are refused with `Overflow`, and the fold is left as it was.
    #[test]
    fn a_merged_k_commonest_fold_reads_back_and_the_extremes_are_refused() {
        let domain = vec![ints(&[0, 1])];
        let classes = names(&["n", "y"]);
        let mut f = ObservedFold::new(&domain, &classes, Keep::Commonest(1)).unwrap();
        f.add_all(&[(ints(&[0]), 0), (ints(&[0]), 0)], Role::Aim)
            .unwrap();
        let mut g = ObservedFold::new(&domain, &classes, Keep::Commonest(1)).unwrap();
        g.add_all(&[(ints(&[1]), 1)], Role::Aim).unwrap();
        f.merge(&g).unwrap();
        assert_eq!((f.seen(), f.kept(), f.drops), (3, 1, 1));
        let text = String::from_utf8(f.bytes()).unwrap();
        assert_eq!(ObservedFold::read(text.as_bytes()).unwrap(), f);
        let more = text.replace("drops 1\n1\n", "drops 1\n2\n");
        assert_ne!(more, text);
        assert_eq!(
            reason(
                ObservedFold::read(more.as_bytes()),
                "an observed fold read from bytes"
            ),
            "it keeps 1 point of 3 seen, keeping commonest 1"
        );

        let max = u64::MAX;
        let huge: Vec<u8> = [
            ("record", "observed-fold".to_string()),
            ("keep", "commonest 1".into()),
            ("values", "0 1".into()),
            ("class", "n".into()),
            ("class", "y".into()),
            ("totals", format!("{max} 0")),
            ("drops", (max / 2).to_string()),
            ("seen", max.to_string()),
        ]
        .iter()
        .flat_map(|(n, v)| crate::ground::text::field(n, v))
        .collect();
        let mut big = ObservedFold::read(&huge).unwrap();
        let was = big.clone();
        assert_eq!(
            big.merge(&g),
            Err(Error::Overflow {
                operation: "an observed fold"
            })
        );
        assert_eq!(big, was);
        let mut none = ObservedFold::new(&domain, &classes, Keep::Commonest(1)).unwrap();
        none.merge(&big).unwrap();
        assert_eq!(
            none.bytes(),
            big.bytes(),
            "an empty fold merged takes the other whole"
        );
    }

    /// An observed table's rules never overlap: one rule for each input seen, each fixing every
    /// input. So its reference needs no priority layer. It has three layers, relu, relu, linear,
    /// one AND unit a rule and one output a class, and no layer of r × r places. It decides as the
    /// rule list does, and as the layered compile of the same list does, at every point of the
    /// domain; the fold's result is the same network.
    #[test]
    fn an_observed_tables_reference_grows_with_its_rules_not_their_square() {
        use crate::ground::net::{decide, grid, Act};
        let domain = vec![ints(&(0..8).collect::<Vec<_>>()); 2];
        let classes = names(&["a", "b", "c"]);
        let points: Vec<Point> = (0..150i128)
            .map(|i| (ints(&[i * 5 % 8, i * 3 % 7]), (i % 5 % 3) as usize))
            .collect();
        let o = from_points(&domain, &classes, &points).unwrap();
        let (net, rules, default) = (&o.table.reference, &o.table.rules, o.table.default.unwrap());
        let r = rules.len();
        assert!(r > 40 && !o.conflicts.is_empty(), "{r} rules");
        assert_eq!(net.acts(), [Act::Relu, Act::Relu, Act::Linear]);
        let widths = net.widths();
        assert_eq!((widths.len(), widths[2], widths[3]), (4, r, 3));
        assert!(net.layers().iter().all(|l| l.w_all().len() < r * r));
        let layered = compile_rules(rules, default, 3, &domain, Layout::Layered).unwrap();
        for x in grid(&domain, 2).unwrap() {
            let want = answer(rules, default, &x).unwrap();
            assert_eq!(decide(net, &x).unwrap(), want, "{x:?}");
            assert_eq!(decide(&layered, &x).unwrap(), want, "{x:?}");
        }
        let mut f = ObservedFold::new(&domain, &classes, Keep::All).unwrap();
        f.add_all(&points, Role::Aim).unwrap();
        assert_eq!(f.result().unwrap().reference, *net);
    }

    /// Misra & Gries (1982), Theorem 1, with k + 1 for their k: an (input, class) seen more than
    /// seen / (k + 1) times still holds a counter; and, as their proof counts, each drop takes
    /// one item of each counter, so a count kept falls short of the true count by at most the
    /// number of drops.
    #[test]
    fn the_k_commonest_keep_every_item_seen_more_than_seen_over_k_plus_one_times() {
        let domain = vec![ints(&[0, 1, 2, 3]); 2];
        let classes = names(&["a", "b", "c"]);
        let stream: Vec<Point> = (0..600i128)
            .map(|i| match i {
                _ if i % 3 == 0 => (ints(&[0, 0]), 0),
                _ if i % 5 == 0 => (ints(&[1, 2]), 1),
                _ => (ints(&[i % 4, i / 4 % 4]), (i % 7 % 3) as usize),
            })
            .collect();
        let mut truth: BTreeMap<(Vec<Rational>, usize), u64> = BTreeMap::new();
        for p in &stream {
            *truth.entry(p.clone()).or_default() += 1;
        }
        for k in [1usize, 2, 3, 5, 8, 12] {
            let mut f = ObservedFold::new(&domain, &classes, Keep::Commonest(k)).unwrap();
            f.add_all(&stream, Role::Aim).unwrap();
            let over = |n: u64| n * (k as u64 + 1) > f.seen();
            if k >= 3 {
                assert!(truth.values().any(|&n| over(n)), "k = {k} tests something");
            }
            for ((x, y), &n) in &truth {
                let c = f.counts.get(x).and_then(|m| m.get(y)).copied().unwrap_or(0);
                assert!(c <= n && n - c <= f.drops, "k = {k}, {x:?} {y}: {c} of {n}");
                assert!(
                    !over(n) || c > 0,
                    "k = {k}, {x:?} {y}: {n} seen, no counter"
                );
            }
            assert_eq!(f.seen() - f.kept(), f.drops * (k as u64 + 1));
        }
    }

    #[test]
    fn a_teaching_folds_memory_does_not_grow_with_the_stream() {
        let domain = vec![ints(&(0..64).collect::<Vec<_>>()); 2];
        let classes = names(&["a", "b"]);
        let count = |b: &[u8], name: &str| {
            crate::ground::text::fields(b)
                .unwrap()
                .iter()
                .filter(|(n, _)| n == name)
                .count()
        };
        let mut most = ObservedFold::new(&domain, &classes, keep("commonest 16")).unwrap();
        let mut last = ObservedFold::new(&domain, &classes, keep("last 40")).unwrap();
        let mut small = ObservedFold::new(&domain, &classes, Keep::All).unwrap();
        for round in 0..40i128 {
            let values: Vec<i128> = (0..500i128).map(|i| (i * 37 + round * 11) % 4096).collect();
            let block: Vec<Point> = values
                .iter()
                .map(|v| (ints(&[v % 64, v / 64]), usize::from(v % 5 == 0)))
                .collect();
            most.add_all(&block, Role::Aim).unwrap();
            last.add_all(&block, Role::Select).unwrap();
            let few: Vec<Point> = values
                .iter()
                .map(|v| (ints(&[v % 4, v / 64 % 4]), usize::from(v % 5 == 0)))
                .collect();
            small.add_all(&few, Role::Aim).unwrap();
            assert!(count(&most.bytes(), "count") <= 16);
            assert_eq!(count(&last.bytes(), "item"), 40);
            assert!(count(&small.bytes(), "count") <= 32);
        }
        assert_eq!(
            (most.seen(), last.seen(), small.seen()),
            (20_000, 20_000, 20_000)
        );
    }

    #[test]
    fn what_a_teaching_fold_refuses() {
        let op = "an observed fold";
        let (domain, classes, _) = taught(0);
        assert_eq!(
            reason(ObservedFold::new(&domain, &[], Keep::All), op),
            "there are no classes"
        );
        assert_eq!(
            reason(ObservedFold::new(&[ints(&[0, 0])], &classes, Keep::All), op),
            "input 0 lists 0 twice"
        );
        assert_eq!(
            reason(
                ObservedFold::new(&domain, &classes, keep("only outcome wrong")),
                op
            ),
            "its items carry no outcome"
        );
        let mut f = ObservedFold::new(&domain, &classes, Keep::All).unwrap();
        assert_eq!(reason(f.result(), op), "there are no points");
        assert_eq!(
            reason(f.add(&ints(&[0]), 0, Role::Aim), op),
            "the point gives 1 value and the domain has 2 inputs"
        );
        assert_eq!(
            reason(f.add(&ints(&[0, 9]), 0, Role::Aim), op),
            "the point has 9 at input 1, which the domain does not list"
        );
        assert_eq!(
            reason(
                f.add_all(&obs(&[(&[0, 0], 0), (&[0, 1], 3)]), Role::Aim),
                op
            ),
            "point 1 has class 3, and the classes run from 0 to 2"
        );
        assert_eq!(f.seen(), 0, "a refused list adds nothing");
        let other = ObservedFold::new(&domain, &classes, keep("last 3")).unwrap();
        assert_eq!(
            reason(f.merge(&other), op),
            "the folds are declared differently"
        );
        f.add(&ints(&[1, 2]), 1, Role::Aim).unwrap();
        let text = String::from_utf8(f.bytes()).unwrap();
        assert_eq!(
            text,
            "record 13\nobserved-fold\nkeep 3\nall\nvalues 7\n0 1 2 3\nvalues 7\n0 1 2 3\n\
             class 1\na\nclass 1\nb\nclass 1\nc\ncount 7\n1 2 1 1\nseen 1\n1\n"
        );
        let bytes_op = "an observed fold read from bytes";
        assert_eq!(
            reason(
                ObservedFold::read(text.replace("seen 1\n1", "seen 1\n4").as_bytes()),
                bytes_op
            ),
            "it keeps 1 point of 4 seen, keeping all"
        );
        assert_eq!(
            reason(ObservedFold::read(text.replace("count 7\n1 2 1 1", "count 7\n1 9 1 1").as_bytes()), bytes_op),
            "`count` \"1 9 1 1\" does not read: the point has 9 at input 1, which the domain does not list"
        );
    }
}

#[cfg(test)]
mod naive_bayes_tests {
    use super::*;
    use crate::ground::net::{decide, decide_or_abstain, forward, Mode};
    use crate::ground::seed::Seed;

    /// A document's counts as the network's input.
    fn input(document: &[usize], terms: usize) -> Vec<Rational> {
        let mut x = vec![0i128; terms];
        for t in document {
            if *t < terms {
                x[*t] += 1;
            }
        }
        x.into_iter().map(Rational::integer).collect()
    }

    const DOCS: [(&[usize], usize); 6] = [
        (&[0, 1, 1, 2], 0),
        (&[0, 0, 3], 0),
        (&[2, 4, 4], 1),
        (&[4, 5, 5, 2], 1),
        (&[1, 4], 2),
        (&[7, 3, 3], 2),
    ];

    fn fold() -> NaiveBayesFold {
        let mut f = NaiveBayesFold::new(6, 3).unwrap();
        for (d, c) in DOCS {
            f.add(d, c).unwrap();
        }
        f
    }

    #[test]
    fn the_fold_counts_and_merges_in_any_order() {
        let f = fold();
        assert_eq!(f.documents(), &[2, 2, 2]);
        assert_eq!(f.tokens(), &[7, 7, 4]);
        assert_eq!(f.outside(), 1);
        assert_eq!(
            (f.count(0, 0), f.count(0, 1), f.count(1, 4), f.count(2, 3)),
            (3, 2, 3, 2)
        );
        assert_eq!((f.count(2, 7), f.count(5, 0)), (0, 0));
        assert_eq!(f.distinct(), 10);
        // Three parts, each filled in reverse order, merged in every order and grouping.
        let mut parts = vec![NaiveBayesFold::new(6, 3).unwrap(); 3];
        for (i, (d, c)) in DOCS.iter().enumerate().rev() {
            parts[i % 3].add(d, *c).unwrap();
        }
        let empty = NaiveBayesFold::new(6, 3).unwrap();
        for order in [
            [0, 1, 2],
            [2, 1, 0],
            [1, 0, 2],
            [2, 0, 1],
            [0, 2, 1],
            [1, 2, 0],
        ] {
            let mut left = parts[order[0]].clone();
            left.merge(&parts[order[1]]).unwrap();
            left.merge(&parts[order[2]]).unwrap();
            let mut right = parts[order[1]].clone();
            right.merge(&parts[order[2]]).unwrap();
            let mut grouped = empty.clone();
            grouped.merge(&parts[order[0]]).unwrap();
            grouped.merge(&right).unwrap();
            assert_eq!(left, f);
            assert_eq!(grouped, f);
        }
    }

    #[test]
    fn scores_are_the_definition_and_the_network_gives_them() {
        let f = fold();
        let doc = [1, 4, 4, 9, 2];
        let s = f.scores(&doc, 16).unwrap();
        let l = |n: i128, d: i128| log2_fixed(&Rational::new(n, d).unwrap(), 16).unwrap();
        // Class 0: D_0 = 2 of 6; N_0 = 7, so each estimate is over 6 + 7 = 13.
        assert_eq!(s[0], l(2, 6) + l(1 + 2, 13) + 2 * l(1, 13) + l(1 + 1, 13));
        assert_eq!(s[1], l(2, 6) + l(1, 13) + 2 * l(1 + 3, 13) + l(1 + 2, 13));
        assert_eq!(s[2], l(2, 6) + l(1 + 1, 10) + 2 * l(1 + 1, 10) + l(1, 10));
        let net = f.network(16).unwrap();
        let x = input(&doc, 6);
        let out = forward(&net, &x).unwrap();
        assert_eq!(
            out,
            s.iter().map(|v| Rational::integer(*v)).collect::<Vec<_>>()
        );
        assert_eq!(decide(&net, &x).unwrap(), 1);
        // A document of no known tokens scores its priors, here all equal: the lowest class.
        let blank = f.scores(&[9], 16).unwrap();
        assert_eq!(blank, vec![l(2, 6); 3]);
        assert_eq!(decide(&net, &[Rational::ZERO; 6]).unwrap(), 0);
    }

    #[test]
    fn the_refusals_count_their_classes_in_plain_words() {
        let reason = |r: Result<(), Error>| match r {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("{other:?}"),
        };
        let mut one = NaiveBayesFold::new(3, 1).unwrap();
        let mut two = NaiveBayesFold::new(3, 2).unwrap();
        let said = reason(one.add(&[0], 1));
        assert!(said.contains("class 1; the fold has 1 class"), "{said}");
        assert!(!said.contains("classs"), "{said}");
        let said = reason(two.add(&[0], 2));
        assert!(said.contains("class 2; the fold has 2 classes"), "{said}");
        let said = reason(two.merge(&NaiveBayesFold::new(1, 3).unwrap()));
        assert!(
            said.contains(
                "a fold of 1 term and 3 classes merged into one of 3 terms and 2 classes"
            ),
            "{said}"
        );
        let said = reason(two.merge(&one.clone()));
        assert!(
            said.contains("a fold of 3 terms and 1 class merged into one of 3 terms and 2 classes"),
            "{said}"
        );
    }

    #[test]
    fn refusals() {
        assert!(NaiveBayesFold::new(0, 2).is_err());
        assert!(NaiveBayesFold::new(2, 0).is_err());
        let mut f = NaiveBayesFold::new(3, 2).unwrap();
        assert!(f.scores(&[0], 8).is_err(), "no documents");
        assert!(f.add(&[0], 2).is_err(), "no class 2");
        f.add(&[0, 1], 0).unwrap();
        assert!(f.scores(&[0], 8).is_err(), "class 1 has no documents");
        assert!(f.network(8).is_err());
        f.add(&[], 1).unwrap();
        assert!(f.scores(&[0], LOG2_FRAC_BITS + 1).is_err());
        assert_eq!(f.scores(&[0], LOG2_FRAC_BITS).unwrap().len(), 2);
        assert!(f.merge(&NaiveBayesFold::new(4, 2).unwrap()).is_err());
        assert!(f.merge(&NaiveBayesFold::new(3, 3).unwrap()).is_err());
        // Every overflow leaves the fold as it was: of the documents, the tokens, the tokens
        // outside and a pair, by add and by merge.
        let one = {
            let mut one = NaiveBayesFold::new(3, 2).unwrap();
            one.add(&[2, 7], 1).unwrap();
            one
        };
        let changes: [&dyn Fn(&mut NaiveBayesFold); 4] = [
            &|g| g.documents[1] = u64::MAX,
            &|g| g.tokens[1] = u64::MAX,
            &|g| g.outside = u64::MAX,
            &|g| {
                g.counts.insert((1, 2), u64::MAX);
            },
        ];
        for change in changes {
            let mut before = f.clone();
            change(&mut before);
            let mut added = before.clone();
            assert!(matches!(added.add(&[2, 7], 1), Err(Error::Overflow { .. })));
            assert_eq!(added, before);
            let mut merged = before.clone();
            assert!(matches!(merged.merge(&one), Err(Error::Overflow { .. })));
            assert_eq!(merged, before);
        }
        // A network of more weights than usize holds is refused, not attempted.
        let mut wide = NaiveBayesFold::new(usize::MAX / 2, 3).unwrap();
        for c in 0..3 {
            wide.add(&[0], c).unwrap();
        }
        assert!(matches!(wide.network(8), Err(Error::Overflow { .. })));
    }

    #[test]
    fn a_lead_of_two_per_token_and_one_decides_the_real_posterior() {
        // Against f64 logarithms: S_c in (R_c − 2(1 + n), R_c] for n tokens in the vocabulary,
        // the network's outputs are the scores, and decide_or_abstain at the margin 2n + 1
        // answers, and often, only a class whose real score is the largest. f64 resolves a unit
        // up to f = 24; at f = 48 only the network and the lead are checked here, and
        // tests/test_make.py checks the bound there with sixty-digit logarithms.
        let mut rng = Seed(7).stream("naive bayes");
        let mut answered = 0;
        for round in 0..60 {
            let (terms, classes) = (
                2 + rng.below(9).unwrap() as usize,
                2 + rng.below(3).unwrap() as usize,
            );
            let mut f = NaiveBayesFold::new(terms, classes).unwrap();
            for c in 0..classes {
                for _ in 0..1 + rng.below(6).unwrap() {
                    let len = rng.below(12).unwrap() as usize;
                    let d: Vec<usize> = (0..len)
                        .map(|_| rng.below(terms as u64 + 2).unwrap() as usize)
                        .collect();
                    f.add(&d, c).unwrap();
                }
            }
            let frac = [0, 8, 16, 24, 48][round % 5];
            let net = f.network(frac).unwrap();
            for _ in 0..10 {
                let len = rng.below(10).unwrap() as usize;
                let d: Vec<usize> = (0..len)
                    .map(|_| rng.below(terms as u64 + 2).unwrap() as usize)
                    .collect();
                let known: Vec<usize> = d.iter().copied().filter(|t| *t < terms).collect();
                let n = known.len() as i128;
                let s = f.scores(&d, frac).unwrap();
                let x = input(&d, terms);
                let out = forward(&net, &x).unwrap();
                assert_eq!(
                    out,
                    s.iter().map(|v| Rational::integer(*v)).collect::<Vec<_>>()
                );
                let total: u64 = f.documents().iter().sum();
                let scale = (frac as f64).exp2();
                let real: Vec<f64> = (0..classes)
                    .map(|c| {
                        let mut r = (f.documents()[c] as f64 / total as f64).log2();
                        for t in &known {
                            let est =
                                (1 + f.count(c, *t)) as f64 / (terms as u64 + f.tokens()[c]) as f64;
                            r += est.log2();
                        }
                        r * scale
                    })
                    .collect();
                // f64's own rounding, relative to the size of the sum: far below a unit here.
                let precise = frac <= 24;
                let slack = 1e-12 * (1.0 + real.iter().fold(0.0_f64, |m, r| m.max(r.abs())));
                for c in (0..classes).filter(|_| precise) {
                    let sc = s[c] as f64;
                    assert!(sc <= real[c] + slack, "{sc} above {}", real[c]);
                    assert!(sc > real[c] - 2.0 * (1 + n) as f64 - slack);
                }
                let margin = Rational::integer(2 * n + 1);
                if let Some(c) = decide_or_abstain(&net, &x, &margin, Mode::Exact).unwrap() {
                    answered += 1;
                    for o in 0..classes {
                        if o != c {
                            assert!(s[c] - s[o] >= 2 * (1 + n));
                            assert!(!precise || real[c] > real[o]);
                        }
                    }
                }
            }
        }
        assert!(answered > 100, "{answered} answers");
    }
}

#[cfg(test)]
mod bayes_prefix_tests {
    use super::*;

    fn r(n: i128) -> Rational {
        Rational::integer(n)
    }

    /// E: every probability a power of two, so every logarithm exact.
    fn e() -> NaiveBayesFold {
        let mut f = NaiveBayesFold::new(4, 2).unwrap();
        f.add(&[0, 0, 0, 1], 0).unwrap();
        f.add(&[2, 2, 2, 3], 1).unwrap();
        f
    }

    /// N: the fold of the naive Bayes doc example.
    fn n() -> NaiveBayesFold {
        let mut f = NaiveBayesFold::new(3, 2).unwrap();
        f.add(&[0, 0, 1], 0).unwrap();
        f.add(&[2, 2, 1], 1).unwrap();
        f
    }

    /// Q: seven empty documents of class 0 and one of class 1.
    fn q() -> NaiveBayesFold {
        let mut f = NaiveBayesFold::new(2, 2).unwrap();
        for _ in 0..7 {
            f.add(&[], 0).unwrap();
        }
        f.add(&[], 1).unwrap();
        f
    }

    /// T: three terms, three classes.
    fn t() -> NaiveBayesFold {
        let mut f = NaiveBayesFold::new(3, 3).unwrap();
        f.add(&[0, 0, 1], 0).unwrap();
        f.add(&[1, 1, 2], 1).unwrap();
        f.add(&[2, 2, 0], 2).unwrap();
        f
    }

    /// M: every count at `u64::MAX`, from 2^64 - 1 copies of two documents.
    fn m() -> NaiveBayesFold {
        let mut base = NaiveBayesFold::new(2, 2).unwrap();
        base.add(&[0], 0).unwrap();
        base.add(&[1], 1).unwrap();
        let mut doubled = vec![base];
        for i in 1..64 {
            let mut g = doubled[i - 1].clone();
            g.merge(&doubled[i - 1]).unwrap();
            doubled.push(g);
        }
        let mut all = doubled[0].clone();
        for g in &doubled[1..] {
            all.merge(g).unwrap();
        }
        assert_eq!(all.documents(), [u64::MAX, u64::MAX]);
        assert_eq!((all.count(0, 0), all.count(1, 1)), (u64::MAX, u64::MAX));
        all
    }

    /// `(words, known, leader, runner_up, leader_score, runner_up_score)`.
    type Row = (Option<usize>, usize, usize, usize, i128, i128);

    fn row(p: &BayesPrefix) -> Row {
        (
            p.words(),
            p.known(),
            p.leader(),
            p.runner_up(),
            p.leader_score(),
            p.runner_up_score(),
        )
    }

    /// The answer, held to its row, bar, bytes and digest, and passed by the checker.
    #[allow(clippy::too_many_arguments)]
    fn holds(
        fold: &NaiveBayesFold,
        document: &[usize],
        odds: Rational,
        f: u32,
        bar: i128,
        want: Row,
        size: usize,
        digest: &str,
    ) -> BayesPrefix {
        let p = bayes_prefix(fold, document, &odds, f).unwrap();
        assert_eq!(row(&p), want, "{document:?} at odds {odds}, {f} places");
        assert_eq!(
            (p.bar(), p.total(), p.frac_bits()),
            (bar, document.len(), f)
        );
        assert_eq!(*p.odds(), odds);
        if size > 0 {
            assert_eq!(p.bytes().len(), size, "{}", p.text());
        }
        if !digest.is_empty() {
            assert_eq!(p.digest(), digest, "{}", p.text());
        }
        assert_eq!(
            verify_bayes_prefix(fold, document, &p).unwrap(),
            Vec::<String>::new()
        );
        p
    }

    #[test]
    fn the_worked_examples_of_two_classes_whose_logarithms_are_exact() {
        let p = holds(
            &e(),
            &[0, 0, 0, 0],
            r(8),
            16,
            196608,
            (Some(2), 2, 0, 1, -196608, -458752),
            131,
            "8e656b67a401f2394106c874eb21ff29ed8460051254df493442bc79bcddf2ed",
        );
        assert_eq!(
            p.text(),
            "bayes-prefix\nodds 8\nplaces 16\nbar 196608\ntotal 4\nwords 2\nknown 2\nleader 0\nrunner-up 1\nleader-score -196608\nrunner-up-score -458752\n"
        );
        assert_eq!((p.at(), p.width(), p.proved_lead()), (2, 6, 262138));
        // One word earlier the lead is 131072, short of the bar.
        let one = bayes_prefix(&e(), &[0], &r(8), 16).unwrap();
        assert_eq!(one.words(), None);
        assert_eq!(one.leader_score() - one.runner_up_score(), 131072);
        holds(
            &e(),
            &[0, 0, 0, 0],
            r(16),
            16,
            262144,
            (Some(3), 3, 0, 1, -262144, -655360),
            0,
            "cb8abf20e4497156e4fa465fc6626bcc715f6476da66e1eaa6d39fdd1a8c9a7d",
        );
        holds(
            &e(),
            &[0, 2, 0, 2],
            r(1),
            16,
            0,
            (Some(1), 1, 0, 1, -131072, -262144),
            126,
            "0af57e4feba9bfca8eb97131d71b53aeb5944c1e778a5d839457d84f2aff26e5",
        );
        // 9 lies outside the vocabulary: a word that moves no score.
        holds(
            &e(),
            &[0, 9, 0, 0],
            r(8),
            16,
            196608,
            (Some(3), 2, 0, 1, -196608, -458752),
            0,
            "7cdc3c426c6a32b2304cd60e29f95b339e104af3e92a7e554f0eac481d308a9c",
        );
        holds(
            &e(),
            &[],
            r(1),
            16,
            0,
            (None, 0, 0, 1, -65536, -65536),
            0,
            "5afd31039b569f29f55d7f298899bde5bb1b73a2cfdbc0bc7c79aeab20e01f93",
        );
        holds(
            &e(),
            &[0],
            r(1),
            16,
            0,
            (Some(1), 1, 0, 1, -131072, -262144),
            126,
            "cd64dee961da8c537c21a53c1b70c8a3d1309db5cf5acf228813f5fb4ccb22f0",
        );
        // At 0 places the width outruns this fold's two bits a word.
        holds(
            &e(),
            &[0],
            r(1),
            0,
            0,
            (None, 1, 0, 1, -2, -4),
            118,
            "f0bff613b9b905912e1b1df74461a593d98f7fcfc7e3a71737b71141af44e93d",
        );
        holds(
            &e(),
            &[0, 0, 0],
            r(1),
            0,
            0,
            (None, 3, 0, 1, -4, -10),
            119,
            "a049b8856a08630f125a55824f5096801125343893df0e809e018e8508f624ab",
        );
        // Odds of 9 and of a hair above 9 give the same bar and the same answer.
        holds(
            &e(),
            &[0, 0, 0, 0],
            r(9),
            16,
            207746,
            (Some(2), 2, 0, 1, -196608, -458752),
            131,
            "a539e3665cbda236e707099b08319ee1fdc3c71fe1903b9d319e93e40a435f6d",
        );
        let hair = Rational::new(9 * (1i128 << 100) + 1, 1i128 << 100).unwrap();
        let p = holds(
            &e(),
            &[0, 0, 0, 0],
            hair,
            16,
            207746,
            (Some(2), 2, 0, 1, -196608, -458752),
            194,
            "1e07e995231de999f9820c2db24c5fe0387fbc5ecabfefa47a0b1c93c1ac9ba7",
        );
        assert!(p
            .text()
            .contains("odds 11408855402054064613470328848385/1267650600228229401496703205376\n"));
    }

    #[test]
    fn the_worked_examples_whose_logarithms_are_enclosed() {
        let p = holds(
            &n(),
            &[0, 0, 0, 0],
            r(19),
            16,
            278394,
            (Some(3), 3, 0, 1, -262144, -573763),
            132,
            "82ea3313339213f59d009792f70ab7667d5a9db5ed68b0f1a1496f6b2ceab566",
        );
        assert_eq!(log2_fixed(&r(19), 16).unwrap(), 278392);
        assert!(p.text().ends_with("runner-up-score -573763\n"));
        holds(
            &n(),
            &[0, 0, 0, 0],
            r(19),
            48,
            1195685297915090,
            (Some(3), 3, 0, 1, -1125899906842624, -2464281755775877),
            0,
            "899026d117861965ebd0c71eb255fa0943fb47a441aeae45c77c5026dd7a211b",
        );
        // The two classes stay level, and the tie names class 0.
        holds(
            &n(),
            &[1, 1, 1, 1],
            r(1),
            16,
            0,
            (None, 4, 0, 1, -481028, -481028),
            129,
            "5a60f1593f7e2d91acf7d653a1588cc31b7bdd5151e46eeb061c2830aad9284a",
        );
        holds(
            &n(),
            &[2, 0, 2, 2, 2],
            Rational::new(3, 2).unwrap(),
            16,
            38338,
            (Some(1), 1, 1, 0, -131072, -234945),
            0,
            "97d2c7e576b542548fef2e4c29ff1b843d4de54576ecd8e86a462b472f4fc839",
        );
        // The priors alone clear.
        holds(
            &q(),
            &[],
            r(4),
            16,
            131072,
            (Some(0), 0, 0, 1, -12626, -196608),
            130,
            "ae8fa6f9653549a53b59e2bebf1ed8748f5b3891431f799d4dcf99fa8dfa09fe",
        );
        holds(
            &q(),
            &[1, 1],
            r(4),
            16,
            131072,
            (Some(0), 0, 0, 1, -12626, -196608),
            130,
            "155fdbea3689c7e22fedcbd1713724bdeb38e61f0c841ccfa90429bfb03e62fa",
        );
        // The ratio is 7, which is not above 7.
        holds(
            &q(),
            &[],
            r(7),
            16,
            183984,
            (None, 0, 0, 1, -12626, -196608),
            133,
            "aca7b83a44809ad175e7c2415a131f4d456a22c7ad2fae4598b44dd8820f5a19",
        );
        holds(
            &q(),
            &[0, 1],
            r(8),
            16,
            196608,
            (None, 2, 0, 1, -143698, -327680),
            134,
            "b21fe7253e7782b436e089eb596ba607c31412463555fcda4aee2a50db0bb53d",
        );
        holds(
            &t(),
            &[0, 0, 0, 0, 0],
            r(3),
            16,
            103874,
            (Some(3), 3, 0, 2, -300481, -415492),
            0,
            "1dd68e15467e9f775bf3173b1d6f40a36acc7eb65acc7acda88a399d38f31196",
        );
        holds(
            &t(),
            &[0, 1, 2, 0, 1, 2],
            r(1),
            16,
            0,
            (Some(1), 1, 0, 2, -169409, -207746),
            126,
            "0d06cf46948ef8fa194625ebf603e584ca3ba8351f5f833da784e081eae88a6a",
        );
    }

    #[test]
    fn the_extreme_odds_and_counts_are_answered() {
        holds(
            &n(),
            &[0, 0, 0, 0, 0],
            r(i128::MAX),
            48,
            35747322042253313,
            (None, 5, 0, 1, -1688849860263936, -3919486275152691),
            203,
            "f58b5fe57ba57e9c7bf89c8468b3fe54b7b99b9e99074e633dfeff2019bb54ca",
        );
        let near = Rational::new(i128::MAX, i128::MAX - 1).unwrap();
        assert_eq!(log2_fixed(&near, 48).unwrap(), 0);
        holds(
            &n(),
            &[0, 0, 0, 0, 0],
            near,
            48,
            2,
            (Some(1), 1, 0, 1, -562949953421312, -1009077236399063),
            223,
            "6ac48e2cb46340397e52f3757293e6bb2f94aa583df45689133096546bec23a6",
        );
        let m = m();
        holds(
            &m,
            &[0, 0],
            r(2),
            48,
            281474976710656,
            (Some(1), 1, 0, 1, -281474976710657, -18295873486192641),
            160,
            "f90c20f3e2c7330ebd036bd00bd430abb2cd2c0bcf5f6bf60d98fd2a40745769",
        );
        holds(
            &m,
            &[0],
            r(2),
            48,
            281474976710656,
            (Some(1), 1, 0, 1, -281474976710657, -18295873486192641),
            160,
            "52c18eeddaaa6defc1e1da662330a6bebec3df0ddb5af5db2d4baab845294a62",
        );
        // A token at usize::MAX is a word outside the vocabulary.
        let p = bayes_prefix(&e(), &[usize::MAX, 0, 0], &r(8), 16).unwrap();
        assert_eq!((p.words(), p.known(), p.total()), (Some(3), 2, 3));
        // 0 and 48 places are answered.
        assert!(bayes_prefix(&e(), &[0], &r(2), 0).is_ok());
        assert!(bayes_prefix(&e(), &[0], &r(2), 48).is_ok());
    }

    fn refused(result: Result<BayesPrefix, Error>) -> String {
        match result {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, PREFIX);
                reason
            }
            other => panic!("not refused as outside the domain: {other:?}"),
        }
    }

    #[test]
    fn every_refusal_in_its_order() {
        let (fold, doc) = (e(), [0usize, 0]);
        // 1. too many places, before the odds are read.
        for f in [49, u32::MAX] {
            assert!(refused(bayes_prefix(&fold, &doc, &r(0), f)).contains("binary places"));
        }
        // 2. odds below 1.
        for odds in [
            r(0),
            Rational::new(1, 2).unwrap(),
            r(-3),
            r(i128::MIN),
            Rational::new(1, i128::MAX).unwrap(),
        ] {
            assert!(refused(bayes_prefix(&fold, &doc, &odds, 16)).contains("odds"));
        }
        // 3. a fold of one class, before its documents are looked at.
        let one = NaiveBayesFold::new(3, 1).unwrap();
        assert!(refused(bayes_prefix(&one, &doc, &r(2), 16)).contains("one class"));
        assert!(
            verify_bayes_prefix(&one, &doc, &bayes_prefix(&fold, &doc, &r(2), 16).unwrap())
                .is_err()
        );
        // 4. more classes than the cap.
        let wide = NaiveBayesFold::new(1, BAYES_PREFIX_MAX_CLASSES + 1).unwrap();
        assert!(refused(bayes_prefix(&wide, &[], &r(2), 16)).contains("at most 65536"));
        // 5. words times classes past the cap, formed without overflow.
        let mut many = NaiveBayesFold::new(1, BAYES_PREFIX_MAX_CLASSES).unwrap();
        for c in 0..BAYES_PREFIX_MAX_CLASSES {
            many.add(&[], c).unwrap();
        }
        assert!(refused(bayes_prefix(&many, &[7; 257], &r(2), 16)).contains("at most 16777216"));
        let long = vec![9usize; (1 << 23) + 1];
        assert!(refused(bayes_prefix(&fold, &long, &r(2), 16)).contains("at most 16777216"));
        // 6. a fold of no documents; then a class of none, the lowest such named.
        let empty = NaiveBayesFold::new(3, 2).unwrap();
        assert!(refused(bayes_prefix(&empty, &doc, &r(2), 16)).contains("no documents"));
        let mut gap = NaiveBayesFold::new(3, 3).unwrap();
        gap.add(&[0], 0).unwrap();
        assert!(refused(bayes_prefix(&gap, &doc, &r(2), 16)).contains("class 1 has no documents"));
        // The checker meets refusals 3 to 6 as refusals.
        let p = bayes_prefix(&fold, &doc, &r(2), 16).unwrap();
        for bad in [&wide, &empty, &gap] {
            assert!(verify_bayes_prefix(bad, &doc, &p).is_err());
        }
        assert!(verify_bayes_prefix(&many, &[7; 257], &p).is_err());
        assert!(verify_bayes_prefix(&fold, &long, &p).is_err());
    }

    #[test]
    fn the_caps_themselves_are_answered() {
        let mut many = NaiveBayesFold::new(1, BAYES_PREFIX_MAX_CLASSES).unwrap();
        for c in 0..BAYES_PREFIX_MAX_CLASSES {
            many.add(&[], c).unwrap();
        }
        let p = bayes_prefix(&many, &[7; 256], &r(1), 16).unwrap();
        assert_eq!((p.words(), p.known(), p.total()), (None, 0, 256));
        assert!(verify_bayes_prefix(&many, &[7; 256], &p)
            .unwrap()
            .is_empty());
        let long = vec![9usize; 1 << 23];
        let p = bayes_prefix(&e(), &long, &r(2), 16).unwrap();
        assert_eq!((p.words(), p.known(), p.total()), (None, 0, 1 << 23));
        assert!(verify_bayes_prefix(&e(), &long, &p).unwrap().is_empty());
    }

    #[test]
    fn the_constructor_refuses_what_no_answer_holds() {
        let ok = |odds: Rational,
                  f: u32,
                  bar: i128,
                  total: usize,
                  words: Option<usize>,
                  known: usize,
                  a: usize,
                  b: usize,
                  sa: i128,
                  sb: i128| {
            BayesPrefix::new(odds, f, bar, total, words, known, a, b, sa, sb)
        };
        assert!(ok(r(1), 16, 0, 4, Some(2), 2, 0, 1, -5, -9).is_ok());
        let big = 1i128 << 100;
        for bad in [
            ok(Rational::new(1, 2).unwrap(), 16, 0, 4, None, 0, 0, 1, 0, 0),
            ok(r(1), 49, 0, 4, None, 0, 0, 1, 0, 0),
            ok(r(1), 16, -1, 4, None, 0, 0, 1, 0, 0),
            ok(r(1), 16, big + 1, 4, None, 0, 0, 1, 0, 0),
            ok(r(1), 16, 0, (1 << 24) + 1, None, 0, 0, 1, 0, 0),
            ok(r(1), 16, 0, 4, Some(5), 0, 0, 1, 0, 0),
            ok(r(1), 16, 0, 4, Some(2), 3, 0, 1, 0, 0),
            ok(r(1), 16, 0, 4, None, 5, 0, 1, 0, 0),
            ok(r(1), 16, 0, 4, None, 0, 1, 1, 0, 0),
            ok(r(1), 16, 0, 4, None, 0, 0, 1, big + 1, 0),
            ok(r(1), 16, 0, 4, None, 0, 0, 1, 0, -big - 1),
            ok(r(1), 16, 0, 4, None, 0, 0, 1, -3, 2),
            ok(r(1), 16, 0, 4, None, 0, 1, 0, 2, 2),
        ] {
            refused(bad);
        }
        assert!(ok(r(1), 16, big, 1 << 24, None, 1 << 24, 0, 1, big, -big).is_ok());
        let p = ok(r(1), 48, big, 1 << 24, None, 1 << 24, 0, 1, big, -big).unwrap();
        assert_eq!(p.proved_lead(), 2 * big - 2 * (1 + (1i128 << 24)));
    }

    /// The numerator of each class's exact posterior after `document`, as a fraction.
    fn exact(fold: &NaiveBayesFold, document: &[usize]) -> Vec<Rational> {
        let all: i128 = fold.documents().iter().map(|d| i128::from(*d)).sum();
        let v = fold.terms() as i128;
        (0..fold.classes())
            .map(|c| {
                let mut p = Rational::new(i128::from(fold.documents()[c]), all).unwrap();
                for &t in document.iter().filter(|t| **t < fold.terms()) {
                    let w = Rational::new(
                        1 + i128::from(fold.count(c, t)),
                        v + i128::from(fold.tokens()[c]),
                    )
                    .unwrap();
                    p = p.checked_mul(&w).unwrap();
                }
                p
            })
            .collect()
    }

    /// Every fold of two classes with each class's term counts in 0 to 2 and documents in 1 to 2.
    fn small_folds() -> Vec<NaiveBayesFold> {
        let mut folds = Vec::new();
        for code in 0..324u32 {
            let mut f = NaiveBayesFold::new(2, 2).unwrap();
            let mut x = code;
            for c in 0..2 {
                let (n0, n1, d) = ((x % 3) as usize, ((x / 3) % 3) as usize, (x / 9) % 2 + 1);
                x /= 18;
                let mut first = vec![0usize; n0];
                first.extend(vec![1usize; n1]);
                f.add(&first, c).unwrap();
                if d == 2 {
                    f.add(&[], c).unwrap();
                }
            }
            folds.push(f);
        }
        folds
    }

    fn documents(longest: usize) -> Vec<Vec<usize>> {
        let mut all = vec![vec![]];
        let mut last = vec![vec![]];
        for _ in 0..longest {
            last = last
                .iter()
                .flat_map(|d: &Vec<usize>| (0..3).map(move |t| [d.clone(), vec![t]].concat()))
                .collect();
            all.extend(last.clone());
        }
        all
    }

    #[test]
    fn a_prefix_that_clears_proves_the_odds_in_exact_fractions() {
        let odds = [r(1), Rational::new(3, 2).unwrap(), r(2), r(3), r(19)];
        let (mut cleared, mut read) = (0, 0);
        for fold in small_folds() {
            for d in documents(3) {
                for o in &odds {
                    for f in [0, 1, 16, 48] {
                        let p = bayes_prefix(&fold, &d, o, f).unwrap();
                        read += 1;
                        // B1: the scores of the fold at the reported position.
                        let s = fold.scores(&d[..p.at()], f).unwrap();
                        assert_eq!(
                            (s[p.leader()], s[p.runner_up()]),
                            (p.leader_score(), p.runner_up_score())
                        );
                        // B3: the least position that clears.
                        for j in 0..p.at() {
                            assert_eq!(bayes_prefix(&fold, &d[..j], o, f).unwrap().words(), None);
                        }
                        assert_eq!(p.words().is_some(), p.proved_lead() >= p.bar());
                        assert!(verify_bayes_prefix(&fold, &d, &p).unwrap().is_empty());
                        if let Some(n) = p.words() {
                            cleared += 1;
                            // B4: P_leader > odds · P_c for the other class, and the share.
                            let e = exact(&fold, &d[..n]);
                            let (a, b) = (e[p.leader()], e[p.runner_up()]);
                            assert!(a > o.checked_mul(&b).unwrap(), "{d:?} {o} {f}");
                            let share = a.checked_div(&a.checked_add(&b).unwrap()).unwrap();
                            let floor = o
                                .checked_div(&o.checked_add(&Rational::ONE).unwrap())
                                .unwrap();
                            assert!(share > floor);
                        }
                    }
                }
            }
        }
        assert_eq!(read, 324 * 40 * 20);
        assert!(cleared > 10_000, "{cleared} cleared of {read}");
    }

    #[test]
    fn the_answer_rests_on_its_prefix_and_an_unknown_token_is_a_word() {
        let (fold, d) = (n(), vec![0usize, 0, 0, 0, 1, 2]);
        let p = bayes_prefix(&fold, &d, &r(19), 16).unwrap();
        let n = p.words().unwrap();
        for j in n..=d.len() {
            let q = bayes_prefix(&fold, &d[..j], &r(19), 16).unwrap();
            assert_eq!(row(&q), row(&p));
            assert_eq!(q.total(), j);
        }
        // B6: a token outside the vocabulary before the answer moves it one word on.
        let mut before = d.clone();
        before.insert(1, 3);
        let q = bayes_prefix(&fold, &before, &r(19), 16).unwrap();
        assert_eq!(q.words(), Some(n + 1));
        assert_eq!(
            (q.known(), q.leader_score(), q.runner_up_score()),
            (p.known(), p.leader_score(), p.runner_up_score())
        );
        let mut after = d.clone();
        after.insert(n, usize::MAX);
        let q = bayes_prefix(&fold, &after, &r(19), 16).unwrap();
        assert_eq!(row(&q), row(&p));
        assert_eq!(q.total(), d.len() + 1);
        // B7: the classes renumbered change the leader and the runner-up only.
        let mut swapped = NaiveBayesFold::new(3, 2).unwrap();
        swapped.add(&[0, 0, 1], 1).unwrap();
        swapped.add(&[2, 2, 1], 0).unwrap();
        let q = bayes_prefix(&swapped, &d, &r(19), 16).unwrap();
        assert_eq!(
            (q.words(), q.known(), q.bar()),
            (p.words(), p.known(), p.bar())
        );
        assert_eq!(
            (q.leader_score(), q.runner_up_score()),
            (p.leader_score(), p.runner_up_score())
        );
        assert_eq!((q.leader(), q.runner_up()), (1, 0));
    }

    #[test]
    fn the_checker_refuses_every_field_changed_unless_it_is_the_answer_too() {
        let cases: Vec<(NaiveBayesFold, Vec<usize>, Rational, u32)> = vec![
            (e(), vec![0, 0, 0, 0], r(8), 16),
            (n(), vec![0, 0, 0, 0], r(19), 16),
            (n(), vec![1, 1, 1, 1], r(1), 16),
            (q(), vec![], r(4), 16),
            (t(), vec![0, 0, 0, 0, 0], r(3), 16),
            (n(), vec![2, 0, 2, 2, 2], Rational::new(3, 2).unwrap(), 16),
        ];
        for (fold, d, odds, f) in cases {
            let p = bayes_prefix(&fold, &d, &odds, f).unwrap();
            // The control: the true value rebuilt from its own fields passes.
            let again = BayesPrefix::new(
                *p.odds(),
                p.frac_bits(),
                p.bar(),
                p.total(),
                p.words(),
                p.known(),
                p.leader(),
                p.runner_up(),
                p.leader_score(),
                p.runner_up_score(),
            )
            .unwrap();
            assert!(verify_bayes_prefix(&fold, &d, &again).unwrap().is_empty());
            let twice = p.odds().checked_mul(&r(2)).unwrap();
            let flip = match p.words() {
                Some(_) => None,
                None => Some(p.total()),
            };
            let forged = [
                BayesPrefix::new(
                    twice,
                    p.frac_bits,
                    p.bar,
                    p.total,
                    p.words,
                    p.known,
                    p.leader,
                    p.runner_up,
                    p.leader_score,
                    p.runner_up_score,
                ),
                BayesPrefix::new(
                    p.odds,
                    p.frac_bits + 1,
                    p.bar,
                    p.total,
                    p.words,
                    p.known,
                    p.leader,
                    p.runner_up,
                    p.leader_score,
                    p.runner_up_score,
                ),
                BayesPrefix::new(
                    p.odds,
                    p.frac_bits,
                    p.bar + 1,
                    p.total,
                    p.words,
                    p.known,
                    p.leader,
                    p.runner_up,
                    p.leader_score,
                    p.runner_up_score,
                ),
                BayesPrefix::new(
                    p.odds,
                    p.frac_bits,
                    p.bar,
                    p.total + 1,
                    p.words,
                    p.known,
                    p.leader,
                    p.runner_up,
                    p.leader_score,
                    p.runner_up_score,
                ),
                BayesPrefix::new(
                    p.odds,
                    p.frac_bits,
                    p.bar,
                    p.total,
                    flip,
                    p.known,
                    p.leader,
                    p.runner_up,
                    p.leader_score,
                    p.runner_up_score,
                ),
                BayesPrefix::new(
                    p.odds,
                    p.frac_bits,
                    p.bar,
                    p.total,
                    p.words,
                    p.known + 1,
                    p.leader,
                    p.runner_up,
                    p.leader_score,
                    p.runner_up_score,
                ),
                BayesPrefix::new(
                    p.odds,
                    p.frac_bits,
                    p.bar,
                    p.total,
                    p.words,
                    p.known,
                    p.runner_up,
                    p.leader,
                    p.leader_score,
                    p.runner_up_score,
                ),
                BayesPrefix::new(
                    p.odds,
                    p.frac_bits,
                    p.bar,
                    p.total,
                    p.words,
                    p.known,
                    p.leader,
                    p.runner_up,
                    p.leader_score + 1,
                    p.runner_up_score,
                ),
                BayesPrefix::new(
                    p.odds,
                    p.frac_bits,
                    p.bar,
                    p.total,
                    p.words,
                    p.known,
                    p.leader,
                    p.runner_up,
                    p.leader_score,
                    p.runner_up_score - 1,
                ),
            ];
            for v in forged.into_iter().flatten() {
                let truth = bayes_prefix(&fold, &d, v.odds(), v.frac_bits()).unwrap();
                let reasons = verify_bayes_prefix(&fold, &d, &v).unwrap();
                assert_eq!(
                    reasons.is_empty(),
                    v == truth,
                    "{} gave {reasons:?}",
                    v.text()
                );
            }
        }
    }

    #[test]
    fn a_full_document_at_the_release_build() {
        let mut fold = NaiveBayesFold::new(64, 2).unwrap();
        let d: Vec<usize> = (0..4096).map(|i| (i * 7) % 64).collect();
        fold.add(&d[..2048], 0).unwrap();
        fold.add(&d[2048..], 1).unwrap();
        let p = bayes_prefix(&fold, &d, &r(1 << 40), 48).unwrap();
        assert!(verify_bayes_prefix(&fold, &d, &p).unwrap().is_empty());
        assert_eq!(p.total(), 4096);
    }

    #[test]
    fn the_refusals_and_the_reasons_are_plain_words_and_figures() {
        // The caps name their classes in the plural, the method and the checker alike.
        let wide = NaiveBayesFold::new(1, BAYES_PREFIX_MAX_CLASSES + 1).unwrap();
        let method = refused(bayes_prefix(&wide, &[], &r(2), 16));
        assert!(method.contains("65537 classes; at most 65536"), "{method}");
        let mut many = NaiveBayesFold::new(1, BAYES_PREFIX_MAX_CLASSES).unwrap();
        for c in 0..BAYES_PREFIX_MAX_CLASSES {
            many.add(&[], c).unwrap();
        }
        let method = refused(bayes_prefix(&many, &[7; 257], &r(2), 16));
        assert!(method.contains("257 words times 65536 classes"), "{method}");
        let p = bayes_prefix(&e(), &[0, 0], &r(2), 16).unwrap();
        for bad in [&wide, &many] {
            match verify_bayes_prefix(bad, &[7; 257], &p) {
                Err(Error::OutsideDomain { reason, .. }) => {
                    assert!(!reason.contains("classs"), "{reason}")
                }
                other => panic!("not refused: {other:?}"),
            }
        }
        // A bar that is not the odds' is named by its figures, not by a Rust value.
        let (fold, d) = (e(), [0usize, 0, 0, 0]);
        let p = bayes_prefix(&fold, &d, &r(8), 16).unwrap();
        let forged = BayesPrefix::new(
            r(8),
            16,
            p.bar() + 1,
            4,
            p.words(),
            p.known(),
            0,
            1,
            p.leader_score(),
            p.runner_up_score(),
        )
        .unwrap();
        let reasons = verify_bayes_prefix(&fold, &d, &forged).unwrap();
        assert_eq!(
            reasons,
            vec!["a bar of 196609, where the odds give 196608".to_string()]
        );
    }

    #[test]
    fn the_checker_calls_nothing_of_the_method() {
        // T7: the checker writes its own refusals and calls nothing of the method, of the fold's
        // scores or of the fold's private parts, beyond the number types.
        // The source is read as it is checked out, and again with a carriage return before every
        // line feed, as a checkout on Windows writes it.
        let source = include_str!("data.rs");
        for text in [source.to_string(), source.replace('\n', "\r\n")] {
            let start = text
                .find("pub fn verify_bayes_prefix(")
                .expect("the checker");
            let body = &text[start..start + text[start..].find("\n}").expect("its end")];
            for name in [
                "prefix_overflow",
                "prefix_admit",
                " bayes_prefix(",
                ".scores(",
                ".priors(",
                ".weight(",
            ] {
                assert!(!body.contains(name), "the checker reaches {name}");
            }
        }
    }
}
