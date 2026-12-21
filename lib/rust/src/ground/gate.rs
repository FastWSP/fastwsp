//! `gate`: four validity gates, total; stated-output spot check.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - GATE-VALIDITY four validity gates, total: [`check`], [`Candidate`], [`Written`], [`Value`], [`Gate`], [`BOUND`], implemented
//! - GATE-SPOT-CHECK stated-output spot check: [`spot_check`], [`Stated`], implemented
//!
//! A candidate is scored only if every gate holds (NB §7.2):
//!
//! $$G(\theta) = G_{\text{shape}} \cdot G_{\text{finite}} \cdot G_{\text{bound}} \cdot G_{\text{size}} \in \{0, 1\}$$
//!
//! **The gates are total.** They answer for anything they are handed: a ragged matrix, an empty
//! layer, an unknown activation or a value that is not a number is a failed gate, never an error
//! of the checker. Their answer is a value, the list of gates that fail, and it is empty when the
//! candidate is well formed.

use std::fmt;

use crate::ground::net::{decide, forward, Act, Layer, Network};
use crate::ground::num::Rational;
use crate::Error;

/// The bound on every weight and bias: `|v| ≤ 10^6` (NB §7.2).
pub const BOUND: i128 = 1_000_000;

/// One value of a candidate, as it was written.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value {
    /// An exact number.
    Exact(Rational),
    /// A double, which may be infinite or not a number.
    Float(f64),
    /// Anything else: text, nothing, a list.
    Other,
}

/// One layer of a candidate as it was written: `W` row by row, `b`, and the activation's name.
#[derive(Clone, Debug, PartialEq)]
pub struct Written {
    /// The rows of `W`, which may be ragged.
    pub w: Vec<Vec<Value>>,
    /// `b`.
    pub b: Vec<Value>,
    /// The activation's name.
    pub act: String,
}

/// What the gates are handed: layers as written, or something that does not read as layers at
/// all, such as text or nothing.
#[derive(Clone, Debug, PartialEq)]
pub enum Candidate {
    /// A list of layers, each `(W, b, activation)`.
    Layers(Vec<Written>),
    /// Not a list of `(W, b, activation)` triples.
    Unreadable,
}

impl Candidate {
    /// A candidate written as network text (NB §10): the layers of the network it reads as, or
    /// [`Candidate::Unreadable`] when it does not read under the grammar.
    pub fn read(text: &str) -> Self {
        crate::ground::text::parse(text).map_or(Self::Unreadable, |net| Self::from(&net))
    }

    /// The network of a candidate that passes the shape and finite gates, every value exact: a
    /// double is taken at its exact value. Its layers are named `L1, L2, …`. Refused when the
    /// candidate does not read as a network, and with `Overflow` for a double whose exact value
    /// needs more than 127 bits.
    pub fn network(&self) -> Result<Network<Rational>, Error> {
        let refuse = || Error::OutsideDomain {
            operation: "a candidate",
            reason: "it does not read as a network".into(),
        };
        let Self::Layers(layers) = self else {
            return Err(refuse());
        };
        let exact = |v: &Value| match v {
            Value::Exact(r) => Ok(*r),
            Value::Float(x) => Rational::from_f64(*x),
            Value::Other => Err(refuse()),
        };
        let mut built = Vec::with_capacity(layers.len());
        for (i, l) in layers.iter().enumerate() {
            let rows = l.w.len();
            let cols = l.w.first().map_or(0, Vec::len);
            let w =
                l.w.iter()
                    .flatten()
                    .map(exact)
                    .collect::<Result<Vec<_>, _>>()?;
            let b = l.b.iter().map(exact).collect::<Result<Vec<_>, _>>()?;
            let act = Act::from_name(&l.act).ok_or_else(refuse)?;
            built.push(Layer::new(format!("L{}", i + 1), rows, cols, w, b, act)?);
        }
        Network::new(built)
    }
}

impl From<&Network<Rational>> for Candidate {
    fn from(net: &Network<Rational>) -> Self {
        Self::Layers(
            net.layers()
                .iter()
                .map(|l| Written {
                    w: (0..l.rows())
                        .map(|r| (0..l.cols()).map(|c| Value::Exact(*l.w(r, c))).collect())
                        .collect(),
                    b: l.b_all().iter().map(|v| Value::Exact(*v)).collect(),
                    act: l.act().name().to_string(),
                })
                .collect(),
        )
    }
}

