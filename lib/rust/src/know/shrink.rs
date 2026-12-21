//! `shrink`: remove dead units; merge proportional duplicates; remove units nobody listens to; remove identity layers; remove an input nobody listens to.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SHRINK-DEAD remove dead units: [`drop_dead`], implemented
//! - SHRINK-MERGE merge proportional duplicates: [`merge_duplicates`], implemented
//! - SHRINK-SILENT remove units nobody listens to: [`drop_unheard`], implemented
//! - SHRINK-IDENTITY remove identity layers: [`drop_identity_layers`], implemented
//! - SHRINK-UNHEARD-INPUT remove an input nobody listens to: [`drop_unheard_input`], implemented
//!
//! The growth laws of NB §6, run backwards. **Shrinking keeps the lower index**, and growth
//! appends last, so shrinking what growth added gives back the network it grew from, exactly,
//! weight for weight and name for name. Only hidden units are removed: an output is never
//! dropped, and a layer never goes to width 0, keeping its lowest unit when every unit would go.

use crate::error::amount;
use crate::ground::net::{Act, Layer, Network};
use crate::ground::num::Rational;
use crate::know::bound::{unit_status, Range, Status};
use crate::Error;

fn with_layer(
    l: &Layer<Rational>,
    rows: usize,
    cols: usize,
    w: Vec<Rational>,
    b: Vec<Rational>,
) -> Result<Layer<Rational>, Error> {
    Layer::new(l.name(), rows, cols, w, b, l.act())
}

/// The network without the units `gone` (ascending, not all of them) of hidden layer `i`: their
/// rows in layer `i`, and their columns in layer `i + 1`.
fn without_units(
    net: &Network<Rational>,
    i: usize,
    gone: &[usize],
) -> Result<Network<Rational>, Error> {
    let mut layers = net.layers().to_vec();
    let (l, next) = (&layers[i], &layers[i + 1]);
    let keep: Vec<usize> = (0..l.rows()).filter(|r| !gone.contains(r)).collect();
    let w = keep
        .iter()
        .flat_map(|&r| (0..l.cols()).map(move |c| *l.w(r, c)))
        .collect();
    let b = keep.iter().map(|&r| *l.b(r)).collect();
    let nw = (0..next.rows())
        .flat_map(|r| keep.iter().map(move |&c| *next.w(r, c)))
        .collect();
    let (new_l, new_next) = (
        with_layer(l, keep.len(), l.cols(), w, b)?,
        with_layer(next, next.rows(), keep.len(), nw, next.b_all().to_vec())?,
    );
    layers[i] = new_l;
    layers[i + 1] = new_next;
    Network::new(layers)
}

/// `gone` without its lowest unit when it would take every unit of a layer of `rows`.
fn keep_one(mut gone: Vec<usize>, rows: usize) -> Vec<usize> {
    if gone.len() == rows {
        gone.remove(0);
    }
    gone
}

/// Removes every hidden unit whose outgoing column is all zero: nothing hears it (NB §6.1, run
/// backwards). It sweeps from the last hidden layer to the first, so a unit heard only by units
/// it removed goes too. The function is unchanged everywhere.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::know::shrink::drop_unheard;
/// use fastwsp::make::build::xor;
/// use fastwsp::make::grow::add_silent_unit;
///
/// let r = Rational::integer;
/// let wider = add_silent_unit(&xor()?, "L1", &[r(5), r(-7)], &r(3))?;
/// assert_eq!(drop_unheard(&wider)?, xor()?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn drop_unheard(net: &Network<Rational>) -> Result<Network<Rational>, Error> {
    let mut out = net.clone();
    for i in (0..out.layers().len().saturating_sub(1)).rev() {
        let (l, next) = (&out.layers()[i], &out.layers()[i + 1]);
        let gone: Vec<usize> = (0..l.rows())
            .filter(|&c| (0..next.rows()).all(|r| *next.w(r, c) == Rational::ZERO))
            .collect();
        let gone = keep_one(gone, l.rows());
        if !gone.is_empty() {
            out = without_units(&out, i, &gone)?;
        }
    }
    Ok(out)
}

