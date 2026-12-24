//! `read`: the form of a reading; grader: agreement and size; structure reader; position reader (the control); general reader.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - READ-DECISION-LIST the form of a reading: [`RuleList`], implemented
//! - READ-GRADE grader: agreement and size: [`grade`], implemented
//! - READ-STRUCTURE structure reader: [`by_structure`], [`MATCHINGS`], implemented
//! - READ-POSITION position reader (the control): [`by_position`], implemented
//! - READ-GENERAL general reader: [`general`], [`GENERAL_CAP`], [`Smallest`], [`DIRECTIONS`], implemented
//!
//! A reading is a first-match rule list (NB §13.2), written as text:
//!
//! ```text
//! if x0 < 2: 1
//! elif x1 >= 1 and x0 - x2 >= 1: 2
//! elif x1 >= 1: 1
//! else: 0
//! ```
//!
//! A reading is data that the grader interprets. It is never run as code.

use std::fmt;

use crate::error::amount;
use crate::ground::net::{decide, grid, Act, Layer, Network};
use crate::ground::num::{content, primitive_factor, Rational};
use crate::law::table::Point;
use crate::make::build::{parse_rules, rules_text, Comparison, Relation, Rule};
use crate::Error;

const ZERO: Rational = Rational::ZERO;
const ONE: Rational = Rational::ONE;

const fn int(n: i128) -> Rational {
    Rational::integer(n)
}

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: "a reading",
        reason: reason.into(),
    }
}

/// The comparison in the two basic forms: `>=` and `<` stay, `x <= c` is `x < c + 1`, `x > c` is
/// `x >= c + 1`, and `x == c` is `x >= c` and `x < c + 1`, in that order.
fn basic(c: &Comparison) -> Result<Vec<Comparison>, Error> {
    let at = |relation, rhs| Comparison {
        coefficients: c.coefficients.clone(),
        relation,
        rhs,
    };
    let next = c.rhs.checked_add(&ONE)?;
    Ok(match c.relation {
        Relation::Ge => vec![at(Relation::Ge, c.rhs)],
        Relation::Lt => vec![at(Relation::Lt, c.rhs)],
        Relation::Le => vec![at(Relation::Lt, next)],
        Relation::Gt => vec![at(Relation::Ge, next)],
        Relation::Eq => vec![at(Relation::Ge, c.rhs), at(Relation::Lt, next)],
    })
}

fn holds(c: &Comparison, x: &[Rational]) -> Result<bool, Error> {
    let mut s = ZERO;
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

/// A reading's points are whole numbers. `x <= c` is stored as `x < c + 1`, `x > c` as
/// `x >= c + 1` and `x == c` as both, each the written comparison only where the sum is whole,
/// as the rule compiler's steps are exact only there. So a value between two whole numbers is
/// refused, and never answered by the stored form.
fn whole(x: &[Rational]) -> Result<(), Error> {
    match x.iter().enumerate().find(|(_, v)| !v.is_integer()) {
        Some((i, v)) => Err(refuse(format!(
            "input {i} has the value {v}; a reading's comparisons are exact only on whole numbers"
        ))),
        None => Ok(()),
    }
}

/// A domain of whole numbers, or the refusal of its first value that is not, input by input.
fn whole_domain(domain: &[Vec<Rational>]) -> Result<(), Error> {
    for (i, values) in domain.iter().enumerate() {
        if let Some(v) = values.iter().find(|v| !v.is_integer()) {
            return Err(refuse(format!(
                "input {i} has the value {v}; a reading's comparisons are exact only on whole numbers"
            )));
        }
    }
    Ok(())
}

/// A sort key for a comparison in the normal form.
fn key(c: &Comparison) -> (Vec<Rational>, u8, Rational) {
    let r = match c.relation {
        Relation::Ge => 0,
        Relation::Lt => 1,
        Relation::Le => 2,
        Relation::Gt => 3,
        Relation::Eq => 4,
    };
    (c.coefficients.clone(), r, c.rhs)
}

/// A reading: a first-match rule list over `inputs` inputs and `outputs` outputs (NB §13.2).
///
/// It stores only the two basic comparisons, `a · x >= c` and `a · x < c`, each with whole
/// coefficients, at least one of them not 0, and a whole right-hand side. `<=`, `>` and `==` are
/// read as basic comparisons in place. A list of no rules, `else: k` alone, is a reading of size 0.
///
/// **A reading is over whole numbers.** `x <= c` read as `x < c + 1` is the same comparison only
/// where the sum is whole, so a point holds a whole number for each input, and
/// [`decide`](Self::decide) refuses any other, as the rule compiler refuses a domain of them.
///
/// Two readings are equal when their **normal forms** are: the same inputs, outputs and default,
/// the same rules in the same order, and within each rule the same set of comparisons, sorted
/// and without repeats.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::know::read::RuleList;
///
/// let r = Rational::integer;
/// let list = RuleList::parse("if x0 >= 5: 1\nelif x0 + x1 > 6: 2\nelse: 0", 2, 3)?;
/// assert_eq!(list.decide(&[r(7), r(9)])?, 1);
/// assert_eq!(list.decide(&[r(3), r(4)])?, 2);
/// assert_eq!(list.size(), 2);
/// // `>` is read in place as `>=`.
/// assert_eq!(list, RuleList::parse("if x0 >= 5: 1\nelif x0 + x1 >= 7: 2\nelse: 0", 2, 3)?);
/// assert!(RuleList::parse("if x0 * x1 >= 5: 1\nelse: 0", 2, 3).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct RuleList {
    inputs: usize,
    outputs: usize,
    rules: Vec<Rule>,
    default: usize,
}

impl PartialEq for RuleList {
    fn eq(&self, other: &Self) -> bool {
        let (a, b) = (self.normal_form(), other.normal_form());
        a.inputs == b.inputs
            && a.outputs == b.outputs
            && a.default == b.default
            && a.rules == b.rules
    }
}

impl Eq for RuleList {}

impl RuleList {
    /// A reading from rules with any of the five comparisons, read in place as basic ones.
    ///
    /// Refused with `OutsideDomain`: no inputs or no outputs; a rule with no comparison; a
    /// coefficient count that is not `inputs`; a coefficient or right-hand side that is not whole;
    /// a comparison with every coefficient 0; an action or a default outside `0..outputs`.
    pub fn from_rules(
        rules: &[Rule],
        default: usize,
        inputs: usize,
        outputs: usize,
    ) -> Result<Self, Error> {
        if inputs == 0 || outputs == 0 {
            return Err(refuse("a reading has at least one input and one output"));
        }
        if default >= outputs {
            return Err(refuse(format!(
                "the default {default} is not one of {}",
                amount(outputs, "output")
            )));
        }
        let mut stored = Vec::with_capacity(rules.len());
        for (i, r) in rules.iter().enumerate() {
            let n = i + 1;
            if r.comparisons.is_empty() {
                return Err(refuse(format!(
                    "rule {n} has no comparison; the rule with none is the default"
                )));
            }
            if r.action >= outputs {
                return Err(refuse(format!(
                    "rule {n} answers {}, which is not one of {}",
                    r.action,
                    amount(outputs, "output")
                )));
            }
            let mut comparisons = Vec::new();
            for c in &r.comparisons {
                if c.coefficients.len() != inputs {
                    return Err(refuse(format!(
                        "rule {n} has {} for {}",
                        amount(c.coefficients.len(), "coefficient"),
                        amount(inputs, "input")
                    )));
                }
                if c.coefficients.iter().any(|a| !a.is_integer()) || !c.rhs.is_integer() {
                    return Err(refuse(format!(
                        "rule {n} has a coefficient or a right-hand side that is not whole"
                    )));
                }
                if c.coefficients.iter().all(|a| *a == ZERO) {
                    return Err(refuse(format!("rule {n} has a comparison of no input")));
                }
                comparisons.extend(basic(c)?);
            }
            stored.push(Rule {
                comparisons,
                action: r.action,
            });
        }
        Ok(Self {
            inputs,
            outputs,
            rules: stored,
            default,
        })
    }

    /// The lookup table of a table (NB §13.3): one rule for each point whose label is not
    /// `default`, in table order, each the AND of `x_i == v_i` for every input. It agrees with the
    /// table everywhere, and its size is `2 · inputs` for each such point.
    pub fn lookup(
        points: &[Point],
        default: usize,
        inputs: usize,
        outputs: usize,
    ) -> Result<Self, Error> {
        let mut rules = Vec::new();
        for (x, y) in points {
            if x.len() != inputs {
                return Err(refuse(format!(
                    "a point has {} for {}",
                    amount(x.len(), "value"),
                    amount(inputs, "input")
                )));
            }
            if *y == default {
                continue;
            }
            let comparisons = (0..inputs)
                .map(|i| Comparison {
                    coefficients: (0..inputs).map(|j| int(i128::from(i == j))).collect(),
                    relation: Relation::Eq,
                    rhs: x[i],
                })
                .collect();
            rules.push(Rule {
                comparisons,
                action: *y,
            });
        }
        Self::from_rules(&rules, default, inputs, outputs)
    }