/// A validity gate (NB §7.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Gate {
    /// Every matrix has the rows and columns the architecture says, and the layers chain.
    Shape,
    /// Every weight is a finite number.
    Finite,
    /// `|v| ≤ 10^6` for every weight.
    Bound,
    /// `P ≤ P_max`.
    Size,
}

impl Gate {
    /// Its name: `shape`, `finite`, `bound` or `size`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Shape => "shape",
            Self::Finite => "finite",
            Self::Bound => "bound",
            Self::Size => "size",
        }
    }
}

impl fmt::Display for Gate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// True when the layers have the declared shape: at least one layer; each with at least one row,
/// rows of one length of at least 1, one bias per row and a known activation; the first reading
/// `inputs` values, each next reading as many as the one before has units, the last giving
/// `outputs`; and every value a number.
fn well_shaped(layers: &[Written], inputs: usize, outputs: usize) -> bool {
    let mut reads = inputs;
    for l in layers {
        let cols = match l.w.first() {
            Some(row) => row.len(),
            None => return false,
        };
        let numbers = |v: &[Value]| v.iter().all(|x| *x != Value::Other);
        if cols == 0
            || cols != reads
            || l.w.iter().any(|row| row.len() != cols || !numbers(row))
            || l.b.len() != l.w.len()
            || !numbers(&l.b)
            || Act::from_name(&l.act).is_none()
        {
            return false;
        }
        reads = l.w.len();
    }
    !layers.is_empty() && reads == outputs
}

/// The gates the candidate fails, in the order shape, finite, bound, size; empty when it passes
/// them all. When the shape fails, the others cannot be read, and `[Shape]` is the answer.
///
/// - **finite**: a double that is infinite or not a number fails it.
/// - **bound**: a finite value with `|v| > 10^6` fails it.
/// - **size**: more than `max_params` weights and biases fail it.
///
/// # Example
///
/// ```
/// use fastwsp::ground::gate::{check, Candidate, Gate};
/// use fastwsp::ground::text::parse;
///
/// let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
///                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
/// let candidate = Candidate::from(&xor);
/// // 2 inputs, 1 output and 9 weights and biases: every gate passes.
/// assert!(check(&candidate, 2, 1, 9).is_empty());
/// assert_eq!(check(&candidate, 2, 1, 8), [Gate::Size]);
/// assert_eq!(check(&candidate, 3, 1, 9), [Gate::Shape]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check(candidate: &Candidate, inputs: usize, outputs: usize, max_params: u128) -> Vec<Gate> {
    let layers = match candidate {
        Candidate::Layers(l) if well_shaped(l, inputs, outputs) => l,
        _ => return vec![Gate::Shape],
    };
    let values = || layers.iter().flat_map(|l| l.w.iter().flatten().chain(&l.b));
    let bound = Rational::integer(BOUND);
    let mut failed = Vec::new();
    if values().any(|v| matches!(v, Value::Float(x) if !x.is_finite())) {
        failed.push(Gate::Finite);
    }
    let past = |v: &Value| match v {
        Value::Exact(r) => r.checked_abs().map_or(true, |a| a > bound),
        Value::Float(x) => x.is_finite() && x.abs() > BOUND as f64,
        Value::Other => false,
    };
    if values().any(past) {
        failed.push(Gate::Bound);
    }
    let size = layers
        .iter()
        .map(|l| (l.w.len() as u128) * (l.w[0].len() as u128 + 1))
        .sum::<u128>();
    if size > max_params {
        failed.push(Gate::Size);
    }
    failed
}

/// What the programmer states a network should give at an input.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Stated {
    /// The decision: the index of the largest output.
    Decision(usize),
    /// The outputs themselves, exactly.
    Outputs(Vec<Rational>),
}