/// Removes `input` when nothing hears it: every unit of the first layer gives it weight 0 (NB §6.1
/// on the input side, run backwards). The inputs after it move down one, so a table read by the
/// network drops the same column. On the remaining inputs the function is unchanged, whatever
/// value the removed input held. Dropping the input [`crate::make::grow::add_silent_input`]
/// added gives back the network it grew from, weight for weight and name for name.
///
/// Refused: an input the network does not read, an input some unit listens to (the first such unit
/// is named), and the network's only input.
///
/// # Example
///
/// ```
/// use fastwsp::know::shrink::drop_unheard_input;
/// use fastwsp::make::build::xor;
/// use fastwsp::make::grow::add_silent_input;
///
/// let more = add_silent_input(&xor()?)?;
/// assert_eq!(drop_unheard_input(&more, 2)?, xor()?);
/// // Input 0 is heard: refused.
/// assert!(drop_unheard_input(&xor()?, 0).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn drop_unheard_input(
    net: &Network<Rational>,
    input: usize,
) -> Result<Network<Rational>, Error> {
    let refuse = |reason: String| Error::OutsideDomain {
        operation: "an unheard input",
        reason,
    };
    let first = &net.layers()[0];
    let cols = first.cols();
    if input >= cols {
        return Err(refuse(format!(
            "the network reads {}; there is no input {input}",
            amount(cols, "input")
        )));
    }
    if let Some(r) = (0..first.rows()).find(|&r| *first.w(r, input) != Rational::ZERO) {
        return Err(refuse(format!(
            "unit {r} of {} listens to input {input}",
            first.name()
        )));
    }
    if cols == 1 {
        return Err(refuse(format!(
            "input {input} is the network's only input, and a network reads at least one"
        )));
    }
    let w = (0..first.rows())
        .flat_map(|r| {
            (0..cols)
                .filter(|&c| c != input)
                .map(move |c| *first.w(r, c))
        })
        .collect();
    let mut layers = net.layers().to_vec();
    layers[0] = with_layer(first, first.rows(), cols - 1, w, first.b_all().to_vec())?;
    Network::new(layers)
}

fn row(l: &Layer<Rational>, r: usize) -> Vec<Rational> {
    (0..l.cols()).map(|c| *l.w(r, c)).chain([*l.b(r)]).collect()
}

/// The factor `c` with `later = c · earlier`, when there is one.
fn factor(earlier: &[Rational], later: &[Rational]) -> Option<Rational> {
    let Some(k) = earlier.iter().position(|v| *v != Rational::ZERO) else {
        return later
            .iter()
            .all(|v| *v == Rational::ZERO)
            .then_some(Rational::ONE);
    };
    let c = later[k].checked_div(&earlier[k]).ok()?;
    let same = earlier
        .iter()
        .zip(later)
        .all(|(e, l)| e.checked_mul(&c).ok().as_ref() == Some(l));
    same.then_some(c)
}

/// Whether a unit `c` times another may be merged into it: relu needs `c > 0`, tanh `c = ±1`
/// (its sign flip), linear any `c ≠ 0`.
fn allowed(act: Act, c: &Rational) -> bool {
    match act {
        Act::Relu => *c > Rational::ZERO,
        Act::Tanh => c.checked_abs().is_ok_and(|a| a == Rational::ONE),
        Act::Linear => *c != Rational::ZERO,
    }
}