    /// Reads a reading from its text (NB §13.2).
    ///
    /// - Lines are `if <condition>: <k>`, then `elif <condition>: <k>`, then `else: <k>`, and
    ///   `else: <k>` alone is a reading. Blank lines are skipped and tokens may be spaced freely,
    ///   as in the network grammar.
    /// - A condition is comparisons joined by `and`. A comparison is a sum of terms, one of `>=`,
    ///   `<`, `<=`, `>`, `==`, and a whole number. A term is `xi`, `-xi` or `k*xi` with `k` a whole
    ///   number of at least 2, each input at most once in a comparison.
    /// - Nothing else belongs to the form: no product of inputs, no `or`, no call.
    ///
    /// Every line that does not read is reported in one `GrammarError`. Refused with
    /// `OutsideDomain`: no inputs or no outputs.
    pub fn parse(text: &str, inputs: usize, outputs: usize) -> Result<Self, Error> {
        if inputs == 0 || outputs == 0 {
            return Err(refuse("a reading has at least one input and one output"));
        }
        let (rules, default) = parse_rules(text, inputs, outputs)?;
        Self::from_rules(&rules, default, inputs, outputs)
    }

    /// The number of inputs.
    pub const fn inputs(&self) -> usize {
        self.inputs
    }

    /// The number of outputs.
    pub const fn outputs(&self) -> usize {
        self.outputs
    }

    /// The rules, in order, each comparison `>=` or `<`, as written.
    pub fn rules(&self) -> &[Rule] {
        &self.rules
    }

    /// The default: the answer when no rule holds.
    pub const fn default(&self) -> usize {
        self.default
    }

    /// The size: the number of comparisons (NB §13.3).
    pub fn size(&self) -> usize {
        self.rules.iter().map(|r| r.comparisons.len()).sum()
    }

    /// The normal form: within each rule the comparisons sorted and without repeats; the rules
    /// and the default as they are.
    pub fn normal_form(&self) -> Self {
        let rules = self
            .rules
            .iter()
            .map(|r| {
                let mut c = r.comparisons.clone();
                c.sort_by_key(key);
                c.dedup();
                Rule {
                    comparisons: c,
                    action: r.action,
                }
            })
            .collect();
        Self {
            rules,
            ..self.clone()
        }
    }

    /// The answer at `x`: the action of the first rule whose comparisons all hold, else the
    /// default. `x` has one whole number for each input.
    ///
    /// Refused with `OutsideDomain`: a point of another length, and a value that is not whole,
    /// whatever the rules are. Up to 0.8.18 such a point was answered by the stored form, so at
    /// `3/2` a reading written `x0 <= 1`, stored `x0 < 2`, answered as if the comparison held.
    pub fn decide(&self, x: &[Rational]) -> Result<usize, Error> {
        if x.len() != self.inputs {
            return Err(refuse(format!(
                "the point has {} for {}",
                amount(x.len(), "value"),
                amount(self.inputs, "input")
            )));
        }
        whole(x)?;
        for r in &self.rules {
            let mut all = true;
            for c in &r.comparisons {
                all = all && holds(c, x)?;
            }
            if all {
                return Ok(r.action);
            }
        }
        Ok(self.default)
    }
}

impl fmt::Display for RuleList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&rules_text(&self.rules, self.default))
    }
}

/// The grade of a reading of a network on a domain (NB §13.3): the share of the domain's points
/// where the reading's answer is the network's exact decision, and the reading's size.
///
/// Refused with `OutsideDomain` when the reading's inputs or outputs are not the network's, as
/// the table is refused, and where the domain holds a value that is not whole, since a reading
/// has no answer there ([`RuleList::decide`]); a tanh network is `InexactRefused`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::know::read::{grade, RuleList};
/// use fastwsp::law::count::Layout;
/// use fastwsp::make::build::compile_truth_table;
///
/// let r = Rational::integer;
/// let bits = vec![vec![r(0), r(1)]; 2];
/// let xor = compile_truth_table(&[0, 1, 1, 0], 0, 2, Layout::Weighted, 16)?;
/// let right = RuleList::parse("if x0 + x1 == 1: 1\nelse: 0", 2, 2)?;
/// let or = RuleList::parse("if x0 + x1 >= 1: 1\nelse: 0", 2, 2)?;
/// assert_eq!(grade(&right, &xor, &bits)?.0, r(1));
/// assert_eq!(grade(&or, &xor, &bits)?, (Rational::new(3, 4)?, 1)); // wrong at (1, 1)
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn grade(
    reading: &RuleList,
    net: &Network<Rational>,
    domain: &[Vec<Rational>],
) -> Result<(Rational, usize), Error> {
    let w = net.widths();
    let (inputs, outputs) = (w[0], w[w.len() - 1]);
    if reading.inputs != inputs || reading.outputs != outputs {
        return Err(Error::OutsideDomain {
            operation: "a grade",
            reason: format!(
                "the reading has {} inputs and {} outputs; the network {inputs} and {outputs}",
                reading.inputs, reading.outputs
            ),
        });
    }
    let points = grid(domain, inputs)?;
    whole_domain(domain)?;
    let mut right: i128 = 0;
    for x in &points {
        right += i128::from(reading.decide(x)? == decide(net, x)?);
    }
    let n = i128::try_from(points.len()).map_err(|_| Error::Overflow {
        operation: "a grade",
    })?;
    Ok((Rational::new(right, n)?, reading.size()))
}

/// The three layers of a compiled list, relu, relu, linear, or nothing.
fn three(
    net: &Network<Rational>,
) -> Option<(&Layer<Rational>, &Layer<Rational>, &Layer<Rational>)> {
    match net.layers() {
        [a, b, c] if (a.act(), b.act(), c.act()) == (Act::Relu, Act::Relu, Act::Linear) => {
            Some((a, b, c))
        }
        _ => None,
    }
}

fn row(l: &Layer<Rational>, r: usize) -> Vec<Rational> {
    l.w_row(r).copied().collect()
}

/// The default: the one output bias that is 1, every other 0.
fn default_of(out: &Layer<Rational>) -> Option<usize> {
    let ones: Vec<usize> = (0..out.rows()).filter(|&i| *out.b(i) == ONE).collect();
    let zeros = (0..out.rows()).filter(|&i| *out.b(i) == ZERO).count();
    match ones[..] {
        [d] if zeros + 1 == out.rows() => Some(d),
        _ => None,
    }
}

fn literal(a: &[Rational], c: Rational, negated: bool) -> Comparison {
    Comparison {
        coefficients: a.to_vec(),
        relation: if negated { Relation::Lt } else { Relation::Ge },
        rhs: c,
    }
}

/// The position reader (NB §13.4), the control: it reads a network of the compiler's weighted
/// kind by trusting every position and scale the compiler writes, and returns `None` for any
/// other network.
///
/// - Layer 1 holds steps side by side: units `2k` and `2k + 1` have equal whole rows `a`, not all
///   0, and biases one apart, the second `−c`; the comparison is `a · x ≥ c`.
/// - Each layer-2 unit is a rule: on each step its weights are `(0, 0)`, `(1, −1)` for the
///   comparison or `(−1, 1)` for its negation, at least one step is used, and its bias is the
///   number negated minus `(m − 1)`.
/// - Rule `i`, counted from 1 of `r`, has one output weight, exactly `2^(r−i+1)`, in the row of
///   its action, and exactly one output bias is 1, the default; the others are 0.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::know::read::{by_position, RuleList};
/// use fastwsp::law::count::Layout;
/// use fastwsp::law::sym::permute;
/// use fastwsp::make::build::compile_rules;
///
/// let r = Rational::integer;
/// let list = RuleList::parse("if x0 >= 5: 1\nelif x0 + x1 >= 7: 2\nelse: 0", 2, 3)?;
/// let domain = vec![(0..=9).map(r).collect::<Vec<_>>(); 2];
/// let net = compile_rules(list.rules(), 0, 3, &domain, Layout::Weighted)?;
/// assert_eq!(by_position(&net), Some(list));
/// // It trusts every position: the same function with its hidden units moved is not read.
/// assert_eq!(by_position(&permute(&net, "L1", &[1, 0, 2, 3])?), None);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn by_position(net: &Network<Rational>) -> Option<RuleList> {
    let (l1, l2, l3) = three(net)?;
    if l1.rows() % 2 != 0 || l2.cols() != l1.rows() || l2.rows() > 126 {
        return None;
    }
    let steps = l1.rows() / 2;
    let mut comps = Vec::with_capacity(steps);
    for k in 0..steps {
        let (a, b) = (row(l1, 2 * k), row(l1, 2 * k + 1));
        let (ba, bb) = (*l1.b(2 * k), *l1.b(2 * k + 1));
        if a != b
            || a.iter().any(|v| !v.is_integer())
            || a.iter().all(|v| *v == ZERO)
            || !bb.is_integer()
            || ba.checked_sub(&bb).ok()? != ONE
        {
            return None;
        }
        comps.push((a, bb.checked_neg().ok()?));
    }
    let r = l2.rows();
    let mut rules = Vec::with_capacity(r);
    for j in 0..r {
        let mut lits = Vec::new();
        let mut negated = 0i128;
        for (k, (a, c)) in comps.iter().enumerate() {
            match (*l2.w(j, 2 * k), *l2.w(j, 2 * k + 1)) {
                (p, q) if p == ZERO && q == ZERO => {}
                (p, q) if p == ONE && q == int(-1) => lits.push(literal(a, *c, false)),
                (p, q) if p == int(-1) && q == ONE => {
                    negated += 1;
                    lits.push(literal(a, *c, true));
                }
                _ => return None,
            }
        }
        let m = lits.len() as i128;
        if m == 0 || *l2.b(j) != int(negated - (m - 1)) {
            return None;
        }
        let want = int(1i128 << (r - j));
        let used: Vec<usize> = (0..l3.rows()).filter(|&i| *l3.w(i, j) != ZERO).collect();
        let [action] = used[..] else {
            return None;
        };
        if *l3.w(action, j) != want {
            return None;
        }
        rules.push(Rule {
            comparisons: lits,
            action,
        });
    }
    let default = default_of(l3)?;
    Some(RuleList {
        inputs: l1.cols(),
        outputs: l3.rows(),
        rules,
        default,
    })
}

