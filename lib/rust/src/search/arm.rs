//! `arm`: no edit; reference repair; placebo; random search under a budget; majority floor; trained arm (optional).
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - ARM-NO-EDIT no edit: [`no_edit`], implemented
//! - ARM-REFERENCE reference repair: [`reference()`], implemented
//! - ARM-PLACEBO placebo: [`placebo`], implemented
//! - ARM-RANDOM-SEARCH random search under a budget: [`random_search`], [`MISSES`], implemented
//! - ARM-MAJORITY majority floor: [`majority`], implemented
//! - ARM-TRAINED trained arm (optional): `trained`, behind the feature `trained`, implemented
//!
//! The arms of NB §12 need no model. Each takes the host and the network it starts from, and
//! returns the host's [`Run`] of it: the host's one reading of the report part.
//!
//! **A random edit of size `k`** picks `k` distinct weights and sets each to another value that
//! already occurs in the network, so it changes exactly `k` weights and uses only the network's
//! own numbers. Weight by weight, it draws the position, by a step of Fisher–Yates from the front
//! over the weights in the one order, and then the value, uniformly among the network's distinct
//! values other than the current one, in ascending order.

use crate::error::amount;
use crate::ground::gate::Candidate;
use crate::ground::net::{Address, Network};
use crate::ground::num::Rational;
use crate::ground::seed::{Seed, Stream};
use crate::measure::oracle::{Host, Run};
use crate::Error;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// One random edit of `size` weights of `net`, drawn from `stream`.
fn random_edit(
    net: &Network<Rational>,
    size: usize,
    stream: &mut Stream,
) -> Result<Network<Rational>, Error> {
    const OP: &str = "a random edit";
    let entries: Vec<(Address, Rational)> = net.entries().map(|(a, v)| (a, *v)).collect();
    if size == 0 || size > entries.len() {
        return Err(refuse(
            OP,
            format!(
                "{} of {}: an edit changes 1 or more",
                amount(size, "weight"),
                entries.len()
            ),
        ));
    }
    let mut values: Vec<Rational> = entries.iter().map(|(_, v)| *v).collect();
    values.sort();
    values.dedup();
    if values.len() < 2 {
        return Err(refuse(OP, "the network has one value, and no other to set"));
    }
    let mut order: Vec<usize> = (0..entries.len()).collect();
    let mut out = net.clone();
    for j in 0..size {
        let r = j + stream.below((order.len() - j) as u64)? as usize;
        order.swap(j, r);
        let (address, current) = &entries[order[j]];
        let others: Vec<&Rational> = values.iter().filter(|v| *v != current).collect();
        let v = *others[stream.below(others.len() as u64)? as usize];
        out.set(address, v)?;
    }
    Ok(out)
}

/// The arm that leaves the network as it is: recovery 0 by definition.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::Mode;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::make::data::{from_rule, split};
/// use fastwsp::make::fault::{plant, Fault};
/// use fastwsp::measure::oracle::{Budget, Host};
/// use fastwsp::measure::stat::gains;
/// use fastwsp::search::arm::no_edit;
///
/// let d7 = from_rule("D7", None)?;
/// let mut host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(5), None, Mode::Exact, None, None)?;
/// let start = plant(&d7.reference, Fault::HotUnit { unit: 1 })?;
/// let run = no_edit(&mut host, &start)?;
/// assert_eq!((run.r#final == start, run.calls), (true, 0));
/// assert_eq!(gains(&[run])?.recovery, Some(Rational::ZERO));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn no_edit(host: &mut Host, start: &Network<Rational>) -> Result<Run, Error> {
    host.record(start, start, start, None)
}

/// The reference repair: the difference to the healthy network applied, which leaves the
/// healthy network itself (NB §10.4). The ceiling of a repair.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::Mode;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::make::data::{from_rule, split};
/// use fastwsp::make::fault::{plant, Fault};
/// use fastwsp::measure::oracle::{Budget, Host};
/// use fastwsp::measure::stat::gains;
/// use fastwsp::search::arm::reference;
///
/// let d7 = from_rule("D7", None)?;
/// let mut host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(5), None, Mode::Exact, None, None)?;
/// let start = plant(&d7.reference, Fault::HotUnit { unit: 1 })?;
/// let run = reference(&mut host, &start, &d7.reference)?;
/// // The healthy network itself: the ceiling of a repair.
/// assert_eq!(run.r#final, d7.reference);
/// assert_eq!(gains(&[run])?.recovery, Some(Rational::ONE));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn reference(
    host: &mut Host,
    start: &Network<Rational>,
    healthy: &Network<Rational>,
) -> Result<Run, Error> {
    if !start.same_shape(healthy) {
        return Err(refuse(
            "the reference repair",
            "the healthy network has another shape",
        ));
    }
    host.record(start, healthy, healthy, None)
}

