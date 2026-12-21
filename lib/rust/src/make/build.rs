//! `build`: step on an integer form; AND, OR, NOT, XOR; parity with n units; priority weights and priority layer; rule-list compiler; piecewise-linear curves; saturating soft steps; symmetric-function compiler; truth-table compiler; recipes: networks written by code.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - BUILD-STEP step on an integer form: [`step`], implemented
//! - BUILD-MCCULLOCH-PITTS AND, OR, NOT, XOR: [`conj`], [`disj`], [`neg`], [`xor`], implemented
//! - BUILD-PARITY parity with n units: [`parity`], implemented
//! - BUILD-PRIORITY priority weights and priority layer: [`priority`], [`priority_layer`], implemented
//! - BUILD-DECISION-LIST rule-list compiler: [`compile_rules`], [`Rule`], [`Comparison`], [`Relation`], implemented
//! - BUILD-PIECEWISE piecewise-linear curves: [`curve`], implemented
//! - BUILD-SOFT-STEP saturating soft steps: [`soft_step`], implemented
//! - BUILD-SYMMETRIC symmetric-function compiler: [`compile_symmetric`], implemented
//! - BUILD-TRUTH-TABLE truth-table compiler: [`compile_truth_table`], implemented
//! - BUILD-RECIPE recipes: networks written by code: [`Recipe`], [`realize`], [`Arg`], [`LEAVES`], [`COMPOSITIONS`], [`RECIPE_DEPTH`], implemented
//!
//! Every network built here but the soft step is exact: on its declared inputs it equals its rule
//! at every point, in exact rationals (NB §3). The soft step is tanh, and is bounded instead.

use std::fmt;
use std::str::FromStr;

use crate::error::amount;
use crate::ground::net::{Act, Layer, Network};
use crate::ground::num::Rational;
use crate::law::count::Layout;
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

fn count(n: usize, operation: &'static str) -> Result<i128, Error> {
    i128::try_from(n).map_err(|_| Error::Overflow { operation })
}

fn whole(v: &Rational, operation: &'static str, what: &str) -> Result<(), Error> {
    if v.is_integer() {
        Ok(())
    } else {
        Err(refuse(
            operation,
            format!("{what} {v} is not a whole number; the step is exact only on integer forms"),
        ))
    }
}

/// A network of two layers, `relu` then `linear`, from its weights row by row.
fn two_layers(
    inputs: usize,
    hidden: (Vec<Rational>, Vec<Rational>),
    output: (Vec<Rational>, Vec<Rational>),
) -> Result<Network<Rational>, Error> {
    let units = hidden.1.len();
    Network::new(vec![
        Layer::new("L1", units, inputs, hidden.0, hidden.1, Act::Relu)?,
        Layer::new("L2", output.1.len(), units, output.0, output.1, Act::Linear)?,
    ])
}

/// The step `[a · x ≥ c]` on whole-number inputs (NB §3.1): two units,
/// `relu(a · x − c + 1) − relu(a · x − c)`.
///
/// It is exact when `a · x` is a whole number, so the coefficients and the threshold must be
/// whole; anything else is refused. Halfway between two whole numbers it gives 1/2.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::forward;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::build::step;
///
/// let r = Rational::integer;
/// // [x + y ≥ 2]
/// let s = step(&[r(1), r(1)], &r(2))?;
/// assert_eq!(forward(&s, &[r(1), r(1)])?, [r(1)]);
/// assert_eq!(forward(&s, &[r(1), r(0)])?, [r(0)]);
/// assert_eq!(s.widths(), [2, 2, 1]);
/// // A coefficient that is not whole is refused.
/// assert!(step(&[Rational::new(1, 2)?, r(1)], &r(2)).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn step(coefficients: &[Rational], threshold: &Rational) -> Result<Network<Rational>, Error> {
    const OP: &str = "a step";
    if coefficients.is_empty() {
        return Err(refuse(OP, "a step needs at least one coefficient"));
    }
    for a in coefficients {
        whole(a, OP, "the coefficient")?;
    }
    whole(threshold, OP, "the threshold")?;
    let rows = [coefficients, coefficients].concat();
    let b = vec![int(1).checked_sub(threshold)?, threshold.checked_neg()?];
    two_layers(
        coefficients.len(),
        (rows, b),
        (vec![int(1), int(-1)], vec![int(0)]),
    )
}

/// AND of `m` bits (NB §3.2): `relu(Σ z − (m − 1))`, then the identity. Widths `[m, 1, 1]`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::forward;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::build::conj;
///
/// let r = Rational::integer;
/// let and3 = conj(3)?;
/// assert_eq!(and3.widths(), [3, 1, 1]);
/// assert_eq!(forward(&and3, &[r(1), r(1), r(1)])?, [r(1)]);
/// assert_eq!(forward(&and3, &[r(1), r(0), r(1)])?, [r(0)]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn conj(m: usize) -> Result<Network<Rational>, Error> {
    if m == 0 {
        return Err(refuse("an AND", "an AND needs at least one input"));
    }
    let bias = int(1).checked_sub(&int(count(m, "an AND")?))?;
    two_layers(
        m,
        (vec![int(1); m], vec![bias]),
        (vec![int(1)], vec![int(0)]),
    )
}

/// OR of `m` bits (NB §3.2): `1 − relu(1 − Σ z)`. Widths `[m, 1, 1]`.
pub fn disj(m: usize) -> Result<Network<Rational>, Error> {
    if m == 0 {
        return Err(refuse("an OR", "an OR needs at least one input"));
    }
    two_layers(
        m,
        (vec![int(-1); m], vec![int(1)]),
        (vec![int(-1)], vec![int(1)]),
    )
}

/// NOT of one bit: `relu(1 − z)`, then the identity. Widths `[1, 1, 1]`, the shape of [`conj`]
/// and [`disj`]. NOT has no one-unit form of its own; this is the one chosen.
pub fn neg() -> Result<Network<Rational>, Error> {
    two_layers(
        1,
        (vec![int(-1)], vec![int(1)]),
        (vec![int(1)], vec![int(0)]),
    )
}

/// XOR of two bits (NB §3.2): `relu(a + b) − 2 relu(a + b − 1)`. Widths `[2, 2, 1]`.
pub fn xor() -> Result<Network<Rational>, Error> {
    two_layers(
        2,
        (vec![int(1); 4], vec![int(0), int(-1)]),
        (vec![int(1), int(-2)], vec![int(0)]),
    )
}

/// Parity of `n` bits with `n` hidden units (NB §3.3). Unit `k` is `relu(s − k)` with
/// `s = Σ z`, and the output weights are `1, −2, 2, −2, …`. Widths `[n, n, 1]`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::forward;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::build::parity;
///
/// let r = Rational::integer;
/// let p = parity(4)?;
/// assert_eq!(p.widths(), [4, 4, 1]);
/// assert_eq!(forward(&p, &[r(1), r(0), r(1), r(1)])?, [r(1)]);
/// assert_eq!(forward(&p, &[r(1), r(0), r(0), r(1)])?, [r(0)]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn parity(n: usize) -> Result<Network<Rational>, Error> {
    const OP: &str = "parity";
    if n == 0 {
        return Err(refuse(OP, "parity needs at least one input"));
    }
    let b = (0..n)
        .map(|k| Ok(int(-count(k, OP)?)))
        .collect::<Result<Vec<_>, Error>>()?;
    let out = (0..n)
        .map(|k| match k {
            0 => int(1),
            k if k % 2 == 1 => int(-2),
            _ => int(2),
        })
        .collect();
    two_layers(n, (vec![int(1); n * n], b), (out, vec![int(0)]))
}

/// The priority weights of `r` rules (NB §3.4): rule `i`, counted from 1, weighs `2^(r−i+1)`.
///
/// Each weight exceeds all later weights together plus the default's 1, by exactly 1, so the
/// first rule that holds wins. `priority(0)` is empty; past `r = 127` the first weight leaves
/// 128 bits and is refused with `Overflow`.
///
/// # Example
///
/// ```
/// use fastwsp::make::build::priority;
///
/// // 8 = 4 + 2 + 1 + 1: each weight beats every later one and the default together.
/// assert_eq!(priority(3)?, [8, 4, 2]);
/// assert!(priority(0)?.is_empty());
/// assert!(priority(128).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn priority(r: usize) -> Result<Vec<u128>, Error> {
    if r > 127 {
        return Err(Error::Overflow {
            operation: "the priority weights",
        });
    }
    Ok((1..=r).map(|i| 1u128 << (r - i + 1)).collect())
}

/// The priority layer of `r` units (NB §3.4), a network of one `relu` layer: unit `i` is
/// `relu(z_i − Σ_{j<i} z_j)`. On `{0, 1}^r` its output is the one-hot of the first 1, or all
/// zeros when there is none.
pub fn priority_layer(r: usize) -> Result<Network<Rational>, Error> {
    if r == 0 {
        return Err(refuse(
            "the priority layer",
            "a priority layer needs at least one unit",
        ));
    }
    Network::new(vec![priority_rows("L1", r)?])
}

fn priority_rows(name: &str, r: usize) -> Result<Layer<Rational>, Error> {
    let places = r.checked_mul(r).ok_or(Error::Overflow {
        operation: "the priority layer",
    })?;
    let mut w = Vec::with_capacity(places);
    for i in 0..r {
        w.extend((0..r).map(|j| match j {
            j if j == i => 1,
            j if j < i => -1,
            _ => 0,
        }));
    }
    small(name, r, r, w, vec![int(0); r], Act::Relu)
}

/// A layer whose weights are small whole numbers, held as bytes naming them (`Layer::indexed`):
/// the rule compiler's layers after the first, whose places grow with the square of the rules.
fn small(
    name: &str,
    rows: usize,
    cols: usize,
    w: Vec<i8>,
    b: Vec<Rational>,
    act: Act,
) -> Result<Layer<Rational>, Error> {
    let mut seen = [false; 256];
    for &v in &w {
        seen[usize::from(v.cast_unsigned())] = true;
    }
    let mut at = [0u8; 256];
    let mut values = Vec::new();
    for v in i8::MIN..=i8::MAX {
        let k = usize::from(v.cast_unsigned());
        if seen[k] {
            at[k] = u8::try_from(values.len()).expect("at most 256 values");
            values.push(int(i128::from(v)));
        }
    }
    // Each byte is turned into its index where it lies, so the layer never needs a second list.
    let index = w
        .into_iter()
        .map(|v| at[usize::from(v.cast_unsigned())])
        .collect();
    Layer::indexed(name, rows, cols, values, index, b, act)
}

/// The piecewise-linear curve through `knots` `(x_0, y_0) … (x_k, y_k)`, with `x` strictly
/// increasing (NB §3.6): one hidden unit `relu(x − x_i)` for each segment, `i = 0 … k−1`, output
/// weights `s_0, s_1 − s_0, …, s_{k−1} − s_{k−2}` for the slopes `s_i`, and bias `y_0`. Widths
/// `[1, k, 1]`.
///
/// It passes through every knot exactly, is constant `y_0` before the first and keeps the last
/// slope after the last. A zero weight keeps its unit, so collinear knots still give one unit for
/// each segment. Fewer than two knots, or an `x` that does not increase, is refused.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::forward;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::build::curve;
///
/// let r = Rational::integer;
/// // A tent: up from (0, 0) to (1, 1), down to (2, 0).
/// let tent = curve(&[(r(0), r(0)), (r(1), r(1)), (r(2), r(0))])?;
/// assert_eq!(tent.widths(), [1, 2, 1]);
/// assert_eq!(forward(&tent, &[Rational::new(1, 2)?])?, [Rational::new(1, 2)?]);
/// assert_eq!(forward(&tent, &[r(-5)])?, [r(0)]); // y_0 before the first knot
/// assert_eq!(forward(&tent, &[r(3)])?, [r(-1)]); // the last slope after the last
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn curve(knots: &[(Rational, Rational)]) -> Result<Network<Rational>, Error> {
    const OP: &str = "a curve";
    if knots.len() < 2 {
        return Err(refuse(OP, "a curve needs at least two knots"));
    }
    let mut slopes = Vec::with_capacity(knots.len() - 1);
    for (i, pair) in knots.windows(2).enumerate() {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        if x1 <= x0 {
            return Err(refuse(
                OP,
                format!(
                    "knot {} has x = {x1}, not above knot {i}'s x = {x0}; x must increase",
                    i + 1
                ),
            ));
        }
        slopes.push(y1.checked_sub(&y0)?.checked_div(&x1.checked_sub(&x0)?)?);
    }
    let k = slopes.len();
    let b = knots[..k]
        .iter()
        .map(|(x, _)| x.checked_neg())
        .collect::<Result<Vec<_>, _>>()?;
    let mut out = Vec::with_capacity(k);
    let mut before = Rational::ZERO;
    for s in &slopes {
        out.push(s.checked_sub(&before)?);
        before = *s;
    }
    two_layers(1, (vec![int(1); k], b), (out, vec![knots[0].1]))
}

