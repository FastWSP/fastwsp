//! `bound`: interval propagation; linear relaxation, back-substituted; complete bound by branch and bound; decision safety under rounding; unit status: dead, active, unstable.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - BOUND-INTERVAL interval propagation: [`interval`], [`interval_layers`], implemented
//! - BOUND-LINEAR-RELAXATION linear relaxation, back-substituted: [`linear`], [`linear_layers`], implemented
//! - BOUND-BRANCH-AND-BOUND complete bound by branch and bound: `bound::complete`, planned
//! - BOUND-SAFE-DECISION decision safety under rounding: [`decision_safe`], implemented
//! - BOUND-UNIT-STATUS unit status: dead, active, unstable: [`unit_status`], [`Status`], implemented
//!
//! Bounds on a box: one `(lo, hi)` for each input, `lo ≤ hi`. The propagation is in exact
//! rationals, so it rounds nothing and is sound by construction: a unit's bounds are its bias
//! plus, for each input, the weight times the end of that input's range its sign picks. relu maps
//! the ends exactly. tanh, which exact arithmetic refuses, is refused.

use crate::ground::net::{decide, Act, Network};
use crate::ground::num::Rational;
use crate::Error;

/// A closed range `(lo, hi)` of exact numbers.
pub type Range = (Rational, Rational);

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: "a bound",
        reason: reason.into(),
    }
}

/// Checks a box against a network: one range for each input, none reversed, and no tanh layer.
pub(crate) fn check(net: &Network<Rational>, domain: &[Range]) -> Result<(), Error> {
    let inputs = net.widths()[0];
    if domain.len() != inputs {
        return Err(refuse(format!(
            "the box has {} ranges for {inputs} inputs",
            domain.len()
        )));
    }
    if let Some((lo, hi)) = domain.iter().find(|(lo, hi)| lo > hi) {
        return Err(refuse(format!("the range ({lo}, {hi}) is reversed")));
    }
    if net.acts().contains(&Act::Tanh) {
        return Err(refuse("a tanh layer is not bounded exactly"));
    }
    Ok(())
}

fn activate(act: Act, (lo, hi): &Range) -> Range {
    match act {
        Act::Relu => (*lo.max(&Rational::ZERO), *hi.max(&Rational::ZERO)),
        _ => (*lo, *hi),
    }
}

/// The bounds of every layer's pre-activation on the box, layer by layer.
pub fn interval_layers(
    net: &Network<Rational>,
    domain: &[Range],
) -> Result<Vec<Vec<Range>>, Error> {
    check(net, domain)?;
    let mut h: Vec<Range> = domain.to_vec();
    let mut out = Vec::new();
    for l in net.layers() {
        let mut pre = Vec::with_capacity(l.rows());
        for r in 0..l.rows() {
            let (mut lo, mut hi) = (*l.b(r), *l.b(r));
            for (c, (a, b)) in h.iter().enumerate() {
                let w = l.w(r, c);
                let (low, high) = if *w >= Rational::ZERO { (a, b) } else { (b, a) };
                lo = lo.checked_add(&w.checked_mul(low)?)?;
                hi = hi.checked_add(&w.checked_mul(high)?)?;
            }
            pre.push((lo, hi));
        }
        h = pre.iter().map(|r| activate(l.act(), r)).collect();
        out.push(pre);
    }
    Ok(out)
}

/// The bounds of each output on the box: the last layer's pre-activation bounds, through its
/// activation. Every exact output at a point of the box lies inside them.
pub fn interval(net: &Network<Rational>, domain: &[Range]) -> Result<Vec<Range>, Error> {
    let layers = interval_layers(net, domain)?;
    let act = net.acts()[layers.len() - 1];
    Ok(layers[layers.len() - 1]
        .iter()
        .map(|r| activate(act, r))
        .collect())
}

/// What a relu unit does on a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    /// Its pre-activation is at most 0 everywhere on the box: it outputs 0 there. A proof.
    Dead,
    /// Its pre-activation is at least 0 everywhere: relu is the identity there. A proof.
    Active,
    /// Neither is proven. It may be a false alarm.
    Unstable,
}

