//! `grow`: wider: a unit nobody listens to; wider: a unit split in two; deeper with ReLU; deeper with tanh.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - GROW-SILENT-UNIT wider: a unit nobody listens to: [`add_silent_unit`], implemented
//! - GROW-NET2WIDER wider: a unit split in two: [`split_unit`], implemented
//! - GROW-NET2DEEPER deeper with ReLU: `grow::add_identity_layer`, planned
//! - GROW-DEEPER-TANH deeper with tanh: `grow::add_near_identity_layer`, planned
//!
//! A move that widens a layer appends its new unit **last**, so every unit keeps its row and
//! every address survives the growth (NB §2.4). Only a hidden layer is widened: a new unit in the
//! output layer would be a new output.

use crate::ground::net::{Layer, Network};
use crate::ground::num::Rational;
use crate::Error;

/// The index of a hidden layer, refusing an unknown name and the output layer.
fn hidden(net: &Network<Rational>, layer: &str, operation: &'static str) -> Result<usize, Error> {
    let refuse = |reason: String| Error::OutsideDomain { operation, reason };
    let i = net
        .layer_index(layer)
        .ok_or_else(|| refuse(format!("there is no layer {layer}")))?;
    if i + 1 == net.layers().len() {
        return Err(refuse(format!(
            "{layer} is the output layer, and a unit there would be a new output"
        )));
    }
    Ok(i)
}

/// The network with layer `i` widened by one unit, last, whose row is `row` and bias `bias`, and
/// layer `i + 1` given one more column, last, from `column`, one value for each of its units.
fn widen(
    net: &Network<Rational>,
    i: usize,
    row: &[Rational],
    bias: Rational,
    column: &[Rational],
    first: impl Fn(usize, &Rational) -> Result<Rational, Error>,
) -> Result<Network<Rational>, Error> {
    let (l, next) = (&net.layers()[i], &net.layers()[i + 1]);
    let mut w = l.w_all().to_vec();
    w.extend_from_slice(row);
    let mut b = l.b_all().to_vec();
    b.push(bias);
    let wider = Layer::new(l.name(), l.rows() + 1, l.cols(), w, b, l.act())?;
    let cols = next.cols();
    let mut nw = Vec::with_capacity(next.rows() * (cols + 1));
    for (r, last) in column.iter().enumerate() {
        for c in 0..cols {
            nw.push(first(c, next.w(r, c))?);
        }
        nw.push(*last);
    }
    let reads = Layer::new(
        next.name(),
        next.rows(),
        cols + 1,
        nw,
        next.b_all().to_vec(),
        next.act(),
    )?;
    let mut layers = net.layers().to_vec();
    layers[i] = wider;
    layers[i + 1] = reads;
    Network::new(layers)
}

/// A unit nobody listens to (NB §6.1): `layer` gains one unit, last, with these `incoming`
/// weights and `bias`, and every unit of the next layer gives it weight 0. Whatever the new unit
/// computes, the outputs do not change, for every activation. A layer of `m` units reading `n`
/// inputs, followed by `k` units, gains `n + 1 + k` weights.
///
/// Refused: an unknown layer, the output layer, and an `incoming` that is not one weight for
/// each input of the layer.
pub fn add_silent_unit(
    net: &Network<Rational>,
    layer: &str,
    incoming: &[Rational],
    bias: &Rational,
) -> Result<Network<Rational>, Error> {
    const OP: &str = "a silent unit";
    let i = hidden(net, layer, OP)?;
    let cols = net.layers()[i].cols();
    if incoming.len() != cols {
        return Err(Error::OutsideDomain {
            operation: OP,
            reason: format!(
                "{} incoming weights for {layer}, which reads {cols} inputs",
                incoming.len()
            ),
        });
    }
    let zeros = vec![Rational::ZERO; net.layers()[i + 1].rows()];
    widen(net, i, incoming, *bias, &zeros, |_, w| Ok(*w))
}