/// A first-layer unit as `s · relu(d · x − t)`: `d` the whole direction with no common factor,
/// `s > 0`. A zero row has none, nor a row whose numbers need more than 128 bits to reduce.
#[derive(Clone, Debug)]
struct Unit {
    d: Vec<Rational>,
    s: Rational,
    t: Rational,
}

fn unit(w: &[Rational], b: Rational) -> Option<Unit> {
    if w.iter().all(|v| *v == ZERO) {
        return None;
    }
    let f = primitive_factor(w)?;
    let d = w
        .iter()
        .map(|v| v.checked_mul(&f))
        .collect::<Result<Vec<_>, _>>()
        .ok()?;
    let s = ONE.checked_div(&f).ok()?;
    let t = b.checked_neg().ok()?.checked_mul(&f).ok()?;
    Some(Unit { d, s, t })
}

/// A step `(a, b, g)`: units `a` and `b` with one direction, `t_b − t_a = 1/g` for a whole
/// `g ≥ 1`, and opposite effective weights in every layer-2 row.
type Step = (usize, usize, Rational);

/// The most ways to pair the first-layer units that the structure reader looks at.
pub const MATCHINGS: usize = 4096;

/// The structure reader (NB §13.4): it reads a network of the compiler's weighted kind from what
/// its units are, not where they sit, so every permutation and every positive rescaling of the
/// hidden units reads the same. It returns `None` for any other network.
///
/// 1. Each layer-1 unit is `s · relu(d · x − t)`, `d` its whole direction with no common
///    factor and `s > 0`; a zero row is no unit of a step. The effective layer-2 weight on a unit
///    is its weight times `s`.
/// 2. A step is a pair `(A, B)` of one direction with `t_B − t_A = 1/g`, `g` a whole number of at
///    least 1, and opposite effective weights in every layer-2 row. Its comparison is
///    `(g · d) · x ≥ g · t_B`, whose right-hand side must be whole. The scale `g` comes from the
///    gap, so a comparison with a common factor, such as `2*x0 >= 4`, reads back as written.
/// 3. The units are paired by a perfect matching into steps. Every such matching is tried, up to
///    [`MATCHINGS`], and all must give the same reading in normal form; otherwise there is none.
/// 4. In a layer-2 row, a step with effective weight `e` on `A` is its comparison when `e > 0`
///    and its negation when `e < 0`; `s₂ = |e| / g` must be the same for every step used, and the
///    bias over `s₂` must be the number negated minus `(m − 1)`.
/// 5. Each output column times its unit's `s₂` has one non-zero entry, positive, in its action's
///    row, and these entries, sorted, are `2^r, …, 4, 2`; rules are ordered by them. Exactly one
///    output bias is 1, the default, and the others are 0.
///
/// Comparisons are written in the order of their step's lowest unit. Refused with
/// `OutsideDomain` when the units can be paired in more than [`MATCHINGS`] ways.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::know::read::{by_structure, RuleList};
/// use fastwsp::law::count::Layout;
/// use fastwsp::law::sym::{permute, rescale};
/// use fastwsp::make::build::compile_rules;
///
/// let r = Rational::integer;
/// let list = RuleList::parse("if x0 >= 5: 1\nelif x0 + x1 >= 7: 2\nelse: 0", 2, 3)?;
/// let domain = vec![(0..=9).map(r).collect::<Vec<_>>(); 2];
/// let net = compile_rules(list.rules(), 0, 3, &domain, Layout::Weighted)?;
/// // Moved and rescaled hidden units read the same.
/// let moved = rescale(&permute(&net, "L1", &[3, 2, 1, 0])?, "L1", 0, &r(7))?;
/// assert_eq!(by_structure(&moved)?, Some(list));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn by_structure(net: &Network<Rational>) -> Result<Option<RuleList>, Error> {
    let Some((l1, l2, l3)) = three(net) else {
        return Ok(None);
    };
    let n = l1.rows();
    if n % 2 != 0 || l2.rows() > 126 {
        return Ok(None);
    }
    let Some(units) = (0..n)
        .map(|u| unit(&row(l1, u), *l1.b(u)))
        .collect::<Option<Vec<_>>>()
    else {
        return Ok(None);
    };
    // Effective layer-2 weights: e[j][u] = W2[j][u] · s_u.
    let mut e = vec![vec![ZERO; n]; l2.rows()];
    for (j, ej) in e.iter_mut().enumerate() {
        for (u, unit) in units.iter().enumerate() {
            match l2.w(j, u).checked_mul(&unit.s) {
                Ok(v) => ej[u] = v,
                Err(_) => return Ok(None),
            }
        }
    }
    let step = |a: usize, b: usize| -> Option<Step> {
        let (ua, ub) = (&units[a], &units[b]);
        if ua.d != ub.d {
            return None;
        }
        let gap = ub.t.checked_sub(&ua.t).ok()?;
        if gap <= ZERO {
            return None;
        }
        let g = ONE.checked_div(&gap).ok()?;
        if !g.is_integer() {
            return None;
        }
        let opposite = e.iter().all(|ej| ej[a].checked_neg().ok() == Some(ej[b]));
        opposite.then_some((a, b, g))
    };
    // Every perfect matching of the units into steps.
    let mut matchings: Vec<Vec<Step>> = Vec::new();
    let mut stack: Vec<(Vec<bool>, Vec<Step>)> = vec![(vec![false; n], Vec::new())];
    while let Some((used, steps)) = stack.pop() {
        let Some(u) = used.iter().position(|x| !x) else {
            matchings.push(steps);
            if matchings.len() > MATCHINGS {
                return Err(Error::OutsideDomain {
                    operation: "the structure reader",
                    reason: format!("the units pair in more than {MATCHINGS} ways"),
                });
            }
            continue;
        };
        for v in (u + 1..n).filter(|&v| !used[v]) {
            if let Some(s) = step(u, v).or_else(|| step(v, u)) {
                let mut used = used.clone();
                used[u] = true;
                used[v] = true;
                let mut steps = steps.clone();
                steps.push(s);
                stack.push((used, steps));
            }
        }
    }
    let mut first: Option<Option<RuleList>> = None;
    for m in &matchings {
        let reading = read_steps(m, &units, &e, l1.cols(), l2, l3);
        match &first {
            None => first = Some(reading),
            Some(f) if *f != reading => return Ok(None),
            Some(_) => {}
        }
    }
    Ok(first.flatten())
}

fn read_steps(
    steps: &[Step],
    units: &[Unit],
    e: &[Vec<Rational>],
    inputs: usize,
    l2: &Layer<Rational>,
    l3: &Layer<Rational>,
) -> Option<RuleList> {
    let mut steps = steps.to_vec();
    steps.sort_by_key(|(a, b, _)| (*a).min(*b));
    let mut comps = Vec::with_capacity(steps.len());
    for (_, b, g) in &steps {
        let ub = &units[*b];
        let a =
            ub.d.iter()
                .map(|v| v.checked_mul(g))
                .collect::<Result<Vec<_>, _>>()
                .ok()?;
        let c = ub.t.checked_mul(g).ok()?;
        if !c.is_integer() || a.iter().any(|v| !v.is_integer()) {
            return None;
        }
        comps.push((a, c));
    }
    let r = l2.rows();
    let mut ranked: Vec<(Rational, usize, Vec<Comparison>)> = Vec::with_capacity(r);
    for (j, ej) in e.iter().enumerate().take(r) {
        let mut lits = Vec::new();
        let mut negated = 0i128;
        let mut s2: Option<Rational> = None;
        for ((a_unit, _, g), (a, c)) in steps.iter().zip(&comps) {
            let w = ej[*a_unit];
            if w == ZERO {
                continue;
            }
            let scale = w.checked_abs().ok()?.checked_div(g).ok()?;
            if s2.is_some_and(|s| s != scale) {
                return None;
            }
            s2 = Some(scale);
            let neg = w < ZERO;
            negated += i128::from(neg);
            lits.push(literal(a, *c, neg));
        }
        let s2 = s2?;
        let m = lits.len() as i128;
        if l2.b(j).checked_div(&s2).ok()? != int(negated - (m - 1)) {
            return None;
        }
        let column: Vec<(usize, Rational)> = (0..l3.rows())
            .filter_map(|i| {
                let v = l3.w(i, j).checked_mul(&s2).ok()?;
                (v != ZERO).then_some((i, v))
            })
            .collect();
        let [(action, weight)] = column[..] else {
            return None;
        };
        if weight <= ZERO {
            return None;
        }
        ranked.push((weight, action, lits));
    }
    ranked.sort_by_key(|x| std::cmp::Reverse(x.0));
    for (i, (w, _, _)) in ranked.iter().enumerate() {
        if *w != int(1i128 << (r - i)) {
            return None;
        }
    }
    let default = default_of(l3)?;
    Some(RuleList {
        inputs,
        outputs: l3.rows(),
        rules: ranked
            .into_iter()
            .map(|(_, action, comparisons)| Rule {
                comparisons,
                action,
            })
            .collect(),
        default,
    })
}

// ---- The general reader (READ-GENERAL) -----------------------------------------------------

/// The size up to which [`general`] searches, unless another cap is given.
pub const GENERAL_CAP: usize = 6;

/// Points as bits, 64 to a word.
type Set = Vec<u64>;

fn and(a: &Set, b: &Set) -> Set {
    a.iter().zip(b).map(|(x, y)| x & y).collect()
}

fn without(a: &Set, b: &Set) -> Set {
    a.iter().zip(b).map(|(x, y)| x & !y).collect()
}

