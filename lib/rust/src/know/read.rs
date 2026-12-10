//! `read`: the form of a reading; grader: agreement and size; structure reader; position reader (the control); general reader.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - READ-DECISION-LIST the form of a reading: [`RuleList`], implemented
//! - READ-GRADE grader: agreement and size: [`grade`], implemented
//! - READ-STRUCTURE structure reader: [`by_structure`], implemented
//! - READ-POSITION position reader (the control): [`by_position`], implemented
//! - READ-GENERAL general reader: [`general`], [`GENERAL_CAP`], implemented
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

use crate::ground::net::{decide, grid, Act, Layer, Network};
use crate::ground::num::Rational;
use crate::law::table::Point;
use crate::make::build::{Comparison, Relation, Rule};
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
/// Two readings are equal when their **normal forms** are: the same inputs, outputs and default,
/// the same rules in the same order, and within each rule the same set of comparisons, sorted
/// and without repeats.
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
                "the default {default} is not one of the {outputs} outputs"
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
                    "rule {n} answers {}, which is not one of the {outputs} outputs",
                    r.action
                )));
            }
            let mut comparisons = Vec::new();
            for c in &r.comparisons {
                if c.coefficients.len() != inputs {
                    return Err(refuse(format!(
                        "rule {n} has {} coefficients for {inputs} inputs",
                        c.coefficients.len()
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
                    "a point has {} values for {inputs} inputs",
                    x.len()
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
        let mut errors: Vec<(usize, String)> = Vec::new();
        let mut lines: Vec<(usize, Kind, Option<Body>)> = Vec::new();
        for (i, raw) in text.split('\n').enumerate() {
            let line = raw.trim();
            if line.is_empty() {
                continue;
            }
            match read_line(line, inputs, outputs) {
                (Some(kind), Ok(body)) => lines.push((i + 1, kind, Some(body))),
                (Some(kind), Err(e)) => {
                    errors.push((i + 1, e));
                    lines.push((i + 1, kind, None));
                }
                (None, Err(e)) => errors.push((i + 1, e)),
                (None, Ok(_)) => {}
            }
        }
        let count = lines.len();
        if count == 0 && errors.is_empty() {
            errors.push((1, "a reading has at least its else line".into()));
        }
        for (k, (n, kind, _)) in lines.iter().enumerate() {
            let last = k + 1 == count;
            let wrong = match (kind, k == 0, last) {
                (Kind::Elif, true, _) => Some("elif cannot come first; a reading starts with if"),
                (Kind::If, false, _) => Some("if comes only first; a later rule is elif"),
                (Kind::Else, _, false) => Some("else is the last line"),
                (Kind::If | Kind::Elif, _, true) => Some("a reading ends with its else line"),
                _ => None,
            };
            if let Some(w) = wrong {
                errors.push((*n, w.into()));
            }
        }
        if !errors.is_empty() {
            errors.sort();
            return Err(Error::GrammarError { errors });
        }
        let mut rules = Vec::new();
        let mut default = 0;
        for (_, kind, body) in lines {
            let Some((comparisons, action)) = body else {
                continue;
            };
            if kind == Kind::Else {
                default = action;
            } else {
                rules.push(Rule {
                    comparisons,
                    action,
                });
            }
        }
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
    /// default. `x` has one value for each input.
    pub fn decide(&self, x: &[Rational]) -> Result<usize, Error> {
        if x.len() != self.inputs {
            return Err(refuse(format!(
                "the point has {} values for {} inputs",
                x.len(),
                self.inputs
            )));
        }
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

fn write_comparison(c: &Comparison, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    let mut first = true;
    for (i, a) in c.coefficients.iter().enumerate() {
        if *a == ZERO {
            continue;
        }
        let k = a.checked_abs().unwrap_or(*a);
        let sign = match (first, *a < ZERO) {
            (true, false) => "",
            (true, true) => "-",
            (false, false) => " + ",
            (false, true) => " - ",
        };
        if k == ONE {
            write!(f, "{sign}x{i}")?;
        } else {
            write!(f, "{sign}{k}*x{i}")?;
        }
        first = false;
    }
    write!(f, " {} {}", c.relation, c.rhs)
}

impl fmt::Display for RuleList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (i, r) in self.rules.iter().enumerate() {
            f.write_str(if i == 0 { "if " } else { "elif " })?;
            for (k, c) in r.comparisons.iter().enumerate() {
                if k > 0 {
                    f.write_str(" and ")?;
                }
                write_comparison(c, f)?;
            }
            writeln!(f, ": {}", r.action)?;
        }
        write!(f, "else: {}", self.default)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    If,
    Elif,
    Else,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tok {
    Var(usize),
    Int(i128),
    Plus,
    Minus,
    Star,
    Op(Relation),
    And,
}

fn tokens(s: &str) -> Result<Vec<Tok>, String> {
    let b: Vec<char> = s.chars().collect();
    let mut out = Vec::new();
    let mut i = 0;
    while i < b.len() {
        let c = b[i];
        if c.is_whitespace() {
            i += 1;
        } else if c.is_ascii_digit() {
            let start = i;
            while i < b.len() && b[i].is_ascii_digit() {
                i += 1;
            }
            let digits: String = b[start..i].iter().collect();
            let v = digits
                .parse::<i128>()
                .map_err(|_| format!("{digits} is too large"))?;
            out.push(Tok::Int(v));
        } else if c.is_ascii_alphabetic() || c == '_' {
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == '_') {
                i += 1;
            }
            let word: String = b[start..i].iter().collect();
            let index = word.strip_prefix('x').filter(|d| {
                !d.is_empty()
                    && d.bytes().all(|c| c.is_ascii_digit())
                    && (d.len() == 1 || !d.starts_with('0'))
            });
            match (word.as_str(), index) {
                ("and", _) => out.push(Tok::And),
                (_, Some(d)) => out.push(Tok::Var(
                    d.parse()
                        .map_err(|_| format!("{word} is too large an input"))?,
                )),
                _ => {
                    return Err(format!(
                        "{word:?} is not part of a reading: inputs are x0, x1, …, and a condition \
                         is comparisons joined by and"
                    ))
                }
            }
        } else {
            let two: String = b[i..(i + 2).min(b.len())].iter().collect();
            let (tok, len) = match (c, two.as_str()) {
                (_, ">=") => (Tok::Op(Relation::Ge), 2),
                (_, "<=") => (Tok::Op(Relation::Le), 2),
                (_, "==") => (Tok::Op(Relation::Eq), 2),
                ('>', _) => (Tok::Op(Relation::Gt), 1),
                ('<', _) => (Tok::Op(Relation::Lt), 1),
                ('+', _) => (Tok::Plus, 1),
                ('-', _) => (Tok::Minus, 1),
                ('*', _) => (Tok::Star, 1),
                _ => return Err(format!("{c:?} is not part of a reading")),
            };
            out.push(tok);
            i += len;
        }
    }
    Ok(out)
}

fn comparison(t: &[Tok], inputs: usize) -> Result<Comparison, String> {
    let ops: Vec<usize> = (0..t.len())
        .filter(|&i| matches!(t[i], Tok::Op(_)))
        .collect();
    let [at] = ops[..] else {
        return Err("a comparison has exactly one of >=, <, <=, >, ==".into());
    };
    let Tok::Op(relation) = t[at] else {
        return Err("a comparison has exactly one of >=, <, <=, >, ==".into());
    };
    let rhs = match &t[at + 1..] {
        [Tok::Int(v)] => int(*v),
        [Tok::Minus, Tok::Int(v)] => int(-*v),
        _ => return Err("the right-hand side is one whole number".into()),
    };
    let mut coefficients = vec![ZERO; inputs];
    let mut set = vec![false; inputs];
    let left = &t[..at];
    if left.is_empty() {
        return Err("a comparison has at least one input".into());
    }
    let mut i = 0;
    let mut sign = 1;
    if left[0] == Tok::Minus {
        sign = -1;
        i = 1;
    }
    loop {
        let (k, var, used) = match left.get(i..) {
            Some([Tok::Var(v), ..]) => (1, *v, 1),
            Some([Tok::Int(k), Tok::Star, Tok::Var(v), ..]) => (*k, *v, 3),
            _ => return Err("a term is xi, -xi or k*xi".into()),
        };
        if k < 2 && used == 3 {
            return Err(format!(
                "the factor {k} is not allowed: write x{var} for 1, and leave out a term of 0"
            ));
        }
        if var >= inputs {
            let s = if inputs == 1 { "" } else { "s" };
            return Err(format!(
                "x{var} is not an input: there are {inputs} input{s}"
            ));
        }
        if std::mem::replace(&mut set[var], true) {
            return Err(format!("x{var} is written twice in one comparison"));
        }
        coefficients[var] = int(sign * k);
        i += used;
        match left.get(i) {
            None => break,
            Some(Tok::Plus) => sign = 1,
            Some(Tok::Minus) => sign = -1,
            Some(_) => return Err("terms are joined by + or -".into()),
        }
        i += 1;
    }
    Ok(Comparison {
        coefficients,
        relation,
        rhs,
    })
}

type Body = (Vec<Comparison>, usize);

fn read_line(line: &str, inputs: usize, outputs: usize) -> (Option<Kind>, Result<Body, String>) {
    let word_end = line
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(line.len());
    let kind = match &line[..word_end] {
        "if" => Kind::If,
        "elif" => Kind::Elif,
        "else" => Kind::Else,
        _ => return (None, Err("a line is if …: k, elif …: k or else: k".into())),
    };
    let rest = &line[word_end..];
    let body = (|| {
        let Some((condition, action)) = rest.rsplit_once(':') else {
            return Err("a line ends with : and its action".to_string());
        };
        let action = action.trim();
        if action.is_empty() || !action.bytes().all(|c| c.is_ascii_digit()) {
            return Err(format!("the action {action:?} is not a whole number"));
        }
        let action: usize = action
            .parse()
            .map_err(|_| format!("the action {action} is too large"))?;
        if action >= outputs {
            return Err(format!(
                "the action {action} is not one of the {outputs} outputs"
            ));
        }
        if condition.contains(':') {
            return Err("a line has one :".into());
        }
        if kind == Kind::Else {
            return if condition.trim().is_empty() {
                Ok((Vec::new(), action))
            } else {
                Err("else has no condition".into())
            };
        }
        if !condition.starts_with(char::is_whitespace) {
            return Err("a condition follows its keyword after a space".into());
        }
        let toks = tokens(condition)?;
        let mut comparisons = Vec::new();
        for part in toks.split(|t| *t == Tok::And) {
            comparisons.push(comparison(part, inputs)?);
        }
        Ok((comparisons, action))
    })();
    (Some(kind), body)
}

/// The grade of a reading of a network on a domain (NB §13.3): the share of the domain's points
/// where the reading's answer is the network's exact decision, and the reading's size.
///
/// Refused with `OutsideDomain` when the reading's inputs or outputs are not the network's, and
/// as the table is refused; a tanh network is `InexactRefused`.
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
    l.w_all()[r * l.cols()..(r + 1) * l.cols()].to_vec()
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

fn gcd(mut a: i128, mut b: i128) -> i128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a.abs()
}

/// A first-layer unit as `s · relu(d · x − t)`: `d` the whole direction with no common factor,
/// `s > 0`. A zero row has none.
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
    let mut l: i128 = 1;
    let mut g: i128 = 0;
    for v in w {
        let den = v.denominator();
        l = (l / gcd(l, den)).checked_mul(den)?;
        g = gcd(g, v.numerator());
    }
    let f = Rational::new(l, g).ok()?;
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
/// cap. Refused as the domain is refused; a tanh network is `InexactRefused`.
pub fn general(
    net: &Network<Rational>,
    domain: &[Vec<Rational>],
    cap: usize,
) -> Result<Option<RuleList>, Error> {
    use crate::know::shrink::{drop_dead, drop_identity_layers, drop_unheard, merge_duplicates};
    let w = net.widths();
    let (inputs, outputs) = (w[0], w[w.len() - 1]);
    let points = grid(domain, inputs)?;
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
    let mut n = crate::law::sym::canonical(net)?;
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
}
