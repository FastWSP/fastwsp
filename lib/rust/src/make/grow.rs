//! `grow`: wider: a unit nobody listens to; wider: a unit split in two; deeper with ReLU; deeper with tanh; an input nobody listens to.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - GROW-SILENT-UNIT wider: a unit nobody listens to: [`add_silent_unit`], implemented
//! - GROW-NET2WIDER wider: a unit split in two: [`split_unit`], implemented
//! - GROW-NET2DEEPER deeper with ReLU: [`add_identity_layer`], implemented
//! - GROW-DEEPER-TANH deeper with tanh: [`add_near_identity_layer`], implemented
//! - GROW-SILENT-INPUT an input nobody listens to: [`add_silent_input`], implemented
//!
//! A move that widens a layer appends its new unit **last**, so every unit keeps its row and
//! every address survives the growth (NB §2.4). Only a hidden layer is widened: a new unit in the
//! output layer would be a new output.
//!
//! A move that deepens a network **renames nothing**. The layers it inserts after a layer `N`
//! take, in order, the first free names `N` + suffix, the suffixes in shortlex order
//! `a, b, …, z, aa, ab, …`: after `L2` the first is `L2a`, and a second insertion after `L2`
//! gives `L2b`, placed directly after `L2`, so the layers read `L1 L2 L2b L2a L3`. The order of
//! the layers is the network's, never the order of their names.

use crate::ground::net::{Act, Layer, Network};
use crate::ground::num::Rational;
use crate::Error;

/// The `n`th suffix in shortlex order, counted from 0: `a … z`, then `aa, ab, …`.
fn suffix(mut n: usize) -> String {
    let mut s = Vec::new();
    loop {
        s.push(b'a' + (n % 26) as u8);
        if n < 26 {
            break;
        }
        n = n / 26 - 1;
    }
    s.reverse();
    String::from_utf8(s).unwrap_or_default()
}

/// The first `k` free names after the layer `after`.
fn fresh(net: &Network<Rational>, after: &str, k: usize) -> Vec<String> {
    let taken = net.names();
    (0..)
        .map(|n| format!("{after}{}", suffix(n)))
        .filter(|name| !taken.contains(name))
        .take(k)
        .collect()
}

/// The index of a layer, refusing an unknown name.
fn find(net: &Network<Rational>, layer: &str, operation: &'static str) -> Result<usize, Error> {
    net.layer_index(layer).ok_or_else(|| Error::OutsideDomain {
        operation,
        reason: format!("there is no layer {layer}"),
    })
}

/// `n × n` identity weights, scaled by `c`.
fn eye(n: usize, c: Rational) -> Vec<Rational> {
    (0..n * n)
        .map(|k| if k / n == k % n { c } else { Rational::ZERO })
        .collect()
}

/// The network with `inserted` placed directly after layer `i`, and layer `i + 1` replaced by
/// `next` when one is given.
fn insert(
    net: &Network<Rational>,
    i: usize,
    inserted: Vec<Layer<Rational>>,
    next: Option<Layer<Rational>>,
) -> Result<Network<Rational>, Error> {
    let mut layers = net.layers().to_vec();
    if let Some(n) = next {
        layers[i + 1] = n;
    }
    let tail = layers.split_off(i + 1);
    layers.extend(inserted);
    layers.extend(tail);
    Network::new(layers)
}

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
    let mut w: Vec<Rational> = l.w_iter().copied().collect();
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
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::build::xor;
/// use fastwsp::make::grow::add_silent_unit;
/// use fastwsp::law::table::same_function;
///
/// let r = Rational::integer;
/// let bits = vec![vec![r(0), r(1)]; 2];
/// let wider = add_silent_unit(&xor()?, "L1", &[r(5), r(-7)], &r(3))?;
/// assert_eq!(wider.widths(), [2, 3, 1]);
/// assert!(same_function(&wider, &xor()?, &bits)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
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

