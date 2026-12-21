//! `sym`: unit permutation; positive rescaling (ReLU); sign flip (tanh); canonical form under the symmetries; symmetric copy.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SYM-PERMUTE unit permutation: [`permute`], implemented
//! - SYM-RESCALE positive rescaling (ReLU): [`rescale`], implemented
//! - SYM-SIGN-FLIP sign flip (tanh): [`flip`], implemented
//! - SYM-CANONICAL canonical form under the symmetries: [`canonical`], implemented
//! - SYM-COPY symmetric copy: [`symmetric_copy`], implemented
//!
//! Each move acts on one hidden layer and leaves the function unchanged (NB §2). **A move that is
//! not a symmetry of the layer's activation is refused**, never applied quietly:
//!
//! | activation | rescale by c | flip |
//! |---|---|---|
//! | relu | c > 0 | refused |
//! | tanh | refused | allowed |
//! | linear | c ≠ 0 | allowed |
//!
//! The output layer is never moved: reordering, scaling or negating an output changes the
//! function.

use crate::ground::net::{Act, Layer, Network};
use crate::ground::num::{primitive_factor, Rational};
use crate::ground::seed::Seed;
use crate::Error;
use std::cmp::Ordering;

/// One hidden layer and the layer after it, as plain vectors, to be changed and put back.
struct Pair {
    i: usize,
    rows: usize,
    cols: usize,
    act: Act,
    w: Vec<Rational>,
    b: Vec<Rational>,
    /// The next layer's `W`, `rows` columns wide.
    out: Vec<Rational>,
}

impl Pair {
    fn take(net: &Network<Rational>, layer: &str, operation: &'static str) -> Result<Self, Error> {
        let refuse = |reason: String| Error::OutsideDomain { operation, reason };
        let i = net
            .layer_index(layer)
            .ok_or_else(|| refuse(format!("there is no layer {layer}")))?;
        if i + 1 == net.layers().len() {
            return Err(refuse(format!(
                "{layer} is the output layer, and moving an output changes the function"
            )));
        }
        let (l, next) = (&net.layers()[i], &net.layers()[i + 1]);
        Ok(Self {
            i,
            rows: l.rows(),
            cols: l.cols(),
            act: l.act(),
            w: l.w_iter().copied().collect(),
            b: l.b_all().to_vec(),
            out: next.w_iter().copied().collect(),
        })
    }

    fn unit(&self, unit: usize, operation: &'static str) -> Result<(), Error> {
        if unit < self.rows {
            Ok(())
        } else {
            Err(Error::OutsideDomain {
                operation,
                reason: format!("unit {unit} is outside 0..{}", self.rows - 1),
            })
        }
    }

    /// Multiplies unit `r`'s incoming row and bias by `c`, and its outgoing column by `1/c`.
    fn scale(&mut self, r: usize, c: &Rational) -> Result<(), Error> {
        let inv = Rational::ONE.checked_div(c)?;
        for v in &mut self.w[r * self.cols..(r + 1) * self.cols] {
            *v = v.checked_mul(c)?;
        }
        self.b[r] = self.b[r].checked_mul(c)?;
        for k in 0..self.out.len() / self.rows {
            let v = &mut self.out[k * self.rows + r];
            *v = v.checked_mul(&inv)?;
        }
        Ok(())
    }

    /// New unit `r` is old unit `order[r]`.
    fn reorder(&mut self, order: &[usize]) {
        let (rows, cols) = (self.rows, self.cols);
        let w = order
            .iter()
            .flat_map(|&o| self.w[o * cols..(o + 1) * cols].to_vec())
            .collect();
        let b = order.iter().map(|&o| self.b[o]).collect();
        let next_rows = self.out.len() / rows;
        let out = (0..next_rows)
            .flat_map(|k| order.iter().map(move |&o| (k, o)))
            .map(|(k, o)| self.out[k * rows + o])
            .collect();
        (self.w, self.b, self.out) = (w, b, out);
    }

    /// Unit `r`'s incoming row with its bias.
    fn row(&self, r: usize) -> Vec<Rational> {
        let mut v = self.w[r * self.cols..(r + 1) * self.cols].to_vec();
        v.push(self.b[r]);
        v
    }