/// The soft step at `threshold` with `gain` (NB §3.7): one tanh unit, `tanh(g (x − c))`, widths
/// `[1, 1]`, `W = [g]`, `b = [−g c]`. At distance `m` past the threshold it misses 1 by
/// `1 − tanh(g m) = 2/(e^{2gm} + 1)`, between `e^{−2gm}` and `2 e^{−2gm}`. It is 0 at the
/// threshold and odd around it. Float mode evaluates it; exact mode refuses tanh. The gain must be
/// positive.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::{evaluate, Mode, Outputs};
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::build::soft_step;
///
/// let r = Rational::integer;
/// let s = soft_step(&r(0), &r(4))?;
/// let Outputs::Float(y) = evaluate(&s, &[r(1)], Mode::Float)? else { unreachable!() };
/// // 1 − tanh(4) lies between e^−8 and 2 e^−8.
/// assert!(1.0 - y[0] > (-8f64).exp() && 1.0 - y[0] < 2.0 * (-8f64).exp());
/// assert!(evaluate(&s, &[r(1)], Mode::Exact).is_err()); // exact mode refuses tanh
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn soft_step(threshold: &Rational, gain: &Rational) -> Result<Network<Rational>, Error> {
    if *gain <= Rational::ZERO {
        return Err(refuse(
            "a soft step",
            format!("a gain of {gain}; the gain is positive"),
        ));
    }
    let b = gain.checked_mul(threshold)?.checked_neg()?;
    Network::new(vec![Layer::new(
        "L1",
        1,
        1,
        vec![*gain],
        vec![b],
        Act::Tanh,
    )?])
}

/// The network of a symmetric function: `values[s]` is `f(s)` for `s = Σ z = 0 … n`, whole
/// numbers. With `Δ_k = f(k+1) − f(k)` and `Δ_{−1} = 0`,
///
/// $$\hat f(s) = f(0) + \sum_{k=0}^{n-1} (\Delta_k - \Delta_{k-1})\,\operatorname{relu}(s - k)$$
///
/// Widths `[n, n, 1]`: hidden unit `k` is `relu(s − k)`, as in [`parity`], and a zero
/// coefficient keeps its unit, so the shape depends on `n` alone. Parity, `f(s) = s mod 2`, gives
/// [`parity`]`(n)` exactly. Fewer than two values, or a value that is not whole, is refused.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::forward;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::build::compile_symmetric;
///
/// let r = Rational::integer;
/// // The majority of 3 bits: f(s) for s = 0, 1, 2, 3.
/// let majority = compile_symmetric(&[r(0), r(0), r(1), r(1)])?;
/// assert_eq!(majority.widths(), [3, 3, 1]);
/// assert_eq!(forward(&majority, &[r(1), r(0), r(1)])?, [r(1)]);
/// assert_eq!(forward(&majority, &[r(0), r(0), r(1)])?, [r(0)]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn compile_symmetric(values: &[Rational]) -> Result<Network<Rational>, Error> {
    const OP: &str = "the symmetric compiler";
    if values.len() < 2 {
        return Err(refuse(
            OP,
            "a symmetric function of n ≥ 1 inputs has n + 1 values",
        ));
    }
    if let Some(v) = values.iter().find(|v| !v.is_integer()) {
        return Err(refuse(
            OP,
            format!("the value {v} is not a whole number; f maps to the whole numbers"),
        ));
    }
    let n = values.len() - 1;
    let mut out = Vec::with_capacity(n);
    let mut before = Rational::ZERO;
    for k in 0..n {
        let delta = values[k + 1].checked_sub(&values[k])?;
        out.push(delta.checked_sub(&before)?);
        before = delta;
    }
    let b = (0..n)
        .map(|k| Ok(int(-count(k, OP)?)))
        .collect::<Result<Vec<_>, Error>>()?;
    two_layers(n, (vec![int(1); n * n], b), (out, vec![values[0]]))
}

/// The network of a truth table: `table` gives an action for each of the `2^n` inputs in
/// `{0, 1}^n`, in product order, `x_0` the most significant bit. It is [`compile_rules`] of one
/// rule per entry that is not `default`, in table order, each the AND of its bits in input order:
/// `x_i >= 1` where the bit is 1 and `x_i < 1` where it is 0. So `λ = n`, and `r` is the number
/// of entries that are not the default.
///
/// Its size grows as `2^n`, so `n` is capped (16 by default). A length that is not a power of
/// two of at least 2, an `n` past the cap, an entry outside `0..actions` and a table that is all
/// `default` are refused.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::decide;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::law::count::Layout;
/// use fastwsp::make::build::compile_truth_table;
///
/// let r = Rational::integer;
/// // XOR: actions for 00, 01, 10, 11; default 0, two actions, at most 16 inputs.
/// let xor = compile_truth_table(&[0, 1, 1, 0], 0, 2, Layout::Weighted, 16)?;
/// assert_eq!(decide(&xor, &[r(0), r(1)])?, 1);
/// assert_eq!(decide(&xor, &[r(1), r(1)])?, 0);
/// // A table of 2^n entries only.
/// assert!(compile_truth_table(&[0, 1, 1], 0, 2, Layout::Weighted, 16).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn compile_truth_table(
    table: &[usize],
    default: usize,
    actions: usize,
    layout: Layout,
    cap: u32,
) -> Result<Network<Rational>, Error> {
    const OP: &str = "the truth-table compiler";
    if table.len() < 2 || !table.len().is_power_of_two() {
        return Err(refuse(
            OP,
            format!(
                "a table of {} entries; a table has 2^n entries, n ≥ 1",
                table.len()
            ),
        ));
    }
    let n = table.len().trailing_zeros();
    if n > cap {
        return Err(refuse(
            OP,
            format!("a table of {n} inputs is past the cap of {cap}"),
        ));
    }
    if let Some((t, a)) = table.iter().enumerate().find(|(_, &a)| a >= actions) {
        return Err(refuse(
            OP,
            format!(
                "entry {t} is {a}, which is not one of {}",
                amount(actions, "action")
            ),
        ));
    }
    let n = n as usize;
    let unit = |i: usize| -> Vec<Rational> { (0..n).map(|j| int(i128::from(i == j))).collect() };
    let rules: Vec<Rule> = table
        .iter()
        .enumerate()
        .filter(|(_, &a)| a != default)
        .map(|(t, &action)| Rule {
            comparisons: (0..n)
                .map(|i| Comparison {
                    coefficients: unit(i),
                    relation: if (t >> (n - 1 - i)) & 1 == 1 {
                        Relation::Ge
                    } else {
                        Relation::Lt
                    },
                    rhs: int(1),
                })
                .collect(),
            action,
        })
        .collect();
    if rules.is_empty() {
        return Err(refuse(
            OP,
            format!("every entry is the default {default}; there is nothing to compile"),
        ));
    }
    let domain = vec![vec![int(0), int(1)]; n];
    compile_rules(&rules, default, actions, &domain, layout)
}

/// A comparison operator of a rule (NB §13.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Relation {
    /// `>=`
    Ge,
    /// `<`
    Lt,
    /// `<=`
    Le,
    /// `>`
    Gt,
    /// `==`
    Eq,
}

impl FromStr for Relation {
    type Err = Error;

    /// `>=`, `<`, `<=`, `>` or `==`.
    fn from_str(s: &str) -> Result<Self, Error> {
        match s {
            ">=" => Ok(Self::Ge),
            "<" => Ok(Self::Lt),
            "<=" => Ok(Self::Le),
            ">" => Ok(Self::Gt),
            "==" => Ok(Self::Eq),
            _ => Err(refuse(
                "a comparison",
                format!("there is no comparison {s:?}; the comparisons are >=, <, <=, > and =="),
            )),
        }
    }
}

impl fmt::Display for Relation {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Ge => ">=",
            Self::Lt => "<",
            Self::Le => "<=",
            Self::Gt => ">",
            Self::Eq => "==",
        })
    }
}

/// `a · x relation rhs`, with whole-number coefficients `a`, one for each input, and a
/// whole-number right-hand side.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Comparison {
    /// The coefficients `a`, one for each input.
    pub coefficients: Vec<Rational>,
    /// The operator.
    pub relation: Relation,
    /// The right-hand side.
    pub rhs: Rational,
}

/// One rule: when every comparison holds, the answer is `action`.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Rule {
    /// The comparisons, all of which must hold. There is at least one.
    pub comparisons: Vec<Comparison>,
    /// The action, an index into the outputs.
    pub action: usize,
}

/// Normalized literals: `(a, c, negated)` for `a · x ≥ c` or its negation.
type Literal = (Vec<Rational>, Rational, bool);

fn literals(c: &Comparison) -> Result<Vec<Literal>, Error> {
    let a = &c.coefficients;
    let next = c.rhs.checked_add(&Rational::ONE)?;
    Ok(match c.relation {
        Relation::Ge => vec![(a.clone(), c.rhs, false)],
        Relation::Lt => vec![(a.clone(), c.rhs, true)],
        Relation::Gt => vec![(a.clone(), next, false)],
        Relation::Le => vec![(a.clone(), next, true)],
        Relation::Eq => vec![(a.clone(), c.rhs, false), (a.clone(), next, true)],
    })
}

/// Compiles a rule list into a network (NB §3.5): the first rule whose comparisons all hold
/// gives the answer, and `default` answers when none does. The network decides as the list does
/// at every point of `domain`, one list of whole numbers for each input.
///
/// 1. **Normalize** each comparison to `a · x ≥ c`, negated or not: `>=` is `(a, c)`; `<` is
///    not `(a, c)`; `>` is `(a, c + 1)`; `<=` is not `(a, c + 1)`; `==` is `(a, c)` and not
///    `(a, c + 1)`. Comparisons are the same only when their exact `(a, c)` are; nothing is
///    divided out.
/// 2. **Layer 1.** The distinct comparisons in the order first seen, rule by rule and left to
///    right. Comparison `k` gives units `2k` and `2k + 1`, the two halves of its step, with rows
///    `a` and `a` and biases `1 − c` and `−c`.
/// 3. **Layer 2.** One AND unit for each rule, over its distinct literals; a literal written
///    twice counts once. A literal adds `+1` at unit `2k` and `−1` at `2k + 1`, the signs
///    swapped when it is negated. The bias is the number negated minus `(m − 1)`, for `m`
///    literals.
/// 4. **Output.** [`Layout::Weighted`]: row `j` weighs rule `i`, counted from 1, by
///    `2^(r−i+1)` when its action is `j`, and the default's bias is 1. Activations
///    relu, relu, linear. [`Layout::Layered`]: the [`priority_layer`] of the rules, then row `j`
///    weighs rule `i` by `[action_i = j] − [j = default]`, and the default's bias is 1.
///    Activations relu, relu, relu, linear.
///
/// A tie between outputs goes to the lower index (NB §3.4).
///
/// Refused with `OutsideDomain`: no rules; a rule with no comparison (the rule with none is the
/// default); an action or a default that is not one of `0..actions`; a coefficient count that is
/// not the number of inputs; a coefficient or right-hand side that is not whole; a domain with no
/// inputs, an input with no values, or a value that is not whole. `Weighted` with more than 126
/// rules is refused with `Overflow`: its first weight `2^r` leaves the 128-bit range.
///
/// The compiler does not apply the gate's bound. A weighted list of 20 rules or more is built and
/// is right, and its first weight `2^20` is past the bound `10^6`, so the gate refuses it
/// (NB §7.2). [`Layout::Layered`] keeps every weight after the first layer in {−1, 0, 1}.
///
/// The layers after the first are held as a byte a weight naming one of the few values they use,
/// not a whole exact number, so the `r × r` priority layer of [`Layout::Layered`] takes `r²`
/// bytes. The network is the same either way; [`Layer::w_all`] makes the whole list on its first
/// call.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::decide;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::law::count::Layout;
/// use fastwsp::make::build::{compile_rules, Comparison, Relation, Rule};
///
/// let r = Rational::integer;
/// // if x ≥ 5 then 1, else if x + y > 6 then 2, else 0; x and y in 0..=9.
/// let rules = [
///     Rule {
///         comparisons: vec![Comparison { coefficients: vec![r(1), r(0)], relation: Relation::Ge, rhs: r(5) }],
///         action: 1,
///     },
///     Rule {
///         comparisons: vec![Comparison { coefficients: vec![r(1), r(1)], relation: Relation::Gt, rhs: r(6) }],
///         action: 2,
///     },
/// ];
/// let domain = vec![(0..=9).map(r).collect::<Vec<_>>(); 2];
/// let net = compile_rules(&rules, 0, 3, &domain, Layout::Weighted)?;
/// assert_eq!(decide(&net, &[r(7), r(9)])?, 1); // the first rule wins
/// assert_eq!(decide(&net, &[r(3), r(4)])?, 2);
/// assert_eq!(decide(&net, &[r(3), r(3)])?, 0);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn compile_rules(
    rules: &[Rule],
    default: usize,
    actions: usize,
    domain: &[Vec<Rational>],
    layout: Layout,
) -> Result<Network<Rational>, Error> {
    let (mut layers, defaults) = rule_layers(rules, default, actions, domain)?;
    let r = rules.len();
    let output: Vec<Rational> =
        match layout {
            Layout::Weighted => {
                let weights = priority(r)?
                    .into_iter()
                    .map(|w| i128::try_from(w).map_err(|_| Error::Overflow { operation: RULES }))
                    .collect::<Result<Vec<_>, _>>()?;
                (0..actions)
                    .flat_map(|j| {
                        rules.iter().zip(&weights).map(move |(rule, &w)| {
                            if rule.action == j {
                                int(w)
                            } else {
                                int(0)
                            }
                        })
                    })
                    .collect()
            }
            Layout::Layered => {
                layers.push(priority_rows("L3", r)?);
                (0..actions)
                    .flat_map(|j| {
                        rules.iter().map(move |rule| {
                            int(i128::from(rule.action == j) - i128::from(j == default))
                        })
                    })
                    .collect()
            }
        };
    let name = format!("L{}", layers.len() + 1);
    layers.push(Layer::new(name, actions, r, output, defaults, Act::Linear)?);
    Network::new(layers)
}