/// The placebo: one random edit of `size` weights, drawn from the stream `arm.placebo` of `seed`,
/// and left in place whatever it scores. It costs no call.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::Mode;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::law::count::edit_size;
/// use fastwsp::make::data::{from_rule, split};
/// use fastwsp::make::fault::{plant, Fault};
/// use fastwsp::measure::oracle::{Budget, Host};
/// use fastwsp::search::arm::placebo;
///
/// let d7 = from_rule("D7", None)?;
/// let mut host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(5), None, Mode::Exact, None, None)?;
/// let start = plant(&d7.reference, Fault::HotUnit { unit: 1 })?;
/// let run = placebo(&mut host, &start, 3, Seed(1))?;
/// // One random edit of 3 weights, left in place whatever it scores, for no call.
/// assert!(edit_size(&run.start, &run.r#final)? <= 3);
/// assert_eq!(run.calls, 0);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn placebo(
    host: &mut Host,
    start: &Network<Rational>,
    size: usize,
    seed: Seed,
) -> Result<Run, Error> {
    let edit = random_edit(start, size, &mut seed.stream("arm.placebo"))?;
    host.record(start, &edit, &edit, None)
}

/// The most random edits that may fail the gates in a row before the search gives up.
pub const MISSES: u32 = 1000;

/// Random search under the host's budget (NB §12.1). The start is scored once; each call left is
/// spent on a random edit of `size` weights of the start, drawn from the stream `arm.search` of
/// `seed`. An edit replaces the best only when it scores strictly higher. The best is proposed,
/// and the host keeps it only when the select part does not object.
///
/// An edit that fails the gates costs nothing and another is drawn; after [`MISSES`] in a row the
/// search is refused. A start that fails the gates is refused.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::Mode;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::make::data::{from_rule, split};
/// use fastwsp::make::fault::{plant, Fault};
/// use fastwsp::measure::oracle::{Budget, Host};
/// use fastwsp::search::arm::random_search;
///
/// let d7 = from_rule("D7", None)?;
/// let mut host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(5), None, Mode::Exact, None, None)?;
/// let start = plant(&d7.reference, Fault::HotUnit { unit: 1 })?;
/// let run = random_search(&mut host, &start, 2, Seed(1))?;
/// assert!(run.calls <= 5);
/// let (first, best) = run.seen.expect("the start is scored");
/// assert!(best >= first); // an edit replaces the best only when it scores higher
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn random_search(
    host: &mut Host,
    start: &Network<Rational>,
    size: usize,
    seed: Seed,
) -> Result<Run, Error> {
    const OP: &str = "random search";
    if host.remaining() == 0 {
        return host.record(start, start, start, None);
    }
    let mut stream = seed.stream("arm.search");
    let mut aim = host.aim();
    let (Some(first), _) = aim.evaluate(&Candidate::from(start))? else {
        return Err(refuse(OP, "the start fails the gates"));
    };
    let (mut best, mut top, mut misses) = (start.clone(), first, 0);
    while aim.remaining() > 0 {
        let edit = random_edit(start, size, &mut stream)?;
        match aim.evaluate(&Candidate::from(&edit))? {
            (Some(s), _) => {
                misses = 0;
                if s > top {
                    (best, top) = (edit, s);
                }
            }
            (None, _) => {
                misses += 1;
                if misses >= MISSES {
                    return Err(refuse(OP, "every edit fails the gates"));
                }
            }
        }
    }
    let kept = best != *start && host.keeps(&best, start)?;
    let r#final = if kept { best.clone() } else { start.clone() };
    host.record(start, &best, &r#final, Some((first, top)))
}

/// The majority floor: the network of the start's shape whose weights are all zero but the
/// output bias of the aim part's commonest class, which is 1. It answers that class everywhere
/// and costs no call. Refused on a curve, which has no classes.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::{decide, Mode};
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::make::data::{from_rule, split};
/// use fastwsp::measure::oracle::{Budget, Host};
/// use fastwsp::search::arm::majority;
///
/// let d7 = from_rule("D7", None)?;
/// let mut host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(5), None, Mode::Exact, None, None)?;
/// let run = majority(&mut host, &d7.reference)?;
/// // One class everywhere, for no call.
/// let r = Rational::integer;
/// let class = decide(&run.r#final, &[r(0), r(0)])?;
/// assert_eq!(decide(&run.r#final, &[r(9), r(4)])?, class);
/// assert_eq!(run.calls, 0);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn majority(host: &mut Host, start: &Network<Rational>) -> Result<Run, Error> {
    let class = host
        .commonest()
        .ok_or_else(|| refuse("the majority floor", "a curve has no classes"))?;
    let mut floor = start.zeros_like();
    let last = floor.layers().last().map(|l| l.name().to_string());
    let address = Address {
        layer: last.ok_or_else(|| refuse("the majority floor", "the network has no layers"))?,
        place: crate::ground::net::Place::B { row: class },
    };
    floor.set(&address, Rational::ONE)?;
    host.record(start, &floor, &floor, None)
}