    /// Unit `r`'s outgoing column.
    fn column(&self, r: usize) -> Vec<Rational> {
        (0..self.out.len() / self.rows)
            .map(|k| self.out[k * self.rows + r])
            .collect()
    }

    fn put(self, net: &Network<Rational>) -> Result<Network<Rational>, Error> {
        let mut layers = net.layers().to_vec();
        let (l, next) = (&net.layers()[self.i], &net.layers()[self.i + 1]);
        layers[self.i] = Layer::new(l.name(), self.rows, self.cols, self.w, self.b, self.act)?;
        layers[self.i + 1] = Layer::new(
            next.name(),
            next.rows(),
            next.cols(),
            self.out,
            next.b_all().to_vec(),
            next.act(),
        )?;
        Network::new(layers)
    }
}

/// Reorders the units of a hidden layer: new unit `r` is old unit `order[r]`, and the next layer's
/// columns move with them. The function is unchanged (NB §2.1).
///
/// `order` must be a permutation of `0..rows`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::law::sym::permute;
/// use fastwsp::law::table::same_function;
///
/// let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
///                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
/// let swapped = permute(&xor, "L1", &[1, 0])?;
/// let bits = vec![vec![Rational::integer(0), Rational::integer(1)]; 2];
/// // Other weights, the same function.
/// assert_ne!(swapped, xor);
/// assert!(same_function(&swapped, &xor, &bits)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn permute(
    net: &Network<Rational>,
    layer: &str,
    order: &[usize],
) -> Result<Network<Rational>, Error> {
    let mut p = Pair::take(net, layer, "a permutation")?;
    let mut seen = vec![false; p.rows];
    let ok = order.len() == p.rows
        && order
            .iter()
            .all(|&o| o < p.rows && !std::mem::replace(&mut seen[o], true));
    if !ok {
        return Err(Error::OutsideDomain {
            operation: "a permutation",
            reason: format!(
                "{order:?} is not an order of the {} units of {layer}",
                p.rows
            ),
        });
    }
    p.reorder(order);
    p.put(net)
}

/// Multiplies one unit's incoming row and bias by `c` and its outgoing column by `1/c`
/// (NB §2.2). On relu this keeps the function for `c > 0` only; on linear for any `c ≠ 0`; on
/// tanh it is no symmetry. Anything else is refused.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::law::sym::rescale;
/// use fastwsp::law::table::same_function;
///
/// let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
///                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
/// let bits = vec![vec![Rational::integer(0), Rational::integer(1)]; 2];
/// let scaled = rescale(&xor, "L1", 1, &Rational::integer(3))?;
/// assert!(same_function(&scaled, &xor, &bits)?);
/// // relu(−3z) is not −3 relu(z): a negative factor is refused on a relu unit.
/// assert!(rescale(&xor, "L1", 1, &Rational::integer(-3)).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn rescale(
    net: &Network<Rational>,
    layer: &str,
    unit: usize,
    c: &Rational,
) -> Result<Network<Rational>, Error> {
    let op = "a rescaling";
    let mut p = Pair::take(net, layer, op)?;
    p.unit(unit, op)?;
    let allowed = match p.act {
        Act::Relu => *c > Rational::ZERO,
        Act::Linear => *c != Rational::ZERO,
        Act::Tanh => false,
    };
    if !allowed {
        return Err(Error::OutsideDomain {
            operation: op,
            reason: format!(
                "scaling a {} unit by {c} changes the function",
                p.act.name()
            ),
        });
    }
    p.scale(unit, c)?;
    p.put(net)
}

/// Negates one unit's incoming row, bias and outgoing column (NB §2.3). It keeps the function on
/// an odd activation, tanh or linear, and is refused on relu.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::law::sym::flip;
/// use fastwsp::law::table::same_function;
///
/// // A linear hidden layer is odd, so negating a unit in and out keeps the function.
/// let net = parse("arch 2-2-1 linear linear\nL1.W[:, :] = [1, 2, 3, 4]\nL1.b[:] = [1, 0]\n\
///                  L2.W[:, :] = [1, -1]\nL2.b[:] = [0]")?;
/// let grid = vec![vec![Rational::integer(-1), Rational::integer(0), Rational::integer(2)]; 2];
/// assert!(same_function(&flip(&net, "L1", 0)?, &net, &grid)?);
/// // relu is not odd: refused.
/// let relu = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 2, 3, 4]\nL2.W[:, :] = [1, -1]")?;
/// assert!(flip(&relu, "L1", 0).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn flip(net: &Network<Rational>, layer: &str, unit: usize) -> Result<Network<Rational>, Error> {
    let op = "a sign flip";
    let mut p = Pair::take(net, layer, op)?;
    p.unit(unit, op)?;
    if p.act == Act::Relu {
        return Err(Error::OutsideDomain {
            operation: op,
            reason: "relu is not odd, so negating a relu unit changes the function".into(),
        });
    }
    p.scale(unit, &Rational::integer(-1))?;
    p.put(net)
}