impl Status {
    /// `dead`, `active` or `unstable`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Dead => "dead",
            Self::Active => "active",
            Self::Unstable => "unstable",
        }
    }
}

/// The status of every unit of every relu layer on the box, from its interval bounds `[l, u]`:
/// dead when `u ≤ 0`, active when `l ≥ 0`, unstable otherwise. Other layers give `None`.
pub fn unit_status(
    net: &Network<Rational>,
    domain: &[Range],
) -> Result<Vec<Option<Vec<Status>>>, Error> {
    let layers = interval_layers(net, domain)?;
    Ok(layers
        .iter()
        .zip(net.acts())
        .map(|(pre, act)| {
            (act == Act::Relu).then(|| {
                pre.iter()
                    .map(|(lo, hi)| {
                        if *hi <= Rational::ZERO {
                            Status::Dead
                        } else if *lo >= Rational::ZERO {
                            Status::Active
                        } else {
                            Status::Unstable
                        }
                    })
                    .collect()
            })
        })
        .collect())
}

/// A unit's post-activation `h` between two lines in its pre-activation `z`:
/// `lo.0 · z + lo.1 ≤ h ≤ hi.0 · z + hi.1`.
#[derive(Clone, Copy)]
struct Relax {
    lo: (Rational, Rational),
    hi: (Rational, Rational),
}

/// The relaxation of `act` on `[l, u]`. A dead relu is 0, an active one the identity. An unstable
/// one lies under the chord, `u/(u − l) · (z − l)`, and over `α z`, with `α = 1` when `u > −l` and
/// `α = 0` otherwise, a tie going to 0 (Singh et al. 2019).
fn relax(act: Act, (l, u): &Range) -> Result<Relax, Error> {
    let (zero, one) = (Rational::ZERO, Rational::ONE);
    let same = Relax {
        lo: (one, zero),
        hi: (one, zero),
    };
    if act != Act::Relu || *l >= zero {
        return Ok(same);
    }
    if *u <= zero {
        return Ok(Relax {
            lo: (zero, zero),
            hi: (zero, zero),
        });
    }
    let slope = u.checked_div(&u.checked_sub(l)?)?;
    let alpha = if *u > l.checked_neg()? { one } else { zero };
    Ok(Relax {
        lo: (alpha, zero),
        hi: (slope, slope.checked_mul(l)?.checked_neg()?),
    })
}

/// One bound of `a · h + c`, where `h` is layer `k − 1`'s output (the input when `k = 0`),
/// substituted back through every earlier layer's relaxation to the input and concretized over the
/// box by each coefficient's sign: the upper bound when `upper`, else the lower.
fn back(
    net: &Network<Rational>,
    relaxed: &[Vec<Relax>],
    k: usize,
    mut a: Vec<Rational>,
    mut c: Rational,
    upper: bool,
    domain: &[Range],
) -> Result<Rational, Error> {
    for j in (0..k).rev() {
        // Through layer j's activation, to its pre-activation z_j.
        let mut az = Vec::with_capacity(a.len());
        for (ai, r) in a.iter().zip(&relaxed[j]) {
            let (slope, int) = if (*ai >= Rational::ZERO) == upper {
                r.hi
            } else {
                r.lo
            };
            az.push(ai.checked_mul(&slope)?);
            c = c.checked_add(&ai.checked_mul(&int)?)?;
        }
        // Through z_j = W_j h + b_j.
        let l = &net.layers()[j];
        let mut ah = vec![Rational::ZERO; l.cols()];
        for (r, ar) in az.iter().enumerate() {
            if *ar == Rational::ZERO {
                continue;
            }
            c = c.checked_add(&ar.checked_mul(l.b(r))?)?;
            for (col, v) in ah.iter_mut().enumerate() {
                *v = v.checked_add(&ar.checked_mul(l.w(r, col))?)?;
            }
        }
        a = ah;
    }
    for (ai, (lo, hi)) in a.iter().zip(domain) {
        let end = if (*ai >= Rational::ZERO) == upper {
            hi
        } else {
            lo
        };
        c = c.checked_add(&ai.checked_mul(end)?)?;
    }
    Ok(c)
}