/// Merges proportional duplicates (NB §6.2, run backwards): when a hidden unit's row, weights
/// and bias, is `c` times an earlier unit's and the activation allows `c`, the later unit goes
/// and the earlier unit's outgoing column gains `c` times the later one's. With relu that is
/// `c > 0`; with tanh `c = ±1`; with linear any `c ≠ 0`. The function is unchanged everywhere.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::forward;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::know::shrink::merge_duplicates;
///
/// let r = Rational::integer;
/// // The second unit is twice the first: 3 relu(x − 1) + relu(2x − 2) = 5 relu(x − 1).
/// let net = parse("arch 1-2-1 relu linear\nL1.W[:, :] = [1, 2]\nL1.b[:] = [-1, -2]\nL2.W[:, :] = [3, 1]")?;
/// let merged = merge_duplicates(&net)?;
/// assert_eq!(merged.widths(), [1, 1, 1]);
/// assert_eq!(merged.weights(), parse("arch 1-1-1 relu linear\nL1.W[:, :] = [1]\nL1.b[:] = [-1]\n\
///                                     L2.W[:, :] = [5]")?.weights());
/// for x in [-3, 0, 1, 4] {
///     assert_eq!(forward(&merged, &[r(x)])?, forward(&net, &[r(x)])?);
/// }
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn merge_duplicates(net: &Network<Rational>) -> Result<Network<Rational>, Error> {
    let mut out = net.clone();
    for i in 0..out.layers().len().saturating_sub(1) {
        'again: loop {
            let l = &out.layers()[i];
            for j in 1..l.rows() {
                for k in 0..j {
                    let Some(c) = factor(&row(l, k), &row(l, j)) else {
                        continue;
                    };
                    if !allowed(l.act(), &c) {
                        continue;
                    }
                    let mut layers = out.layers().to_vec();
                    let next = &layers[i + 1];
                    let mut w: Vec<Rational> = next.w_iter().copied().collect();
                    for r in 0..next.rows() {
                        let add = next.w(r, j).checked_mul(&c)?;
                        w[r * next.cols() + k] = w[r * next.cols() + k].checked_add(&add)?;
                    }
                    layers[i + 1] =
                        with_layer(next, next.rows(), next.cols(), w, next.b_all().to_vec())?;
                    out = without_units(&Network::new(layers)?, i, &[j])?;
                    continue 'again;
                }
            }
            break;
        }
    }
    Ok(out)
}

fn is_identity(l: &Layer<Rational>) -> bool {
    l.rows() == l.cols()
        && (0..l.rows()).all(|r| {
            *l.b(r) == Rational::ZERO
                && (0..l.cols()).all(|c| *l.w(r, c) == Rational::integer(i128::from(r == c)))
        })
}

/// `[I; −I]` with bias 0: `2n` units reading `n` inputs.
fn is_pair(l: &Layer<Rational>) -> bool {
    let n = l.cols();
    l.rows() == 2 * n
        && (0..2 * n).all(|r| {
            let (sign, at) = if r < n { (1, r) } else { (-1, r - n) };
            *l.b(r) == Rational::ZERO
                && (0..n).all(|c| *l.w(r, c) == Rational::integer(if c == at { sign } else { 0 }))
        })
}

/// `[V, −V]`: the right half of every row is minus the left half. `V`, when it is.
fn halves(l: &Layer<Rational>) -> Option<Vec<Rational>> {
    let n = l.cols() / 2;
    if l.cols() != 2 * n || n == 0 {
        return None;
    }
    let mut v = Vec::with_capacity(l.rows() * n);
    for r in 0..l.rows() {
        for c in 0..n {
            if l.w(r, c + n).checked_neg().ok()? != *l.w(r, c) {
                return None;
            }
            v.push(*l.w(r, c));
        }
    }
    Some(v)
}

/// The network after one removal of an identity layer, or `None` when it has none.
fn drop_one_identity(net: &Network<Rational>) -> Result<Option<Network<Rational>>, Error> {
    let layers = net.layers();
    let last = layers.len() - 1;
    for i in 0..layers.len() {
        let l = &layers[i];
        if l.act() != Act::Relu || layers.len() == 1 {
            continue;
        }
        // Plain: relu with W = I and b = 0, directly after a relu layer.
        if i > 0 && layers[i - 1].act() == Act::Relu && is_identity(l) {
            let mut kept = layers.to_vec();
            kept.remove(i);
            return Network::new(kept).map(Some);
        }
        if i < last && is_pair(l) {
            let next = &layers[i + 1];
            // The pair at the end: a linear [I, −I] with bias 0 after it; both go.
            let n = l.cols();
            let end = i + 1 == last
                && next.act() == Act::Linear
                && next.rows() == n
                && next.b_all().iter().all(|b| *b == Rational::ZERO)
                && halves(next).is_some_and(|v| {
                    (0..n).all(|r| {
                        (0..n).all(|c| v[r * n + c] == Rational::integer(i128::from(r == c)))
                    })
                });
            let mut kept = layers.to_vec();
            if end {
                kept.drain(i..=i + 1);
                return Network::new(kept).map(Some);
            }
            // The pair before a layer [V, −V]: folded into V.
            if let Some(v) = halves(next) {
                kept[i + 1] = with_layer(next, next.rows(), n, v, next.b_all().to_vec())?;
                kept.remove(i);
                return Network::new(kept).map(Some);
            }
        }
    }
    Ok(None)
}