/// The primitive factor of a non-zero row (`num`'s), refused as an overflow where it needs more
/// than 128 bits: for a row whose every numerator is 0 or `i128::MIN`, or whose denominators'
/// least common multiple is past `i128`.
fn integer_factor(row: &[Rational]) -> Result<Rational, Error> {
    primitive_factor(row).ok_or(Error::Overflow {
        operation: "the canonical form",
    })
}

fn compare(a: &[Rational], b: &[Rational]) -> Ordering {
    a.iter().cmp(b.iter())
}

/// The canonical form of a network under the symmetries its activations admit (NB §2, §13.4).
///
/// For each hidden layer, front to back:
/// 1. **Normalize each unit** by its incoming row `(w_i, b_i)` and the activation:
///    - relu: scale by `c > 0` so the row is whole numbers with no common factor;
///    - tanh: negate the unit when the first non-zero entry of its row is negative;
///    - linear: both, so the row is coprime whole numbers whose first non-zero entry is positive.
///
///    The inverse factor goes into the unit's outgoing column.
/// 2. **Order the units** by their row, compared lexicographically as exact rationals, and move
///    the next layer's columns with them.
///
/// `canonical(g·θ) = canonical(θ)` for every move `g` that [`permute`], [`rescale`] and [`flip`]
/// allow, and `canonical(θ)` computes the same function as θ. Two networks with the same function
/// need not have the same canonical form: a split or a dead unit is another writing of it.
///
/// Refused with [`Error::OutsideDomain`], as no unit of either kind has a place of its own: a
/// hidden unit whose row is zero, which outputs 0 at every scale, and two units of one layer with
/// one row once normalized, which only the next layer's order could tell apart. Merging the
/// second (`merge_duplicates`) leaves the network's function and gives it a canonical form.
/// Refused with [`Error::Overflow`] when a row's normalizing factor is beyond 128 bits: the gcd of
/// its numerators is 2^127 when every one is 0 or `i128::MIN`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::law::sym::{canonical, permute, rescale};
///
/// let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
///                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
/// let moved = rescale(&permute(&xor, "L1", &[1, 0])?, "L1", 0, &Rational::new(5, 2)?)?;
/// // Two settings of one function under the symmetries share one canonical form.
/// assert_ne!(moved, xor);
/// assert_eq!(canonical(&moved)?, canonical(&xor)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn canonical(net: &Network<Rational>) -> Result<Network<Rational>, Error> {
    normal_form(net, true)
}

/// The canonical form's steps, with `refuse` the refusals that make it canonical. Without them it
/// is a normalization only, which the general reader takes as its first step.
pub(crate) fn normal_form(
    net: &Network<Rational>,
    refuse: bool,
) -> Result<Network<Rational>, Error> {
    const OP: &str = "the canonical form";
    let mut net = net.clone();
    for i in 0..net.layers().len() - 1 {
        let name = net.layers()[i].name().to_string();
        let mut p = Pair::take(&net, &name, OP)?;
        for r in 0..p.rows {
            let row = p.row(r);
            let Some(first) = row.iter().find(|v| **v != Rational::ZERO) else {
                if refuse {
                    return Err(Error::OutsideDomain {
                        operation: OP,
                        reason: format!(
                            "unit {r} of {name} is zero on its way in, weights and bias, so it \
                             outputs 0 whatever its scale and no scale of it is canonical: remove it"
                        ),
                    });
                }
                continue;
            };
            let negative = *first < Rational::ZERO;
            let c = match p.act {
                Act::Relu => integer_factor(&row)?,
                Act::Tanh if negative => Rational::integer(-1),
                Act::Tanh => continue,
                Act::Linear if negative => integer_factor(&row)?.checked_neg()?,
                Act::Linear => integer_factor(&row)?,
            };
            if c != Rational::ONE {
                p.scale(r, &c)?;
            }
        }
        let mut order: Vec<usize> = (0..p.rows).collect();
        order.sort_by(|&a, &b| {
            compare(&p.row(a), &p.row(b)).then_with(|| compare(&p.column(a), &p.column(b)))
        });
        if refuse {
            if let Some(w) = order
                .windows(2)
                .find(|w| compare(&p.row(w[0]), &p.row(w[1])) == Ordering::Equal)
            {
                let (a, b) = (w[0].min(w[1]), w[0].max(w[1]));
                return Err(Error::OutsideDomain {
                    operation: OP,
                    reason: format!(
                        "units {a} and {b} of {name} have one row once normalized, so only the \
                         next layer's order would place them: merge them first (merge_duplicates)"
                    ),
                });
            }
        }
        p.reorder(&order);
        net = p.put(&net)?;
    }
    Ok(net)
}