fn members(s: &Set) -> impl Iterator<Item = usize> + '_ {
    s.iter().enumerate().flat_map(|(w, bits)| {
        (0..64)
            .filter(move |b| bits >> b & 1 == 1)
            .map(move |b| w * 64 + b)
    })
}

/// The one label of a set's points, `Some(None)` for no points, and `None` for several labels.
fn one_label(s: &Set, labels: &[usize]) -> Option<Option<usize>> {
    let mut seen = None;
    for p in members(s) {
        match seen {
            None => seen = Some(labels[p]),
            Some(l) if l != labels[p] => return None,
            _ => {}
        }
    }
    Some(seen)
}

/// The search for a first-match list over candidate literals, smallest first.
struct Synthesis<'a> {
    literals: &'a [Set],
    labels: &'a [usize],
    failed: std::collections::HashSet<(Set, usize)>,
}

type Found = (Vec<(Vec<usize>, usize)>, usize);

impl Synthesis<'_> {
    /// A list of total size at most `budget` that answers every point of `remaining` right.
    fn list(&mut self, remaining: &Set, budget: usize) -> Option<Found> {
        if let Some(label) = one_label(remaining, self.labels) {
            return Some((Vec::new(), label.unwrap_or(0)));
        }
        if budget == 0 || self.failed.contains(&(remaining.clone(), budget)) {
            return None;
        }
        // Each rule takes one decision and the default one more, so d decisions need d - 1 rules.
        let mut seen = Vec::new();
        for p in members(remaining) {
            if !seen.contains(&self.labels[p]) {
                seen.push(self.labels[p]);
            }
        }
        if seen.len() - 1 > budget {
            return None;
        }
        for k in 1..=budget {
            let mut chosen = Vec::with_capacity(k);
            if let Some(found) = self.rule(remaining, remaining, 0, k, budget - k, &mut chosen) {
                return Some(found);
            }
        }
        self.failed.insert((remaining.clone(), budget));
        None
    }

    /// Conjunctions of exactly `k` more literals from `from` on, ascending, covering `cover`.
    fn rule(
        &mut self,
        remaining: &Set,
        cover: &Set,
        from: usize,
        k: usize,
        rest: usize,
        chosen: &mut Vec<usize>,
    ) -> Option<Found> {
        if k == 0 {
            let label = one_label(cover, self.labels)??;
            // Every literal must matter: without any one, the rule covers more.
            let needed = chosen.iter().all(|&skip| {
                let mut c = remaining.clone();
                for &j in chosen.iter().filter(|&&j| j != skip) {
                    c = and(&c, &self.literals[j]);
                }
                c != *cover
            });
            if !needed {
                return None;
            }
            let (mut rules, default) = self.list(&without(remaining, cover), rest)?;
            rules.insert(0, (chosen.clone(), label));
            return Some((rules, default));
        }
        for j in from..self.literals.len() {
            let c = and(cover, &self.literals[j]);
            if c.iter().all(|w| *w == 0) {
                continue;
            }
            // A conjunction already of one decision is not grown: the shorter rule takes a
            // superset of its points, so a list with the longer one is never the least.
            if k > 1 && matches!(one_label(&c, self.labels), Some(Some(_))) {
                continue;
            }
            chosen.push(j);
            let found = self.rule(remaining, &c, j + 1, k - 1, rest, chosen);
            chosen.pop();
            if found.is_some() {
                return found;
            }
        }
        None
    }
}

/// The general reader (NB §13, extended): a reading of any relu network on a finite domain.
/// 1. **Normalize.** The canonical form (§2), then the shrinks: identity layers, unheard units,
///    proportional duplicates, and units dead on the domain's box. The decisions on the domain do
///    not change.
/// 2. **Read by structure.** When [`by_structure`] reads the normalized network, and its reading
///    agrees with the network on the whole domain, that is the answer.
/// 3. **Synthesize.** Otherwise the candidate comparisons are the steps the network itself draws:
///    each first-layer unit, `d · x > t` in its whole direction `d`, gives `d · x ≥ ⌊t⌋ + 1` and
///    its neighbour `d · x ≥ ⌊t⌋ + 2`, each with its negation. A comparison true everywhere or
///    nowhere on the domain is dropped, and so is one true at the same points as an earlier one.
///    First-match lists are tried by total size, from 0 up to `cap`: each rule covers at least
///    one remaining point, all with one decision, and every comparison in it matters. The first
///    list that agrees on the whole domain is the answer.
/// 4. **No rule.** `None`, when no list within the cap agrees.
///
/// Every answer agrees with the network at every point of the domain. A synthesized answer's
/// size is the least among the candidate lists within the cap, not over all lists; a reading by
/// structure is returned as read, and the cap does not bound it. The cost is exponential in the
/// cap. Refused as the domain is refused, and where it holds a value that is not whole, since a
/// reading has no answer there; a tanh network is `InexactRefused`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::know::read::{general, grade};
///
/// let r = Rational::integer;
/// // No compiler wrote this one: outputs relu(x0 − x1) and relu(x1 − x0).
/// let net = parse("arch 2-2-2 relu linear\nL1.W[:, :] = [1, -1, -1, 1]\nL1.b[:] = [0, 0]\n\
///                  L2.W[:, :] = [1, 0, 0, 1]\nL2.b[:] = [0, 0]")?;
/// let domain = vec![(0..=3).map(r).collect::<Vec<_>>(); 2];
/// let reading = general(&net, &domain, 4)?.expect("a list within the cap");
/// assert_eq!(grade(&reading, &net, &domain)?, (r(1), reading.size()));
/// assert_eq!(reading.decide(&[r(1), r(3)])?, 1);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn general(
    net: &Network<Rational>,
    domain: &[Vec<Rational>],
    cap: usize,
) -> Result<Option<RuleList>, Error> {
    use crate::know::shrink::{drop_dead, drop_identity_layers, drop_unheard, merge_duplicates};
    let w = net.widths();
    let (inputs, outputs) = (w[0], w[w.len() - 1]);
    let points = grid(domain, inputs)?;
    whole_domain(domain)?;
    let labels: Vec<usize> = points
        .iter()
        .map(|x| decide(net, x))
        .collect::<Result<_, _>>()?;
    let agrees = |r: &RuleList| -> Result<bool, Error> {
        for (x, y) in points.iter().zip(&labels) {
            if r.decide(x)? != *y {
                return Ok(false);
            }
        }
        Ok(true)
    };
    // 1. Normalize.
    let bounds: Vec<(Rational, Rational)> = domain
        .iter()
        .map(|vs| {
            let lo = vs.iter().min().copied().unwrap_or(ZERO);
            let hi = vs.iter().max().copied().unwrap_or(ZERO);
            (lo, hi)
        })
        .collect();
    let mut n = crate::law::sym::normal_form(net, false)?;
    n = drop_identity_layers(&n)?;
    n = drop_unheard(&n)?;
    n = merge_duplicates(&n)?;
    n = drop_dead(&n, &bounds)?;
    n = drop_unheard(&n)?;
    // 2. Read by structure.
    if let Some(r) = by_structure(&n)? {
        if agrees(&r)? {
            return Ok(Some(r));
        }
    }
    // 3. Synthesize.
    let words = points.len().div_ceil(64);
    let mut all: Set = vec![0; words];
    for p in 0..points.len() {
        all[p / 64] |= 1 << (p % 64);
    }
    let l1 = &n.layers()[0];
    let mut comparisons: Vec<Comparison> = Vec::new();
    let mut literals: Vec<Set> = Vec::new();
    for r in 0..l1.rows() {
        let Some(u) = unit(&row(l1, r), *l1.b(r)) else {
            continue;
        };
        let c = int(u.t.numerator().div_euclid(u.t.denominator()) + 1);
        for rhs in [c, c.checked_add(&ONE)?] {
            for relation in [Relation::Ge, Relation::Lt] {
                let cmp = Comparison {
                    coefficients: u.d.clone(),
                    relation,
                    rhs,
                };
                let mut set: Set = vec![0; words];
                for (p, x) in points.iter().enumerate() {
                    let mut v = ZERO;
                    for (a, xi) in cmp.coefficients.iter().zip(x) {
                        v = v.checked_add(&a.checked_mul(xi)?)?;
                    }
                    if (v >= rhs) == (relation == Relation::Ge) {
                        set[p / 64] |= 1 << (p % 64);
                    }
                }
                if set == all || set.iter().all(|w| *w == 0) || literals.contains(&set) {
                    continue;
                }
                comparisons.push(cmp);
                literals.push(set);
            }
        }
    }
    let mut search = Synthesis {
        literals: &literals,
        labels: &labels,
        failed: std::collections::HashSet::new(),
    };
    for size in 0..=cap {
        if let Some((rules, default)) = search.list(&all, size) {
            let rules: Vec<Rule> = rules
                .into_iter()
                .map(|(lits, action)| Rule {
                    comparisons: lits.iter().map(|&j| comparisons[j].clone()).collect(),
                    action,
                })
                .collect();
            let reading = RuleList::from_rules(&rules, default, inputs, outputs)?;
            return Ok(agrees(&reading)?.then_some(reading));
        }
    }
    Ok(None)
}

/// The most directions [`smallest`] takes: `((2w + 1)^n - 1) / 2` for `n` inputs and weight `w`.
pub const DIRECTIONS: usize = 4096;

/// What [`smallest`] proved: no list in the class smaller than `lower` agrees at every point;
/// `best`, where there is one, agrees at every point; and `exact` when `best` has size `lower`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Smallest {
    /// The proven lower bound on the size, within the class.
    pub lower: usize,
    /// The smallest list found in the class.
    pub best: Option<RuleList>,
    /// Whether `best` is proved smallest in the class.
    pub exact: bool,
}