/// An input nobody listens to (NB §6.1, moved to the input side): the network reads one more
/// input, last, and every unit of the first layer gives it weight 0. On the old inputs, with any
/// value of the new one, the outputs do not change, for every activation. A first layer of `m`
/// units gains `m` weights.
///
/// The input goes last so that every address survives (L7): a weight is addressed by layer, row
/// and column, and the new column comes after every old one. Inputs carry no names in the text,
/// so nothing is renamed and nothing can clash. Every network accepts a silent input.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::forward;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::build::xor;
/// use fastwsp::make::grow::add_silent_input;
///
/// let r = Rational::integer;
/// let more = add_silent_input(&xor()?)?;
/// assert_eq!(more.widths(), [3, 2, 1]);
/// // Whatever the new input holds, the outputs are xor's.
/// for z in [r(-4), r(0), r(9)] {
///     assert_eq!(forward(&more, &[r(1), r(0), z])?, [r(1)]);
/// }
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn add_silent_input(net: &Network<Rational>) -> Result<Network<Rational>, Error> {
    let first = &net.layers()[0];
    let cols = first.cols();
    let mut w = Vec::with_capacity(first.rows() * (cols + 1));
    for r in 0..first.rows() {
        w.extend(first.w_row(r).copied());
        w.push(Rational::ZERO);
    }
    let wider = Layer::new(
        first.name(),
        first.rows(),
        cols + 1,
        w,
        first.b_all().to_vec(),
        first.act(),
    )?;
    let mut layers = net.layers().to_vec();
    layers[0] = wider;
    Network::new(layers)
}

/// A unit split in two (NB §6.2; Chen, Goodfellow & Shlens 2015): `unit` of `layer` is copied,
/// the copy last, and the two share its outgoing weights, each sending half. The copy computes
/// the same value as the original, so `W h` is unchanged for every activation; with relu and
/// linear the outputs are equal in exact arithmetic.
///
/// Refused: an unknown layer, the output layer, and a unit the layer does not have.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::build::xor;
/// use fastwsp::make::grow::split_unit;
/// use fastwsp::law::table::same_function;
///
/// let r = Rational::integer;
/// let bits = vec![vec![r(0), r(1)]; 2];
/// let wider = split_unit(&xor()?, "L1", 1)?;
/// assert_eq!(wider.widths(), [2, 3, 1]);
/// assert!(same_function(&wider, &xor()?, &bits)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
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
    let row: Vec<Rational> = l.w_row(unit).copied().collect();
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