/// The scales a symmetric copy draws for a relu unit: never 1, so every unit with a non-zero row
/// moves.
const RELU_SCALES: [(i128, i128); 4] = [(1, 3), (1, 2), (2, 1), (3, 1)];

/// The scales a symmetric copy draws for a linear hidden unit.
const LINEAR_SCALES: [(i128, i128); 4] = [(-2, 1), (-1, 2), (1, 2), (2, 1)];

/// A copy of the network drawn from its symmetries (NB §2.4, §13.4): other weights, the same
/// function. It is the control a reader of weights must pass.
///
/// For each hidden layer, front to back, from the stream `sym.copy` of `seed`:
/// 1. a permutation of the layer's units, by Fisher–Yates from the top (for `top = n − 1` down to
///    `1`, exchange place `top` with place `below(top + 1)`), applied with [`permute`];
/// 2. then for each unit, in its new place, one move the activation admits: relu, a scale
///    `[1/3, 1/2, 2, 3][below(4)]`; linear, a scale `[−2, −1/2, 1/2, 2][below(4)]`; tanh, a sign
///    flip when `below(2)` is 1.
///
/// Every move is one of [`permute`], [`rescale`] and [`flip`], so the copy computes the same
/// function and has the same canonical form. The same seed gives the same copy. Refused: a network
/// of one layer, which has no hidden unit, and a draw that moves nothing, which happens only when
/// no hidden unit has a non-zero row.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::ground::text::parse;
/// use fastwsp::law::sym::{canonical, symmetric_copy};
/// use fastwsp::law::table::same_function;
///
/// let xor = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 1, 1, 1]\nL1.b[:] = [0, -1]\n\
///                  L2.W[:, :] = [1, -2]\nL2.b[:] = [0]")?;
/// let copy = symmetric_copy(&xor, Seed(2026))?;
/// let bits = vec![vec![Rational::integer(0), Rational::integer(1)]; 2];
/// assert!(same_function(&copy, &xor, &bits)?);
/// assert_eq!(canonical(&copy)?, canonical(&xor)?);
/// // The same seed draws the same copy.
/// assert_eq!(symmetric_copy(&xor, Seed(2026))?, copy);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn symmetric_copy(net: &Network<Rational>, seed: Seed) -> Result<Network<Rational>, Error> {
    const OP: &str = "a symmetric copy";
    let refuse = |reason: &str| Error::OutsideDomain {
        operation: OP,
        reason: reason.into(),
    };
    let layers = net.layers();
    if layers.len() < 2 {
        return Err(refuse("a network of one layer has no hidden unit to move"));
    }
    let mut stream = seed.stream("sym.copy");
    let mut copy = net.clone();
    for l in &layers[..layers.len() - 1] {
        let (name, n) = (l.name(), l.rows());
        let mut order: Vec<usize> = (0..n).collect();
        for top in (1..n).rev() {
            let j = stream.below(top as u64 + 1)? as usize;
            order.swap(top, j);
        }
        copy = permute(&copy, name, &order)?;
        for unit in 0..n {
            copy = match l.act() {
                Act::Relu | Act::Linear => {
                    let scales = if l.act() == Act::Relu {
                        RELU_SCALES
                    } else {
                        LINEAR_SCALES
                    };
                    let (p, q) = scales[stream.below(4)? as usize];
                    rescale(&copy, name, unit, &Rational::new(p, q)?)?
                }
                Act::Tanh if stream.below(2)? == 1 => flip(&copy, name, unit)?,
                Act::Tanh => copy,
            };
        }
    }
    if copy == *net {
        return Err(refuse(
            "the drawn moves change nothing: no hidden unit has a non-zero row",
        ));
    }
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::net::forward;
    use crate::ground::text::{parse, render, Digits, Layout};
    use crate::law::table::same_function;

    const N0: &str = "arch 3-4-4-2 relu relu linear\n\
        L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n\
        L1.b[:] = [1/2, -1, 1/4, 0]\n\
        L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n\
        L2.b[:] = [-1/4, 1/2, 0, 3/4]\n\
        L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n\
        L3.b[:] = [0, 1/4]";

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn cube() -> Vec<Vec<Rational>> {
        vec![(-2..=2).map(Rational::integer).collect(); 3]
    }

    #[test]
    fn the_moves_keep_the_function_and_change_the_weights() {
        let n0 = parse(N0).unwrap();
        let moved = permute(&n0, "L1", &[2, 0, 3, 1]).unwrap();
        assert!(moved != n0 && same_function(&moved, &n0, &cube()).unwrap());
        let scaled = rescale(&n0, "L2", 0, &q(7, 3)).unwrap();
        assert!(scaled != n0 && same_function(&scaled, &n0, &cube()).unwrap());
        let swapped = permute(&n0, "L1", &[1, 0, 2, 3]).unwrap();
        assert_eq!(crate::law::count::edit_size(&n0, &swapped).unwrap(), 16);
    }

    /// A relu unit whose row holds `i128::MIN`: the row's numerators have a greatest common
    /// divisor of 2^127 when every one is 0 or `i128::MIN`, which no `i128` holds, so its factor
    /// is refused as an overflow; any other row is reduced exactly. Neither panics, in any build:
    /// the magnitude of `i128::MIN` is taken without negating it.
    #[test]
    fn a_row_holding_i128_min_is_reduced_exactly_or_refused_as_an_overflow() {
        let net = |w: i128, b: i128, out: i128| {
            let l1 = Layer::new("L1", 1, 1, vec![q(w, 1)], vec![q(b, 1)], Act::Relu).unwrap();
            let l2 = Layer::new("L2", 1, 1, vec![q(out, 1)], vec![q(0, 1)], Act::Linear).unwrap();
            Network::new(vec![l1, l2]).unwrap()
        };
        let min = i128::MIN;
        // gcd(2^127, 1) = 1: the row is coprime whole numbers already.
        assert_eq!(canonical(&net(min, -1, 1)).unwrap(), net(min, -1, 1));
        assert_eq!(canonical(&net(-1, min, 1)).unwrap(), net(-1, min, 1));
        // gcd(2^127, 2) = 2: the row is halved and the outgoing weight doubled.
        assert_eq!(canonical(&net(min, 2, 1)).unwrap(), net(min / 2, 1, 2));
        for (w, b) in [(min, 0), (0, min), (min, min)] {
            assert_eq!(
                canonical(&net(w, b, 1)).unwrap_err(),
                Error::Overflow {
                    operation: "the canonical form"
                }
            );
        }
    }

    #[test]
    fn a_move_that_is_no_symmetry_is_refused() {
        let n0 = parse(N0).unwrap();
        for c in [q(-7, 3), q(0, 1)] {
            assert_eq!(
                rescale(&n0, "L2", 0, &c).unwrap_err().name(),
                "OutsideDomain"
            );
        }
        assert_eq!(flip(&n0, "L1", 0).unwrap_err().name(), "OutsideDomain");
        assert_eq!(
            permute(&n0, "L3", &[1, 0]).unwrap_err().name(),
            "OutsideDomain"
        );
        assert_eq!(
            permute(&n0, "L1", &[0, 0, 1, 2]).unwrap_err().name(),
            "OutsideDomain"
        );
        assert_eq!(
            rescale(&n0, "L1", 4, &q(2, 1)).unwrap_err().name(),
            "OutsideDomain"
        );
        let t = parse("arch 1-3-1 tanh linear\nL1.W[:, :] = [7/10, -11/10, 3/10]").unwrap();
        assert_eq!(
            rescale(&t, "L1", 0, &q(2, 1)).unwrap_err().name(),
            "OutsideDomain"
        );
        assert!(flip(&t, "L1", 1).unwrap() != t);
        // A negative factor on relu changes the function (NB §2, takeaway 2).
        let negated = crate::ground::edit::apply(
            &n0,
            "L2.W[0, :] *= -7/3\nL2.b[0] *= -7/3\nL3.W[:, 0] *= -3/7",
        )
        .unwrap();
        assert!(!same_function(&negated, &n0, &cube()).unwrap());
        let x = [-2, -2, -2].map(Rational::integer);
        assert_eq!(forward(&negated, &x).unwrap(), [q(-11, 8), q(2, 1)]);
        assert_eq!(forward(&n0, &x).unwrap(), [q(-9, 8), q(15, 8)]);
    }

    #[test]
    fn the_canonical_form_of_n0() {
        let n0 = parse(N0).unwrap();
        let c = canonical(&n0).unwrap();
        let want = "arch 3-4-4-2 relu relu linear\n\
            L1.W[:, :] = [-6, 4, 1, -1, -3, 6, 2, 8, -4, 4, -2, 3]\n\
            L1.b[:] = [-4, 0, 1, 2]\n\
            L2.W[:, :] = [-4, 4, 2, 3, 1, -3, 2, -2, 1, -2, -8, 4, 6, 1, -3, -2]\n\
            L2.b[:] = [-4, 6, 0, 8]\n\
            L3.W[:, :] = [1/16, -1/8, 1/32, -3/64, -1/32, 3/16, -1/64, 1/16]\n\
            L3.b[:] = [0, 1/4]";
        assert_eq!(render(&c, Layout::Dense, Digits::Exact), want);
        assert!(same_function(&c, &n0, &cube()).unwrap());
        // Invariance under the group.
        let g = rescale(
            &permute(&n0, "L2", &[3, 1, 0, 2]).unwrap(),
            "L1",
            2,
            &q(5, 9),
        )
        .unwrap();
        assert_eq!(canonical(&g).unwrap(), c);
    }

    /// Each generator of the group alone leaves the canonical form where it is (G5): every
    /// permutation of each hidden layer of N0 that moves one unit, each positive rescale of each
    /// unit, and on T0 each sign flip.
    #[test]
    fn each_move_alone_keeps_the_canonical_form() {
        let n0 = parse(N0).unwrap();
        let c = canonical(&n0).unwrap();
        for layer in ["L1", "L2"] {
            for unit in 1..4 {
                let mut order = vec![0, 1, 2, 3];
                order.swap(0, unit);
                assert_eq!(canonical(&permute(&n0, layer, &order).unwrap()).unwrap(), c);
                for factor in [q(1, 3), q(7, 2), q(1, 1000)] {
                    let moved = rescale(&n0, layer, unit, &factor).unwrap();
                    assert_eq!(canonical(&moved).unwrap(), c, "{layer} {unit} by {factor}");
                }
            }
        }
        // At i128's end a rescale is refused as an overflow, never wrapped.
        assert_eq!(
            rescale(&n0, "L1", 1, &q(i128::MAX, 1)).unwrap_err(),
            Error::Overflow {
                operation: "rational multiplication"
            }
        );
        let t0 = parse(&N0.replace("relu relu", "tanh tanh")).unwrap();
        let c = canonical(&t0).unwrap();
        for layer in ["L1", "L2"] {
            for unit in 0..4 {
                assert_eq!(canonical(&flip(&t0, layer, unit).unwrap()).unwrap(), c);
            }
        }
    }

    #[test]
    fn the_canonical_form_of_t0() {
        let t0 = parse(&N0.replace("relu relu", "tanh tanh")).unwrap();
        let c = canonical(&t0).unwrap();
        let want = "arch 3-4-4-2 tanh tanh linear\n\
            L1.W[:, :] = [1/4, 3/4, -3/2, 1/2, 2, -1, 1, -1/2, 3/4, 3/2, -1, -1/4]\n\
            L1.b[:] = [0, 1/4, 1/2, 1]\n\
            L2.W[:, :] = [1/4, 3/4, 1/2, 3/2, 1/2, -2, 1, -1/4, 1, -1/2, -3/4, -1, 3/2, 1, -1, -1/2]\n\
            L2.b[:] = [-1/2, 0, 1/4, 3/4]\n\
            L3.W[:, :] = [3/4, 1/2, -1, -1, -1, -1/4, 1/2, 3/2]\n\
            L3.b[:] = [0, 1/4]";
        assert_eq!(render(&c, Layout::Dense, Digits::Exact), want);
        let g = flip(&permute(&t0, "L1", &[3, 2, 1, 0]).unwrap(), "L2", 1).unwrap();
        assert_eq!(canonical(&g).unwrap(), c);
    }

    #[test]
    fn a_unit_with_no_canonical_place_is_refused() {
        // L1's two units are one unit twice, so only their columns in L2 would tell them apart, and
        // which column comes first depends on L2's order: two copies would get two forms.
        let twice = parse(
            "arch 1-2-2-1 relu relu linear\nL1.W[:, :] = [1, 1]\n\
             L2.W[:, :] = [1, 2, 3, 1]\nL3.W[:, :] = [1, 1]",
        )
        .unwrap();
        let swapped = permute(&twice, "L2", &[1, 0]).unwrap();
        for net in [&twice, &swapped] {
            let refused = canonical(net).unwrap_err();
            assert_eq!(refused.name(), "OutsideDomain");
            assert!(
                refused.to_string().contains("units 0 and 1 of L1"),
                "{refused}"
            );
        }
        // A unit that is zero on its way in outputs 0 whatever its scale, so no scale is its own.
        let zero =
            parse("arch 1-2-1 relu linear\nL1.W[:, :] = [1, 0]\nL2.W[:, :] = [1, 5]").unwrap();
        let scaled = rescale(&zero, "L1", 1, &q(2, 1)).unwrap();
        for net in [&zero, &scaled] {
            let refused = canonical(net).unwrap_err();
            assert_eq!(refused.name(), "OutsideDomain");
            assert!(refused.to_string().contains("unit 1 of L1"), "{refused}");
        }
        // The same for tanh and linear units.
        for acts in ["tanh linear", "linear linear"] {
            let net = parse(&format!(
                "arch 1-2-1 {acts}\nL1.W[:, :] = [1, 0]\nL2.W[:, :] = [1, 5]"
            ))
            .unwrap();
            assert_eq!(canonical(&net).unwrap_err().name(), "OutsideDomain");
        }
    }

    #[test]
    fn a_symmetric_copy_has_other_weights_and_the_same_function() {
        let n0 = parse(N0).unwrap();
        for seed in 0..20 {
            let copy = symmetric_copy(&n0, Seed(seed)).unwrap();
            assert!(copy != n0, "seed {seed}");
            assert_eq!((copy.widths(), copy.acts()), (n0.widths(), n0.acts()));
            assert!(same_function(&copy, &n0, &cube()).unwrap(), "seed {seed}");
            assert_eq!(
                canonical(&copy).unwrap(),
                canonical(&n0).unwrap(),
                "seed {seed}"
            );
            assert_eq!(symmetric_copy(&n0, Seed(seed)).unwrap(), copy);
        }
        assert_ne!(
            symmetric_copy(&n0, Seed(0)).unwrap(),
            symmetric_copy(&n0, Seed(1)).unwrap()
        );
        // A tanh layer is only flipped and a linear one scaled by a negative factor too; the
        // canonical form is the same either way.
        for acts in ["tanh relu linear", "linear tanh linear"] {
            let net = parse(&N0.replace("relu relu linear", acts)).unwrap();
            let copy = symmetric_copy(&net, Seed(7)).unwrap();
            assert!(copy != net);
            assert_eq!(canonical(&copy).unwrap(), canonical(&net).unwrap());
        }
        let one = parse("arch 2-1 linear\nL1.W[:, :] = [1, 2]").unwrap();
        assert_eq!(
            symmetric_copy(&one, Seed(0)).unwrap_err().name(),
            "OutsideDomain"
        );
        let silent = parse("arch 1-2-1 relu linear\nL2.W[:, :] = [0, 0]").unwrap();
        assert_eq!(
            symmetric_copy(&silent, Seed(0)).unwrap_err().name(),
            "OutsideDomain"
        );
    }
}