/// A rule list of which at most one rule holds at any point of `domain`, compiled as
/// [`Layout::Layered`] compiles it but without the priority layer, which is there only to let
/// the first rule that holds win over the later ones. Where no two rules hold together, the
/// AND layer is already the one-hot of the rule that holds, or all zeros. So the output reads it
/// directly: row `j` weighs rule `i` by `[action_i = j] − [j = default]`, and the default's
/// bias is 1. Three layers, relu, relu, linear; the layers after the first are held as bytes,
/// `r` rows of AND units and `actions` rows over them, so the network grows with the rules and
/// never with their square.
///
/// The caller is the one that knows the rules never overlap; nothing here checks it. The
/// majority lookup's rules do not: one for each distinct input seen, each fixing every input.
/// Refused as [`compile_rules`] refuses.
pub(crate) fn compile_disjoint(
    rules: &[Rule],
    default: usize,
    actions: usize,
    domain: &[Vec<Rational>],
) -> Result<Network<Rational>, Error> {
    let (mut layers, defaults) = rule_layers(rules, default, actions, domain)?;
    let r = rules.len();
    let places = actions
        .checked_mul(r)
        .ok_or(Error::Overflow { operation: RULES })?;
    let mut output = Vec::with_capacity(places);
    for j in 0..actions {
        output.extend(
            rules
                .iter()
                .map(|rule| i8::from(rule.action == j) - i8::from(j == default)),
        );
    }
    layers.push(small("L3", actions, r, output, defaults, Act::Linear)?);
    Network::new(layers)
}

const RULES: &str = "the rule compiler";

/// The first two layers of a compiled rule list, its steps and its AND units, with the
/// default's output biases; refused as [`compile_rules`] refuses.
fn rule_layers(
    rules: &[Rule],
    default: usize,
    actions: usize,
    domain: &[Vec<Rational>],
) -> Result<(Vec<Layer<Rational>>, Vec<Rational>), Error> {
    const OP: &str = RULES;
    if rules.is_empty() {
        return Err(refuse(
            OP,
            "there are no rules; a list has at least one rule before its default",
        ));
    }
    if domain.is_empty() {
        return Err(refuse(OP, "the domain has no inputs"));
    }
    for (j, values) in domain.iter().enumerate() {
        if values.is_empty() {
            return Err(refuse(OP, format!("input {j} has no values")));
        }
        if let Some(v) = values.iter().find(|v| !v.is_integer()) {
            return Err(refuse(
                OP,
                format!("input {j} has the value {v}; the steps are exact only on whole numbers"),
            ));
        }
    }
    if default >= actions {
        return Err(refuse(
            OP,
            format!(
                "the default {default} is not one of {}",
                amount(actions, "action")
            ),
        ));
    }
    let d = domain.len();
    let r = rules.len();
    let mut steps: Vec<(Vec<Rational>, Rational)> = Vec::new();
    let mut ands: Vec<Vec<(usize, bool)>> = Vec::with_capacity(r);
    for (i, rule) in rules.iter().enumerate() {
        let n = i + 1;
        if rule.comparisons.is_empty() {
            return Err(refuse(
                OP,
                format!("rule {n} has no comparison; the rule with none is the default"),
            ));
        }
        if rule.action >= actions {
            return Err(refuse(
                OP,
                format!(
                    "rule {n} answers {}, which is not one of {}",
                    rule.action,
                    amount(actions, "action")
                ),
            ));
        }
        let mut lits: Vec<(usize, bool)> = Vec::new();
        for c in &rule.comparisons {
            if c.coefficients.len() != d {
                return Err(refuse(
                    OP,
                    format!(
                        "rule {n} has {} coefficients for {d} inputs",
                        c.coefficients.len()
                    ),
                ));
            }
            for a in &c.coefficients {
                whole(a, OP, &format!("rule {n} has the coefficient"))?;
            }
            whole(&c.rhs, OP, &format!("rule {n} has the right-hand side"))?;
            for (a, c, negated) in literals(c)? {
                let k = match steps.iter().position(|(sa, sc)| *sa == a && *sc == c) {
                    Some(k) => k,
                    None => {
                        steps.push((a, c));
                        steps.len() - 1
                    }
                };
                if !lits.contains(&(k, negated)) {
                    lits.push((k, negated));
                }
            }
        }
        ands.push(lits);
    }
    let units = 2 * steps.len();
    let mut w1 = Vec::with_capacity(units * d);
    let mut b1 = Vec::with_capacity(units);
    for (a, c) in &steps {
        w1.extend_from_slice(a);
        w1.extend_from_slice(a);
        b1.push(int(1).checked_sub(c)?);
        b1.push(c.checked_neg()?);
    }
    let mut w2 = vec![0i8; r * units];
    let mut b2 = Vec::with_capacity(r);
    let overflow = || Error::Overflow { operation: OP };
    for (i, lits) in ands.iter().enumerate() {
        let row = &mut w2[i * units..(i + 1) * units];
        let mut negated = 0;
        for &(k, neg) in lits {
            let s = if neg {
                negated += 1;
                -1
            } else {
                1
            };
            row[2 * k] = row[2 * k].checked_add(s).ok_or_else(overflow)?;
            row[2 * k + 1] = row[2 * k + 1].checked_sub(s).ok_or_else(overflow)?;
        }
        let m = count(lits.len(), OP)?;
        b2.push(int(negated - (m - 1)));
    }
    let defaults: Vec<Rational> = (0..actions)
        .map(|j| if j == default { int(1) } else { int(0) })
        .collect();
    let layers = vec![
        Layer::new("L1", units, d, w1, b1, Act::Relu)?,
        small("L2", r, units, w2, b2, Act::Relu)?,
    ];
    Ok((layers, defaults))
}

// ---- Recipes (BUILD-RECIPE) --------------------------------------------------------------------

/// The leaves a recipe may name: the build functions that end in a linear layer, and `ident`.
pub const LEAVES: [&str; 11] = [
    "step",
    "conj",
    "disj",
    "neg",
    "xor",
    "parity",
    "curve",
    "compile_symmetric",
    "compile_truth_table",
    "compile_rules",
    "ident",
];

/// The compositions a recipe may name.
pub const COMPOSITIONS: [&str; 3] = ["then", "beside", "pad"];

/// The deepest a recipe's expressions may nest, and, separately, its lists.
pub const RECIPE_DEPTH: usize = 32;

/// An argument of a recipe: a recipe, an exact number, a list, or a text.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Arg {
    /// A construction.
    Recipe(Recipe),
    /// A whole number or a fraction.
    Number(Rational),
    /// A list of arguments.
    List(Vec<Arg>),
    /// A text: `compile_rules`' rule list, or a layout's name.
    Text(String),
}

/// A network written by code, as data (NB §9.2): one expression of named constructions that
/// [`realize`] builds. Nothing in it is run. Its text does not grow with the network: `parity(8)`
/// is 9 characters for 81 parameters.
///
/// # Example
///
/// ```
/// use fastwsp::law::count::params;
/// use fastwsp::make::build::{realize, Recipe};
///
/// let recipe = Recipe::parse("parity(8)")?;
/// let net = realize(&recipe)?;
/// // 9 characters of recipe for 81 parameters.
/// assert_eq!(recipe.length(), 9);
/// let widths: Vec<u64> = net.widths().iter().map(|&w| w as u64).collect();
/// assert_eq!(params(&widths)?, 81);
/// assert_eq!(realize(&Recipe::parse("then(conj(2), neg())")?)?.widths(), [2, 1, 1, 1]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Recipe {
    name: &'static str,
    args: Vec<Arg>,
}

struct Reader {
    chars: Vec<char>,
    at: usize,
}

impl Reader {
    fn line(&self) -> usize {
        1 + self.chars[..self.at.min(self.chars.len())]
            .iter()
            .filter(|c| **c == '\n')
            .count()
    }

    fn bad(&self, reason: impl Into<String>) -> Error {
        Error::GrammarError {
            errors: vec![(self.line(), reason.into())],
        }
    }

    fn blank(&mut self) {
        while self.at < self.chars.len() && matches!(self.chars[self.at], ' ' | '\t' | '\n' | '\r')
        {
            self.at += 1;
        }
    }

    fn peek(&mut self) -> Option<char> {
        self.blank();
        self.chars.get(self.at).copied()
    }

    fn expect(&mut self, c: char, what: &str) -> Result<(), Error> {
        if self.peek() == Some(c) {
            self.at += 1;
            Ok(())
        } else {
            Err(self.bad(what.to_string()))
        }
    }

    fn recipe(&mut self, depth: usize) -> Result<Recipe, Error> {
        if depth > RECIPE_DEPTH {
            return Err(self.bad(format!("a recipe nests at most {RECIPE_DEPTH} deep")));
        }
        self.blank();
        let start = self.at;
        while self.at < self.chars.len()
            && (self.chars[self.at].is_ascii_alphanumeric() || self.chars[self.at] == '_')
        {
            self.at += 1;
        }
        let word: String = self.chars[start..self.at].iter().collect();
        if word.is_empty() || word.starts_with(|c: char| c.is_ascii_digit()) {
            return Err(
                self.bad("a recipe is a construction's name with its arguments in parentheses")
            );
        }
        let Some(name) = LEAVES.iter().chain(&COMPOSITIONS).find(|n| **n == word) else {
            return Err(Error::OutsideDomain {
                operation: "a recipe",
                reason: format!(
                    "{word:?} is not a construction: the leaves are {} and the compositions {}",
                    LEAVES.join(", "),
                    COMPOSITIONS.join(", ")
                ),
            });
        };
        self.expect('(', &format!("{name} takes its arguments in parentheses"))?;
        let mut args = Vec::new();
        let mut first = self.line();
        if self.peek() == Some(')') {
            self.at += 1;
        } else {
            loop {
                if args.is_empty() {
                    self.blank();
                    first = self.line();
                }
                args.push(self.arg(depth, 0)?);
                match self.peek() {
                    Some(',') => self.at += 1,
                    Some(')') => {
                        self.at += 1;
                        break;
                    }
                    None => return Err(self.bad(format!("{name}( is not closed"))),
                    Some(c) => return Err(self.bad(format!("{c:?} where , or ) was expected"))),
                }
            }
        }
        if *name == "compile_rules" {
            rule_text(&args, first)?;
        }
        Ok(Recipe { name, args })
    }

    fn arg(&mut self, depth: usize, lists: usize) -> Result<Arg, Error> {
        match self.peek() {
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {
                Ok(Arg::Recipe(self.recipe(depth + 1)?))
            }
            Some(c) if c.is_ascii_digit() || c == '-' => self.number(),
            Some('"') => self.string(),
            Some('[') => {
                if lists >= RECIPE_DEPTH {
                    return Err(self.bad(format!("lists nest at most {RECIPE_DEPTH} deep")));
                }
                self.at += 1;
                let mut items = Vec::new();
                if self.peek() == Some(']') {
                    self.at += 1;
                    return Ok(Arg::List(items));
                }
                loop {
                    items.push(self.arg(depth, lists + 1)?);
                    match self.peek() {
                        Some(',') => self.at += 1,
                        Some(']') => {
                            self.at += 1;
                            return Ok(Arg::List(items));
                        }
                        None => return Err(self.bad("a list [ is not closed")),
                        Some(c) => return Err(self.bad(format!("{c:?} where , or ] was expected"))),
                    }
                }
            }
            None => Err(self.bad("the text ends where an argument was expected")),
            Some(c) => Err(self.bad(format!("{c:?} does not begin an argument"))),
        }
    }