/// Removes identity layers (NB §6.3, run backwards), until none is left:
/// - a relu layer with `W = I` and `b = 0` directly after a relu layer, whose outputs are never
///   negative (after a linear layer it would clip, and is kept);
/// - the pair form `relu(x) − relu(−x)`: a relu layer `[I; −I]` with `b = 0`, and the layer after
///   it, `[V, −V]`, folded to `V`; or at the end, a linear `[I, −I]` with bias 0, which goes too.
///
/// A near identity, tanh with a small factor, is not exact, and is kept. The function is
/// unchanged everywhere.
///
/// # Example
///
/// ```
/// use fastwsp::know::shrink::drop_identity_layers;
/// use fastwsp::make::build::xor;
/// use fastwsp::make::grow::add_identity_layer;
///
/// let deeper = add_identity_layer(&add_identity_layer(&xor()?, "L1", false)?, "L2", true)?;
/// assert_eq!(deeper.widths(), [2, 2, 2, 1, 2, 1]);
/// assert_eq!(drop_identity_layers(&deeper)?, xor()?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn drop_identity_layers(net: &Network<Rational>) -> Result<Network<Rational>, Error> {
    let mut out = net.clone();
    while let Some(next) = drop_one_identity(&out)? {
        out = next;
    }
    Ok(out)
}