/// The bounds of every layer's pre-activation on the box by linear relaxation, back-substituted to
/// the input (the DeepPoly form, Singh et al. 2019), each intersected with the interval step from
/// the layer before, so it is never looser than [`interval_layers`] and equals it on the first
/// layer.
pub fn linear_layers(net: &Network<Rational>, domain: &[Range]) -> Result<Vec<Vec<Range>>, Error> {
    check(net, domain)?;
    let mut out: Vec<Vec<Range>> = Vec::new();
    let mut relaxed: Vec<Vec<Relax>> = Vec::new();
    let mut h: Vec<Range> = domain.to_vec();
    for (k, l) in net.layers().iter().enumerate() {
        let mut pre = Vec::with_capacity(l.rows());
        for r in 0..l.rows() {
            let row: Vec<Rational> = (0..l.cols()).map(|c| *l.w(r, c)).collect();
            let lo = back(net, &relaxed, k, row.clone(), *l.b(r), false, domain)?;
            let hi = back(net, &relaxed, k, row, *l.b(r), true, domain)?;
            // The interval step from the previous layer's bounds.
            let (mut ilo, mut ihi) = (*l.b(r), *l.b(r));
            for (c, (a, b)) in h.iter().enumerate() {
                let w = l.w(r, c);
                let (low, high) = if *w >= Rational::ZERO { (a, b) } else { (b, a) };
                ilo = ilo.checked_add(&w.checked_mul(low)?)?;
                ihi = ihi.checked_add(&w.checked_mul(high)?)?;
            }
            pre.push((lo.max(ilo), hi.min(ihi)));
        }
        relaxed.push(
            pre.iter()
                .map(|b| relax(l.act(), b))
                .collect::<Result<_, _>>()?,
        );
        h = pre.iter().map(|b| activate(l.act(), b)).collect();
        out.push(pre);
    }
    Ok(out)
}

/// The bounds of each output on the box by linear relaxation: the last layer's pre-activation
/// bounds from [`linear_layers`], through its activation. Inside [`interval`]'s, and as sound.
pub fn linear(net: &Network<Rational>, domain: &[Range]) -> Result<Vec<Range>, Error> {
    let layers = linear_layers(net, domain)?;
    let act = net.acts()[layers.len() - 1];
    Ok(layers[layers.len() - 1]
        .iter()
        .map(|r| activate(act, r))
        .collect())
}