    fn digits(&mut self) -> Result<i128, Error> {
        let start = self.at;
        while self.at < self.chars.len() && self.chars[self.at].is_ascii_digit() {
            self.at += 1;
        }
        if start == self.at {
            return Err(self.bad("a number has digits"));
        }
        let d: String = self.chars[start..self.at].iter().collect();
        d.parse().map_err(|_| Error::Overflow {
            operation: "a recipe",
        })
    }

    fn number(&mut self) -> Result<Arg, Error> {
        let negative = self.chars[self.at] == '-';
        if negative {
            self.at += 1;
        }
        let n = self.digits()?;
        let d = if self.chars.get(self.at) == Some(&'/') {
            self.at += 1;
            self.digits()?
        } else {
            1
        };
        if matches!(self.chars.get(self.at), Some('.' | 'e' | 'E' | '_')) {
            return Err(
                self.bad("a number is whole or a fraction a/b: no decimal point, no exponent")
            );
        }
        if d == 0 {
            return Err(self.bad("a fraction's denominator is not 0"));
        }
        Ok(Arg::Number(Rational::new(
            if negative { -n } else { n },
            d,
        )?))
    }

    fn string(&mut self) -> Result<Arg, Error> {
        self.at += 1;
        let mut out = String::new();
        loop {
            match self.chars.get(self.at) {
                None => return Err(self.bad("a text \" is not closed")),
                Some('"') => {
                    self.at += 1;
                    return Ok(Arg::Text(out));
                }
                Some('\n') => return Err(self.bad("a text stays on one line; write \\n")),
                Some('\\') => {
                    match self.chars.get(self.at + 1) {
                        Some('n') => out.push('\n'),
                        Some('"') => out.push('"'),
                        _ => return Err(self.bad("the only escapes are \\n and \\\"")),
                    }
                    self.at += 2;
                }
                Some(c) => {
                    out.push(*c);
                    self.at += 1;
                }
            }
        }
    }
}

impl Recipe {
    /// A recipe's text read, never run. A name outside [`LEAVES`] and [`COMPOSITIONS`] is
    /// `OutsideDomain`; any other text outside the grammar is a `GrammarError`:
    ///
    /// ```text
    /// recipe := name "(" [arg ("," arg)*] ")"
    /// arg    := recipe | number | list | text
    /// list   := "[" [arg ("," arg)*] "]"
    /// number := ["-"] digits ["/" digits]        no decimal point, no exponent, no zero denominator
    /// text   := '"' … '"'                        \n and \" the only escapes
    /// ```
    ///
    /// Spaces, tabs and line breaks are free between tokens; recipes and lists each nest at most
    /// [`RECIPE_DEPTH`] deep.
    pub fn parse(text: &str) -> Result<Self, Error> {
        let mut r = Reader {
            chars: text.chars().collect(),
            at: 0,
        };
        let recipe = r.recipe(1)?;
        if r.peek().is_some() {
            return Err(r.bad("one recipe: text follows it"));
        }
        Ok(recipe)
    }

    /// The construction's name.
    pub const fn name(&self) -> &'static str {
        self.name
    }

    /// Its arguments.
    pub fn args(&self) -> &[Arg] {
        &self.args
    }

    /// The length of its canonical text, in characters: the measure NB §9.2 sets beside a
    /// network's text length.
    pub fn length(&self) -> usize {
        self.to_string().chars().count()
    }
}

impl fmt::Display for Arg {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Recipe(r) => write!(f, "{r}"),
            Self::Number(n) => write!(f, "{n}"),
            Self::List(items) => {
                f.write_str("[")?;
                for (i, a) in items.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "{a}")?;
                }
                f.write_str("]")
            }
            Self::Text(t) => write!(f, "\"{}\"", t.replace('"', "\\\"").replace('\n', "\\n")),
        }
    }
}

impl fmt::Display for Recipe {
    /// The one canonical text: `", "` between arguments, fractions reduced.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}(", self.name)?;
        for (i, a) in self.args.iter().enumerate() {
            if i > 0 {
                f.write_str(", ")?;
            }
            write!(f, "{a}")?;
        }
        f.write_str(")")
    }
}

fn recipe_refuse(reason: impl Into<String>) -> Error {
    refuse("a recipe", reason)
}

fn arity(r: &Recipe, least: usize, most: usize, what: &str) -> Result<(), Error> {
    let n = r.args.len();
    if n < least || n > most {
        return Err(recipe_refuse(format!(
            "{} takes {what}; it was given {}",
            r.name,
            amount(n, "argument")
        )));
    }
    Ok(())
}

fn number_arg(a: &Arg, what: &str) -> Result<Rational, Error> {
    match a {
        Arg::Number(n) => Ok(*n),
        _ => Err(recipe_refuse(format!("{what} is a number, not {a}"))),
    }
}

/// `compile_rules`' rule text, read where the recipe is read, so that a grammar error in it names
/// the recipe's line: the line of the text, which a text never leaves, with the rule text's own
/// line in the reason. Arguments of another shape are left to [`realize`] to refuse.
fn rule_text(args: &[Arg], line: usize) -> Result<(), Error> {
    let [Arg::Text(text), actions, Arg::List(ranges), ..] = args else {
        return Ok(());
    };
    let Ok(actions) = count_arg(actions, "actions") else {
        return Ok(());
    };
    if ranges.is_empty() || actions == 0 {
        return Ok(());
    }
    match parse_rules(text, ranges.len(), actions) {
        Err(Error::GrammarError { errors }) => Err(Error::GrammarError {
            errors: errors
                .into_iter()
                .map(|(k, reason)| (line, format!("rule line {k}: {reason}")))
                .collect(),
        }),
        _ => Ok(()),
    }
}

fn count_arg(a: &Arg, what: &str) -> Result<usize, Error> {
    let n = number_arg(a, what)?;
    if !n.is_integer() || n < Rational::ZERO {
        return Err(recipe_refuse(format!(
            "{what} is a whole number of at least 0, not {n}"
        )));
    }
    usize::try_from(n.numerator()).map_err(|_| Error::Overflow {
        operation: "a recipe",
    })
}

fn list_arg<'a>(a: &'a Arg, what: &str) -> Result<&'a [Arg], Error> {
    match a {
        Arg::List(items) => Ok(items),
        _ => Err(recipe_refuse(format!("{what} is a list, not {a}"))),
    }
}

fn numbers_arg(a: &Arg, what: &str) -> Result<Vec<Rational>, Error> {
    list_arg(a, what)?
        .iter()
        .map(|x| number_arg(x, what))
        .collect()
}

fn layout_arg(r: &Recipe, at: usize) -> Result<Layout, Error> {
    match r.args.get(at) {
        None => Ok(Layout::Weighted),
        Some(Arg::Text(t)) => t.parse(),
        Some(a) => Err(recipe_refuse(format!(
            "a layout is \"weighted\" or \"layered\", not {a}"
        ))),
    }
}

/// The identity on all of `R^m` through `k` relu layers of `2m` units carrying
/// `(relu(x), relu(−x))`, then the linear layer `[I, −I]`.
fn ident(m: usize, k: usize) -> Result<Network<Rational>, Error> {
    if m == 0 || k == 0 {
        return Err(recipe_refuse("ident(m, k) needs m ≥ 1 and k ≥ 1"));
    }
    let (one, zero) = (Rational::ONE, Rational::ZERO);
    let mut layers = Vec::with_capacity(k + 1);
    let mut first = vec![zero; 2 * m * m];
    for i in 0..m {
        first[i * m + i] = one;
        first[(m + i) * m + i] = Rational::integer(-1);
    }
    layers.push(Layer::new(
        "L1",
        2 * m,
        m,
        first,
        vec![zero; 2 * m],
        Act::Relu,
    )?);
    for l in 1..k {
        let mut w = vec![zero; 4 * m * m];
        for i in 0..2 * m {
            w[i * 2 * m + i] = one;
        }
        layers.push(Layer::new(
            format!("L{}", l + 1),
            2 * m,
            2 * m,
            w,
            vec![zero; 2 * m],
            Act::Relu,
        )?);
    }
    let mut last = vec![zero; 2 * m * m];
    for i in 0..m {
        last[i * 2 * m + i] = one;
        last[i * 2 * m + m + i] = Rational::integer(-1);
    }
    layers.push(Layer::new(
        format!("L{}", k + 1),
        m,
        2 * m,
        last,
        vec![zero; m],
        Act::Linear,
    )?);
    Network::new(layers)
}

fn renamed(layers: Vec<Layer<Rational>>) -> Result<Network<Rational>, Error> {
    let mut out = Vec::with_capacity(layers.len());
    for (i, l) in layers.into_iter().enumerate() {
        out.push(Layer::new(
            format!("L{}", i + 1),
            l.rows(),
            l.cols(),
            l.w_iter().copied().collect(),
            l.b_all().to_vec(),
            l.act(),
        )?);
    }
    Network::new(out)
}

/// `b` after `a`: `a`'s last layer, linear `(W, c)`, merges into `b`'s first `(V, d, act)` as
/// `(V·W, V·c + d, act)`. Depth `depth(a) + depth(b) − 1`.
fn then(a: &Network<Rational>, b: &Network<Rational>) -> Result<Network<Rational>, Error> {
    let (wa, wb) = (a.widths(), b.widths());
    if wa[wa.len() - 1] != wb[0] {
        return Err(recipe_refuse(format!(
            "then: the first gives {} and the second reads {}",
            amount(wa[wa.len() - 1], "output"),
            amount(wb[0], "input")
        )));
    }
    let (la, lb) = (a.layers(), b.layers());
    let last = &la[la.len() - 1];
    if last.act() != Act::Linear {
        return Err(recipe_refuse(
            "then: the first must end in a linear layer to merge",
        ));
    }
    let first = &lb[0];
    let (n, o, h) = (first.rows(), first.cols(), last.cols());
    let mut w = vec![Rational::ZERO; n * h];
    let mut bias = Vec::with_capacity(n);
    for i in 0..n {
        for j in 0..h {
            let mut s = Rational::ZERO;
            for k in 0..o {
                s = s.checked_add(&first.w(i, k).checked_mul(last.w(k, j))?)?;
            }
            w[i * h + j] = s;
        }
        let mut s = *first.b(i);
        for k in 0..o {
            s = s.checked_add(&first.w(i, k).checked_mul(last.b(k))?)?;
        }
        bias.push(s);
    }
    let mut layers: Vec<Layer<Rational>> = la[..la.len() - 1].to_vec();
    layers.push(Layer::new("merged", n, h, w, bias, first.act())?);
    layers.extend(lb[1..].iter().cloned());
    renamed(layers)
}

/// `a` and `b` on the same inputs, `a`'s outputs then `b`'s: the first layers stacked, the others
/// block-diagonal. Equal inputs, depths and activations are needed.
fn beside(a: &Network<Rational>, b: &Network<Rational>) -> Result<Network<Rational>, Error> {
    let (wa, wb) = (a.widths(), b.widths());
    if wa[0] != wb[0] {
        return Err(recipe_refuse(format!(
            "beside: {} beside {}",
            amount(wa[0], "input"),
            amount(wb[0], "input")
        )));
    }
    let (da, db) = (a.layers().len(), b.layers().len());
    if da != db {
        return Err(recipe_refuse(format!(
            "beside: depth {da} beside depth {db}; pad the shallower"
        )));
    }
    if a.acts() != b.acts() {
        return Err(recipe_refuse(
            "beside: the activations differ at some layer",
        ));
    }
    let mut layers = Vec::with_capacity(da);
    for (i, (x, y)) in a.layers().iter().zip(b.layers()).enumerate() {
        let (rows, cols) = (
            x.rows() + y.rows(),
            if i == 0 {
                x.cols()
            } else {
                x.cols() + y.cols()
            },
        );
        let mut w = vec![Rational::ZERO; rows * cols];
        for r in 0..x.rows() {
            for c in 0..x.cols() {
                w[r * cols + c] = *x.w(r, c);
            }
        }
        let shift = if i == 0 { 0 } else { x.cols() };
        for r in 0..y.rows() {
            for c in 0..y.cols() {
                w[(x.rows() + r) * cols + shift + c] = *y.w(r, c);
            }
        }
        let mut bias = x.b_all().to_vec();
        bias.extend_from_slice(y.b_all());
        layers.push(Layer::new(
            format!("L{}", i + 1),
            rows,
            cols,
            w,
            bias,
            x.act(),
        )?);
    }
    Network::new(layers)
}