/// An identity layer after `after` (NB §6.3; Chen, Goodfellow & Shlens 2015).
///
/// - **Plain**: a relu layer with `W = I` and `b = 0`. It is exact only where its inputs are never
///   negative, so `after` must be a relu layer; after a linear or tanh layer it would clip negative
///   values, and is refused. A relu output layer accepts it.
/// - **Paired** (`paired`): a relu layer `[I; −I]`, `b = 0`, of twice the width, using
///   `x = relu(x) − relu(−x)`, so it is exact after any layer. When a layer follows, its `W`
///   becomes `[W, −W]` with the same bias, and one layer is added. After the last layer a linear
///   layer `[I, −I]` with bias 0 is added too, so the outputs keep their width.
///
/// The inserted layers take fresh names after `after`; no layer is renamed.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::build::xor;
/// use fastwsp::make::grow::add_identity_layer;
/// use fastwsp::law::table::same_function;
///
/// let r = Rational::integer;
/// let bits = vec![vec![r(0), r(1)]; 2];
/// let deeper = add_identity_layer(&xor()?, "L1", false)?;
/// assert_eq!(deeper.widths(), [2, 2, 2, 1]);
/// assert!(same_function(&deeper, &xor()?, &bits)?);
/// // After a linear layer a plain relu identity would clip, and is refused.
/// assert!(add_identity_layer(&xor()?, "L2", false).is_err());
/// assert_eq!(add_identity_layer(&xor()?, "L2", true)?.widths(), [2, 2, 1, 2, 1]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn add_identity_layer(
    net: &Network<Rational>,
    after: &str,
    paired: bool,
) -> Result<Network<Rational>, Error> {
    const OP: &str = "an identity layer";
    let i = find(net, after, OP)?;
    let l = &net.layers()[i];
    let w = l.rows();
    let last = i + 1 == net.layers().len();
    if !paired {
        if l.act() != Act::Relu {
            return Err(Error::OutsideDomain {
                operation: OP,
                reason: format!(
                    "{after} is {}: its values can be negative, and a plain identity relu would \
                     clip them; the paired identity keeps them",
                    l.act().name()
                ),
            });
        }
        let name = fresh(net, after, 1).remove(0);
        let id = Layer::new(
            name,
            w,
            w,
            eye(w, Rational::ONE),
            vec![Rational::ZERO; w],
            Act::Relu,
        )?;
        return insert(net, i, vec![id], None);
    }
    let names = fresh(net, after, if last { 2 } else { 1 });
    let one = eye(w, Rational::ONE);
    let minus = eye(w, Rational::integer(-1));
    let split = Layer::new(
        names[0].clone(),
        2 * w,
        w,
        [one.clone(), minus.clone()].concat(),
        vec![Rational::ZERO; 2 * w],
        Act::Relu,
    )?;
    if last {
        let join = (0..w)
            .flat_map(|r| {
                one[r * w..(r + 1) * w]
                    .iter()
                    .chain(&minus[r * w..(r + 1) * w])
                    .copied()
                    .collect::<Vec<_>>()
            })
            .collect();
        let join = Layer::new(
            names[1].clone(),
            w,
            2 * w,
            join,
            vec![Rational::ZERO; w],
            Act::Linear,
        )?;
        return insert(net, i, vec![split, join], None);
    }
    let next = &net.layers()[i + 1];
    let mut nw = Vec::with_capacity(next.rows() * 2 * w);
    for r in 0..next.rows() {
        let row: Vec<Rational> = next.w_row(r).copied().collect();
        nw.extend_from_slice(&row);
        for v in &row {
            nw.push(v.checked_neg()?);
        }
    }
    let next = Layer::new(
        next.name(),
        next.rows(),
        2 * w,
        nw,
        next.b_all().to_vec(),
        next.act(),
    )?;
    insert(net, i, vec![split], Some(next))
}