/// The smallest reading in a declared class: first-match lists whose comparisons are `a · x ≥ c`
/// or `a · x < c`, with whole `a` of entries in `-weight..=weight`, not all 0, and `c` any value
/// `a · x` takes on the domain's grid. The search is [`general`]'s, by total size from 0 up to
/// `cap`, over every such comparison: a direction is taken with its first nonzero entry positive
/// and its entries coprime, which loses no set of points, and the directions go by the sum of
/// `|a_i|`, then in decreasing lexicographic order; within one, the values ascending, `≥` before
/// `<`. A comparison true everywhere or nowhere is dropped, and so is one true at the same points
/// as an earlier one.
/// - Found at size `s`: `lower = s`, `best` that list, `exact`. No smaller list in the class
///   agrees, because every size below was searched in full.
/// - Nothing within `cap`: `lower = cap + 1`, `best` the general reader's reading at the same cap
///   when every comparison in it lies in the class (it is larger than `cap`), and not `exact`.
///
/// The bound holds for this class only: a list with a weight over `weight` may be smaller. The
/// cost is exponential in `cap`. Refused: a weight of 0, more than [`DIRECTIONS`] directions, and
/// what [`general`] refuses.
pub fn smallest(
    net: &Network<Rational>,
    domain: &[Vec<Rational>],
    weight: u32,
    cap: usize,
) -> Result<Smallest, Error> {
    if weight == 0 {
        return Err(refuse("a weight of 0 gives no comparison"));
    }
    let w = net.widths();
    let (inputs, outputs) = (w[0], w[w.len() - 1]);
    let wt = i128::from(weight);
    let side = 2 * wt + 1;
    let count = u32::try_from(inputs)
        .ok()
        .and_then(|n| side.checked_pow(n))
        .map_or(usize::MAX, |c| {
            usize::try_from((c - 1) / 2).unwrap_or(usize::MAX)
        });
    if count > DIRECTIONS {
        return Err(refuse(format!(
            "weight {weight} on {inputs} inputs gives more than {DIRECTIONS} directions"
        )));
    }
    let points = grid(domain, inputs)?;
    whole_domain(domain)?;
    let labels: Vec<usize> = points
        .iter()
        .map(|x| decide(net, x))
        .collect::<Result<_, _>>()?;
    // The directions: first nonzero entry positive, entries coprime.
    let mut directions: Vec<Vec<i128>> = Vec::new();
    let mut a = vec![-wt; inputs];
    loop {
        let first = a.iter().find(|v| **v != 0);
        if first.is_some_and(|f| *f > 0) && content(a.iter().copied()) == 1 {
            directions.push(a.clone());
        }
        let mut i = inputs;
        loop {
            if i == 0 {
                break;
            }
            i -= 1;
            if a[i] < wt {
                a[i] += 1;
                break;
            }
            a[i] = -wt;
        }
        if a.iter().all(|v| *v == -wt) {
            break;
        }
    }
    directions.sort_by(|x, y| {
        let l1 = |v: &[i128]| v.iter().map(|e| e.abs()).sum::<i128>();
        l1(x).cmp(&l1(y)).then_with(|| y.cmp(x))
    });
    let words = points.len().div_ceil(64);
    let mut all: Set = vec![0; words];
    for p in 0..points.len() {
        all[p / 64] |= 1 << (p % 64);
    }
    let mut comparisons: Vec<Comparison> = Vec::new();
    let mut literals: Vec<Set> = Vec::new();
    let mut known = std::collections::HashSet::new();
    for d in &directions {
        let coefficients: Vec<Rational> = d.iter().map(|&v| int(v)).collect();
        let values: Vec<Rational> = points
            .iter()
            .map(|x| {
                coefficients
                    .iter()
                    .zip(x)
                    .try_fold(ZERO, |v, (a, xi)| v.checked_add(&a.checked_mul(xi)?))
            })
            .collect::<Result<_, _>>()?;
        let mut attained = values.clone();
        attained.sort();
        attained.dedup();
        for &rhs in attained.iter().skip(1) {
            for relation in [Relation::Ge, Relation::Lt] {
                let mut set: Set = vec![0; words];
                for (p, v) in values.iter().enumerate() {
                    if (*v >= rhs) == (relation == Relation::Ge) {
                        set[p / 64] |= 1 << (p % 64);
                    }
                }
                if !known.insert(set.clone()) {
                    continue;
                }
                comparisons.push(Comparison {
                    coefficients: coefficients.clone(),
                    relation,
                    rhs,
                });
                literals.push(set);
            }
        }
    }
    let mut search = Synthesis {
        literals: &literals,
        labels: &labels,
        failed: std::collections::HashSet::new(),
    };
    for size in 0..=cap {
        if let Some((rules, default)) = search.list(&all, size) {
            let rules: Vec<Rule> = rules
                .into_iter()
                .map(|(lits, action)| Rule {
                    comparisons: lits.iter().map(|&j| comparisons[j].clone()).collect(),
                    action,
                })
                .collect();
            let best = RuleList::from_rules(&rules, default, inputs, outputs)?;
            return Ok(Smallest {
                lower: size,
                best: Some(best),
                exact: true,
            });
        }
    }
    let within = |r: &RuleList| {
        r.rules().iter().all(|rule| {
            rule.comparisons.iter().all(|c| {
                c.coefficients
                    .iter()
                    .all(|a| a.denominator() == 1 && a.numerator().abs() <= wt)
            })
        })
    };
    let best = general(net, domain, cap)?.filter(within);
    Ok(Smallest {
        lower: cap + 1,
        best,
        exact: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::net::Mode;
    use crate::ground::seed::Seed;
    use crate::ground::text::parse as parse_net;
    use crate::law::count::Layout;
    use crate::law::sym::{permute, rescale, symmetric_copy};
    use crate::law::table::agreement;
    use crate::make::build::compile_rules;
    use crate::make::data::{from_rule, relabel_twin, Points, Table};
    use crate::make::fault::{plant, Fault};

    const D5: &str = "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0";
    const SEED: Seed = Seed(20_261_204);
    const SIX: [&str; 6] = ["D1", "D2", "D3", "D5", "D6", "D7"];

    fn reading(t: &Table) -> RuleList {
        RuleList::from_rules(
            &t.rules,
            t.default.unwrap(),
            t.features.len(),
            t.classes.len(),
        )
        .unwrap()
    }

    fn table(name: &str) -> Table {
        from_rule(name, Some(SEED)).unwrap()
    }

    fn range(n: i128) -> Vec<Rational> {
        (0..n).map(int).collect()
    }

    fn compile(r: &RuleList, domain: &[Vec<Rational>]) -> Network<Rational> {
        compile_rules(
            r.rules(),
            r.default(),
            r.outputs(),
            domain,
            Layout::Weighted,
        )
        .unwrap()
    }

    /// A first-layer row holding `i128::MIN`: its direction is reduced exactly when the gcd of
    /// its numerators fits an `i128`, and is no unit when the gcd is 2^127; never a panic, in any
    /// build. The structure reader then reads such a network or says it has no reading.
    #[test]
    fn a_row_holding_i128_min_is_a_unit_or_none_and_never_a_panic() {
        let min = i128::MIN;
        let u = unit(&[int(min), int(-1)], ZERO).unwrap();
        assert_eq!((u.d, u.s), (vec![int(min), int(-1)], ONE));
        let u = unit(&[int(min), int(2)], ZERO).unwrap();
        assert_eq!((u.d, u.s), (vec![int(min / 2), ONE], int(2)));
        assert!(unit(&[int(min)], ZERO).is_none());
        assert!(unit(&[int(min), ZERO], ZERO).is_none());
        let l1 = Layer::new(
            "L1",
            2,
            2,
            vec![int(min), int(-1), ONE, ONE],
            vec![ZERO, ZERO],
            Act::Relu,
        )
        .unwrap();
        let l2 = Layer::new("L2", 1, 2, vec![ONE, ONE], vec![ZERO], Act::Relu).unwrap();
        let l3 = Layer::new("L3", 1, 1, vec![ONE], vec![ZERO], Act::Linear).unwrap();
        let net = Network::new(vec![l1, l2, l3]).unwrap();
        assert_eq!(by_structure(&net).unwrap(), None);
    }

    #[test]
    fn the_normal_form_sorts_each_rule_and_drops_its_repeats() {
        let text = "if x1 >= 1 and x0 >= 1 and x1 >= 1: 2\n\
                    elif x2 < 3 and x0 - x1 >= 1 and x2 < 3: 1\nelse: 0";
        let r = RuleList::parse(text, 3, 3).unwrap();
        let n = r.normal_form();
        assert_eq!(
            n.to_string(),
            "if x1 >= 1 and x0 >= 1: 2\nelif x2 < 3 and x0 - x1 >= 1: 1\nelse: 0"
        );
        assert_eq!(
            (r.size(), n.size(), n.default(), n.rules().len()),
            (6, 4, 0, 2)
        );
        assert_eq!(n.normal_form().to_string(), n.to_string());
        assert_eq!(n, r);
        for x in 0..64_i128 {
            let x = [x / 16, x / 4 % 4, x % 4].map(Rational::integer);
            assert_eq!(n.decide(&x).unwrap(), r.decide(&x).unwrap());
        }
    }

    #[test]
    fn a_reading_comes_back_from_its_text() {
        for name in SIX {
            let t = table(name);
            let r = reading(&t);
            let again = RuleList::parse(&r.to_string(), r.inputs(), r.outputs()).unwrap();
            assert_eq!(again.rules(), &t.rules[..], "{name}");
            assert_eq!(again.to_string(), r.to_string(), "{name}");
        }
        assert_eq!(reading(&table("D5")).to_string(), D5);
        let r = RuleList::parse("if x0 <= 12 and x0 > 3 and x0 == 5: 1\nelse: 0", 1, 2).unwrap();
        assert_eq!(
            r.to_string(),
            "if x0 < 13 and x0 >= 4 and x0 >= 5 and x0 < 6: 1\nelse: 0"
        );
        assert_eq!(r.size(), 4);
        // Terms in input order; spaces between tokens and blank lines are free.
        let r =
            RuleList::parse("\nif  -x0+x2>=1 and 2*x0-3*x1+x2 < -4 :2\n\nelse:0\n", 3, 3).unwrap();
        assert_eq!(
            r.to_string(),
            "if -x0 + x2 >= 1 and 2*x0 - 3*x1 + x2 < -4: 2\nelse: 0"
        );
        let only = RuleList::parse("else: 0", 3, 3).unwrap();
        assert_eq!((only.size(), only.to_string()), (0, "else: 0".to_string()));
    }

    #[test]
    fn a_text_outside_the_form_is_refused_line_by_line() {
        let texts = [
            "",
            "if x0 >= 1: 1",
            "elif x0 >= 1: 1\nelse: 0",
            "if x0 >= 1: 1\nelse: 9",
            "if x7 >= 1: 1\nelse: 0",
            "if x0 >= 1.5: 1\nelse: 0",
            "if x0 * x0 >= 1: 1\nelse: 0",
            "if x0 >= 1 or x0 < 0: 1\nelse: 0",
            "if __import__('os') >= 1: 1\nelse: 0",
            "if x0 + x0 >= 1: 1\nelse: 0",
            "if 0*x0 >= 1: 1\nelse: 0",
            "if 1*x0 >= 1: 1\nelse: 0",
            "if 3 >= 1: 1\nelse: 0",
            "if x0 >= 1: 1\nif x0 >= 2: 1\nelse: 0",
            "if x0 >= 1: 1\nelse: 0\nelse: 1",
            "if x0 >= 1 and: 1\nelse: 0",
            "if x0 >= x0: 1\nelse: 0",
            "if x01 >= 1: 1\nelse: 0",
            "if x0 >= 1: -1\nelse: 0",
        ];
        for text in texts {
            match RuleList::parse(text, 1, 2) {
                Err(Error::GrammarError { errors }) => assert!(!errors.is_empty(), "{text:?}"),
                other => panic!("{text:?} gave {other:?}"),
            }
        }
        // Every bad line is reported.
        let Err(Error::GrammarError { errors }) =
            RuleList::parse("elif x9 >= 1: 1\nif x0 or 1: 1\nelse: 0", 1, 2)
        else {
            panic!("refused")
        };
        assert_eq!(errors.iter().map(|e| e.0).collect::<Vec<_>>(), [1, 1, 2, 2]);
        assert_eq!(
            RuleList::parse("else: 0", 0, 2).unwrap_err().name(),
            "OutsideDomain"
        );
    }

    #[test]
    fn grades_are_agreement_and_size() {
        let sizes: Vec<(Rational, usize)> = SIX
            .iter()
            .map(|n| {
                let t = table(n);
                grade(&reading(&t), &t.reference, &t.domain).unwrap()
            })
            .collect();
        let one = |s| (ONE, s);
        assert_eq!(sizes, [one(1), one(2), one(2), one(4), one(3), one(2)]);
        let d5 = table("D5");
        let wait = RuleList::parse("else: 0", 3, 3).unwrap();
        assert_eq!(
            grade(&wait, &d5.reference, &d5.domain).unwrap(),
            (Rational::new(48, 512).unwrap(), 0)
        );
        let points = |t: &Table| match &t.points {
            Points::Classes(p) => p.clone(),
            Points::Values(_) => panic!("classes"),
        };
        let d7 = table("D7");
        let lookup = RuleList::lookup(&points(&d7), 0, 2, 3).unwrap();
        assert_eq!(grade(&lookup, &d7.reference, &d7.domain).unwrap(), one(360));
        let lookup = RuleList::lookup(&points(&d5), 0, 3, 3).unwrap();
        assert_eq!((lookup.rules().len(), lookup.size()), (464, 2784));
        assert_eq!(
            grade(&lookup, &d5.reference, &d5.domain).unwrap(),
            one(2784)
        );
        let two = RuleList::parse("else: 0", 3, 2).unwrap();
        assert_eq!(
            grade(&two, &d5.reference, &d5.domain).unwrap_err().name(),
            "OutsideDomain"
        );
    }

    #[test]
    fn both_readers_read_the_references_and_only_structure_reads_the_copies() {
        for name in SIX {
            let t = table(name);
            let r = reading(&t);
            assert_eq!(by_position(&t.reference), Some(r.clone()), "{name}");
            assert_eq!(
                by_structure(&t.reference).unwrap(),
                Some(r.clone()),
                "{name}"
            );
            let copy = symmetric_copy(&t.reference, SEED).unwrap();
            assert_eq!(by_structure(&copy).unwrap(), Some(r.clone()), "{name}");
            assert_ne!(by_position(&copy), Some(r.clone()), "{name}");
            let twin = relabel_twin(&t, None).unwrap();
            assert_eq!(
                by_structure(&twin.reference).unwrap(),
                Some(reading(&twin)),
                "{name}"
            );
        }
        let d5 = table("D5").reference;
        for seed in 0..6 {
            let copy = symmetric_copy(&d5, Seed(seed)).unwrap();
            assert_eq!(by_structure(&copy).unwrap(), Some(reading(&table("D5"))));
            assert_eq!(by_position(&copy), None);
        }
        // The two units of the first step exchanged, or one unit doubled: position fails,
        // structure reads.
        let r = reading(&table("D5"));
        for moved in [
            permute(&d5, "L1", &[1, 0, 2, 3, 4, 5]).unwrap(),
            rescale(&d5, "L1", 2, &int(2)).unwrap(),
        ] {
            assert_eq!(by_position(&moved), None);
            assert_eq!(by_structure(&moved).unwrap(), Some(r.clone()));
        }
    }

    #[test]
    fn the_faults_read_as_the_notebook_says() {
        let t = from_rule("D5", None).unwrap();
        let d5 = &t.reference;
        assert_eq!(
            by_structure(&plant(d5, Fault::HotUnit { unit: 3 }).unwrap()).unwrap(),
            None
        );
        assert_eq!(
            by_structure(&plant(d5, Fault::OutputBias { row: 0 }).unwrap()).unwrap(),
            None
        );
        let swapped = plant(d5, Fault::SwappedOutputs { rows: (1, 2) }).unwrap();
        let mirrored = plant(d5, Fault::MirroredInputs { columns: (0, 2) }).unwrap();
        let rs = by_structure(&swapped).unwrap().unwrap();
        let rm = by_structure(&mirrored).unwrap().unwrap();
        assert_eq!(
            rs.to_string(),
            "if x0 < 2: 2\nelif x1 >= 1 and x0 - x2 >= 1: 1\nelif x1 >= 1: 2\nelse: 0"
        );
        assert_eq!(
            rm.to_string(),
            "if x2 < 2: 1\nelif x1 >= 1 and -x0 + x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0"
        );
        for (r, f) in [(&rs, &swapped), (&rm, &mirrored)] {
            assert_eq!(grade(r, f, &t.domain).unwrap(), (ONE, 4));
        }
    }

    #[test]
    fn other_networks_have_no_reading() {
        for seed in 0..20 {
            let net = Network::random(&[3, 6, 3, 3], Seed(seed), None, None, None).unwrap();
            assert_eq!(by_structure(&net).unwrap(), None, "seed {seed}");
            assert_eq!(by_position(&net), None, "seed {seed}");
        }
        let d5 = table("D5").reference;
        // A second entry in rule 1's output column; rule 1's AND bias one higher.
        for statement in ["L3.W[0, 0] = 1", "L2.b[0] = 2"] {
            let edited = crate::ground::edit::apply(&d5, statement).unwrap();
            assert_eq!(by_structure(&edited).unwrap(), None, "{statement}");
        }
        let tanh = parse_net("arch 1-2-1-2 tanh relu linear").unwrap();
        assert_eq!(by_structure(&tanh).unwrap(), None);
    }

    #[test]
    fn a_literal_written_twice_has_two_matchings_and_one_reading() {
        // D5 with rule 1's literal (x0 < 2) written twice: a second copy of step 0.
        let d5 = table("D5").reference;
        let text = crate::ground::text::render(
            &d5,
            crate::ground::text::Layout::Dense,
            crate::ground::text::Digits::Exact,
        );
        let twice = text
            .replace("arch 3-6-3-3", "arch 3-8-3-3")
            .replace(
                "L1.W[:, :] = [1, 0, 0, 1, 0, 0,",
                "L1.W[:, :] = [1, 0, 0, 1, 0, 0, 1, 0, 0, 1, 0, 0,",
            )
            .replace("L1.b[:] = [-1, -2,", "L1.b[:] = [-1, -2, -1, -2,")
            .replace(
                "L2.W[:, :] = [-1, 1, 0, 0, 0, 0, 0, 0, 1, -1, 1, -1, 0, 0, 1, -1, 0, 0]",
                "L2.W[:, :] = [-1, 1, -1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, -1, 1, -1, 0, 0, 0, 0, 1, -1, 0, 0]",
            );
        let twice = parse_net(&twice).unwrap();
        let t = table("D5");
        assert_eq!(
            agreement(
                &twice,
                match &t.points {
                    Points::Classes(p) => p,
                    Points::Values(_) => unreachable!(),
                },
                Mode::Exact
            )
            .unwrap(),
            ONE
        );
        let r = by_structure(&twice).unwrap().unwrap();
        assert_eq!(r, reading(&t));
        assert_eq!(r.size(), 5);
        // The general reader merges the copy first. The merged unit has weight -2 into its AND,
        // which the structure reader does not read, so it synthesizes: three comparisons.
        let g = general(&twice, &t.domain, GENERAL_CAP).unwrap().unwrap();
        assert_eq!(
            g.to_string(),
            "if x0 < 2: 1\nelif x1 < 1: 0\nelif x0 - x2 >= 1: 2\nelse: 1"
        );
        assert_eq!(grade(&g, &twice, &t.domain).unwrap(), (ONE, 3));
        assert_eq!(
            r.to_string().lines().next(),
            Some("if x0 < 2 and x0 < 2: 1")
        );
    }

    #[test]
    fn the_round_trip_holds_for_a_comparison_with_a_common_factor() {
        // F11: "2*x0 >= 4" compiles to units with a factor 2; both readers read it as written.
        let domain = vec![range(5), range(5)];
        let r = RuleList::parse("if 2*x0 >= 4: 1\nelif 3*x1 < 6: 2\nelse: 0", 2, 3).unwrap();
        let net = compile(&r, &domain);
        assert_eq!(by_position(&net), Some(r.clone()));
        assert_eq!(by_structure(&net).unwrap(), Some(r.clone()));
        assert_eq!(
            by_structure(&symmetric_copy(&net, SEED).unwrap()).unwrap(),
            Some(r)
        );
        // Unit order: the reader writes rule 2 as "x1 >= 1 and x0 >= 2", equal in normal form.
        let domain = vec![range(4), range(4)];
        let r =
            RuleList::parse("if x1 >= 1: 1\nelif x0 >= 2 and x1 >= 1: 2\nelse: 0", 2, 3).unwrap();
        let read = by_structure(&compile(&r, &domain)).unwrap().unwrap();
        assert_eq!(read, r);
        assert_eq!(
            read.to_string(),
            "if x1 >= 1: 1\nelif x1 >= 1 and x0 >= 2: 2\nelse: 0"
        );
    }

    #[test]
    fn the_general_reader_reads_what_structure_reads_and_more() {
        let t = table("D5");
        let r = reading(&t);
        assert_eq!(
            general(&t.reference, &t.domain, GENERAL_CAP).unwrap(),
            Some(r.clone())
        );
        for seed in 0..3 {
            let copy = symmetric_copy(&t.reference, Seed(seed)).unwrap();
            assert_eq!(
                general(&copy, &t.domain, GENERAL_CAP).unwrap(),
                Some(r.clone())
            );
        }
        // A network no compiler wrote: one unit, relu(x0 - 2), against a constant 1/2.
        let one = parse_net("arch 1-1-2 relu linear\nL1.W[:, :] = [1]\nL1.b[:] = [-2]\nL2.W[:, :] = [0, 1]\nL2.b[:] = [1/2, 0]").unwrap();
        assert_eq!(by_structure(&one).unwrap(), None);
        let read = general(&one, &[range(5)], GENERAL_CAP).unwrap().unwrap();
        assert_eq!(read.to_string(), "if x0 >= 3: 1\nelse: 0");
        let zeros = Network::<Rational>::zeros(&[2, 3, 2], &[Act::Relu, Act::Linear]).unwrap();
        let read = general(&zeros, &[range(3), range(3)], 0).unwrap().unwrap();
        assert_eq!((read.size(), read.to_string()), (0, "else: 0".to_string()));
        let tanh = parse_net("arch 1-2-1-2 tanh relu linear").unwrap();
        assert_eq!(
            general(&tanh, &[range(3)], 2).unwrap_err().name(),
            "InexactRefused"
        );
    }

    #[test]
    fn the_general_reader_reads_the_faults_and_stops_at_the_cap() {
        let t = table("D5");
        let hot = plant(&t.reference, Fault::HotUnit { unit: 3 }).unwrap();
        let bias = plant(&t.reference, Fault::OutputBias { row: 0 }).unwrap();
        for (net, text) in [
            (
                &hot,
                "if x0 < 2: 1\nelif x1 >= 2: 0\nelif x1 < 1: 0\nelif x0 - x2 >= 1: 2\nelse: 1",
            ),
            (&bias, "if x0 >= 2: 0\nelse: 1"),
        ] {
            let r = general(net, &t.domain, GENERAL_CAP).unwrap().unwrap();
            assert_eq!(r.to_string(), text);
            assert_eq!(grade(&r, net, &t.domain).unwrap(), (ONE, r.size()));
            assert_eq!(general(net, &t.domain, r.size() - 1).unwrap(), None);
        }
        // Random networks: constant ones read at size 0, the others have no rule within 4.
        let read: Vec<Option<String>> = (0..6)
            .map(|seed| {
                let net = Network::random(&[3, 6, 3, 3], Seed(seed), None, None, None).unwrap();
                general(&net, &t.domain, 4).unwrap().map(|r| r.to_string())
            })
            .collect();
        let constant = |label: &str| Some(format!("else: {label}"));
        assert_eq!(
            read,
            [
                constant("1"),
                None,
                constant("1"),
                constant("0"),
                None,
                None
            ]
        );
    }

    #[test]
    fn the_smallest_reading_is_proved_within_its_class() {
        let small = |name: &str, w: u32, cap: usize| {
            let t = from_rule(name, Some(SEED)).unwrap();
            let s = smallest(&t.reference, &t.domain, w, cap).unwrap();
            (s.lower, s.exact, s.best.map(|b| b.to_string()))
        };
        let exact = |lower: usize, text: &str| (lower, true, Some(text.to_string()));
        assert_eq!(small("D1", 1, 4), exact(1, "if x0 >= 10: 1\nelse: 0"));
        assert_eq!(
            small("D2", 1, 4),
            exact(2, "if x0 < 4: 0\nelif x0 >= 8: 0\nelse: 1")
        );
        assert_eq!(
            small("D3", 1, 4),
            exact(2, "if x0 + x1 < 1: 0\nelif x0 + x1 >= 2: 0\nelse: 1")
        );
        assert_eq!(
            small("D7", 2, 4),
            exact(2, "if x0 - x1 < 0: 1\nelif x0 - x1 >= 1: 2\nelse: 0")
        );
        assert_eq!(
            small("D6", 2, 4),
            exact(
                3,
                "if x0 < 5: 0\nelif x1 < 2: 0\nelif x0 + 2*x1 >= 35: 0\nelse: 1"
            )
        );
        // Compiled lists: a conjunction, and an equality that takes two comparisons.
        let range = |hi: i128| (0..=hi).map(int).collect::<Vec<_>>();
        let compiled = |text: &str, domain: Vec<Vec<Rational>>, outputs: usize, cap: usize| {
            let r = RuleList::parse(text, domain.len(), outputs).unwrap();
            let net = compile(&r, &domain);
            let s = smallest(&net, &domain, 1, cap).unwrap();
            (s.lower, s.exact, s.best.map(|b| b.to_string()))
        };
        assert_eq!(
            compiled(
                "if x0 >= 3 and x1 >= 2: 1\nelse: 0",
                vec![range(7), range(7)],
                2,
                4
            ),
            exact(2, "if x0 < 3: 0\nelif x1 >= 2: 1\nelse: 0")
        );
        assert_eq!(
            compiled(
                "if x0 + x1 == 3: 1\nelif x0 <= 1 and x1 >= 5: 2\nelse: 0",
                vec![range(5), range(6)],
                3,
                5
            ),
            exact(
                4,
                "if x0 + x1 < 3: 0\nelif x0 + x1 < 4: 1\nelif x0 >= 2: 0\nelif x1 >= 5: 2\nelse: 0"
            )
        );
        // D5's own rule has size 4; within weight 1 the smallest has size 3.
        let three = "if x0 < 2: 1\nelif x1 < 1: 0\nelif x0 - x2 >= 1: 2\nelse: 1";
        assert_eq!(small("D5", 1, 4), exact(3, three));
        // Unresolved at cap 2: no list of size 2 or less, and the general reader's reading, by
        // structure and within the class, is the best found.
        assert_eq!(
            small("D5", 1, 2),
            (
                3,
                false,
                Some(
                    "if x0 < 2: 1\nelif x1 >= 1 and x0 - x2 >= 1: 2\nelif x1 >= 1: 1\nelse: 0"
                        .to_string()
                )
            )
        );
        let t = from_rule("D5", Some(SEED)).unwrap();
        let bias = plant(&t.reference, Fault::OutputBias { row: 0 }).unwrap();
        let s = smallest(&bias, &t.domain, 1, 4).unwrap();
        assert_eq!(
            (s.lower, s.exact, s.best.map(|b| b.to_string())),
            exact(1, "if x0 >= 2: 0\nelse: 1")
        );
        // Every answer agrees at every point.
        let best = smallest(&t.reference, &t.domain, 1, 4)
            .unwrap()
            .best
            .unwrap();
        let points = grid(&t.domain, 3).unwrap();
        for x in &points {
            assert_eq!(best.decide(x).unwrap(), decide(&t.reference, x).unwrap());
        }
        // Refused: no grid, no weight, and too many directions: 21^3 gives 4630 at weight 10.
        let none: Vec<Vec<Rational>> = vec![vec![], vec![], vec![]];
        assert_eq!(
            smallest(&t.reference, &none, 1, 1).unwrap_err().name(),
            "OutsideDomain"
        );
        for w in [0, 10] {
            assert_eq!(
                smallest(&t.reference, &t.domain, w, 1).unwrap_err().name(),
                "OutsideDomain"
            );
        }
        assert!(smallest(&t.reference, &t.domain, 9, 0).is_ok());
    }

    fn refused<T: std::fmt::Debug>(result: Result<T, Error>, why: &str) {
        match result {
            Err(Error::OutsideDomain { reason, .. }) => assert_eq!(reason, why),
            other => panic!("expected the refusal {why:?}, got {other:?}"),
        }
    }

    #[test]
    fn a_reading_outside_its_inputs_and_outputs_is_refused_with_its_reason() {
        let at = |coefficients: &[i128], rhs: Rational| Comparison {
            coefficients: coefficients.iter().map(|&a| int(a)).collect(),
            relation: Relation::Ge,
            rhs,
        };
        let rule = |comparisons: Vec<Comparison>, action| Rule {
            comparisons,
            action,
        };
        let half = Rational::new(1, 2).unwrap();
        let reasons = [
            (
                vec![],
                0,
                0,
                "a reading has at least one input and one output",
            ),
            (vec![], 1, 1, "the default 1 is not one of 1 output"),
            (
                vec![rule(vec![], 1)],
                0,
                1,
                "rule 1 has no comparison; the rule with none is the default",
            ),
            (
                vec![rule(vec![at(&[1], ONE)], 2)],
                0,
                1,
                "rule 1 answers 2, which is not one of 2 outputs",
            ),
            (
                vec![rule(vec![at(&[1, 0], ONE)], 1)],
                0,
                1,
                "rule 1 has 2 coefficients for 1 input",
            ),
            (
                vec![rule(vec![at(&[1], ONE)], 1), rule(vec![at(&[1], half)], 1)],
                0,
                1,
                "rule 2 has a coefficient or a right-hand side that is not whole",
            ),
            (
                vec![rule(vec![at(&[0], ONE)], 1)],
                0,
                1,
                "rule 1 has a comparison of no input",
            ),
        ];
        for (rules, default, inputs, why) in reasons {
            let outputs = if why.contains("1 output") { 1 } else { 2 };
            refused(RuleList::from_rules(&rules, default, inputs, outputs), why);
        }
        let point: Point = (vec![ONE, ONE], 1);
        refused(
            RuleList::lookup(&[point], 0, 1, 2),
            "a point has 2 values for 1 input",
        );
        let r = RuleList::parse("if x0 >= 1: 1\nelse: 0", 1, 2).unwrap();
        refused(r.decide(&[ONE, ONE]), "the point has 2 values for 1 input");
        refused(r.decide(&[]), "the point has 0 values for 1 input");
    }

    #[test]
    fn a_comparison_read_in_place_is_the_written_one_at_whole_points_and_refused_between_them() {
        // A reading stores `x <= c` as `x < c + 1`, `x > c` as `x >= c + 1` and `x == c` as both:
        // the written comparison wherever the sum is whole, and nowhere else. At 3/2 the stored
        // `x0 < 2` holds and the written `x0 <= 1` does not. Up to 0.8.18 `decide` answered there
        // by the stored form, and `grade` gave a right reading 3/4.
        type Holds = fn(i128, i128) -> bool;
        let written: [(&str, Holds); 5] = [
            ("<=", |s, c| s <= c),
            (">", |s, c| s > c),
            ("==", |s, c| s == c),
            (">=", |s, c| s >= c),
            ("<", |s, c| s < c),
        ];
        for (relation, holds) in written {
            for c in -3..=3_i128 {
                // One input, and a sum of two with a negative and a larger coefficient.
                let one = format!("if x0 {relation} {c}: 1\nelse: 0");
                let two = format!("if 2*x0 - 3*x1 {relation} {c}: 1\nelse: 0");
                let (one, two) = (
                    RuleList::parse(&one, 1, 2).unwrap(),
                    RuleList::parse(&two, 2, 2).unwrap(),
                );
                for a in -6..=6_i128 {
                    let said = one.decide(&[int(a)]).unwrap() == 1;
                    assert_eq!(said, holds(a, c), "x0 {relation} {c} at {a}");
                    for b in -3..=3_i128 {
                        let said = two.decide(&[int(a), int(b)]).unwrap() == 1;
                        assert_eq!(said, holds(2 * a - 3 * b, c), "{relation} {c} at {a}, {b}");
                    }
                }
            }
        }
        // Between two whole numbers no answer is given: whatever the comparison, and with no rule.
        const WHY: &str = "a reading's comparisons are exact only on whole numbers";
        let half = Rational::new(3, 2).unwrap();
        for text in [
            "if x0 <= 1: 1\nelse: 0",
            "if x0 > 1: 1\nelse: 0",
            "if x0 == 1: 1\nelse: 0",
            "if x0 >= 1: 1\nelse: 0",
            "if x0 < 2: 1\nelse: 0",
            "else: 0",
        ] {
            let list = RuleList::parse(text, 1, 2).unwrap();
            refused(
                list.decide(&[half]),
                &format!("input 0 has the value 3/2; {WHY}"),
            );
        }
        let sum = RuleList::parse("if 2*x0 + 2*x1 <= 3: 1\nelse: 0", 2, 2).unwrap();
        refused(
            sum.decide(&[ONE, Rational::new(-1, 2).unwrap()]),
            &format!("input 1 has the value -1/2; {WHY}"),
        );
        // A value of any size is whole or it is not: both ends of i128, and the smallest fraction.
        let wide = RuleList::parse("if x0 >= 1: 1\nelse: 0", 1, 2).unwrap();
        assert_eq!(wide.decide(&[int(i128::MAX)]).unwrap(), 1);
        assert_eq!(wide.decide(&[int(i128::MIN)]).unwrap(), 0);
        refused(
            wide.decide(&[Rational::new(1, i128::MAX).unwrap()]),
            &format!("input 0 has the value 1/{}; {WHY}", i128::MAX),
        );
        // The grader: this network answers 1 where 3 > 2x, so `x0 <= 1` reads it on 0, 1, 3/2 and
        // 2. Over the whole points the reading is right; with 3/2 among them it is refused, as the
        // rule compiler refuses that domain, and so is every reader that would grade a reading.
        let net = parse_net("arch 1-2 linear\nL1.W[:, :] = [2, 0]\nL1.b[:] = [0, 3]").unwrap();
        let reading = RuleList::parse("if x0 <= 1: 1\nelse: 0", 1, 2).unwrap();
        let (whole, mixed) = (
            vec![vec![int(0), int(1), int(2)]],
            vec![vec![int(0), int(1), half, int(2)]],
        );
        assert_eq!(grade(&reading, &net, &whole).unwrap(), (ONE, 1));
        let why = format!("input 0 has the value 3/2; {WHY}");
        refused(grade(&reading, &net, &mixed), &why);
        refused(general(&net, &mixed, 4), &why);
        refused(smallest(&net, &mixed, 1, 4), &why);
        refused(
            compile_rules(reading.rules(), 0, 2, &mixed, Layout::Weighted),
            "input 0 has the value 3/2; the steps are exact only on whole numbers",
        );
        assert!(general(&net, &whole, 4).unwrap().is_some());
    }

    #[test]
    fn an_edit_that_breaks_the_compilers_form_leaves_neither_reader_a_reading() {
        let d5 = table("D5").reference;
        assert!(by_position(&d5).is_some());
        let edits = [
            // Rule 1 reads its step with a weight pair that is neither (1, -1) nor (-1, 1).
            "L2.W[0, 0] = -2",
            // Rule 2 reads its two steps at two scales.
            "L2.W[1, 2] = 2\nL2.W[1, 3] = -2",
            // Rule 1's output weight is not 8, or not positive.
            "L3.W[1, 0] = 16",
            "L3.W[1, 0] = -8",
            // Step 0 is one apart but at a half, so its comparison's right-hand side is not whole.
            "L1.b[0] = -1/2\nL1.b[1] = -3/2",
            // A zero row is no unit of a step.
            "L1.W[0, 0] = 0",
            // Rule 1's AND bias is one higher; rule 1 has a second output entry.
            "L2.b[0] = 2",
            "L3.W[0, 0] = 1",
        ];
        for statement in edits {
            let edited = crate::ground::edit::apply(&d5, statement).unwrap();
            assert_eq!(by_structure(&edited).unwrap(), None, "{statement}");
            assert_eq!(by_position(&edited), None, "{statement}");
        }
        let odd = Network::random(&[3, 5, 3, 3], Seed(0), None, None, None).unwrap();
        assert_eq!(
            (by_structure(&odd).unwrap(), by_position(&odd)),
            (None, None)
        );
    }

    #[test]
    fn units_that_pair_in_more_than_the_cap_of_ways_are_refused() {
        // `x0 >= 1` written m times as m copies of one step: the units pair in m! ways, and
        // 6! = 720 is within the cap of 4096 while 7! = 5040 is past it.
        let copies = |m: usize| {
            let text = format!(
                "arch 1-{}-1-2 relu relu linear\nL1.W[:, :] = [{}]\nL1.b[:] = [{}]\n\
                 L2.W[:, :] = [{}]\nL2.b[:] = [{}]\nL3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]",
                2 * m,
                vec!["1"; 2 * m].join(", "),
                vec!["0, -1"; m].join(", "),
                vec!["1, -1"; m].join(", "),
                1 - m as i128,
            );
            parse_net(&text).unwrap()
        };
        let six = by_structure(&copies(6)).unwrap().unwrap();
        assert_eq!(
            six,
            RuleList::parse("if x0 >= 1: 1\nelse: 0", 1, 2).unwrap()
        );
        assert_eq!(six.size(), 6);
        refused(
            by_structure(&copies(7)),
            "the units pair in more than 4096 ways",
        );
    }
}