/// The network a recipe describes, built exactly. A leaf is its build function's network, and a
/// build function's refusal surfaces as it is. Refused (`OutsideDomain`): an argument of the
/// wrong kind or count, widths that do not meet in `then`, inputs, depths or activations that
/// differ in `beside`, and `pad` by fewer than 1 layer.
///
/// Leaves: `step(coefficients, threshold)`, `conj(m)`, `disj(m)`, `neg()`, `xor()`,
/// `parity(n)`, `curve([[x, y], …])`, `compile_symmetric([v0, …, vn])`,
/// `compile_truth_table([a0, …], default, actions[, layout])`,
/// `compile_rules(text, actions, [[lo, hi], …][, layout])` and `ident(m, k)`. A layout is
/// `"weighted"`, the default, or `"layered"`; a truth table's cap is 16 inputs. Compositions:
/// `then(a, b)`, `beside(a, b)` and `pad(a, k) = then(a, ident(outputs(a), k))`.
pub fn realize(recipe: &Recipe) -> Result<Network<Rational>, Error> {
    let r = recipe;
    let a = &r.args;
    let sub = |i: usize| match &a[i] {
        Arg::Recipe(x) => realize(x),
        other => Err(recipe_refuse(format!(
            "{} takes recipes, not {other}",
            r.name
        ))),
    };
    match r.name {
        "step" => {
            arity(r, 2, 2, "coefficients and a threshold")?;
            step(
                &numbers_arg(&a[0], "the coefficients")?,
                &number_arg(&a[1], "the threshold")?,
            )
        }
        "conj" => {
            arity(r, 1, 1, "m")?;
            conj(count_arg(&a[0], "m")?)
        }
        "disj" => {
            arity(r, 1, 1, "m")?;
            disj(count_arg(&a[0], "m")?)
        }
        "neg" => {
            arity(r, 0, 0, "no arguments")?;
            neg()
        }
        "xor" => {
            arity(r, 0, 0, "no arguments")?;
            xor()
        }
        "parity" => {
            arity(r, 1, 1, "n")?;
            parity(count_arg(&a[0], "n")?)
        }
        "curve" => {
            arity(r, 1, 1, "its knots")?;
            let knots = list_arg(&a[0], "the knots")?
                .iter()
                .map(|k| match numbers_arg(k, "a knot")?.as_slice() {
                    [x, y] => Ok((*x, *y)),
                    _ => Err(recipe_refuse("a knot is [x, y]")),
                })
                .collect::<Result<Vec<_>, Error>>()?;
            curve(&knots)
        }
        "compile_symmetric" => {
            arity(r, 1, 1, "its values")?;
            compile_symmetric(&numbers_arg(&a[0], "the values")?)
        }
        "compile_truth_table" => {
            arity(r, 3, 4, "a table, a default, the actions and a layout")?;
            let table = list_arg(&a[0], "the table")?
                .iter()
                .map(|x| count_arg(x, "an entry"))
                .collect::<Result<Vec<_>, Error>>()?;
            compile_truth_table(
                &table,
                count_arg(&a[1], "the default")?,
                count_arg(&a[2], "the actions")?,
                layout_arg(r, 3)?,
                16,
            )
        }
        "compile_rules" => {
            arity(
                r,
                3,
                4,
                "a rule list's text, the actions, the domain and a layout",
            )?;
            let Arg::Text(text) = &a[0] else {
                return Err(recipe_refuse(
                    "compile_rules takes the rule list's text first",
                ));
            };
            let actions = count_arg(&a[1], "the actions")?;
            let mut domain = Vec::new();
            for range in list_arg(&a[2], "the domain")? {
                match numbers_arg(range, "a range")?.as_slice() {
                    [lo, hi] if lo.is_integer() && hi.is_integer() && lo <= hi => {
                        domain.push(if lo == hi { vec![*lo] } else { vec![*lo, *hi] });
                    }
                    _ => {
                        return Err(recipe_refuse(format!(
                            "a range is [lo, hi], whole, with lo ≤ hi, not {range}"
                        )))
                    }
                }
            }
            if domain.is_empty() || actions == 0 {
                return Err(recipe_refuse(
                    "compile_rules needs at least one input and one action",
                ));
            }
            let (rules, default) = parse_rules(text, domain.len(), actions)?;
            compile_rules(&rules, default, actions, &domain, layout_arg(r, 3)?)
        }
        "ident" => {
            arity(r, 2, 2, "m and k")?;
            ident(count_arg(&a[0], "m")?, count_arg(&a[1], "k")?)
        }
        "then" => {
            arity(r, 2, 2, "two recipes")?;
            then(&sub(0)?, &sub(1)?)
        }
        "beside" => {
            arity(r, 2, 2, "two recipes")?;
            beside(&sub(0)?, &sub(1)?)
        }
        "pad" => {
            arity(r, 2, 2, "a recipe and k")?;
            let k = count_arg(&a[1], "k")?;
            if k < 1 {
                return Err(recipe_refuse("pad by at least 1 layer"));
            }
            let net = sub(0)?;
            let w = net.widths();
            then(&net, &ident(w[w.len() - 1], k)?)
        }
        other => Err(recipe_refuse(format!("{other} is not a construction"))),
    }
}

// ---- The text of a rule list -----------------------------------------------------------------

/// A rule list's text read into its rules and its default, every comparison as written.
/// The one grammar of a reading (`know::read::RuleList::parse` is this, then its normal form):
/// `if …: k`, then `elif …: k` lines, then `else: k`, a condition being comparisons joined by
/// `and`, each `Σ terms rel n` with a term `xi`, `-xi` or `k*xi` and `rel` one of `>=`, `<`, `<=`,
/// `>`, `==`. Every line that does not read is reported in one `GrammarError`.
pub(crate) fn parse_rules(
    text: &str,
    inputs: usize,
    outputs: usize,
) -> Result<(Vec<Rule>, usize), Error> {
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
    Ok((rules, default))
}