/// Removes the hidden relu units that are dead on the box: their interval upper bound is at most
/// 0, so they output 0 everywhere on it. The function is unchanged on the box, and no claim is
/// made off it. Refused as the bounds are refused.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::forward;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::text::parse;
/// use fastwsp::know::shrink::drop_dead;
///
/// let r = Rational::integer;
/// // relu(x) + relu(−x) = |x|; on x ∈ [0, 5] the second unit is dead.
/// let net = parse("arch 1-2-1 relu linear\nL1.W[:, :] = [1, -1]\nL2.W[:, :] = [1, 1]")?;
/// let small = drop_dead(&net, &[(r(0), r(5))])?;
/// assert_eq!(small.widths(), [1, 1, 1]);
/// assert_eq!(forward(&small, &[r(4)])?, forward(&net, &[r(4)])?);
/// // No claim off the box.
/// assert_ne!(forward(&small, &[r(-2)])?, forward(&net, &[r(-2)])?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn drop_dead(net: &Network<Rational>, domain: &[Range]) -> Result<Network<Rational>, Error> {
    let status = unit_status(net, domain)?;
    let mut out = net.clone();
    for i in (0..net.layers().len() - 1).rev() {
        let Some(units) = &status[i] else { continue };
        let gone: Vec<usize> = units
            .iter()
            .enumerate()
            .filter(|(_, s)| **s == Status::Dead)
            .map(|(r, _)| r)
            .collect();
        let gone = keep_one(gone, units.len());
        if !gone.is_empty() {
            out = without_units(&out, i, &gone)?;
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::edit::apply;
    use crate::ground::net::forward;
    use crate::ground::text::parse;
    use crate::law::count::{params, Layout};
    use crate::make::build::compile_rules;
    use crate::make::data::from_rule;
    use crate::make::grow::{
        add_identity_layer, add_near_identity_layer, add_silent_input, add_silent_unit, split_unit,
    };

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

    fn v(xs: &[(i128, i128)]) -> Vec<Rational> {
        xs.iter().map(|&(n, d)| q(n, d)).collect()
    }

    fn n0() -> Network<Rational> {
        parse(N0).unwrap()
    }

    fn d5() -> Network<Rational> {
        let t = from_rule("D5", None).unwrap();
        let domain: Vec<Vec<Rational>> = vec![(0..8).map(Rational::integer).collect(); 3];
        compile_rules(&t.rules, t.default.unwrap(), 3, &domain, Layout::Weighted).unwrap()
    }

    fn points() -> Vec<Vec<Rational>> {
        let mut out = vec![vec![]];
        for _ in 0..3 {
            out = out
                .into_iter()
                .flat_map(|p| {
                    (-2..=2).map(move |x| [p.clone(), vec![Rational::integer(x)]].concat())
                })
                .collect();
        }
        out
    }

    fn same(a: &Network<Rational>, b: &Network<Rational>) -> bool {
        points()
            .iter()
            .all(|x| forward(a, x).unwrap() == forward(b, x).unwrap())
    }

    fn widths(n: &Network<Rational>) -> Vec<usize> {
        n.widths()
    }

    fn cube(lo: i128, hi: i128) -> Vec<Range> {
        vec![(Rational::integer(lo), Rational::integer(hi)); 3]
    }

    #[test]
    fn unheard_units_go() {
        let n0 = n0();
        let silent = |n: &Network<Rational>, l: &str, w: &[(i128, i128)], b: (i128, i128)| {
            add_silent_unit(n, l, &v(w), &q(b.0, b.1)).unwrap()
        };
        assert_eq!(
            drop_unheard(&silent(&n0, "L1", &[(1, 1), (-2, 1), (3, 1)], (-3, 1))).unwrap(),
            n0
        );
        let d5 = d5();
        assert_eq!(
            drop_unheard(&silent(
                &d5,
                "L2",
                &[(1, 1), (-2, 1), (3, 1), (0, 1), (-1, 1), (2, 1)],
                (-3, 1)
            ))
            .unwrap(),
            d5
        );
        let chain = silent(
            &silent(&n0, "L2", &[(0, 1); 4], (1, 1)),
            "L1",
            &[(1, 1); 3],
            (0, 1),
        );
        let chain = apply(&chain, "L2.W[4, 4] = 5").unwrap();
        assert_eq!(drop_unheard(&chain).unwrap(), n0);
        assert_eq!(drop_unheard(&n0).unwrap(), n0);
        let mute = apply(&n0, "L3.W[:, :] *= 0").unwrap();
        let shrunk = drop_unheard(&mute).unwrap();
        assert_eq!(widths(&shrunk), [3, 4, 1, 2]);
        assert!(same(&shrunk, &mute));
    }

    #[test]
    fn a_split_network_has_a_canonical_form_once_merged() {
        // The canonical form refuses a layer with one unit twice; merged, every copy has one form.
        use crate::law::sym::{canonical, permute};
        let split = split_unit(&n0(), "L1", 2).unwrap();
        let copy = permute(&split, "L2", &[3, 1, 0, 2]).unwrap();
        for net in [&split, &copy] {
            assert_eq!(canonical(net).unwrap_err().name(), "OutsideDomain");
        }
        let merged = merge_duplicates(&split).unwrap();
        assert_eq!(merged, n0());
        assert_eq!(
            canonical(&merge_duplicates(&copy).unwrap()).unwrap(),
            canonical(&merged).unwrap()
        );
    }

    #[test]
    fn proportional_duplicates_merge() {
        let n0 = n0();
        assert_eq!(
            merge_duplicates(&split_unit(&n0, "L2", 2).unwrap()).unwrap(),
            n0
        );
        let d5 = d5();
        assert_eq!(
            merge_duplicates(&split_unit(&d5, "L2", 1).unwrap()).unwrap(),
            d5
        );
        let twice = add_silent_unit(&n0, "L1", &v(&[(-3, 1), (2, 1), (1, 2)]), &q(-2, 1)).unwrap();
        let twice = apply(&twice, "L2.W[:, 4] = [1, -2, 1/2, 3]").unwrap();
        let merged = merge_duplicates(&twice).unwrap();
        assert_eq!(widths(&merged), [3, 4, 4, 2]);
        assert_eq!(
            merged
                .weights_of(Some("L2"))
                .unwrap()
                .iter()
                .skip(1)
                .step_by(4)
                .take(4)
                .copied()
                .collect::<Vec<_>>(),
            v(&[(1, 1), (-5, 2), (5, 4), (13, 2)])
        );
        assert!(same(&merged, &twice));
        let minus = add_silent_unit(&n0, "L1", &v(&[(3, 1), (-2, 1), (-1, 2)]), &q(2, 1)).unwrap();
        assert_eq!(widths(&merge_duplicates(&minus).unwrap()), [3, 5, 4, 2]);
        let t0 = parse(&N0.replace("relu relu", "tanh tanh")).unwrap();
        let flipped =
            add_silent_unit(&t0, "L1", &v(&[(-1, 2), (-2, 1), (1, 1)]), &q(-1, 4)).unwrap();
        let flipped = apply(&flipped, "L2.W[:, 4] = [1, 1, -1, 2]").unwrap();
        let merged = merge_duplicates(&flipped).unwrap();
        assert_eq!(widths(&merged), [3, 4, 4, 2]);
        assert_eq!(
            merged
                .weights_of(Some("L2"))
                .unwrap()
                .iter()
                .skip(2)
                .step_by(4)
                .take(4)
                .copied()
                .collect::<Vec<_>>(),
            v(&[(-1, 2), (-7, 4), (-1, 1), (-1, 1)])
        );
        let doubled = add_silent_unit(&t0, "L1", &v(&[(1, 1), (4, 1), (-2, 1)]), &q(1, 2)).unwrap();
        assert_eq!(widths(&merge_duplicates(&doubled).unwrap()), [3, 5, 4, 2]);
    }

    #[test]
    fn identity_layers_go() {
        let n0 = n0();
        for after in ["L1", "L2"] {
            assert_eq!(
                drop_identity_layers(&add_identity_layer(&n0, after, false).unwrap()).unwrap(),
                n0
            );
        }
        assert_eq!(
            drop_identity_layers(&add_identity_layer(&n0, "L1", true).unwrap()).unwrap(),
            n0
        );
        let line = parse("arch 1-1 linear\nL1.W[0, 0] = 1").unwrap();
        assert_eq!(
            drop_identity_layers(&add_identity_layer(&line, "L1", true).unwrap()).unwrap(),
            line
        );
        let two = add_identity_layer(&add_identity_layer(&n0, "L1", false).unwrap(), "L2", false)
            .unwrap();
        assert_eq!(drop_identity_layers(&two).unwrap(), n0);
        let clipped = parse("arch 1-1-1 linear relu\nL1.W[0, 0] = 1\nL2.W[0, 0] = 1").unwrap();
        assert_eq!(widths(&drop_identity_layers(&clipped).unwrap()), [1, 1, 1]);
        let near = add_near_identity_layer(&n0, "L2", &q(1, 100)).unwrap();
        assert_eq!(
            widths(&drop_identity_layers(&near).unwrap()),
            [3, 4, 4, 4, 2]
        );
    }

    #[test]
    fn dead_units_go_on_their_box_only() {
        let n0 = n0();
        let dead = add_silent_unit(&n0, "L1", &v(&[(1, 1), (1, 1), (1, 1)]), &q(-7, 1)).unwrap();
        let dead = apply(&dead, "L2.W[:, 4] = [9, -9, 9, -9]").unwrap();
        let shrunk = drop_dead(&dead, &cube(-2, 2)).unwrap();
        assert_eq!(shrunk, n0);
        assert!(same(&shrunk, &dead));
        assert_eq!(
            widths(&drop_dead(&dead, &cube(-2, 3)).unwrap()),
            [3, 5, 4, 2]
        );
        let edge = add_silent_unit(&n0, "L1", &v(&[(1, 1), (1, 1), (1, 1)]), &q(-6, 1)).unwrap();
        assert_eq!(
            unit_status(&edge, &cube(-2, 2)).unwrap()[0]
                .as_ref()
                .unwrap()[4],
            Status::Dead
        );
        assert!(drop_dead(&n0, &cube(-2, 2)[..2]).is_err());
        assert!(drop_dead(&n0, &cube(2, -2)).is_err());
    }

    #[test]
    fn shrinking_a_grown_network_never_adds_a_weight() {
        let n0 = n0();
        let count = |n: &Network<Rational>| {
            params(&n.widths().iter().map(|&w| w as u64).collect::<Vec<_>>()).unwrap()
        };
        type Shrink = fn(&Network<Rational>) -> Result<Network<Rational>, Error>;
        let moves: [(Network<Rational>, Shrink); 4] = [
            (
                add_silent_unit(&n0, "L1", &v(&[(1, 1), (-2, 1), (3, 1)]), &q(-3, 1)).unwrap(),
                drop_unheard,
            ),
            (split_unit(&n0, "L1", 1).unwrap(), merge_duplicates),
            (
                add_identity_layer(&n0, "L2", false).unwrap(),
                drop_identity_layers,
            ),
            (
                add_identity_layer(&n0, "L1", true).unwrap(),
                drop_identity_layers,
            ),
        ];
        for (grown, shrink) in moves {
            let s = shrink(&grown).unwrap();
            assert!(count(&s) <= count(&grown));
            assert!(same(&s, &grown));
            assert_eq!(s, n0);
        }
    }

    fn refused<T: std::fmt::Debug>(r: Result<T, Error>) -> String {
        match r {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, "an unheard input");
                reason
            }
            other => panic!("expected OutsideDomain, got {other:?}"),
        }
    }

    #[test]
    fn an_unheard_input_goes_and_the_later_ones_move_down() {
        let n0 = n0();
        // Growth appends a silent input; dropping it gives N0 back, weight for weight and name
        // for name.
        let grown = add_silent_input(&n0).unwrap();
        assert_eq!(drop_unheard_input(&grown, 3).unwrap(), n0);
        let mid = parse(
            "arch 3-2-1 relu linear\nL1.W[:, :] = [1, 0, 2, -1, 0, 3]\nL1.b[:] = [1, 0]\n\
             L2.W[:, :] = [1, 1]",
        )
        .unwrap();
        let less = drop_unheard_input(&mid, 1).unwrap();
        assert_eq!(
            less,
            parse(
                "arch 2-2-1 relu linear\nL1.W[:, :] = [1, 2, -1, 3]\nL1.b[:] = [1, 0]\n\
                 L2.W[:, :] = [1, 1]"
            )
            .unwrap()
        );
        // The function on the remaining inputs is unchanged, whatever the dropped input holds.
        for x in points() {
            assert_eq!(
                forward(&mid, &x).unwrap(),
                forward(&less, &[x[0], x[2]]).unwrap()
            );
        }
    }

    #[test]
    fn what_dropping_an_input_refuses() {
        let n0 = n0();
        assert_eq!(
            refused(drop_unheard_input(&n0, 3)),
            "the network reads 3 inputs; there is no input 3"
        );
        assert_eq!(
            refused(drop_unheard_input(&n0, 1)),
            "unit 0 of L1 listens to input 1"
        );
        let late = parse("arch 2-2-1 relu linear\nL1.W[:, :] = [1, 0, 0, 5]").unwrap();
        assert_eq!(
            refused(drop_unheard_input(&late, 1)),
            "unit 1 of L1 listens to input 1"
        );
        let alone = parse("arch 1-1 linear").unwrap();
        assert_eq!(
            refused(drop_unheard_input(&alone, 0)),
            "input 0 is the network's only input, and a network reads at least one"
        );
        assert_eq!(
            refused(drop_unheard_input(&alone, 1)),
            "the network reads 1 input; there is no input 1"
        );
    }
}