/// The spot check (NB §7.2; Gross 2026): the programmer states the intended output for a few
/// inputs, and the written network is tested on them before anything else. The answer is the
/// indices of the cases the network gets wrong, empty when it gets them all right.
///
/// The network is evaluated exactly, so a tanh layer is refused with `InexactRefused`. A stated
/// decision that is not one of the outputs, stated outputs of the wrong length, and an input of
/// the wrong length are refused with `OutsideDomain`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::gate::{spot_check, Stated};
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
///
/// let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
///                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
/// let r = Rational::integer;
/// let cases = [
///     (vec![r(0), r(1)], Stated::Outputs(vec![r(1)])),
///     (vec![r(1), r(1)], Stated::Outputs(vec![r(1)])),
/// ];
/// // The second statement is wrong about XOR, so the check names it.
/// assert_eq!(spot_check(&xor, &cases)?, [1]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn spot_check(
    net: &Network<Rational>,
    cases: &[(Vec<Rational>, Stated)],
) -> Result<Vec<usize>, Error> {
    let outputs = *net.widths().last().unwrap_or(&0);
    let refuse = |reason: String| Error::OutsideDomain {
        operation: "the spot check",
        reason,
    };
    let mut wrong = Vec::new();
    for (i, (x, stated)) in cases.iter().enumerate() {
        let right = match stated {
            Stated::Decision(d) => {
                if *d >= outputs {
                    return Err(refuse(format!(
                        "case {i} states decision {d}, and the network has {outputs} outputs"
                    )));
                }
                decide(net, x)? == *d
            }
            Stated::Outputs(want) => {
                if want.len() != outputs {
                    return Err(refuse(format!(
                        "case {i} states {} outputs, and the network has {outputs}",
                        want.len()
                    )));
                }
                forward(net, x)? == *want
            }
        };
        if !right {
            wrong.push(i);
        }
    }
    Ok(wrong)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::edit::apply;
    use crate::ground::text::parse;

    /// The compiled list of SPEC §6.4, weighted: 3-6-3-3, 57 weights.
    const LIST: &str = "arch 3-6-3-3 relu relu linear\n\
        L1.W[:, :] = [1, 0, 0, 1, 0, 0, 0, 1, 0, 0, 1, 0, 1, 0, -1, 1, 0, -1]\n\
        L1.b[:] = [-1, -2, 0, -1, 0, -1]\n\
        L2.W[:, :] = [-1, 1, 0, 0, 0, 0, 0, 0, 1, -1, 1, -1, 0, 0, 1, -1, 0, 0]\n\
        L2.b[:] = [1, -1, 0]\n\
        L3.W[:, :] = [0, 0, 0, 8, 0, 2, 0, 4, 0]\n\
        L3.b[:] = [1, 0, 0]";

    fn ints(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|&n| Rational::integer(n)).collect()
    }

    fn layers(c: Candidate) -> Vec<Written> {
        match c {
            Candidate::Layers(l) => l,
            Candidate::Unreadable => panic!("a network reads as layers"),
        }
    }

    fn exact(v: &[i128]) -> Vec<Value> {
        v.iter()
            .map(|&n| Value::Exact(Rational::integer(n)))
            .collect()
    }

    #[test]
    fn the_gates_pass_a_well_formed_network_and_name_each_failure() {
        let list = parse(LIST).unwrap();
        let c = Candidate::from(&list);
        assert_eq!(check(&c, 3, 3, 57), vec![]);
        assert_eq!(check(&c, 3, 3, 56), vec![Gate::Size]);
        assert_eq!(check(&c, 2, 3, 57), vec![Gate::Shape]);
        assert_eq!(check(&c, 3, 2, 57), vec![Gate::Shape]);
        // One row too many.
        let mut l = layers(c.clone());
        let extra = l[1].w[0].clone();
        l[1].w.push(extra);
        assert_eq!(check(&Candidate::Layers(l), 3, 3, 57), vec![Gate::Shape]);
        // A weight of 10^7; 10^6 itself is within the bound.
        let huge = apply(&list, "L1.W[0, 0] = 10000000").unwrap();
        assert_eq!(check(&Candidate::from(&huge), 3, 3, 57), vec![Gate::Bound]);
        let edge = apply(&list, "L1.W[0, 0] = 1000000").unwrap();
        assert_eq!(check(&Candidate::from(&edge), 3, 3, 57), vec![]);
        // A value that is not a number fails the finite gate; an infinite one fails it too.
        let mut l = layers(c.clone());
        l[0].w[0][0] = Value::Float(f64::NAN);
        assert_eq!(
            check(&Candidate::Layers(l.clone()), 3, 3, 57),
            vec![Gate::Finite]
        );
        l[0].w[0][0] = Value::Float(f64::INFINITY);
        assert_eq!(
            check(&Candidate::Layers(l.clone()), 3, 3, 57),
            vec![Gate::Finite]
        );
        l[0].w[0][0] = Value::Float(-2e6);
        assert_eq!(
            check(&Candidate::Layers(l.clone()), 3, 3, 56),
            vec![Gate::Bound, Gate::Size]
        );
        l[0].w[0][0] = Value::Float(0.5);
        assert_eq!(check(&Candidate::Layers(l), 3, 3, 57), vec![]);
    }

    #[test]
    fn the_shape_gate_never_fails_itself() {
        let list = Candidate::from(&parse(LIST).unwrap());
        let mut ragged = layers(list);
        ragged[1].w[0].pop();
        let one = |w: Vec<Vec<Value>>, b: Vec<Value>, act: &str| {
            Candidate::Layers(vec![Written {
                w,
                b,
                act: act.into(),
            }])
        };
        let broken = [
            Candidate::Layers(ragged),
            Candidate::Unreadable,
            Candidate::Layers(vec![]),
            one(vec![], vec![], "relu"),
            one(vec![vec![]], exact(&[0]), "linear"),
            one(vec![exact(&[1, 1, 1])], exact(&[0]), "sigmoid"),
            one(
                vec![vec![
                    Value::Other,
                    Value::Exact(Rational::ONE),
                    Value::Exact(Rational::ONE),
                ]],
                exact(&[0]),
                "linear",
            ),
            one(vec![exact(&[1, 1, 1])], vec![Value::Other], "linear"),
            one(vec![exact(&[1, 1, 1])], exact(&[0, 0]), "linear"),
        ];
        for b in &broken {
            assert_eq!(
                check(b, 3, if b == &broken[0] { 3 } else { 1 }, 57),
                vec![Gate::Shape],
                "{b:?}"
            );
        }
        assert_eq!(
            check(
                &one(vec![exact(&[1, 1, 1])], exact(&[0]), "linear"),
                3,
                1,
                57
            ),
            vec![]
        );
        assert_eq!(
            [Gate::Shape, Gate::Finite, Gate::Bound, Gate::Size].map(Gate::name),
            ["shape", "finite", "bound", "size"]
        );
    }

    #[test]
    fn a_row_of_no_weights_fails_the_shape_whatever_the_inputs() {
        // A network reads at least one input (the grammar refuses a width of 0), so a row of
        // length 0 is a shape failure even when `inputs` is 0.
        let layer = |w: Vec<Vec<Value>>, b: &[i128], act: &str| Written {
            w,
            b: exact(b),
            act: act.into(),
        };
        let cases = [
            (vec![layer(vec![vec![]], &[0], "linear")], 1),
            (vec![layer(vec![vec![], vec![]], &[0, 1], "linear")], 2),
            (
                vec![
                    layer(vec![vec![]], &[0], "relu"),
                    layer(vec![exact(&[2])], &[1], "linear"),
                ],
                1,
            ),
        ];
        for (l, outputs) in cases {
            assert_eq!(
                check(&Candidate::Layers(l), 0, outputs, 46),
                vec![Gate::Shape]
            );
        }
    }

    #[test]
    fn the_spot_check_names_the_cases_the_network_gets_wrong() {
        let list = parse(LIST).unwrap();
        let x = |v: &[i128]| ints(v);
        // x0 < 2 answers 1; x1 >= 1 and x0 - x2 >= 1 answers 2; x1 >= 1 answers 1; else 0.
        let cases = vec![
            (x(&[0, 0, 0]), Stated::Decision(1)),
            (x(&[5, 1, 2]), Stated::Decision(2)),
            (x(&[5, 1, 7]), Stated::Decision(1)),
            (x(&[5, 0, 0]), Stated::Decision(0)),
            (x(&[5, 0, 0]), Stated::Outputs(ints(&[1, 0, 0]))),
        ];
        assert_eq!(spot_check(&list, &cases).unwrap(), Vec::<usize>::new());
        let wrong = vec![
            (x(&[0, 0, 0]), Stated::Decision(0)),
            (x(&[5, 1, 2]), Stated::Decision(2)),
            (x(&[0, 0, 0]), Stated::Outputs(ints(&[1, 0, 0]))),
        ];
        assert_eq!(spot_check(&list, &wrong).unwrap(), vec![0, 2]);
        let refuse = |c: Vec<(Vec<Rational>, Stated)>| match spot_check(&list, &c) {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("{other:?}"),
        };
        assert!(refuse(vec![(x(&[0, 0, 0]), Stated::Decision(3))]).contains("3 outputs"));
        assert!(
            refuse(vec![(x(&[0, 0, 0]), Stated::Outputs(ints(&[1, 0])))])
                .contains("states 2 outputs")
        );
        assert!(spot_check(&list, &[(x(&[0, 0]), Stated::Decision(0))]).is_err());
        let tanh = parse("arch 1-1 tanh\nL1.W[:, :] = [1]").unwrap();
        assert!(matches!(
            spot_check(&tanh, &[(x(&[0]), Stated::Decision(0))]),
            Err(Error::InexactRefused { .. })
        ));
    }
}