/// A rule list's text, every comparison as written: what [`parse_rules`] reads back to the same
/// rules and default, for rules whose coefficients and right-hand sides are whole numbers.
pub(crate) fn rules_text(rules: &[Rule], default: usize) -> String {
    use fmt::Write;
    let mut out = String::new();
    for (i, r) in rules.iter().enumerate() {
        out.push_str(if i == 0 { "if " } else { "elif " });
        for (k, c) in r.comparisons.iter().enumerate() {
            if k > 0 {
                out.push_str(" and ");
            }
            let mut first = true;
            for (j, a) in c.coefficients.iter().enumerate() {
                if *a == Rational::ZERO {
                    continue;
                }
                let size = a.checked_abs().unwrap_or(*a);
                let sign = match (first, *a < Rational::ZERO) {
                    (true, false) => "",
                    (true, true) => "-",
                    (false, false) => " + ",
                    (false, true) => " - ",
                };
                if size == Rational::ONE {
                    let _ = write!(out, "{sign}x{j}");
                } else {
                    let _ = write!(out, "{sign}{size}*x{j}");
                }
                first = false;
            }
            let _ = write!(out, " {} {}", c.relation, c.rhs);
        }
        let _ = writeln!(out, ": {}", r.action);
    }
    let _ = write!(out, "else: {default}");
    out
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
        [Tok::Int(v)] => Rational::integer(*v),
        [Tok::Minus, Tok::Int(v)] => Rational::integer(-*v),
        _ => return Err("the right-hand side is one whole number".into()),
    };
    let mut coefficients = vec![Rational::ZERO; inputs];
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
            let (are, s) = if inputs == 1 {
                ("is", "")
            } else {
                ("are", "s")
            };
            return Err(format!(
                "x{var} is not an input: there {are} {inputs} input{s}"
            ));
        }
        if std::mem::replace(&mut set[var], true) {
            return Err(format!("x{var} is written twice in one comparison"));
        }
        coefficients[var] = Rational::integer(sign * k);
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
                "the action {action} is not one of {}",
                amount(outputs, "output")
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::net::{decide, forward, grid};
    use crate::ground::text::{parse, render, Digits, Layout as TextLayout};
    use crate::law::count::{compiled_size, params};

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn ints(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|&n| int(n)).collect()
    }

    fn range(lo: i128, hi: i128) -> Vec<Rational> {
        (lo..=hi).map(int).collect()
    }

    /// The network's text, one line each, every line ended.
    fn text(net: &Network<Rational>) -> String {
        render(net, TextLayout::Dense, Digits::Exact) + "\n"
    }

    fn net(t: &str) -> Network<Rational> {
        parse(t).unwrap()
    }

    fn refused<T: fmt::Debug>(r: Result<T, Error>) -> String {
        match r {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("expected OutsideDomain, got {other:?}"),
        }
    }

    fn cmp(a: &[i128], rel: &str, c: i128) -> Comparison {
        Comparison {
            coefficients: ints(a),
            relation: rel.parse().unwrap(),
            rhs: int(c),
        }
    }

    fn rule(comparisons: Vec<Comparison>, action: usize) -> Rule {
        Rule {
            comparisons,
            action,
        }
    }

    /// The list decides `x` as written: the first rule that holds, else the default.
    fn reference(rules: &[Rule], default: usize, x: &[Rational]) -> usize {
        let holds = |c: &Comparison| {
            let ax = c.coefficients.iter().zip(x).fold(int(0), |s, (a, v)| {
                s.checked_add(&a.checked_mul(v).unwrap()).unwrap()
            });
            match c.relation {
                Relation::Ge => ax >= c.rhs,
                Relation::Lt => ax < c.rhs,
                Relation::Le => ax <= c.rhs,
                Relation::Gt => ax > c.rhs,
                Relation::Eq => ax == c.rhs,
            }
        };
        rules
            .iter()
            .find(|r| r.comparisons.iter().all(holds))
            .map_or(default, |r| r.action)
    }

    /// Both layouts decide as the list on the whole domain, have the size law's size, and keep
    /// their layout's promises.
    fn compiles(rules: &[Rule], default: usize, actions: usize, domain: &[Vec<Rational>]) {
        let d = domain.len() as u64;
        for layout in [Layout::Weighted, Layout::Layered] {
            let net = compile_rules(rules, default, actions, domain, layout).unwrap();
            let w = net.widths();
            let lambda = (w[1] / 2) as u64;
            let size = compiled_size(d, lambda, rules.len() as u64, actions as u64, layout);
            let widths: Vec<u64> = w.iter().map(|&n| n as u64).collect();
            assert_eq!(params(&widths).unwrap(), size.unwrap());
            for x in grid(domain, domain.len()).unwrap() {
                assert_eq!(decide(&net, &x).unwrap(), reference(rules, default, &x));
                let out = forward(&net, &x).unwrap();
                if layout == Layout::Layered {
                    let ones = out.iter().filter(|v| **v == int(1)).count();
                    let zeros = out.iter().filter(|v| **v == int(0)).count();
                    assert_eq!((ones, zeros), (1, out.len() - 1));
                } else {
                    let mut sorted = out.clone();
                    sorted.sort();
                    if sorted.len() > 1 {
                        let margin = sorted[sorted.len() - 1]
                            .checked_sub(&sorted[sorted.len() - 2])
                            .unwrap();
                        assert!(margin >= int(1), "margin {margin} at {x:?}");
                    }
                }
            }
            if layout == Layout::Layered {
                let k = net.layers().len();
                for l in &net.layers()[k - 2..] {
                    assert!(l.w_all().iter().all(|v| v.checked_abs().unwrap() <= int(1)));
                }
            } else {
                let bound = int(1_000_000);
                assert!(net
                    .weights()
                    .iter()
                    .all(|v| v.checked_abs().unwrap() <= bound));
            }
        }
    }

    #[test]
    fn the_step_is_the_comparison_on_whole_numbers() {
        assert_eq!(
            text(&step(&ints(&[1, -1]), &int(2)).unwrap()),
            "arch 2-2-1 relu linear\nL1.W[:, :] = [1, -1, 1, -1]\nL1.b[:] = [-1, -2]\n\
             L2.W[:, :] = [1, -1]\nL2.b[:] = [0]\n"
        );
        for c in -4..=4 {
            let s = step(&ints(&[1]), &int(c)).unwrap();
            for x in -9..=9 {
                assert_eq!(
                    forward(&s, &[int(x)]).unwrap(),
                    vec![int(i128::from(x >= c))]
                );
            }
        }
        let half = step(&ints(&[1]), &int(0)).unwrap();
        assert_eq!(forward(&half, &[q(-1, 2)]).unwrap(), vec![q(1, 2)]);
        let s = step(&ints(&[2, -3]), &int(1)).unwrap();
        for x in grid(&[range(-4, 4), range(-4, 4)], 2).unwrap() {
            let holds = int(2).checked_mul(&x[0]).unwrap()
                >= int(3)
                    .checked_mul(&x[1])
                    .unwrap()
                    .checked_add(&int(1))
                    .unwrap();
            assert_eq!(forward(&s, &x).unwrap(), vec![int(i128::from(holds))]);
        }
        assert!(refused(step(&[], &int(0))).contains("at least one coefficient"));
        assert!(refused(step(&[q(1, 2)], &int(0))).contains("1/2 is not a whole number"));
        assert!(refused(step(&ints(&[1]), &q(1, 2))).contains("threshold 1/2"));
    }

    #[test]
    fn the_gates_are_their_truth_tables() {
        assert_eq!(
            text(&conj(3).unwrap()),
            "arch 3-1-1 relu linear\nL1.W[:, :] = [1, 1, 1]\nL1.b[:] = [-2]\nL2.W[:, :] = [1]\nL2.b[:] = [0]\n"
        );
        assert_eq!(
            text(&disj(3).unwrap()),
            "arch 3-1-1 relu linear\nL1.W[:, :] = [-1, -1, -1]\nL1.b[:] = [1]\nL2.W[:, :] = [-1]\nL2.b[:] = [1]\n"
        );
        assert_eq!(
            text(&neg().unwrap()),
            "arch 1-1-1 relu linear\nL1.W[:, :] = [-1]\nL1.b[:] = [1]\nL2.W[:, :] = [1]\nL2.b[:] = [0]\n"
        );
        assert_eq!(
            text(&xor().unwrap()),
            "arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\nL2.W[:, :] = [1, -2]\nL2.b[:] = [0]\n"
        );
        let bit = range(0, 1);
        for m in 1..=6 {
            let (and, or) = (conj(m).unwrap(), disj(m).unwrap());
            for x in grid(&vec![bit.clone(); m], m).unwrap() {
                let ones = x.iter().filter(|v| **v == int(1)).count();
                assert_eq!(forward(&and, &x).unwrap(), vec![int(i128::from(ones == m))]);
                assert_eq!(forward(&or, &x).unwrap(), vec![int(i128::from(ones > 0))]);
            }
        }
        for z in 0..=1 {
            assert_eq!(
                forward(&neg().unwrap(), &[int(z)]).unwrap(),
                vec![int(1 - z)]
            );
        }
        for x in grid(&[bit.clone(), bit], 2).unwrap() {
            let ones = x.iter().filter(|v| **v == int(1)).count() as i128;
            assert_eq!(forward(&xor().unwrap(), &x).unwrap(), vec![int(ones % 2)]);
        }
        assert!(refused(conj(0)).contains("at least one input"));
        assert!(refused(disj(0)).contains("at least one input"));
    }

    #[test]
    fn parity_has_n_units_and_alternating_weights() {
        assert_eq!(
            text(&parity(4).unwrap()),
            "arch 4-4-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]\n\
             L1.b[:] = [0, -1, -2, -3]\nL2.W[:, :] = [1, -2, 2, -2]\nL2.b[:] = [0]\n"
        );
        assert_eq!(
            parity(8).unwrap().weights_of(Some("L2")).unwrap(),
            ints(&[1, -2, 2, -2, 2, -2, 2, -2, 0])
        );
        for n in 1..=10 {
            let p = parity(n).unwrap();
            assert_eq!(p.widths(), vec![n, n, 1]);
            for x in grid(&vec![range(0, 1); n], n).unwrap() {
                let ones = x.iter().filter(|v| **v == int(1)).count() as i128;
                assert_eq!(forward(&p, &x).unwrap(), vec![int(ones % 2)]);
            }
        }
        assert!(refused(parity(0)).contains("at least one input"));
    }

    #[test]
    fn priority_weights_win_by_exactly_one() {
        let expected: [&[u128]; 6] = [
            &[],
            &[2],
            &[4, 2],
            &[8, 4, 2],
            &[16, 8, 4, 2],
            &[32, 16, 8, 4, 2],
        ];
        for (r, w) in expected.iter().enumerate() {
            assert_eq!(priority(r).unwrap(), w.to_vec());
        }
        for r in 1..=24 {
            let w = priority(r).unwrap();
            for i in 0..r {
                let later: u128 = w[i + 1..].iter().sum();
                assert_eq!(w[i] - later - 1, 1);
            }
        }
        assert_eq!(priority(19).unwrap()[0], 524_288);
        assert!(priority(20).unwrap()[0] > 1_000_000);
        assert_eq!(priority(127).unwrap()[0], 1 << 127);
        assert!(matches!(priority(128), Err(Error::Overflow { .. })));
    }

    #[test]
    fn the_priority_layer_keeps_the_first_one() {
        assert_eq!(
            text(&priority_layer(3).unwrap()),
            "arch 3-3 relu\nL1.W[:, :] = [1, 0, 0, -1, 1, 0, -1, -1, 1]\nL1.b[:] = [0, 0, 0]\n"
        );
        for r in 1..=10 {
            let p = priority_layer(r).unwrap();
            for x in grid(&vec![range(0, 1); r], r).unwrap() {
                let first = x.iter().position(|v| *v == int(1));
                let want: Vec<Rational> =
                    (0..r).map(|i| int(i128::from(first == Some(i)))).collect();
                assert_eq!(forward(&p, &x).unwrap(), want);
            }
        }
        assert!(refused(priority_layer(0)).contains("at least one unit"));
    }

    #[test]
    fn the_notebook_example_compiles_in_both_layouts() {
        let rules = [rule(vec![cmp(&[1, 0], ">=", 3), cmp(&[0, 1], ">=", 2)], 1)];
        let domain = [range(0, 7), range(0, 7)];
        let weighted = compile_rules(&rules, 0, 2, &domain, Layout::Weighted).unwrap();
        let l12 = "L1.W[:, :] = [1, 0, 1, 0, 0, 1, 0, 1]\nL1.b[:] = [-2, -3, -1, -2]\n\
                   L2.W[:, :] = [1, -1, 1, -1]\nL2.b[:] = [-1]\n";
        assert_eq!(
            text(&weighted),
            format!("arch 2-4-1-2 relu relu linear\n{l12}L3.W[:, :] = [0, 2]\nL3.b[:] = [1, 0]\n")
        );
        let layered = compile_rules(&rules, 0, 2, &domain, Layout::Layered).unwrap();
        assert_eq!(
            text(&layered),
            format!(
                "arch 2-4-1-1-2 relu relu relu linear\n{l12}L3.W[:, :] = [1]\nL3.b[:] = [0]\n\
                 L4.W[:, :] = [-1, 1]\nL4.b[:] = [1, 0]\n"
            )
        );
        compiles(&rules, 0, 2, &domain);
        // One step lower, the rule only ties with the default, and the tie goes to the lower index.
        let mut lower = weighted.clone();
        let place = crate::ground::net::Address {
            layer: "L3".into(),
            place: crate::ground::net::Place::W { row: 1, col: 0 },
        };
        lower.set(&place, int(1)).unwrap();
        for x in grid(&domain, 2).unwrap() {
            assert_eq!(decide(&lower, &x).unwrap(), 0);
        }
    }

    #[test]
    fn the_design_list_compiles_to_the_vectors() {
        let rules = [
            rule(vec![cmp(&[1, 0, 0], "<", 2)], 1),
            rule(vec![cmp(&[0, 1, 0], ">=", 1), cmp(&[1, 0, -1], ">=", 1)], 2),
            rule(vec![cmp(&[0, 1, 0], ">=", 1)], 1),
        ];
        let domain = [range(0, 7), range(0, 3), range(0, 7)];
        let l12 = "L1.W[:, :] = [1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 1, 0, 1, 0, -1, 1, 0, -1]\n\
                   L1.b[:] = [-1, -2, 0, -1, 0, -1]\n\
                   L2.W[:, :] = [-1, 1, 0, 0, 0, 0, 0, 0, 1, -1, 1, -1, 0, 0, 1, -1, 0, 0]\n\
                   L2.b[:] = [1, -1, 0]\n";
        assert_eq!(
            text(&compile_rules(&rules, 0, 3, &domain, Layout::Weighted).unwrap()),
            format!(
                "arch 3-6-3-3 relu relu linear\n{l12}L3.W[:, :] = [0, 0, 0, 8, 0, 2, 0, 4, 0]\nL3.b[:] = [1, 0, 0]\n"
            )
        );
        assert_eq!(
            text(&compile_rules(&rules, 0, 3, &domain, Layout::Layered).unwrap()),
            format!(
                "arch 3-6-3-3-3 relu relu relu linear\n{l12}L3.W[:, :] = [1, 0, 0, -1, 1, 0, -1, -1, 1]\n\
                 L3.b[:] = [0, 0, 0]\nL4.W[:, :] = [-1, -1, -1, 1, 0, 1, 0, 1, 0]\nL4.b[:] = [1, 0, 0]\n"
            )
        );
        assert_eq!(
            params(&[3, 6, 3, 3]).unwrap(),
            compiled_size(3, 3, 3, 3, Layout::Weighted).unwrap()
        );
        compiles(&rules, 0, 3, &domain);
    }

    #[test]
    fn equal_at_most_and_greater_normalize_as_stated() {
        let rules = [
            rule(vec![cmp(&[1, 1], "==", 3)], 1),
            rule(vec![cmp(&[1, 0], "<=", 1), cmp(&[0, 1], ">", 4)], 2),
        ];
        let domain = [range(0, 5), range(0, 6)];
        let l12 = "L1.W[:, :] = [1, 1, 1, 1, 1, 1, 1, 1, 1, 0, 1, 0, 0, 1, 0, 1]\n\
                   L1.b[:] = [-2, -3, -3, -4, -1, -2, -4, -5]\n\
                   L2.W[:, :] = [1, -1, -1, 1, 0, 0, 0, 0, 0, 0, 0, 0, -1, 1, 1, -1]\n\
                   L2.b[:] = [0, 0]\n";
        assert_eq!(
            text(&compile_rules(&rules, 0, 3, &domain, Layout::Weighted).unwrap()),
            format!("arch 2-8-2-3 relu relu linear\n{l12}L3.W[:, :] = [0, 0, 4, 0, 0, 2]\nL3.b[:] = [1, 0, 0]\n")
        );
        assert_eq!(
            text(&compile_rules(&rules, 0, 3, &domain, Layout::Layered).unwrap()),
            format!(
                "arch 2-8-2-2-3 relu relu relu linear\n{l12}L3.W[:, :] = [1, 0, -1, 1]\nL3.b[:] = [0, 0]\n\
                 L4.W[:, :] = [-1, -1, 1, 0, 0, 1]\nL4.b[:] = [1, 0, 0]\n"
            )
        );
        compiles(&rules, 0, 3, &domain);
        // Two literals of one comparison: the rule never fires.
        let never = [rule(vec![cmp(&[1, 0], ">=", 3), cmp(&[1, 0], "<", 3)], 1)];
        let net =
            compile_rules(&never, 0, 2, &[range(0, 7), range(0, 7)], Layout::Weighted).unwrap();
        assert_eq!(net.widths(), vec![2, 2, 1, 2]);
        compiles(&never, 0, 2, &[range(0, 7), range(0, 7)]);
    }

    #[test]
    fn the_margin_can_be_exactly_one() {
        let mut rules = vec![rule(vec![cmp(&[1], ">=", 1)], 1)];
        rules.extend((2..=5).map(|k| rule(vec![cmp(&[1], ">=", k)], 0)));
        let domain = [range(0, 7)];
        let net = compile_rules(&rules, 0, 2, &domain, Layout::Weighted).unwrap();
        let out = forward(&net, &[int(7)]).unwrap();
        assert_eq!(out[1].checked_sub(&out[0]).unwrap(), int(1));
        compiles(&rules, 0, 2, &domain);
    }

    #[test]
    fn twenty_rules_are_built_in_both_layouts() {
        let list = |r: i128| -> Vec<Rule> {
            (1..=r)
                .map(|k| rule(vec![cmp(&[1], ">=", k)], (k % 2) as usize))
                .collect()
        };
        let domain = [range(-1, 20)];
        let largest = |net: &Network<Rational>| {
            net.weights()
                .into_iter()
                .map(|v| v.checked_abs().unwrap())
                .max()
        };
        let w19 = compile_rules(&list(19), 0, 2, &domain, Layout::Weighted).unwrap();
        assert_eq!(largest(&w19), Some(int(524_288)));
        compiles(&list(19), 0, 2, &domain);
        // Twenty rules are right, and their first weight is past the gate's bound.
        let w20 = compile_rules(&list(20), 0, 2, &domain, Layout::Weighted).unwrap();
        assert_eq!(largest(&w20), Some(int(1_048_576)));
        let layered = compile_rules(&list(20), 0, 2, &domain, Layout::Layered).unwrap();
        assert_eq!(layered.widths(), vec![1, 40, 20, 20, 2]);
        for net in [&w20, &layered] {
            for x in grid(&domain, 1).unwrap() {
                assert_eq!(decide(net, &x).unwrap(), reference(&list(20), 0, &x));
            }
        }
        assert!(compile_rules(&list(126), 0, 2, &domain, Layout::Weighted).is_ok());
        assert!(matches!(
            compile_rules(&list(127), 0, 2, &domain, Layout::Weighted),
            Err(Error::Overflow { .. })
        ));
        assert!(compile_rules(&list(127), 0, 2, &domain, Layout::Layered).is_ok());
    }

    #[test]
    fn what_the_compiler_refuses() {
        let ok = || rule(vec![cmp(&[1, 0], ">=", 3)], 1);
        let domain = [range(0, 7), range(0, 7)];
        let w = Layout::Weighted;
        assert!("!=".parse::<Relation>().is_err());
        let three = [rule(vec![cmp(&[1, 0, 0], ">=", 3)], 1)];
        assert!(refused(compile_rules(&three, 0, 2, &domain, w))
            .contains("3 coefficients for 2 inputs"));
        let half = [rule(
            vec![Comparison {
                coefficients: vec![q(1, 2), int(0)],
                relation: Relation::Ge,
                rhs: int(1),
            }],
            1,
        )];
        assert!(refused(compile_rules(&half, 0, 2, &domain, w)).contains("1/2"));
        let rhs = [rule(
            vec![Comparison {
                coefficients: ints(&[1, 0]),
                relation: Relation::Ge,
                rhs: q(5, 2),
            }],
            1,
        )];
        assert!(refused(compile_rules(&rhs, 0, 2, &domain, w)).contains("5/2"));
        let action = [rule(vec![cmp(&[1, 0], ">=", 3)], 2)];
        assert!(refused(compile_rules(&action, 0, 2, &domain, w)).contains("answers 2"));
        assert!(refused(compile_rules(&[ok()], 2, 2, &domain, w)).contains("default 2"));
        let bare = [rule(vec![], 1)];
        assert!(refused(compile_rules(&bare, 0, 2, &domain, w)).contains("no comparison"));
        assert!(refused(compile_rules(&[], 0, 2, &domain, w)).contains("no rules"));
        assert!("flat".parse::<Layout>().is_err());
        assert!(
            refused(compile_rules(&[ok()], 0, 2, &[range(0, 7), vec![]], w))
                .contains("input 1 has no values")
        );
        assert!(refused(compile_rules(&[ok()], 0, 2, &[], w)).contains("no inputs"));
        assert!(refused(compile_rules(
            &[ok()],
            0,
            2,
            &[range(0, 7), vec![q(1, 2)]],
            w
        ))
        .contains("whole numbers"));
    }

    #[test]
    fn a_curve_passes_through_its_knots() {
        let square: Vec<(Rational, Rational)> = (0..=4).map(|i| (q(i, 4), q(i * i, 16))).collect();
        let c = curve(&square).unwrap();
        assert_eq!(
            text(&c),
            "arch 1-4-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1/4, -1/2, -3/4]\n\
             L2.W[:, :] = [1/4, 1/2, 1/2, 1/2]\nL2.b[:] = [0]\n"
        );
        let mut worst = (Rational::ZERO, Vec::new());
        for j in 0..=64 {
            let x = q(j, 64);
            let err = forward(&c, &[x]).unwrap()[0]
                .checked_sub(&x.checked_mul(&x).unwrap())
                .unwrap()
                .checked_abs()
                .unwrap();
            if err > worst.0 {
                worst = (err, vec![j]);
            } else if err == worst.0 {
                worst.1.push(j);
            }
        }
        assert_eq!(worst, (q(1, 64), vec![8, 24, 40, 56]));
        let bent = curve(&[(int(-2), int(2)), (int(0), int(0)), (int(3), int(3))]).unwrap();
        assert_eq!(
            text(&bent),
            "arch 1-2-1 relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [2, 0]\nL2.W[:, :] = [-1, 2]\nL2.b[:] = [2]\n"
        );
        for (x, y) in [(-7, 2), (-2, 2), (-1, 1), (0, 0), (2, 2), (3, 3), (5, 5)] {
            assert_eq!(forward(&bent, &[int(x)]).unwrap(), vec![int(y)]);
        }
        let line = curve(&[(int(0), int(1)), (int(1), int(2)), (int(2), int(3))]).unwrap();
        assert_eq!(line.weights_of(Some("L2")).unwrap(), ints(&[1, 0, 1]));
        assert!(refused(curve(&[(int(0), int(0))])).contains("two knots"));
        assert!(refused(curve(&[(int(0), int(0)), (int(0), int(1))])).contains("must increase"));
        assert!(refused(curve(&[(int(1), int(0)), (int(0), int(1))])).contains("must increase"));
    }

    #[test]
    fn a_soft_step_misses_by_at_most_twice_the_exponential() {
        use crate::ground::net::{evaluate, Mode, Outputs};
        let s = soft_step(&q(3, 2), &int(4)).unwrap();
        assert_eq!(
            text(&s),
            "arch 1-1 tanh\nL1.W[:, :] = [4]\nL1.b[:] = [-6]\n"
        );
        let float = |net: &Network<Rational>, x: Rational| match evaluate(net, &[x], Mode::Float) {
            Ok(Outputs::Float(v)) => v[0],
            other => panic!("{other:?}"),
        };
        for g in [1, 4, 16] {
            let step = soft_step(&int(0), &int(g)).unwrap();
            for k in 0..=12 {
                let t = (g * k) as f64 / 4.0;
                let miss = 1.0 - float(&step, q(k, 4));
                assert!(miss <= 2.0 * (-2.0 * t).exp() + 1e-15, "g {g} k {k}");
                // Odd around the threshold; at it, the exact input 0 has no sign.
                if k > 0 {
                    assert_eq!(
                        float(&step, q(-k, 4)).to_bits(),
                        (-float(&step, q(k, 4))).to_bits()
                    );
                }
            }
        }
        assert_eq!(float(&s, q(3, 2)), 0.0);
        assert!(matches!(
            forward(&s, &[int(1)]),
            Err(Error::InexactRefused { .. })
        ));
        assert!(refused(soft_step(&int(0), &int(0))).contains("gain is positive"));
        assert!(refused(soft_step(&int(0), &int(-1))).contains("gain is positive"));
    }

    /// McCulloch and Pitts's XOR is parity on two inputs, weight for weight (G5), and both are
    /// the symmetric function `s mod 2` of two.
    #[test]
    fn xor_is_parity_of_two() {
        let (xor, parity) = (xor().unwrap(), parity(2).unwrap());
        assert_eq!(xor, parity);
        assert_eq!(compile_symmetric(&ints(&[0, 1, 0])).unwrap(), xor);
        assert_ne!(parity, super::parity(3).unwrap());
    }

    #[test]
    fn a_symmetric_function_is_a_hinge_curve_in_the_sum() {
        for n in 1..=8 {
            let values: Vec<Rational> = (0..=n).map(|s| int(s % 2)).collect();
            assert_eq!(
                compile_symmetric(&values).unwrap(),
                parity(n as usize).unwrap()
            );
        }
        let cases: [(&[i128], &[i128], i128); 5] = [
            (&[0, 0, 0, 1, 1], &[0, 0, 1, -1], 0),
            (&[0, 0, 1, 0, 0], &[0, 1, -2, 1], 0),
            (&[0, 1, 2, 3, 4], &[1, 0, 0, 0], 0),
            (&[5, 5, 5, 5, 5], &[0, 0, 0, 0], 5),
            (&[0, -2, -2, 0, 4], &[-2, 2, 2, 2], 0),
        ];
        for (values, out, bias) in cases {
            let net = compile_symmetric(&ints(values)).unwrap();
            let mut want = ints(out);
            want.push(int(bias));
            assert_eq!(net.weights_of(Some("L2")).unwrap(), want);
            for x in grid(&vec![range(0, 1); 4], 4).unwrap() {
                let s = x.iter().filter(|v| **v == int(1)).count();
                assert_eq!(forward(&net, &x).unwrap(), vec![int(values[s])]);
            }
        }
        assert_eq!(
            text(&compile_symmetric(&ints(&[0, 0, 1, 0, 0])).unwrap()),
            "arch 4-4-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1]\n\
             L1.b[:] = [0, -1, -2, -3]\nL2.W[:, :] = [0, 1, -2, 1]\nL2.b[:] = [0]\n"
        );
        assert!(refused(compile_symmetric(&ints(&[1]))).contains("n + 1 values"));
        assert!(refused(compile_symmetric(&[int(0), q(1, 2)])).contains("1/2"));
    }

    #[test]
    fn a_truth_table_is_one_rule_per_entry() {
        let table = [0, 2, 1, 0, 2, 2, 0, 1];
        let net = compile_truth_table(&table, 0, 3, Layout::Weighted, 16).unwrap();
        assert_eq!(
            text(&net),
            "arch 3-6-5-3 relu relu linear\n\
             L1.W[:, :] = [1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 1]\n\
             L1.b[:] = [0, -1, 0, -1, 0, -1]\n\
             L2.W[:, :] = [-1, 1, -1, 1, 1, -1, -1, 1, 1, -1, -1, 1, 1, -1, -1, 1, -1, 1, 1, -1, -1, 1, 1, -1, 1, -1, 1, -1, 1, -1]\n\
             L2.b[:] = [0, 0, 0, -1, -2]\n\
             L3.W[:, :] = [0, 0, 0, 0, 0, 0, 16, 0, 0, 2, 32, 0, 8, 4, 0]\n\
             L3.b[:] = [1, 0, 0]\n"
        );
        let bits = vec![range(0, 1); 3];
        for (t, x) in grid(&bits, 3).unwrap().into_iter().enumerate() {
            assert_eq!(decide(&net, &x).unwrap(), table[t]);
        }
        let odd: Vec<usize> = (0..8usize).map(|t| t.count_ones() as usize % 2).collect();
        for layout in [Layout::Weighted, Layout::Layered] {
            let p = compile_truth_table(&odd, 0, 2, layout, 16).unwrap();
            for (t, x) in grid(&bits, 3).unwrap().into_iter().enumerate() {
                assert_eq!(decide(&p, &x).unwrap(), odd[t]);
            }
            let widths: Vec<u64> = p.widths().iter().map(|&w| w as u64).collect();
            assert_eq!(
                params(&widths).unwrap(),
                compiled_size(3, 3, 4, 2, layout).unwrap()
            );
        }
        assert_eq!(
            compile_truth_table(&odd, 0, 2, Layout::Weighted, 16)
                .unwrap()
                .widths(),
            vec![3, 6, 4, 2]
        );
        let six: Vec<usize> = (0..64usize).map(|t| t.count_ones() as usize % 2).collect();
        let layered = compile_truth_table(&six, 0, 2, Layout::Layered, 16).unwrap();
        assert_eq!(layered.widths(), vec![6, 12, 32, 32, 2]);
        assert!(compile_truth_table(&six, 0, 2, Layout::Weighted, 16).is_ok());
        assert!(
            refused(compile_truth_table(&[0, 1, 0], 0, 2, Layout::Weighted, 16))
                .contains("3 entries")
        );
        assert!(refused(compile_truth_table(&odd, 0, 2, Layout::Weighted, 2)).contains("cap of 2"));
        assert!(
            refused(compile_truth_table(&[0; 4], 0, 2, Layout::Weighted, 16))
                .contains("every entry")
        );
        assert!(
            refused(compile_truth_table(&[0, 2], 0, 2, Layout::Weighted, 16))
                .contains("entry 1 is 2")
        );
    }

    #[test]
    fn a_rounded_network_is_its_text() {
        // The compiled weights are whole numbers, so the text at 0 decimals reads back unchanged.
        let rules = [rule(vec![cmp(&[1, 0], ">=", 3), cmp(&[0, 1], ">=", 2)], 1)];
        let n = compile_rules(&rules, 0, 2, &[range(0, 7), range(0, 7)], Layout::Weighted).unwrap();
        assert_eq!(net(&render(&n, TextLayout::Dense, Digits::Fixed(0))), n);
    }

    // ---- Recipes ----

    fn recipe(text: &str) -> Recipe {
        Recipe::parse(text).unwrap()
    }

    fn built(text: &str) -> Network<Rational> {
        realize(&recipe(text)).unwrap()
    }

    fn dense(net: &Network<Rational>) -> String {
        render(net, TextLayout::Dense, Digits::Exact)
    }

    fn square(lo: i128, hi: i128, n: usize) -> Vec<Vec<Rational>> {
        vec![(lo..=hi).map(int).collect(); n]
    }

    #[test]
    fn a_recipe_reads_and_renders_one_canonical_text() {
        let r = recipe("then( beside(step([1,0],2),step([0,1],2)) ,xor( ))");
        assert_eq!(
            r.to_string(),
            "then(beside(step([1, 0], 2), step([0, 1], 2)), xor())"
        );
        assert_eq!(
            recipe("step([-1, 2/4], -3)").to_string(),
            "step([-1, 1/2], -3)"
        );
        let text = "compile_rules(\"if x0 >= 2: 1\\nelse: 0\", 2, [[2, 2]], \"layered\")";
        assert_eq!(recipe(text).to_string(), text);
        assert_eq!(
            Recipe::parse(&recipe(text).to_string()).unwrap(),
            recipe(text)
        );
        for t in ["exec(1)", "__import__(1)", "Step([1], 2)"] {
            assert_eq!(Recipe::parse(t).unwrap_err().name(), "OutsideDomain", "{t}");
        }
        for t in [
            "step([1.5], 2)",
            "step([1e3], 2)",
            "xor() xor()",
            "xor(",
            "step([1], 2/0)",
            "compile_rules(\"\\x\", 2, [[0, 1]])",
            "1",
            "xor();",
            "",
            "step([1, 2)",
            "compile_rules(\"if\nx\", 2, [[0, 1]])",
        ] {
            assert_eq!(
                Recipe::parse(t).unwrap_err().name(),
                "GrammarError",
                "{t:?}"
            );
        }
        let nested = |n: usize| format!("{}step([1], 3){}", "pad(".repeat(n), ", 1)".repeat(n));
        assert!(Recipe::parse(&nested(31)).is_ok());
        assert_eq!(
            Recipe::parse(&nested(33)).unwrap_err().name(),
            "GrammarError"
        );
        let Err(Error::GrammarError { errors }) = Recipe::parse("xor(\n\n  ;") else {
            panic!("refused")
        };
        assert_eq!(errors[0].0, 3);
    }

    #[test]
    fn the_leaves_are_the_build_functions() {
        let d5 = "if x0 < 2: 1\\nelif x1 >= 1 and x0 - x2 >= 1: 2\\nelif x1 >= 1: 1\\nelse: 0";
        let table = crate::make::data::from_rule("D5", None).unwrap();
        assert_eq!(
            built(&format!(
                "compile_rules(\"{d5}\", 3, [[0, 7], [0, 7], [0, 7]])"
            )),
            table.reference
        );
        let id = built("ident(2, 3)");
        assert_eq!(id.widths(), [2, 4, 4, 4, 2]);
        for x in grid(&square(-3, 3, 2), 2).unwrap() {
            assert_eq!(forward(&id, &x).unwrap(), x);
        }
        assert_eq!(
            built("compile_rules(\"if x0 >= 2: 1\\nelse: 0\", 2, [[2, 2]])").widths(),
            [1, 2, 1, 2]
        );
        for t in [
            "compile_rules(\"if x0 >= 2: 1\\nelse: 0\", 2, [[3, 1]])",
            "compile_rules(\"if x0 >= 2: 1\\nelse: 0\", 2, [[0]])",
            "conj(0)",
            "step([1/2], 1)",
            "step(1, 1)",
            "xor(1)",
            "compile_rules(\"if x0 >= 2: 1\\nelse: 0\", 2, [[0, 3]], \"diagonal\")",
        ] {
            assert_eq!(
                realize(&recipe(t)).unwrap_err().name(),
                "OutsideDomain",
                "{t}"
            );
        }
        // A rule text's grammar error is found where the recipe is read, and names the recipe's
        // line, with the rule text's own line in the reason.
        let Err(Error::GrammarError { errors }) = Recipe::parse(
            "then(xor(),\n\n compile_rules(\"if x0 < 1: 0\\nif x9 < 2: 1\\nelse: 0\", 2, [[0, 3]]))",
        ) else {
            panic!("a rule text's grammar error is a GrammarError")
        };
        assert_eq!(
            errors,
            [
                (
                    3,
                    "rule line 2: if comes only first; a later rule is elif".into()
                ),
                (
                    3,
                    "rule line 2: x9 is not an input: there is 1 input".into()
                )
            ]
        );
        assert_eq!(
            Recipe::parse("compile_rules(\"if x0 >> 2: 1\\nelse: 0\", 2, [[0, 3]])")
                .unwrap_err()
                .name(),
            "GrammarError"
        );
        assert_eq!(
            built("curve([[0, 0], [1, 1], [2, 0]])"),
            curve(&[(int(0), int(0)), (int(1), int(1)), (int(2), int(0))]).unwrap()
        );
        assert_eq!(
            built("compile_symmetric([0, 1, 0])"),
            compile_symmetric(&[int(0), int(1), int(0)]).unwrap()
        );
        assert_eq!(
            built("compile_truth_table([0, 1, 1, 0], 0, 2, \"layered\")"),
            compile_truth_table(&[0, 1, 1, 0], 0, 2, Layout::Layered, 16).unwrap()
        );
        // NB §9.2: the recipe's length does not grow with P.
        for n in 2..=8usize {
            let r = recipe(&format!("parity({n})"));
            let p = params(
                &built(&r.to_string())
                    .widths()
                    .iter()
                    .map(|&w| w as u64)
                    .collect::<Vec<_>>(),
            )
            .unwrap();
            assert_eq!((r.length(), p), (9, (n * n + 2 * n + 1) as u128), "{n}");
        }
    }

    #[test]
    fn the_compositions_compute_what_they_claim() {
        let net = built("then(beside(step([1, 0], 2), step([0, 1], 2)), xor())");
        assert_eq!(
            dense(&net),
            "arch 2-4-2-1 relu relu linear\nL1.W[:, :] = [1, 0, 1, 0, 0, 1, 0, 1]\nL1.b[:] = [-1, -2, -1, -2]\nL2.W[:, :] = [1, -1, 1, -1, 1, -1, 1, -1]\nL2.b[:] = [0, -1]\nL3.W[:, :] = [1, -2]\nL3.b[:] = [0]"
        );
        for x in grid(&square(0, 3, 2), 2).unwrap() {
            let want = i128::from((x[0] >= int(2)) != (x[1] >= int(2)));
            assert_eq!(forward(&net, &x).unwrap(), [int(want)]);
        }
        let compiled = built("compile_rules(\"if x0 >= 2 and x1 < 2: 1\\nelif x0 < 2 and x1 >= 2: 1\\nelse: 0\", 2, [[0, 3], [0, 3]])");
        assert_eq!(compiled.widths(), [2, 4, 2, 2]);
        let padded = built("pad(step([1], 3), 2)");
        assert_eq!(
            dense(&padded),
            "arch 1-2-2-2-1 relu relu relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-2, -3]\nL2.W[:, :] = [1, -1, -1, 1]\nL2.b[:] = [0, 0]\nL3.W[:, :] = [1, 0, 0, 1]\nL3.b[:] = [0, 0]\nL4.W[:, :] = [1, -1]\nL4.b[:] = [0]"
        );
        let step3 = built("step([1], 3)");
        for x in grid(&square(0, 5, 1), 1).unwrap() {
            assert_eq!(forward(&padded, &x).unwrap(), forward(&step3, &x).unwrap());
        }
        let Err(Error::OutsideDomain { reason, .. }) =
            realize(&recipe("beside(conj(2), then(conj(2), neg()))"))
        else {
            panic!("refused")
        };
        assert_eq!(reason, "beside: depth 2 beside depth 3; pad the shallower");
        let both = built("beside(pad(conj(2), 1), then(conj(2), neg()))");
        assert_eq!(both.widths(), [2, 2, 3, 2]);
        for x in grid(&square(0, 1, 2), 2).unwrap() {
            let and = i128::from(x[0] == int(1) && x[1] == int(1));
            assert_eq!(forward(&both, &x).unwrap(), [int(and), int(1 - and)]);
        }
        for t in [
            "then(xor(), xor())",
            "beside(conj(2), conj(3))",
            "pad(xor(), 0)",
            "then(xor(), 1)",
        ] {
            assert_eq!(
                realize(&recipe(t)).unwrap_err().name(),
                "OutsideDomain",
                "{t}"
            );
        }
        // then is associative on the weights.
        let (a, b, c) = ("step([1, -1], 0)", "neg()", "step([1], 1)");
        let left = built(&format!("then(then({a}, {b}), {c})"));
        assert_eq!(
            dense(&left),
            dense(&built(&format!("then({a}, then({b}, {c}))")))
        );
        for x in grid(&square(0, 3, 2), 2).unwrap() {
            assert_eq!(forward(&left, &x).unwrap(), [int(i128::from(x[0] < x[1]))]);
        }
        // then(a, b)(x) = b(a(x)) and beside(a, b)(x) = a(x) ++ b(x).
        let (sa, sb) = (built("step([1, 0], 2)"), built("step([0, 1], 1)"));
        let side = built("beside(step([1, 0], 2), step([0, 1], 1))");
        let after = built("then(step([1, 1], 2), neg())");
        let (s11, n) = (built("step([1, 1], 2)"), built("neg()"));
        for x in grid(&square(0, 3, 2), 2).unwrap() {
            let mut both = forward(&sa, &x).unwrap();
            both.extend(forward(&sb, &x).unwrap());
            assert_eq!(forward(&side, &x).unwrap(), both);
            assert_eq!(
                forward(&after, &x).unwrap(),
                forward(&n, &forward(&s11, &x).unwrap()).unwrap()
            );
        }
    }

    #[test]
    fn each_recipe_refusal_names_its_reason() {
        let grammar = |text: &str| match Recipe::parse(text) {
            Err(Error::GrammarError { errors }) => errors,
            other => panic!("{text:?} gave {other:?}"),
        };
        let deep = |n: usize| format!("step({}1{}, 2)", "[".repeat(n), "]".repeat(n));
        let cases = [
            (
                "xor 1".to_string(),
                1,
                "xor takes its arguments in parentheses",
            ),
            ("xor(1".into(), 1, "xor( is not closed"),
            ("xor(1;".into(), 1, "';' where , or ) was expected"),
            (
                "xor(".into(),
                1,
                "the text ends where an argument was expected",
            ),
            ("xor(@)".into(), 1, "'@' does not begin an argument"),
            ("step([1, 2".into(), 1, "a list [ is not closed"),
            (deep(33), 1, "lists nest at most 32 deep"),
            ("step([-], 2)".into(), 1, "a number has digits"),
            ("step([1/], 2)".into(), 1, "a number has digits"),
            ("xor(\"abc".into(), 1, "a text \" is not closed"),
            (
                "xor(\"a\\qb\")".into(),
                1,
                "the only escapes are \\n and \\\"",
            ),
            (
                "1".into(),
                1,
                "a recipe is a construction's name with its arguments in parentheses",
            ),
            ("xor()\n\nxor()".into(), 3, "one recipe: text follows it"),
        ];
        for (text, line, reason) in &cases {
            assert_eq!(grammar(text), [(*line, reason.to_string())], "{text:?}");
        }
        assert!(Recipe::parse(&deep(32)).is_ok());
        assert_eq!(
            Recipe::parse(&format!("step([{}], 1)", "9".repeat(40))).unwrap_err(),
            Error::Overflow {
                operation: "a recipe"
            }
        );
        // A text with an escaped quote and an empty list read, render back, and are refused only
        // when built.
        let r = recipe("xor(\"a\\\"b\", [])");
        assert_eq!(
            (r.name(), r.args()),
            (
                "xor",
                &[Arg::Text("a\"b".into()), Arg::List(Vec::new())][..]
            )
        );
        assert_eq!(r.to_string(), "xor(\"a\\\"b\", [])");
        let refused = |text: &str| match realize(&recipe(text)) {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("{text:?} gave {other:?}"),
        };
        let rules = "compile_rules(\"else: 0\"";
        let cases = [
            ("xor(1)".to_string(), "xor takes no arguments; it was given 1 argument"),
            (r.to_string(), "xor takes no arguments; it was given 2 arguments"),
            ("step([1], [2])".into(), "the threshold is a number, not [2]"),
            ("conj(1/2)".into(), "m is a whole number of at least 0, not 1/2"),
            ("disj(-1)".into(), "m is a whole number of at least 0, not -1"),
            ("curve([[0, 1, 2]])".into(), "a knot is [x, y]"),
            ("ident(0, 1)".into(), "ident(m, k) needs m ≥ 1 and k ≥ 1"),
            ("then(xor(), 1)".into(), "then takes recipes, not 1"),
            ("then(xor(), xor())".into(), "then: the first gives 1 output and the second reads 2 inputs"),
            ("beside(neg(), xor())".into(), "beside: 1 input beside 2 inputs"),
            ("compile_rules(1, 2, [[0, 1]])".into(), "compile_rules takes the rule list's text first"),
            (
                format!("{rules}, 2)"),
                "compile_rules takes a rule list's text, the actions, the domain and a layout; it was given 2 arguments",
            ),
            (format!("{rules}, [2], [[0, 1]])"), "the actions is a number, not [2]"),
            (format!("{rules}, 0, [[0, 1]])"), "compile_rules needs at least one input and one action"),
            (format!("{rules}, 2, [])"), "compile_rules needs at least one input and one action"),
            (format!("{rules}, 2, [[0, 1]], 3)"), "a layout is \"weighted\" or \"layered\", not 3"),
        ];
        for (text, reason) in &cases {
            assert_eq!(refused(text), *reason, "{text:?}");
        }
        assert_eq!(
            realize(&recipe(&format!("conj({})", "9".repeat(30)))).unwrap_err(),
            Error::Overflow {
                operation: "a recipe"
            }
        );
        assert_eq!(realize(&recipe("disj(2)")).unwrap().widths(), [2, 1, 1]);
    }
}