/// A unit split in two (NB §6.2; Chen, Goodfellow & Shlens 2015): `unit` of `layer` is copied,
/// the copy last, and the two share its outgoing weights, each sending half. The copy computes
/// the same value as the original, so `W h` is unchanged for every activation; with relu and
/// linear the outputs are equal in exact arithmetic.
///
/// Refused: an unknown layer, the output layer, and a unit the layer does not have.
pub fn split_unit(
    net: &Network<Rational>,
    layer: &str,
    unit: usize,
) -> Result<Network<Rational>, Error> {
    const OP: &str = "a split";
    let i = hidden(net, layer, OP)?;
    let (l, next) = (&net.layers()[i], &net.layers()[i + 1]);
    if unit >= l.rows() {
        return Err(Error::OutsideDomain {
            operation: OP,
            reason: format!("{layer} has {} units; there is no unit {unit}", l.rows()),
        });
    }
    let two = Rational::integer(2);
    let row = l.w_all()[unit * l.cols()..(unit + 1) * l.cols()].to_vec();
    let halves = (0..next.rows())
        .map(|r| next.w(r, unit).checked_div(&two))
        .collect::<Result<Vec<_>, _>>()?;
    widen(net, i, &row, *l.b(unit), &halves, |c, w| {
        if c == unit {
            w.checked_div(&two)
        } else {
            Ok(*w)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::net::{evaluate, grid, Mode, Outputs};
    use crate::ground::text::{parse, render, Digits, Layout};
    use crate::law::count::params;
    use crate::law::table::same_function;

    const N0: &str = "arch 3-4-4-2 relu relu linear\n\
        L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n\
        L1.b[:] = [1/2, -1, 1/4, 0]\n\
        L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n\
        L2.b[:] = [-1/4, 1/2, 0, 3/4]\n\
        L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n\
        L3.b[:] = [0, 1/4]";

    /// The compiled list of SPEC §6.4, weighted: 3-6-3-3, 57 weights, on 0..7 × 0..3 × 0..7.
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

    fn range(lo: i128, hi: i128) -> Vec<Rational> {
        (lo..=hi).map(Rational::integer).collect()
    }

    fn size(net: &Network<Rational>) -> u128 {
        let w: Vec<u64> = net.widths().iter().map(|&n| n as u64).collect();
        params(&w).unwrap()
    }

    fn refused<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
        match r {
            Err(Error::OutsideDomain { reason, .. }) => reason,
            other => panic!("expected OutsideDomain, got {other:?}"),
        }
    }

    #[test]
    fn a_silent_unit_changes_nothing_the_outputs_see() {
        let n0 = parse(N0).unwrap();
        let cube = vec![range(-2, 2); 3];
        let wider = add_silent_unit(&n0, "L1", &ints(&[1, -2, 3]), &Rational::integer(-3)).unwrap();
        assert_eq!(
            render(&wider, Layout::Dense, Digits::Exact),
            "arch 3-5-4-2 relu relu linear\n\
             L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2, 1, -2, 3]\n\
             L1.b[:] = [1/2, -1, 1/4, 0, -3]\n\
             L2.W[:, :] = [3/4, -1, 1/2, 1, 0, -1/2, 3/2, -3/4, 1/4, 0, 1, 1/4, -2, -1/2, 0, -1, 1/2, 1, -3/2, 0]\n\
             L2.b[:] = [-1/4, 1/2, 0, 3/4]\n\
             L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n\
             L3.b[:] = [0, 1/4]"
        );
        assert_eq!((size(&n0), size(&wider)), (46, 54));
        assert!(same_function(&wider, &n0, &cube).unwrap());
        let list = parse(LIST).unwrap();
        let domain = [range(0, 7), range(0, 3), range(0, 7)];
        for u in [vec![0; 6], vec![1, -2, 3, 0, -1, 2], vec![3; 6]] {
            let w = add_silent_unit(&list, "L2", &ints(&u), &Rational::integer(-3)).unwrap();
            assert_eq!(size(&w), 67);
            assert!(same_function(&w, &list, &domain).unwrap());
        }
    }

    #[test]
    fn a_split_unit_sends_half_from_each_copy() {
        let n0 = parse(N0).unwrap();
        let cube = vec![range(-2, 2); 3];
        let halves = split_unit(&n0, "L2", 2).unwrap();
        assert_eq!(
            render(&halves, Layout::Dense, Digits::Exact),
            "arch 3-4-5-2 relu relu linear\n\
             L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n\
             L1.b[:] = [1/2, -1, 1/4, 0]\n\
             L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2, 1, 1/4, -2, -1/2]\n\
             L2.b[:] = [-1/4, 1/2, 0, 3/4, 0]\n\
             L3.W[:, :] = [1, -3/4, 1/4, -1, 1/4, -1/2, 1, -1/8, 3/2, -1/8]\n\
             L3.b[:] = [0, 1/4]"
        );
        assert!(same_function(&halves, &n0, &cube).unwrap());
        let list = parse(LIST).unwrap();
        let split = split_unit(&list, "L2", 1).unwrap();
        assert_eq!(size(&split), 67);
        let domain = [range(0, 7), range(0, 3), range(0, 7)];
        assert!(same_function(&split, &list, &domain).unwrap());
        // Under tanh the copy computes the same value; float mode agrees to rounding.
        let t0 = parse(&N0.replace("relu relu", "tanh tanh")).unwrap();
        let t_split = split_unit(&t0, "L1", 0).unwrap();
        for x in grid(&cube, 3).unwrap() {
            let (Ok(Outputs::Float(a)), Ok(Outputs::Float(b))) = (
                evaluate(&t0, &x, Mode::Float),
                evaluate(&t_split, &x, Mode::Float),
            ) else {
                panic!("float mode evaluates tanh");
            };
            assert!(a.iter().zip(&b).all(|(u, v)| (u - v).abs() <= 1e-12));
        }
    }

    #[test]
    fn what_widening_refuses() {
        let n0 = parse(N0).unwrap();
        let three = ints(&[1, 2, 3]);
        let b = Rational::ZERO;
        assert!(
            refused(add_silent_unit(&n0, "L3", &ints(&[1, 2, 3, 4]), &b)).contains("output layer")
        );
        assert!(refused(add_silent_unit(&n0, "L1", &ints(&[1, 2]), &b))
            .contains("2 incoming weights for L1, which reads 3"));
        assert!(refused(add_silent_unit(&n0, "L4", &three, &b)).contains("no layer L4"));
        assert!(refused(add_silent_unit(&n0, "X1", &three, &b)).contains("no layer X1"));
        assert!(refused(split_unit(&n0, "L2", 4)).contains("there is no unit 4"));
        assert!(refused(split_unit(&n0, "L3", 0)).contains("output layer"));
    }
}
