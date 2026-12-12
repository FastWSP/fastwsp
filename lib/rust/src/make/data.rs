//! `data`: rule tables with reference networks; every allowed parameter checked; relabelled and feature twins; aim, select, report split.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - DATA-RULE-TABLE rule tables with reference networks: [`from_rule`], [`from_rules`], implemented
//! - DATA-EVERY-DRAW every allowed parameter checked: [`check_every_draw`], implemented
//! - DATA-TWINS relabelled and feature twins: [`relabel_twin`], [`feature_twin`], implemented
//! - DATA-SPLIT aim, select, report split: [`split`], implemented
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

use crate::ground::net::{grid, Act, Layer, Mode, Network};
use crate::ground::num::Rational;
use crate::ground::seed::Seed;
use crate::law::count::Layout;
use crate::law::table::{agreement, Point};
use crate::make::build::{compile_rules, curve, parity, Comparison, Relation, Rule};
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
    /// `D1` to `D8`, or `rules` for a list of one's own; a twin adds what was done to it.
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
    /// Every point with the rule's answer.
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
    let row = out.w_all().to_vec();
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
        w[t * cols..(t + 1) * cols].copy_from_slice(&l.w_all()[y * cols..(y + 1) * cols]);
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
            format!("the table has {d} features; {i} and {j} must be among 0..{d}"),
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
    let mut w = first.w_all().to_vec();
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

/// Splits a table into aim, select and report (NB §4.3), class by class.
///
/// - A table of fewer than `4 · minimum` points is not split: the whole table plays every role.
/// - Otherwise each class in turn, in class order (a curve is one class), shuffles its points,
///   taken in table order, by Fisher–Yates from the top: for `top = n − 1` down to `1`, exchange
///   place `top` with place `below(top + 1)`, all classes drawing from the one stream
///   `data.split`. The first `⌊n/2⌋` go to aim, the next `⌊n/4⌋` to select, the rest to report.
/// - Each part keeps table order. A class of at least 4 points appears in every part, and no
///   point is in two parts or left out.
///
/// Refused: a `minimum` of 0, and a split that would leave a part under `minimum` points, so a
/// table too small for three parts is never split into an empty one.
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
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    match &table.points {
        Points::Classes(p) => {
            for (i, (_, y)) in p.iter().enumerate() {
                groups.entry(*y).or_default().push(i);
            }
        }
        Points::Values(_) => {
            groups.insert(0, (0..n).collect());
        }
    }
    let mut stream = seed.stream("data.split");
    let (mut aim, mut select, mut report) = (Vec::new(), Vec::new(), Vec::new());
    for mut g in groups.into_values() {
        for top in (1..g.len()).rev() {
            let k = stream.below(top as u64 + 1)? as usize;
            g.swap(top, k);
        }
        let (a, s) = (g.len() / 2, g.len() / 4);
        aim.extend_from_slice(&g[..a]);
        select.extend_from_slice(&g[a..a + s]);
        report.extend_from_slice(&g[a + s..]);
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
}