/// One layer's weights in `f64`, row by row, its biases and its activation.
#[cfg(feature = "trained")]
struct Fit {
    w: Vec<f64>,
    b: Vec<f64>,
    rows: usize,
    cols: usize,
    act: crate::ground::net::Act,
}

#[cfg(feature = "trained")]
fn act_f64(act: crate::ground::net::Act, z: f64) -> f64 {
    use crate::ground::net::Act;
    use crate::ground::num::{Float, Scalar};
    match act {
        Act::Relu => z.max(0.0),
        Act::Linear => z,
        Act::Tanh => Float(z).tanh().map_or(z, |t| t.0),
    }
}

#[cfg(feature = "trained")]
fn slope_f64(act: crate::ground::net::Act, z: f64, a: f64) -> f64 {
    use crate::ground::net::Act;
    match act {
        Act::Relu => {
            if z > 0.0 {
                1.0
            } else {
                0.0
            }
        }
        Act::Linear => 1.0,
        Act::Tanh => 1.0 - a * a,
    }
}

/// The trained arm (NB §14.1): the start's architecture fitted by gradient descent on `labels`
/// points of the aim part with their answers. It answers what the result costs in labels, and
/// spends no call.
/// - The points are drawn without replacement from the stream `arm.trained` of `seed`, by
///   Fisher–Yates steps from the front. The weights start uniform in `±1/√fan_in` from the same
///   stream, row by row and layer by layer, and the biases at 0. Only the architecture of
///   `start` is used: a start with every weight 0 could not break its own symmetry.
/// - Each of `steps` steps is one full-batch step of size `rate` on the mean squared error to
///   the answer: one-hot for classes, the value for a curve. Only `+ − × ÷ √` and the crate's own
///   tanh are used, so the steps give the same bits on every platform.
/// - The fitted weights are rounded to 4 decimals and become exact.
///
/// Refused for 0 labels or more than the aim part holds, and for an output width the table does
/// not have.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::Mode;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::seed::Seed;
/// use fastwsp::make::data::{from_rule, split};
/// use fastwsp::measure::oracle::{Budget, Host};
/// use fastwsp::search::arm::trained;
///
/// let d7 = from_rule("D7", None)?;
/// let mut host = Host::new(&d7, split(&d7, Seed(1), 5)?, Budget(5), None, Mode::Exact, None, None)?;
/// // The start's architecture fitted on 20 labelled points: 10 steps at rate 1/10.
/// let run = trained(&mut host, &d7.reference, 20, 10, &Rational::new(1, 10)?, Seed(1))?;
/// assert_eq!(run.r#final.widths(), d7.reference.widths());
/// assert_eq!(run.calls, 0); // it pays in labels, not calls
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[cfg(feature = "trained")]
pub fn trained(
    host: &mut Host,
    start: &Network<Rational>,
    labels: usize,
    steps: u32,
    rate: &Rational,
    seed: Seed,
) -> Result<Run, Error> {
    use crate::ground::net::Layer;
    use crate::make::data::Points;
    const OP: &str = "the trained arm";
    let widths = start.widths();
    let outputs = *widths.last().unwrap_or(&0);
    let data: Vec<(Vec<f64>, Vec<f64>)> = match host.aim_points() {
        Points::Classes(p) => p
            .iter()
            .map(|(x, c)| {
                let t = (0..outputs)
                    .map(|k| if k == *c { 1.0 } else { 0.0 })
                    .collect();
                (x.iter().map(Rational::to_f64).collect(), t)
            })
            .collect(),
        Points::Values(p) => p
            .iter()
            .map(|(x, y)| (x.iter().map(Rational::to_f64).collect(), vec![y.to_f64()]))
            .collect(),
    };
    let fits = match host.aim_points() {
        Points::Classes(p) => p.iter().all(|(_, c)| *c < outputs),
        Points::Values(_) => outputs == 1,
    };
    if !fits || data.iter().any(|(x, _)| x.len() != widths[0]) {
        return Err(refuse(OP, "the network's widths do not fit the table"));
    }
    if labels == 0 || labels > data.len() {
        return Err(refuse(
            OP,
            format!(
                "{} of an aim part of {}",
                amount(labels, "label"),
                data.len()
            ),
        ));
    }
    let mut stream = seed.stream("arm.trained");
    let mut order: Vec<usize> = (0..data.len()).collect();
    for j in 0..labels {
        let r = j + stream.below((order.len() - j) as u64)? as usize;
        order.swap(j, r);
    }
    let batch: Vec<&(Vec<f64>, Vec<f64>)> = order[..labels].iter().map(|&i| &data[i]).collect();
    let mut fit: Vec<Fit> = Vec::new();
    for l in start.layers() {
        let s = 1.0 / (l.cols() as f64).sqrt();
        let w = (0..l.rows() * l.cols())
            .map(|_| (2.0 * stream.unit() - 1.0) * s)
            .collect();
        fit.push(Fit {
            w,
            b: vec![0.0; l.rows()],
            rows: l.rows(),
            cols: l.cols(),
            act: l.act(),
        });
    }
    let (eta, n) = (rate.to_f64(), labels as f64);
    for _ in 0..steps {
        let mut gw: Vec<Vec<f64>> = fit.iter().map(|f| vec![0.0; f.w.len()]).collect();
        let mut gb: Vec<Vec<f64>> = fit.iter().map(|f| vec![0.0; f.b.len()]).collect();
        for (x, t) in &batch {
            // Forward, keeping each layer's input, pre-activation and output.
            let mut h = vec![x.clone()];
            let mut zs = Vec::with_capacity(fit.len());
            for f in &fit {
                let input = h.last().map(Vec::as_slice).unwrap_or_default();
                let z: Vec<f64> = (0..f.rows)
                    .map(|r| {
                        f.b[r]
                            + (0..f.cols)
                                .map(|c| f.w[r * f.cols + c] * input[c])
                                .sum::<f64>()
                    })
                    .collect();
                h.push(z.iter().map(|v| act_f64(f.act, *v)).collect());
                zs.push(z);
            }
            // Backward: d(loss)/d(output) is (y − t)/N for the loss Σ ‖y − t‖² / 2N.
            let y = h.last().map(Vec::as_slice).unwrap_or_default();
            let mut delta: Vec<f64> = y.iter().zip(t).map(|(a, b)| (a - b) / n).collect();
            for (k, f) in fit.iter().enumerate().rev() {
                let d: Vec<f64> = (0..f.rows)
                    .map(|r| delta[r] * slope_f64(f.act, zs[k][r], h[k + 1][r]))
                    .collect();
                for r in 0..f.rows {
                    gb[k][r] += d[r];
                    for c in 0..f.cols {
                        gw[k][r * f.cols + c] += d[r] * h[k][c];
                    }
                }
                delta = (0..f.cols)
                    .map(|c| (0..f.rows).map(|r| f.w[r * f.cols + c] * d[r]).sum())
                    .collect();
            }
        }
        for (k, f) in fit.iter_mut().enumerate() {
            for (w, g) in f.w.iter_mut().zip(&gw[k]) {
                *w -= eta * g;
            }
            for (b, g) in f.b.iter_mut().zip(&gb[k]) {
                *b -= eta * g;
            }
        }
    }
    let exact = |v: f64| -> Result<Rational, Error> {
        let k = (v * 10_000.0).round();
        if !k.is_finite() || k.abs() > 1e30 {
            return Err(refuse(OP, "the fit diverged"));
        }
        Rational::new(k as i128, 10_000)
    };
    let mut layers = Vec::with_capacity(fit.len());
    for (f, l) in fit.iter().zip(start.layers()) {
        let w = f.w.iter().map(|v| exact(*v)).collect::<Result<_, _>>()?;
        let b = f.b.iter().map(|v| exact(*v)).collect::<Result<_, _>>()?;
        layers.push(Layer::new(l.name(), f.rows, f.cols, w, b, f.act)?);
    }
    let net = Network::new(layers)?;
    host.record(start, &net, &net, None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::net::{decide, Mode};
    use crate::law::count::edit_size;
    use crate::make::data::{from_rule, split, Table, MINIMUM};
    use crate::make::fault::{plant, Fault};
    use crate::measure::oracle::{Batch, Budget};
    use crate::measure::stat::gains;

    const SEED: Seed = Seed(20_261_204);

    fn d5() -> (Table, crate::make::data::Split) {
        let t = from_rule("D5", None).unwrap();
        let parts = split(&t, SEED, MINIMUM).unwrap();
        (t, parts)
    }

    fn host(t: &Table, parts: &crate::make::data::Split, budget: u32, seed: u64) -> Host {
        Host::new(
            t,
            parts.clone(),
            Budget(budget),
            Some(Batch::new(64).unwrap()),
            Mode::Float,
            Some(Seed(seed)),
            None,
        )
        .unwrap()
    }

    fn faults(d5: &Network<Rational>) -> Vec<(Network<Rational>, usize)> {
        vec![
            (plant(d5, Fault::HotUnit { unit: 3 }).unwrap(), 2),
            (plant(d5, Fault::OutputBias { row: 0 }).unwrap(), 1),
            (
                plant(d5, Fault::SwappedOutputs { rows: (1, 2) }).unwrap(),
                6,
            ),
            (
                plant(d5, Fault::MirroredInputs { columns: (0, 2) }).unwrap(),
                8,
            ),
        ]
    }

    #[test]
    fn a_random_edit_changes_exactly_its_size_with_the_networks_own_values() {
        let (t, _) = d5();
        let values: Vec<Rational> = t.reference.weights();
        for size in [1, 2, 6, 8, 57] {
            for s in 0..50 {
                let e =
                    random_edit(&t.reference, size, &mut Seed(s).stream("arm.placebo")).unwrap();
                assert_eq!(edit_size(&e, &t.reference).unwrap(), size);
                assert!(e.weights().iter().all(|v| values.contains(v)));
            }
        }
        assert!(random_edit(&t.reference, 58, &mut Seed(0).stream("x")).is_err());
        assert!(random_edit(&t.reference, 0, &mut Seed(0).stream("x")).is_err());
        let a = random_edit(&t.reference, 3, &mut Seed(9).stream("arm.placebo")).unwrap();
        let b = random_edit(&t.reference, 3, &mut Seed(9).stream("arm.placebo")).unwrap();
        assert_eq!(a, b);
    }

    #[test]
    fn no_edit_reference_and_majority() {
        let (t, parts) = d5();
        let d5 = &t.reference;
        for (f, _) in faults(d5) {
            let g = gains(&[no_edit(&mut host(&t, &parts, 0, 0), &f).unwrap()]).unwrap();
            assert_eq!(
                (g.recovery, g.full, g.seen),
                (Some(Rational::ZERO), 0, None)
            );
            let run = reference(&mut host(&t, &parts, 0, 0), &f, d5).unwrap();
            assert_eq!(
                (
                    gains(std::slice::from_ref(&run)).unwrap().recovery,
                    run.r#final == *d5
                ),
                (Some(Rational::ONE), true)
            );
        }
        let run = majority(&mut host(&t, &parts, 0, 0), d5).unwrap();
        let crate::make::data::Points::Classes(points) = &t.points else {
            panic!("classes")
        };
        let crate::make::data::Points::Classes(aim) = &parts.aim else {
            panic!("classes")
        };
        let count = |c: usize| aim.iter().filter(|(_, y)| *y == c).count();
        let c = (0..3)
            .max_by_key(|&c| (count(c), std::cmp::Reverse(c)))
            .unwrap();
        assert!(points
            .iter()
            .all(|(x, _)| decide(&run.r#final, x).unwrap() == c));
        assert_eq!(run.calls, 0);
        // The report part is read once, by the record.
        let mut h = host(&t, &parts, 0, 0);
        no_edit(&mut h, d5).unwrap();
        assert_eq!(h.report(d5).unwrap_err(), Error::ReportRead);
    }

    #[test]
    fn the_draw_order_is_pinned_by_vectors() {
        let (t, parts) = d5();
        let d5 = &t.reference;
        let q = |n, d| Rational::new(n, d).unwrap();
        let hot = plant(d5, Fault::HotUnit { unit: 3 }).unwrap();
        let mut h = Host::new(&t, parts.clone(), Budget(0), None, Mode::Exact, None, None).unwrap();
        let run = placebo(&mut h, &hot, 2, Seed(0)).unwrap();
        let edited = crate::ground::edit::apply(&hot, "L1.b[2] = -20\nL2.W[0, 4] = 4").unwrap();
        assert_eq!((run.r#final == edited, run.reported), (true, q(22, 65)));
        assert_eq!(gains(&[run]).unwrap().recovery, Some(q(-17, 69)));
        let run = random_search(&mut host(&t, &parts, 10, 0), &hot, 2, Seed(0)).unwrap();
        assert_eq!(run.seen, Some((q(31, 64), q(1, 2))));
        assert_eq!(
            (run.aim, run.held_out),
            ((q(109, 255), q(9, 17)), (q(61, 130), q(31, 65)))
        );
        assert_eq!((run.reported, run.r#final == run.best), (q(31, 65), true));
        let g = gains(&[run]).unwrap();
        assert_eq!(
            (g.seen, g.r#true, g.recovery),
            (Some(q(1, 64)), q(26, 255), Some(q(1, 69)))
        );
        let run = majority(&mut host(&t, &parts, 0, 0), &hot).unwrap();
        assert_eq!(
            (run.reported, run.aim),
            (q(7, 13), (q(109, 255), q(137, 255)))
        );
    }

    #[test]
    fn random_search_spends_its_budget_and_leaves_the_healthy_network() {
        let (t, parts) = d5();
        let d5 = &t.reference;
        for (f, k) in faults(d5) {
            for b in [1, 5, 10] {
                let run = random_search(&mut host(&t, &parts, b, 3), &f, k, Seed(3)).unwrap();
                assert_eq!(run.calls, b);
                assert!(run.r#final == f || run.r#final == run.best);
            }
        }
        for i in 0..5 {
            let run = random_search(&mut host(&t, &parts, 50, i), d5, 2, Seed(i)).unwrap();
            assert_eq!(
                (run.r#final == *d5, run.reported, run.calls),
                (true, Rational::ONE, 50)
            );
        }
        let a = random_search(&mut host(&t, &parts, 25, 4), &faults(d5)[0].0, 2, Seed(4)).unwrap();
        let b = random_search(&mut host(&t, &parts, 25, 4), &faults(d5)[0].0, 2, Seed(4)).unwrap();
        assert_eq!(a, b);
        let run = random_search(&mut host(&t, &parts, 0, 4), d5, 2, Seed(4)).unwrap();
        assert_eq!((run.calls, run.seen), (0, None));
    }

    #[cfg(feature = "trained")]
    #[test]
    fn the_trained_arm_pays_in_labels() {
        let (t, parts) = d5();
        let tenth = Rational::new(1, 10).unwrap();
        let run = |labels: usize, seed: u64| {
            let mut h = host(&t, &parts, 0, 0);
            trained(&mut h, &t.reference, labels, 300, &tenth, Seed(seed))
        };
        let (a, b) = (run(64, 0).unwrap(), run(64, 0).unwrap());
        assert_eq!(
            (a.reported, a.aim.1),
            (
                Rational::new(107, 130).unwrap(),
                Rational::new(43, 51).unwrap()
            )
        );
        assert_eq!(a, b);
        assert_eq!(a.calls, 0);
        assert!(run(0, 0).is_err());
        assert!(run(256, 0).is_err());
    }

    fn refused<T: std::fmt::Debug>(result: Result<T, Error>, op: &str, why: &str) {
        match result {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!((operation, reason.as_str()), (op, why));
            }
            other => panic!("{op}: expected the refusal {why:?}, got {other:?}"),
        }
    }

    #[test]
    fn an_edit_needs_a_second_value_and_a_reference_needs_the_starts_shape() {
        let (t, parts) = d5();
        let zero = t.reference.zeros_like();
        let one_value = "the network has one value, and no other to set";
        refused(
            random_edit(&zero, 1, &mut Seed(0).stream("arm.placebo")),
            "a random edit",
            one_value,
        );
        refused(
            placebo(&mut host(&t, &parts, 0, 0), &zero, 1, Seed(0)),
            "a random edit",
            one_value,
        );
        let d7 = from_rule("D7", None).unwrap().reference;
        refused(
            reference(&mut host(&t, &parts, 0, 0), &t.reference, &d7),
            "the reference repair",
            "the healthy network has another shape",
        );
    }

    #[test]
    fn a_start_that_fails_the_gates_is_refused_and_spends_no_call() {
        let (t, parts) = d5();
        let mut start = t.reference.clone();
        let (address, _) = start.entries().next().unwrap();
        start.set(&address, Rational::integer(2_000_000)).unwrap();
        let mut h = host(&t, &parts, 10, 0);
        refused(
            random_search(&mut h, &start, 1, Seed(0)),
            "random search",
            "the start fails the gates",
        );
        assert_eq!(h.calls(), 0);
    }

    #[cfg(feature = "trained")]
    #[test]
    fn the_trained_arm_fits_a_curve_and_tanh_and_refuses_what_does_not_fit() {
        use crate::ground::net::{Act, Layer};
        let q = |n, d| Rational::new(n, d).unwrap();
        // A curve is scored exactly, so a fit rounded to 4 decimals meets none of its points.
        let t8 = from_rule("D8", Some(SEED)).unwrap();
        let p8 = split(&t8, SEED, MINIMUM).unwrap();
        let curve = |labels: usize| {
            let mut h =
                Host::new(&t8, p8.clone(), Budget(0), None, Mode::Exact, None, None).unwrap();
            trained(&mut h, &t8.reference, labels, 200, &q(1, 10), Seed(0))
        };
        let run = curve(16).unwrap();
        assert_eq!(
            (run.calls, run.aim, run.reported, run.ceiling),
            (
                0,
                (Rational::ONE, Rational::ZERO),
                Rational::ZERO,
                Rational::ONE
            )
        );
        assert!(run.r#final.same_shape(&t8.reference));
        assert_eq!(curve(16).unwrap(), run);
        // The same weights with tanh in every layer.
        let (t, parts) = d5();
        let tanh = Network::new(
            t.reference
                .layers()
                .iter()
                .map(|l| {
                    let w = (0..l.rows())
                        .flat_map(|r| (0..l.cols()).map(move |c| (r, c)))
                        .map(|(r, c)| *l.w(r, c))
                        .collect();
                    let b = (0..l.rows()).map(|r| *l.b(r)).collect();
                    Layer::new(l.name(), l.rows(), l.cols(), w, b, Act::Tanh).unwrap()
                })
                .collect(),
        )
        .unwrap();
        let run = trained(
            &mut host(&t, &parts, 0, 0),
            &tanh,
            64,
            300,
            &q(1, 10),
            Seed(0),
        )
        .unwrap();
        assert_eq!((run.reported, run.aim.1), (q(23, 26), q(46, 51)));
        assert_eq!(
            run.r#final.acts(),
            vec![Act::Tanh; t.reference.layers().len()]
        );
        // A step too large diverges, and the fit is refused rather than rounded.
        refused(
            trained(
                &mut host(&t, &parts, 0, 0),
                &t.reference,
                64,
                300,
                &q(10, 1),
                Seed(0),
            ),
            "the trained arm",
            "the fit diverged",
        );
        // A network that reads other inputs, or gives other outputs, does not fit the table.
        let widths = "the network's widths do not fit the table";
        let d7 = from_rule("D7", None).unwrap().reference;
        refused(
            trained(&mut host(&t, &parts, 0, 0), &d7, 8, 1, &q(1, 10), Seed(0)),
            "the trained arm",
            widths,
        );
        let mut h = Host::new(&t8, p8.clone(), Budget(0), None, Mode::Exact, None, None).unwrap();
        refused(
            trained(&mut h, &t.reference, 8, 1, &q(1, 10), Seed(0)),
            "the trained arm",
            widths,
        );
        refused(curve(0), "the trained arm", "0 labels of an aim part of 32");
    }
}