/// Whether the decision at `x` survives rounding every weight and bias by at most `delta` (NB
/// §9.4). A unit whose input lies in the intervals `h` moves by at most `delta · (‖h‖₁ + 1)`, with
/// `‖h‖₁ = Σ max(|lo|, |hi|)`; that widening is carried through the layers as intervals, relu
/// applied to the ends. The decision is the exact one at `x`, a tie going to the lowest index, and
/// it is safe when its output's lower bound is **strictly** above every other output's upper
/// bound, so an exact tie is never safe. Refused for a point of the wrong length, a negative
/// `delta`, or a tanh layer.
pub fn decision_safe(
    net: &Network<Rational>,
    x: &[Rational],
    delta: &Rational,
) -> Result<bool, Error> {
    let point: Vec<Range> = x.iter().map(|v| (*v, *v)).collect();
    check(net, &point)?;
    if *delta < Rational::ZERO {
        return Err(refuse(format!("delta {delta} is negative")));
    }
    let best = decide(net, x)?;
    let mut h = point;
    for l in net.layers() {
        let mut norm = Rational::ONE;
        for (lo, hi) in &h {
            norm = norm.checked_add(&lo.checked_abs()?.max(hi.checked_abs()?))?;
        }
        let spread = delta.checked_mul(&norm)?;
        let mut next = Vec::with_capacity(l.rows());
        for r in 0..l.rows() {
            let (mut lo, mut hi) = (*l.b(r), *l.b(r));
            for (c, (a, b)) in h.iter().enumerate() {
                let w = l.w(r, c);
                let (low, high) = if *w >= Rational::ZERO { (a, b) } else { (b, a) };
                lo = lo.checked_add(&w.checked_mul(low)?)?;
                hi = hi.checked_add(&w.checked_mul(high)?)?;
            }
            next.push(activate(
                l.act(),
                &(lo.checked_sub(&spread)?, hi.checked_add(&spread)?),
            ));
        }
        h = next;
    }
    let floor = h[best].0;
    Ok(h.iter()
        .enumerate()
        .all(|(j, (_, hi))| j == best || floor > *hi))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::net::forward;
    use crate::ground::text::parse;
    use crate::law::count::Layout;
    use crate::make::build::compile_rules;
    use crate::make::data::from_rule;

    pub(crate) const N0: &str = "arch 3-4-4-2 relu relu linear\n\
        L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n\
        L1.b[:] = [1/2, -1, 1/4, 0]\n\
        L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n\
        L2.b[:] = [-1/4, 1/2, 0, 3/4]\n\
        L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n\
        L3.b[:] = [0, 1/4]";

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn cube(lo: i128, hi: i128, n: usize) -> Vec<Range> {
        vec![(Rational::integer(lo), Rational::integer(hi)); n]
    }

    fn grid(lo: i128, hi: i128, n: usize) -> Vec<Vec<Rational>> {
        let mut out = vec![vec![]];
        for _ in 0..n {
            out = out
                .into_iter()
                .flat_map(|p| {
                    (lo..=hi).map(move |v| [p.clone(), vec![Rational::integer(v)]].concat())
                })
                .collect();
        }
        out
    }

    fn d5() -> Network<Rational> {
        let t = from_rule("D5", None).unwrap();
        let domain: Vec<Vec<Rational>> = vec![(0..8).map(Rational::integer).collect(); 3];
        compile_rules(&t.rules, t.default.unwrap(), 3, &domain, Layout::Weighted).unwrap()
    }

    #[test]
    fn interval_bounds_hold_every_point() {
        let n0 = parse(N0).unwrap();
        assert_eq!(
            interval(&n0, &cube(-2, 2, 3)).unwrap(),
            [(q(-133, 8), q(243, 16)), (q(-235, 32), q(193, 8))]
        );
        let d5 = d5();
        let one = Rational::ONE;
        assert_eq!(
            interval(&d5, &cube(0, 7, 3)).unwrap(),
            [
                (one, one),
                (Rational::ZERO, Rational::integer(62)),
                (Rational::ZERO, Rational::integer(52))
            ]
        );
        for (net, lo, hi) in [(&n0, -2, 2), (&d5, 0, 7)] {
            let b = interval(net, &cube(lo, hi, 3)).unwrap();
            for x in grid(lo, hi, 3) {
                let y = forward(net, &x).unwrap();
                assert!(y.iter().zip(&b).all(|(v, (l, h))| l <= v && v <= h));
            }
        }
        let x = [Rational::ONE, Rational::ZERO, Rational::integer(-1)];
        let point: Vec<Range> = x.iter().map(|v| (*v, *v)).collect();
        let y = forward(&n0, &x).unwrap();
        assert_eq!(
            interval(&n0, &point).unwrap(),
            y.iter().map(|v| (*v, *v)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn unit_status_and_refusals() {
        use Status::{Active, Unstable};
        let n0 = parse(N0).unwrap();
        assert_eq!(
            unit_status(&n0, &cube(-2, 2, 3)).unwrap(),
            [Some(vec![Unstable; 4]), Some(vec![Unstable; 4]), None]
        );
        let origin = unit_status(&n0, &cube(0, 0, 3)).unwrap();
        assert!(origin.iter().flatten().flatten().all(|s| *s != Unstable));
        assert_eq!(
            unit_status(&d5(), &cube(0, 7, 3)).unwrap(),
            [
                Some(vec![
                    Unstable, Unstable, Active, Unstable, Unstable, Unstable
                ]),
                Some(vec![Unstable; 3]),
                None
            ]
        );
        let outside = |r: Result<Vec<Range>, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        assert!(outside(interval(&n0, &cube(-2, 2, 2))));
        assert!(outside(interval(&n0, &cube(2, -2, 3))));
        assert!(outside(interval(
            &parse(&N0.replace("relu relu", "tanh tanh")).unwrap(),
            &cube(-2, 2, 3)
        )));
    }

    fn eighths(lo: i128, hi: i128, n: usize) -> Vec<Vec<Rational>> {
        let span = 64 * (hi - lo) + 1;
        (0..200)
            .map(|i| {
                (0..n as i128)
                    .map(|j| q(64 * lo + (i * 37 + j * 11 + i * j) % span, 64))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn linear_bounds_are_tighter_and_hold_every_point() {
        let n0 = parse(N0).unwrap();
        assert_eq!(
            linear(&n0, &cube(-2, 2, 3)).unwrap(),
            [(q(-133, 8), q(1297, 112)), (q(-1241, 224), q(193, 8))]
        );
        let d5 = d5();
        let z = Rational::integer;
        assert_eq!(
            linear(&d5, &cube(0, 7, 3)).unwrap(),
            [(z(1), z(1)), (z(0), z(18)), (z(0), z(28))]
        );
        for (net, lo, hi) in [(&n0, -2, 2), (&d5, 0, 7)] {
            let b = cube(lo, hi, 3);
            let (lin, int) = (linear(net, &b).unwrap(), interval(net, &b).unwrap());
            for x in grid(lo, hi, 3).into_iter().chain(eighths(lo, hi, 3)) {
                let y = forward(net, &x).unwrap();
                assert!(y.iter().zip(&lin).all(|(v, (l, h))| l <= v && v <= h));
            }
            assert!(lin
                .iter()
                .zip(&int)
                .all(|((a, b), (c, d))| c <= a && b <= d));
            assert_eq!(
                linear_layers(net, &b).unwrap()[0],
                interval_layers(net, &b).unwrap()[0]
            );
        }
        let x = [Rational::ONE, Rational::ZERO, Rational::integer(-1)];
        let point: Vec<Range> = x.iter().map(|v| (*v, *v)).collect();
        let y: Vec<Range> = forward(&n0, &x).unwrap().iter().map(|v| (*v, *v)).collect();
        assert_eq!(linear(&n0, &point).unwrap(), y);
        // A tie, u = -l, gives alpha = 0: 2 relu(x) - relu(x) on [-1, 1].
        let tie =
            parse("arch 1-2-1 relu linear\nL1.W[:, 0] = [1, 1]\nL2.W[0, :] = [2, -1]").unwrap();
        assert_eq!(linear(&tie, &cube(-1, 1, 1)).unwrap(), [(z(-1), z(2))]);
    }

    #[test]
    fn a_decision_is_safe_only_strictly() {
        let line = parse("arch 1-2 linear\nL1.W[:, 0] = [1, 0]\nL1.b[:] = [0, 1]").unwrap();
        let (one, two) = ([Rational::ONE], [Rational::integer(2)]);
        assert!(!decision_safe(&line, &one, &Rational::ZERO).unwrap());
        assert!(decision_safe(&line, &two, &q(1, 7)).unwrap());
        assert!(!decision_safe(&line, &two, &q(1, 6)).unwrap());
        let d5 = d5();
        let points = grid(0, 7, 3);
        let safe = |d: Rational| {
            points
                .iter()
                .filter(|x| !decision_safe(&d5, x, &d).unwrap())
                .cloned()
                .collect::<Vec<_>>()
        };
        for d in [Rational::ZERO, q(5, 10000), q(17, 10000)] {
            assert!(safe(d).is_empty(), "{d}");
        }
        let fails = safe(q(18, 10000));
        assert_eq!(fails[0], [7, 7, 4].map(Rational::integer));
        let outside = |r: Result<bool, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        assert!(outside(decision_safe(&line, &[], &Rational::ZERO)));
        assert!(outside(decision_safe(&line, &two, &q(-1, 2))));
    }
}