/// A near-identity tanh layer after `after` (NB §6.4): `tanh(ε h)`, `W = ε I`, `b = 0`, and the
/// factor `1/ε` folded into the layer that follows, whose `W` becomes `W/ε`, exactly. After the
/// last layer a linear layer `(1/ε) I` is added instead. tanh has no exact identity, so the result
/// is near: `|tanh(ε h)/ε − h| ≤ ε² |h|³ / 3`, and the next layer carries that error through its
/// weights. `ε` must be positive. The inserted layers take fresh names after `after`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::{evaluate, Mode, Outputs};
/// use fastwsp::ground::num::Rational;
/// use fastwsp::make::build::xor;
/// use fastwsp::make::grow::add_near_identity_layer;
///
/// let r = Rational::integer;
/// let deeper = add_near_identity_layer(&xor()?, "L1", &Rational::new(1, 100)?)?;
/// assert_eq!(deeper.widths(), [2, 2, 2, 1]);
/// let Outputs::Float(y) = evaluate(&deeper, &[r(1), r(0)], Mode::Float)? else { unreachable!() };
/// assert!((y[0] - 1.0).abs() < 1e-3); // near, not equal: tanh has no exact identity
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn add_near_identity_layer(
    net: &Network<Rational>,
    after: &str,
    eps: &Rational,
) -> Result<Network<Rational>, Error> {
    const OP: &str = "a near-identity layer";
    let i = find(net, after, OP)?;
    if *eps <= Rational::ZERO {
        return Err(Error::OutsideDomain {
            operation: OP,
            reason: format!("an eps of {eps}; eps is positive"),
        });
    }
    let w = net.layers()[i].rows();
    let last = i + 1 == net.layers().len();
    let names = fresh(net, after, if last { 2 } else { 1 });
    let squash = Layer::new(
        names[0].clone(),
        w,
        w,
        eye(w, *eps),
        vec![Rational::ZERO; w],
        Act::Tanh,
    )?;
    let inverse = Rational::ONE.checked_div(eps)?;
    if last {
        let unsquash = Layer::new(
            names[1].clone(),
            w,
            w,
            eye(w, inverse),
            vec![Rational::ZERO; w],
            Act::Linear,
        )?;
        return insert(net, i, vec![squash, unsquash], None);
    }
    let next = &net.layers()[i + 1];
    let nw = next
        .w_iter()
        .map(|v| v.checked_mul(&inverse))
        .collect::<Result<Vec<_>, _>>()?;
    let next = Layer::new(
        next.name(),
        next.rows(),
        w,
        nw,
        next.b_all().to_vec(),
        next.act(),
    )?;
    insert(net, i, vec![squash], Some(next))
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
    fn a_silent_input_changes_nothing_on_the_old_inputs() {
        let n0 = parse(N0).unwrap();
        let wider = add_silent_input(&n0).unwrap();
        assert_eq!(
            render(&wider, Layout::Dense, Digits::Exact),
            "arch 4-4-4-2 relu relu linear\n\
             L1.W[:, :] = [1, -1/2, 3/4, 0, -3/2, 1, 1/4, 0, 1/2, 2, -1, 0, -1/4, -3/4, 3/2, 0]\n\
             L1.b[:] = [1/2, -1, 1/4, 0]\n\
             L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n\
             L2.b[:] = [-1/4, 1/2, 0, 3/4]\n\
             L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n\
             L3.b[:] = [0, 1/4]"
        );
        assert_eq!((size(&n0), size(&wider)), (46, 50));
        // Every old address keeps its weight, and every name stays.
        assert_eq!(wider.names(), n0.names());
        for (old, new) in n0.layers().iter().zip(wider.layers()) {
            for r in 0..old.rows() {
                for c in 0..old.cols() {
                    assert_eq!(old.w(r, c), new.w(r, c));
                }
            }
            assert_eq!(old.b_all(), new.b_all());
        }
        // On the old domain, extended by any value of the new input, the function is unchanged.
        for x in grid(&[range(-2, 2), range(-2, 2), range(-2, 2), range(-3, 3)], 4).unwrap() {
            assert_eq!(
                evaluate(&wider, &x, Mode::Exact).unwrap(),
                evaluate(&n0, &x[..3], Mode::Exact).unwrap()
            );
        }
        // Twice gives two silent inputs, last.
        let twice = add_silent_input(&wider).unwrap();
        assert_eq!(twice.widths(), [5, 4, 4, 2]);
        let one = parse("arch 1-1 linear\nL1.W[:, :] = [3]\nL1.b[:] = [1]").unwrap();
        assert_eq!(
            render(
                &add_silent_input(&one).unwrap(),
                Layout::Dense,
                Digits::Exact
            ),
            "arch 2-1 linear\nL1.W[:, :] = [3, 0]\nL1.b[:] = [1]"
        );
        let tanh = parse("arch 2-2-1 tanh linear\nL1.W[:, :] = [1, 2, 3, 4]").unwrap();
        let grown = add_silent_input(&tanh).unwrap();
        assert_eq!(grown.widths(), [3, 2, 1]);
        assert_eq!(grown.layers()[0].w_all()[2], Rational::ZERO);
        assert_eq!(grown.layers()[0].w_all()[5], Rational::ZERO);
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

    fn halves() -> Vec<Vec<Rational>> {
        vec![(-6..=6).map(|v| Rational::new(v, 2).unwrap()).collect()]
    }

    fn reads_back(net: &Network<Rational>) {
        let t = render(net, Layout::Dense, Digits::Exact);
        assert_eq!(&parse(&t).unwrap(), net, "{t}");
    }

    #[test]
    fn suffixes_run_in_shortlex_order() {
        let s: Vec<String> = [0, 1, 25, 26, 27, 51, 52, 701, 702].map(suffix).to_vec();
        assert_eq!(s, ["a", "b", "z", "aa", "ab", "az", "ba", "zz", "aaa"]);
    }

    #[test]
    fn an_identity_layer_keeps_the_function_and_every_name() {
        let n0 = parse(N0).unwrap();
        let cube = vec![range(-2, 2); 3];
        let list = parse(LIST).unwrap();
        let domain = [range(0, 7), range(0, 3), range(0, 7)];
        for (after, size_after) in [("L1", 99), ("L2", 69)] {
            let deeper = add_identity_layer(&list, after, false).unwrap();
            assert_eq!(size(&deeper), size_after);
            assert!(same_function(&deeper, &list, &domain).unwrap());
            reads_back(&deeper);
        }
        let d1 = add_identity_layer(&n0, "L1", false).unwrap();
        assert_eq!(d1.names(), ["L1", "L1a", "L2", "L3"]);
        assert!(same_function(&d1, &n0, &cube).unwrap());
        let pair = add_identity_layer(&n0, "L1", true).unwrap();
        assert_eq!(pair.widths(), vec![3, 4, 8, 4, 2]);
        assert_eq!(pair.names(), ["L1", "L1a", "L2", "L3"]);
        assert_eq!(size(&pair), 46 + 56);
        assert!(same_function(&pair, &n0, &cube).unwrap());
        reads_back(&pair);
        let line = parse("arch 1-1 linear\nL1.W[:, :] = [1]").unwrap();
        let plain = parse("arch 1-1-1 relu linear\nL1.W[:, :] = [1]\nL2.W[:, :] = [1]").unwrap();
        assert!(!same_function(&plain, &line, &halves()).unwrap());
        let lp = add_identity_layer(&line, "L1", true).unwrap();
        assert_eq!(
            render(&lp, Layout::Dense, Digits::Exact),
            "arch 1-1-2-1 linear relu linear layers L1 L1a L1b\n\
             L1.W[:, :] = [1]\nL1.b[:] = [0]\n\
             L1a.W[:, :] = [1, -1]\nL1a.b[:] = [0, 0]\n\
             L1b.W[:, :] = [1, -1]\nL1b.b[:] = [0]"
        );
        assert!(same_function(&lp, &line, &halves()).unwrap());
        reads_back(&lp);
        // Two insertions after one layer: the second goes directly after it.
        let twice = add_identity_layer(&d1, "L1", false).unwrap();
        assert_eq!(twice.names(), ["L1", "L1b", "L1a", "L2", "L3"]);
        assert!(same_function(&twice, &n0, &cube).unwrap());
        reads_back(&twice);
        // A block of two after L1, then another: L1a L1b, then L1c L1d.
        let b1 = add_identity_layer(&line, "L1", true).unwrap();
        let b2 = add_identity_layer(&b1, "L1", true).unwrap();
        assert_eq!(b2.names(), ["L1", "L1c", "L1a", "L1b"]);
        assert!(same_function(&b2, &line, &halves()).unwrap());
    }

    #[test]
    fn a_near_identity_misses_by_the_cube_law() {
        let line = parse("arch 1-1 linear\nL1.W[:, :] = [1]").unwrap();
        let tenth = Rational::new(1, 10).unwrap();
        let near = add_near_identity_layer(&line, "L1", &tenth).unwrap();
        assert_eq!(
            render(&near, Layout::Dense, Digits::Exact),
            "arch 1-1-1-1 linear tanh linear layers L1 L1a L1b\n\
             L1.W[:, :] = [1]\nL1.b[:] = [0]\n\
             L1a.W[:, :] = [1/10]\nL1a.b[:] = [0]\n\
             L1b.W[:, :] = [10]\nL1b.b[:] = [0]"
        );
        reads_back(&near);
        let float = |net: &Network<Rational>, x: &[Rational]| match evaluate(net, x, Mode::Float) {
            Ok(Outputs::Float(v)) => v,
            other => panic!("{other:?}"),
        };
        for eps in [
            Rational::new(1, 10).unwrap(),
            Rational::new(1, 100).unwrap(),
        ] {
            let near = add_near_identity_layer(&line, "L1", &eps).unwrap();
            let e = eps.to_f64();
            for k in -30..=30 {
                let x = f64::from(k) / 10.0;
                let out = float(&near, &[Rational::new(k.into(), 10).unwrap()])[0];
                assert!(
                    (out - x).abs() <= e * e * x.abs().powi(3) / 3.0 + 1e-12,
                    "eps {e} x {x}"
                );
            }
            assert_eq!(float(&near, &[Rational::ZERO])[0], 0.0);
        }
        // After N0's L2, the factor folds into L3: exactly 100 times N0's L3.
        let n0 = parse(N0).unwrap();
        let hundredth = Rational::new(1, 100).unwrap();
        let deep = add_near_identity_layer(&n0, "L2", &hundredth).unwrap();
        assert_eq!(deep.widths(), vec![3, 4, 4, 4, 2]);
        assert_eq!(deep.names(), ["L1", "L2", "L2a", "L3"]);
        let hundred = Rational::integer(100);
        let scaled: Vec<Rational> = n0.layers()[2]
            .w_all()
            .iter()
            .map(|v| v.checked_mul(&hundred).unwrap())
            .collect();
        assert_eq!(deep.layers()[3].w_all(), &scaled[..]);
        reads_back(&deep);
        // Every output errs by at most sum_j |W3_ij| eps^2 |h_j|^3 / 3, h the exact L2 output.
        let front = Network::new(n0.layers()[..2].to_vec()).unwrap();
        let w3 = &n0.layers()[2];
        let mut worst: f64 = 0.0;
        for x in grid(&vec![range(-2, 2); 3], 3).unwrap() {
            let h: Vec<f64> = crate::ground::net::forward(&front, &x)
                .unwrap()
                .iter()
                .map(Rational::to_f64)
                .collect();
            let exact = crate::ground::net::forward(&n0, &x).unwrap();
            let got = float(&deep, &x);
            for (i, (g, want)) in got.iter().zip(&exact).enumerate() {
                let bound: f64 = (0..4)
                    .map(|j| w3.w(i, j).to_f64().abs() * 1e-4 * h[j].abs().powi(3) / 3.0)
                    .sum();
                let err = (g - want.to_f64()).abs();
                assert!(err <= bound + 1e-9, "x {x:?} output {i}: {err} > {bound}");
                worst = worst.max(err);
            }
        }
        assert!((worst - 0.024894).abs() < 1e-6, "worst {worst}");
    }

    #[test]
    fn what_deepening_refuses() {
        let line = parse("arch 1-1 linear\nL1.W[:, :] = [1]").unwrap();
        let t0 = parse(&N0.replace("relu relu", "tanh tanh")).unwrap();
        assert!(refused(add_identity_layer(&line, "L1", false)).contains("L1 is linear"));
        assert!(refused(add_identity_layer(&t0, "L1", false)).contains("L1 is tanh"));
        assert!(refused(add_identity_layer(&line, "L2", false)).contains("no layer L2"));
        assert!(
            refused(add_near_identity_layer(&line, "L1", &Rational::ZERO))
                .contains("eps is positive")
        );
        let minus = Rational::new(-1, 10).unwrap();
        assert!(refused(add_near_identity_layer(&line, "L1", &minus)).contains("eps is positive"));
        // A relu output layer accepts the plain identity.
        let relu_out = parse("arch 1-1 relu\nL1.W[:, :] = [2]\nL1.b[:] = [-1]").unwrap();
        let deeper = add_identity_layer(&relu_out, "L1", false).unwrap();
        assert!(same_function(&deeper, &relu_out, &halves()).unwrap());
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
