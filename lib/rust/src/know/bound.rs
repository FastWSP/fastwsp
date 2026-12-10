//! `bound`: interval propagation; linear relaxation, back-substituted; complete bound by branch and bound; decision safety under rounding; unit status: dead, active, unstable.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - BOUND-INTERVAL interval propagation: [`interval`], [`interval_layers`], implemented
//! - BOUND-LINEAR-RELAXATION linear relaxation, back-substituted: `bound::linear`, planned
//! - BOUND-BRANCH-AND-BOUND complete bound by branch and bound: `bound::complete`, planned
//! - BOUND-SAFE-DECISION decision safety under rounding: `bound::decision_safe`, planned
//! - BOUND-UNIT-STATUS unit status: dead, active, unstable: [`unit_status`], [`Status`], implemented
//!
//! Bounds on a box: one `(lo, hi)` for each input, `lo ≤ hi`. The propagation is in exact
//! rationals, so it rounds nothing and is sound by construction: a unit's bounds are its bias
//! plus, for each input, the weight times the end of that input's range its sign picks. relu maps
//! the ends exactly. tanh, which exact arithmetic refuses, is refused.

use crate::ground::net::{Act, Network};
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
}
