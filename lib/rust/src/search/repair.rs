//! `repair`: visible faults by structure; invisible faults by class enumeration; repair guided by a reading.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - REPAIR-VISIBLE visible faults by structure: [`visible`], [`Repair`], [`Move`], implemented
//! - REPAIR-INVISIBLE invisible faults by class enumeration: [`invisible`], [`invisible_candidates`], [`RENAMINGS`], implemented
//! - REPAIR-BY-READING repair guided by a reading: [`from_reading`], implemented
//! - REPAIR-PERCEPTRON the perceptron, as edits from any one-layer linear network: [`perceptron`], [`averaged_perceptron`], [`Learned`], [`Mistake`], implemented
//! - REPAIR-WINNOW Winnow, its weights exact, as a two-output network: [`winnow`], [`Winnow`], implemented
//!
//! Three repairs that need no model. Each takes the faulty network, the specification as a
//! [`RuleList`] and the domain it holds on, and is judged by one rule: **a repair agrees with the
//! specification at every point of the domain**. Each answers:
//! - `Some((net, None))` when the network already agrees: it is returned unchanged, with no move;
//! - `Some((repaired, Some(move)))` when it repairs, with the [`Move`] it made;
//! - `None` when it cannot repair.
//!
//! Two repairs learn from labelled points instead, one mistake at a time: the perceptron, as
//! Collins (2002) gives it, from any one-layer linear network, such as the one naive Bayes
//! compiles; and Winnow, as Littlestone (1988) gives it, on inputs of 0 and 1. Each gives the
//! network it ends with, the edit from where it began, and every mistake it made ([`Learned`]).

use crate::ground::edit::{diff, Edit};
use crate::ground::net::{Act, Layer, Network};
use crate::ground::num::{content, Rational};
use crate::know::read::{by_structure, grade, RuleList};
use crate::law::table::Point;
use crate::make::build::{Comparison, Rule};
use crate::Error;

/// What a repair did.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Move {
    /// The output rows, each with its bias, in a new order: row `r` of the repair is row
    /// `order[r]` of the faulty network.
    Outputs(Vec<usize>),
    /// The first layer's input columns in a new order: column `c` of the repair is column
    /// `order[c]` of the faulty network.
    Inputs(Vec<usize>),
    /// An edit program, one statement a line, as `edit::apply` reads it.
    Program(String),
}

/// The answer of a repair: the network and its move, or `None`.
pub type Repair = Option<(Network<Rational>, Option<Move>)>;

/// The most renamings [`from_reading`] tries of the outputs, and of the inputs: `8!`.
pub const RENAMINGS: u64 = 40_320;

fn full(spec: &RuleList, net: &Network<Rational>, domain: &[Vec<Rational>]) -> Result<bool, Error> {
    Ok(grade(spec, net, domain)?.0 == Rational::ONE)
}

fn rebuilt(
    net: &Network<Rational>,
    at: usize,
    w: Vec<Rational>,
    b: Vec<Rational>,
) -> Result<Network<Rational>, Error> {
    let mut layers = net.layers().to_vec();
    let l = &layers[at];
    layers[at] = Layer::new(l.name(), l.rows(), l.cols(), w, b, l.act())?;
    Network::new(layers)
}

/// The output rows in the order `order`: row `r` is row `order[r]`.
fn reorder_outputs(net: &Network<Rational>, order: &[usize]) -> Result<Network<Rational>, Error> {
    let at = net.layers().len() - 1;
    let l = &net.layers()[at];
    let w = order
        .iter()
        .flat_map(|&o| (0..l.cols()).map(move |c| *l.w(o, c)))
        .collect();
    let b = order.iter().map(|&o| *l.b(o)).collect();
    rebuilt(net, at, w, b)
}

/// The first layer's columns in the order `order`: column `c` is column `order[c]`.
fn reorder_inputs(net: &Network<Rational>, order: &[usize]) -> Result<Network<Rational>, Error> {
    let l = &net.layers()[0];
    let w = (0..l.rows())
        .flat_map(|r| order.iter().map(move |&o| *l.w(r, o)))
        .collect();
    rebuilt(net, 0, w, l.b_all().to_vec())
}

fn transposition(n: usize, i: usize, j: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..n).collect();
    order.swap(i, j);
    order
}

fn pairs(n: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..n).flat_map(move |i| (i + 1..n).map(move |j| (i, j)))
}

/// Every order of `0..n` but the identity, in lexicographic order.
fn orders(n: usize) -> Result<Vec<Vec<usize>>, Error> {
    if (1..=n as u64)
        .try_fold(1u64, |p, k| p.checked_mul(k))
        .is_none_or(|p| p > RENAMINGS)
    {
        return Err(Error::OutsideDomain {
            operation: "a repair by reading",
            reason: format!("{n} outputs or inputs have more than {RENAMINGS} renamings"),
        });
    }
    let mut out = Vec::new();
    let mut p: Vec<usize> = (0..n).collect();
    loop {
        // The next permutation in lexicographic order.
        let Some(i) = (1..n).rev().find(|&i| p[i - 1] < p[i]) else {
            return Ok(out);
        };
        let j = (i..n).rev().find(|&j| p[j] > p[i - 1]).unwrap_or(i);
        p.swap(i - 1, j);
        p[i..].reverse();
        out.push(p.clone());
    }
}

/// The candidates of [`invisible`], in its order, each with its move: every transposition of two
/// output rows, then every transposition of two input columns, `(i, j)` with `i < j`.
pub fn invisible_candidates(
    net: &Network<Rational>,
) -> Result<Vec<(Network<Rational>, Move)>, Error> {
    let w = net.widths();
    let (d, a) = (w[0], w[w.len() - 1]);
    let mut out = Vec::new();
    for (i, j) in pairs(a) {
        let order = transposition(a, i, j);
        out.push((reorder_outputs(net, &order)?, Move::Outputs(order)));
    }
    for (i, j) in pairs(d) {
        let order = transposition(d, i, j);
        out.push((reorder_inputs(net, &order)?, Move::Inputs(order)));
    }
    Ok(out)
}

/// The repair of an invisible fault by enumerating its class: the transpositions of
/// [`invisible_candidates`], `C(a, 2) + C(d, 2)` of them, the first that agrees fully.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::know::read::RuleList;
/// use fastwsp::law::count::Layout;
/// use fastwsp::make::build::compile_rules;
/// use fastwsp::make::fault::{is_invisible, plant, Fault};
/// use fastwsp::search::repair::{invisible, Move};
///
/// let r = Rational::integer;
/// let spec = RuleList::parse("if x0 >= 5: 1\nelif x0 + x1 >= 7: 2\nelse: 0", 2, 3)?;
/// let domain = vec![(0..=9).map(r).collect::<Vec<_>>(); 2];
/// let healthy = compile_rules(spec.rules(), 0, 3, &domain, Layout::Weighted)?;
/// let swapped = plant(&healthy, Fault::SwappedOutputs { rows: (0, 2) })?;
/// assert!(is_invisible(&swapped, &healthy));
/// let (repaired, change) = invisible(&swapped, &spec, &domain)?.expect("a repair");
/// assert_eq!(repaired, healthy);
/// assert_eq!(change, Some(Move::Outputs(vec![2, 1, 0])));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn invisible(
    net: &Network<Rational>,
    spec: &RuleList,
    domain: &[Vec<Rational>],
) -> Result<Repair, Error> {
    if full(spec, net, domain)? {
        return Ok(Some((net.clone(), None)));
    }
    for (candidate, how) in invisible_candidates(net)? {
        if full(spec, &candidate, domain)? {
            return Ok(Some((candidate, Some(how))));
        }
    }
    Ok(None)
}

fn renamed(reading: &RuleList, actions: &[usize], inputs: &[usize]) -> Result<RuleList, Error> {
    let rules: Vec<Rule> = reading
        .rules()
        .iter()
        .map(|r| Rule {
            comparisons: r
                .comparisons
                .iter()
                .map(|c| Comparison {
                    coefficients: inputs.iter().map(|&o| c.coefficients[o]).collect(),
                    relation: c.relation,
                    rhs: c.rhs,
                })
                .collect(),
            action: actions[r.action],
        })
        .collect();
    RuleList::from_rules(
        &rules,
        actions[reading.default()],
        reading.inputs(),
        reading.outputs(),
    )
}

fn inverse(order: &[usize]) -> Vec<usize> {
    let mut inv = vec![0; order.len()];
    for (r, &o) in order.iter().enumerate() {
        inv[o] = r;
    }
    inv
}

/// The repair guided by a reading. The structure reader reads the network; a network it cannot
/// read is not repaired. A reading equal to the specification leaves the network as it is. Else
/// every renaming of the outputs is tried, then every renaming of the inputs, each in
/// lexicographic order of `order`: when the renamed reading equals the specification, the
/// output rows (or input columns) are put in that order, and the result is kept if it agrees
/// fully. One renaming reaches beyond the transpositions of [`invisible`]: a cycle of three
/// outputs is one renaming.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::know::read::RuleList;
/// use fastwsp::law::count::Layout;
/// use fastwsp::make::build::compile_rules;
/// use fastwsp::make::fault::{plant, Fault};
/// use fastwsp::search::repair::{from_reading, invisible};
///
/// let r = Rational::integer;
/// let spec = RuleList::parse("if x0 >= 5: 1\nelif x0 + x1 >= 7: 2\nelse: 0", 2, 3)?;
/// let domain = vec![(0..=9).map(r).collect::<Vec<_>>(); 2];
/// let healthy = compile_rules(spec.rules(), 0, 3, &domain, Layout::Weighted)?;
/// // A cycle of three outputs: no one transposition undoes it.
/// let cycled = plant(&plant(&healthy, Fault::SwappedOutputs { rows: (0, 1) })?,
///                    Fault::SwappedOutputs { rows: (1, 2) })?;
/// assert_eq!(invisible(&cycled, &spec, &domain)?, None);
/// let (repaired, _) = from_reading(&cycled, &spec, &domain)?.expect("a repair");
/// assert_eq!(repaired, healthy);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn from_reading(
    net: &Network<Rational>,
    spec: &RuleList,
    domain: &[Vec<Rational>],
) -> Result<Repair, Error> {
    let Some(reading) = by_structure(net)? else {
        return Ok(None);
    };
    let (d, a) = (reading.inputs(), reading.outputs());
    let (same_in, same_out): (Vec<usize>, Vec<usize>) = ((0..d).collect(), (0..a).collect());
    if reading == *spec {
        return Ok(full(spec, net, domain)?.then(|| (net.clone(), None)));
    }
    for order in orders(a)? {
        // Row r of the repair is row order[r]: action k of the reading becomes inverse[k].
        if renamed(&reading, &inverse(&order), &same_in)? == *spec {
            let repaired = reorder_outputs(net, &order)?;
            if full(spec, &repaired, domain)? {
                return Ok(Some((repaired, Some(Move::Outputs(order)))));
            }
        }
    }
    for order in orders(d)? {
        // Column c of the repair is column order[c]: so is its coefficient.
        if renamed(&reading, &same_out, &order)? == *spec {
            let repaired = reorder_inputs(net, &order)?;
            if full(spec, &repaired, domain)? {
                return Ok(Some((repaired, Some(Move::Inputs(order)))));
            }
        }
    }
    Ok(None)
}

/// The repair of a visible fault by structure. A network that agrees is left as it is. Else it
/// makes two kinds of change, and keeps them only if the result agrees fully:
/// - every first-layer unit whose weights and bias are whole, with a common factor `g > 1`, is
///   divided by `g`;
/// - every output bias is set to the margin law's value (NB §3.4): 1 on the specification's
///   default, 0 elsewhere.
///
/// The move is the edit program of the changes made. Refused with `Overflow` when a unit's common
/// factor is beyond 128 bits (2^127, for a row whose every number is 0 or `i128::MIN`), since
/// `1/g` cannot be written.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::know::read::{grade, RuleList};
/// use fastwsp::law::count::Layout;
/// use fastwsp::make::build::compile_rules;
/// use fastwsp::make::fault::{plant, Fault};
/// use fastwsp::search::repair::{visible, Move};
///
/// let r = Rational::integer;
/// let spec = RuleList::parse("if x0 >= 5: 1\nelif x0 + x1 >= 7: 2\nelse: 0", 2, 3)?;
/// let domain = vec![(0..=9).map(r).collect::<Vec<_>>(); 2];
/// let healthy = compile_rules(spec.rules(), 0, 3, &domain, Layout::Weighted)?;
/// let hot = plant(&healthy, Fault::HotUnit { unit: 1 })?;
/// assert!(grade(&spec, &hot, &domain)?.0 < r(1));
/// let (repaired, change) = visible(&hot, &spec, &domain)?.expect("a repair");
/// assert_eq!(grade(&spec, &repaired, &domain)?.0, r(1));
/// assert!(matches!(change, Some(Move::Program(_))));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn visible(
    net: &Network<Rational>,
    spec: &RuleList,
    domain: &[Vec<Rational>],
) -> Result<Repair, Error> {
    if full(spec, net, domain)? {
        return Ok(Some((net.clone(), None)));
    }
    let mut statements = Vec::new();
    let first = &net.layers()[0];
    let mut w: Vec<Rational> = first.w_iter().copied().collect();
    let mut b = first.b_all().to_vec();
    for r in 0..first.rows() {
        let row = (0..first.cols())
            .map(|c| *first.w(r, c))
            .chain([*first.b(r)]);
        let whole: Option<Vec<i128>> = row.map(|v| v.is_integer().then(|| v.numerator())).collect();
        let g = whole.map_or(1, content);
        if g > 1 {
            let g = i128::try_from(g).map_err(|_| Error::Overflow {
                operation: "a visible repair",
            })?;
            let by = Rational::new(1, g)?;
            for c in 0..first.cols() {
                w[r * first.cols() + c] = w[r * first.cols() + c].checked_mul(&by)?;
            }
            b[r] = b[r].checked_mul(&by)?;
            statements.push(format!(
                "{0}.W[{r}, :] *= 1/{g}\n{0}.b[{r}] *= 1/{g}",
                first.name()
            ));
        }
    }
    let mut out = rebuilt(net, 0, w, b)?;
    let at = out.layers().len() - 1;
    let last = &out.layers()[at];
    let mut b = last.b_all().to_vec();
    for (r, v) in b.iter_mut().enumerate() {
        let want = Rational::integer(i128::from(r == spec.default()));
        if *v != want {
            *v = want;
            statements.push(format!("{}.b[{r}] = {want}", last.name()));
        }
    }
    out = rebuilt(&out, at, last.w_iter().copied().collect(), b)?;
    if statements.is_empty() || !full(spec, &out, domain)? {
        return Ok(None);
    }
    Ok(Some((out, Some(Move::Program(statements.join("\n"))))))
}

/// A mistake a learning repair made: in which pass over the points, at which point, and the
/// class it chose there.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub struct Mistake {
    /// The pass, from 0.
    pub pass: usize,
    /// The point's index in the list.
    pub point: usize,
    /// The class chosen, which was not the point's.
    pub chosen: usize,
}

/// What a learning repair gives: the network it ends with, the edit from the network it began
/// with (`edit::apply(start, &edit)` gives `network`, and its length is the number of weights that
/// changed), every mistake in the order made, the passes run, and whether the last of them made
/// no mistake, after which further passes would change nothing.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Learned {
    /// The network learned.
    pub network: Network<Rational>,
    /// The edit from the starting network to `network`.
    pub edit: Edit,
    /// Every mistake, in the order made.
    pub mistakes: Vec<Mistake>,
    /// The passes over the points that were run.
    pub passes: usize,
    /// Whether the last pass made no mistake.
    pub converged: bool,
}

fn learning(operation: &'static str, reason: String) -> Error {
    Error::OutsideDomain { operation, reason }
}

/// The points checked against `inputs` inputs and `classes` classes.
fn checked_points(
    operation: &'static str,
    points: &[Point],
    inputs: usize,
    classes: usize,
    passes: usize,
) -> Result<(), Error> {
    if points.is_empty() {
        return Err(learning(operation, "there are no points".into()));
    }
    if passes == 0 {
        return Err(learning(operation, "no passes".into()));
    }
    for (i, (x, y)) in points.iter().enumerate() {
        if x.len() != inputs {
            return Err(learning(
                operation,
                format!("point {i} gives {} for {inputs} inputs", x.len()),
            ));
        }
        if *y >= classes {
            return Err(learning(
                operation,
                format!(
                    "point {i} has class {y}, and the classes run from 0 to {}",
                    classes - 1
                ),
            ));
        }
    }
    Ok(())
}

/// The class of the largest score, a tie to the lowest, as `ground::net::decide` chooses.
fn largest(scores: &[Rational]) -> usize {
    let mut best = 0;
    for (i, v) in scores.iter().enumerate().skip(1) {
        if v > &scores[best] {
            best = i;
        }
    }
    best
}

/// The perceptron (REPAIR-PERCEPTRON), as Collins (2002, Figure 2) gives it, on a one-layer
/// linear network of `d` inputs and `C` outputs, from `start`, over the labelled `points`.
///
/// Each point's features are its `x` and a constant 1 placed in the row of a class, so a class's
/// score is its row of `W` times `x` plus its bias, summed in `ground::net::forward`'s order: the
/// products, then the bias. The choice is the largest score, a tie to the lowest class, as
/// `ground::net::decide` chooses; Collins leaves a tie open, so a tie that misses the point's class
/// is a mistake here. The points are taken in order, pass after pass. At a point of class `y` where
/// the choice is `z ≠ y`, a mistake, `x` is added to row `y` and taken from row `z`, and 1 is
/// added to `b[y]` and taken from `b[z]`; nothing changes otherwise. A pass with no mistake ends
/// the run, since the passes after it would change nothing; else it ends after `passes`, where
/// Collins runs a fixed number. Every mistake is kept, so a run that does not converge holds up to
/// `passes × points` of them.
///
/// Collins starts from 0. Starting from another network, such as the one naive Bayes compiles,
/// makes it a repair: the edit says what the mistakes changed. Theorem 1 of the paper bounds the
/// mistakes from 0: where some `U` of norm 1 scores every point's class above every other by at
/// least `δ`, and `R` bounds the norm of every feature difference, at most `R²/δ²` mistakes are
/// made, however many passes are run. It is a theorem over the reals; the weights here are exact
/// fractions, the same values, so it holds wherever no step overflows.
///
/// Refused with [`Error::OutsideDomain`] where `start` is not one linear layer, there are no
/// points or no passes, or a point has the wrong number of values or a class outside the
/// outputs; and with [`Error::Overflow`] where any step leaves `i128`: a product, a score, a
/// weight or a bias. Where `decide` gives a choice at a point, the perceptron's is the same.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::{decide, Act, Network};
/// use fastwsp::ground::num::Rational;
/// use fastwsp::search::repair::perceptron;
///
/// let r = Rational::integer;
/// // AND of two bits, from a network of zeros: one linear layer, two classes.
/// let start = Network::zeros(&[2, 2], &[Act::Linear])?;
/// let points = [(vec![r(0), r(0)], 0), (vec![r(0), r(1)], 0), (vec![r(1), r(0)], 0), (vec![r(1), r(1)], 1)];
/// let learned = perceptron(&start, &points, 20)?;
/// assert!(learned.converged);
/// for (x, y) in &points {
///     assert_eq!(decide(&learned.network, x)?, *y);
/// }
/// assert!(!learned.mistakes.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn perceptron(
    start: &Network<Rational>,
    points: &[Point],
    passes: usize,
) -> Result<Learned, Error> {
    let run = run_perceptron("the perceptron", start, points, passes, false)?;
    learned(start, run.network, run.mistakes, run.passes, run.converged)
}

/// The averaged perceptron (REPAIR-PERCEPTRON): Collins's (2002, §2.5) "averaged parameters",
/// each weight and bias the mean of its values after each point of each pass,
///
/// ```text
/// γ_s = Σ_{t = 1 … T, i = 1 … n} α_s^{t,i} / nT
/// ```
///
/// where `α_s^{t,i}` is the value of parameter `s` after the `i`-th point has been processed in
/// pass `t`, `T` is `passes` and `n` the number of points. The run is [`perceptron`]'s from the same
/// arguments, with the same mistakes, passes run and convergence; what it gives as `network` is the
/// averaged one, and `edit` goes from `start` to it. A run that converges before `passes` holds its
/// last weights through the passes it does not run, which would change nothing, so its average is
/// the one a run of all `T` passes gives, as Collins runs them.
///
/// The mean is exact: each parameter's sum is a fraction, kept as it changes (its value times the
/// points it held for, so a parameter that does not change costs nothing per point), and divided
/// by `nT` at the end, so an averaged weight may carry the denominator `nT`. Collins found the
/// averaged parameters significantly better than the final ones on his tagging and chunking
/// development data; the theorem for the final ones (at most `R²/δ²` mistakes on separable data)
/// is about the run, which is the same.
///
/// Refused as [`perceptron`] refuses, and with [`Error::Overflow`] also where `nT` passes `2^64` or
/// a sum leaves `i128`: a sum is at most `nT` times the largest value its parameter takes.
pub fn averaged_perceptron(
    start: &Network<Rational>,
    points: &[Point],
    passes: usize,
) -> Result<Learned, Error> {
    let run = run_perceptron("the averaged perceptron", start, points, passes, true)?;
    let averaged = run.averaged.expect("an averaged run keeps its sums");
    learned(start, averaged, run.mistakes, run.passes, run.converged)
}

/// What a learning repair gives, its edit taken from `start` to `network`.
fn learned(
    start: &Network<Rational>,
    network: Network<Rational>,
    mistakes: Vec<Mistake>,
    passes: usize,
    converged: bool,
) -> Result<Learned, Error> {
    Ok(Learned {
        edit: diff(start, &network)?,
        network,
        mistakes,
        passes,
        converged,
    })
}

/// The perceptron's run: the network it ends with, every mistake, the passes run, whether the last
/// made no mistake, and with `average` the averaged network.
struct PerceptronRun {
    network: Network<Rational>,
    averaged: Option<Network<Rational>>,
    mistakes: Vec<Mistake>,
    passes: usize,
    converged: bool,
}

/// A parameter's running sum for the average: its value times each point it held through, added
/// when it changes and at the end.
struct Sums {
    sum: Vec<Rational>,
    since: Vec<u64>,
}

impl Sums {
    fn new(n: usize) -> Self {
        Self {
            sum: vec![Rational::ZERO; n],
            since: vec![0; n],
        }
    }

    /// Parameter `k`, of value `value` since step `since[k]`, changes after step `step`'s point:
    /// it held `value` for the steps `since[k] … step − 1`.
    fn settle(&mut self, k: usize, value: &Rational, step: u64) -> Result<(), Error> {
        let held = Rational::integer(i128::from(step - self.since[k]));
        self.sum[k] = self.sum[k].checked_add(&value.checked_mul(&held)?)?;
        self.since[k] = step;
        Ok(())
    }

    /// Each parameter's mean over `steps` steps, its last value held to the end.
    fn means(mut self, values: &[Rational], steps: u64) -> Result<Vec<Rational>, Error> {
        let total = Rational::integer(i128::from(steps));
        for (k, v) in values.iter().enumerate() {
            self.settle(k, v, steps)?;
        }
        self.sum.iter().map(|s| s.checked_div(&total)).collect()
    }
}

fn run_perceptron(
    op: &'static str,
    start: &Network<Rational>,
    points: &[Point],
    passes: usize,
    average: bool,
) -> Result<PerceptronRun, Error> {
    let [layer] = start.layers() else {
        return Err(learning(
            op,
            format!("{} layers; it learns one", start.layers().len()),
        ));
    };
    if layer.act() != Act::Linear {
        return Err(learning(
            op,
            format!(
                "{} is {}; it learns a linear layer",
                layer.name(),
                layer.act().name()
            ),
        ));
    }
    let (rows, cols) = (layer.rows(), layer.cols());
    checked_points(op, points, cols, rows, passes)?;
    let mut w = layer.w_all().to_vec();
    let mut b = layer.b_all().to_vec();
    let n = points.len() as u64;
    // Only an averaged run counts its steps, one a point of each pass: nT, which the averages
    // divide by. The perceptron itself runs any number of passes.
    let steps = if average {
        u64::try_from(passes)
            .ok()
            .and_then(|t| n.checked_mul(t))
            .ok_or(Error::Overflow { operation: op })?
    } else {
        0
    };
    let mut sums = average.then(|| (Sums::new(w.len()), Sums::new(b.len())));
    let mut mistakes = Vec::new();
    let mut run = 0;
    let mut converged = false;
    for pass in 0..passes {
        run = pass + 1;
        let before = mistakes.len();
        for (i, (x, y)) in points.iter().enumerate() {
            let mut scores = Vec::with_capacity(rows);
            for r in 0..rows {
                // As `forward` sums: the products in order, then the bias.
                let mut z = Rational::ZERO;
                for (wj, xj) in w[r * cols..(r + 1) * cols].iter().zip(x) {
                    z = z.checked_add(&wj.checked_mul(xj)?)?;
                }
                scores.push(z.checked_add(&b[r])?);
            }
            let chosen = largest(&scores);
            if chosen == *y {
                continue;
            }
            if let Some((sw, sb)) = sums.as_mut() {
                // This point's step, counted from 0, below nT: the parameters it changes hold
                // their new values from it on, so the old ones held through the step before.
                let step = pass as u64 * n + i as u64;
                for (j, xj) in x.iter().enumerate() {
                    if *xj != Rational::ZERO {
                        let (k, l) = (y * cols + j, chosen * cols + j);
                        sw.settle(k, &w[k], step)?;
                        sw.settle(l, &w[l], step)?;
                    }
                }
                sb.settle(*y, &b[*y], step)?;
                sb.settle(chosen, &b[chosen], step)?;
            }
            for (j, xj) in x.iter().enumerate() {
                w[y * cols + j] = w[y * cols + j].checked_add(xj)?;
                w[chosen * cols + j] = w[chosen * cols + j].checked_sub(xj)?;
            }
            b[*y] = b[*y].checked_add(&Rational::ONE)?;
            b[chosen] = b[chosen].checked_sub(&Rational::ONE)?;
            mistakes.push(Mistake {
                pass,
                point: i,
                chosen,
            });
        }
        if mistakes.len() == before {
            converged = true;
            break;
        }
    }
    let one = |w: Vec<Rational>, b: Vec<Rational>| {
        Network::new(vec![Layer::new(
            layer.name(),
            rows,
            cols,
            w,
            b,
            Act::Linear,
        )?])
    };
    let averaged = match sums {
        Some((sw, sb)) => Some(one(sw.means(&w, steps)?, sb.means(&b, steps)?)?),
        None => None,
    };
    Ok(PerceptronRun {
        network: one(w, b)?,
        averaged,
        mistakes,
        passes: run,
        converged,
    })
}

/// Which Winnow: what a mistake on a point of class 0 does to the weights of its inputs of 1.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Winnow {
    /// WINNOW1: elimination, each such weight set to 0.
    Eliminate,
    /// WINNOW2: demotion, each such weight divided by `α`.
    Demote,
}

impl crate::Choice for Winnow {
    const OPERATION: &'static str = "Winnow";
    const ALL: &'static [Self] = &[Self::Eliminate, Self::Demote];
    const WORDS: &'static [&'static str] = &["eliminate", "demote"];

    fn read(word: &str) -> Result<Self, crate::Error> {
        match word {
            "eliminate" => Ok(Self::Eliminate),
            "demote" => Ok(Self::Demote),
            _ => Err(crate::Error::OutsideDomain {
                operation: "Winnow",
                reason: format!("{word:?} is not a variant: eliminate or demote"),
            }),
        }
    }
}

/// Winnow (REPAIR-WINNOW), as Littlestone (1988, Algorithms 3 and 4) gives it, WINNOW1 and WINNOW2,
/// over `points` whose values are 0 or 1 and whose class is 0 or 1.
///
/// Every weight starts at 1. A point's sum is `s = Σ w_i x_i`, and the choice is 1 where
/// `s > θ` and 0 otherwise: the paper leaves `s = θ` open ("not critical for our results"), and
/// its proofs promote only where `s ≤ θ`. On a mistake only the weights of the inputs of 1
/// change: where the class is 1, promotion, each multiplied by `α`; where it is 0, elimination
/// (WINNOW1, [`Winnow::Eliminate`]) sets each to 0, for good, or demotion (WINNOW2,
/// [`Winnow::Demote`]) divides each by `α`. The weights are exact: powers of `α`, or 0. The paper
/// learns online, from each example as it comes; here the points are taken in order, pass after
/// pass, and the passes end as the perceptron's do, every mistake kept.
///
/// The network is one linear layer of two outputs, `[0, s − θ]`: row 0 all zero with bias 0, and
/// row 1 the weights with bias `−θ`. Winnow computes `s + (−θ)` as `ground::net::forward` does, so
/// `ground::net::decide`, a tie to class 0, makes Winnow's choice at every input where that sum
/// stays within `i128`, and refuses with [`Error::Overflow`] elsewhere. The edit runs from the
/// network of weights all 1.
///
/// `θ` is any exact number, and the paper's mistake bounds hold where their conditions do: for a
/// target `x_{i1} ∨ … ∨ x_{ik}`, WINNOW1 with `α > 1` and `θ ≥ 1/α` makes at most
/// `αk(log_α θ + 1) + n/θ` mistakes (its Theorem 7); for a target with `μ_i ≥ 0` such that
/// `Σ μ_i x_i ≥ 1` where it is 1 and `≤ 1 − δ` where it is 0, `0 < δ ≤ 1`, WINNOW2 with
/// `α = 1 + δ/2` and `θ ≥ 1` makes at most `(8/δ²)(n/θ) + (5/δ + 14 ln θ / δ²) Σ μ_i` (its
/// Theorem 9).
///
/// Refused with [`Error::OutsideDomain`] where `α ≤ 1`, there are no points or no passes, the
/// points differ in length or hold none, or a value or a class is not 0 or 1; and with
/// [`Error::Overflow`] where `−θ`, a weight or a sum leaves `i128`, which repeated demotions by an
/// `α` that is not whole reach soonest.
///
/// # Example
///
/// ```
/// use fastwsp::ground::net::decide;
/// use fastwsp::ground::num::Rational;
/// use fastwsp::search::repair::{winnow, Winnow};
///
/// let r = Rational::integer;
/// // The target x0 ∨ x2 over every point of {0, 1}³.
/// let points: Vec<_> = (0..8)
///     .map(|k: i128| {
///         let x = vec![r(k >> 2 & 1), r(k >> 1 & 1), r(k & 1)];
///         let y = usize::from(k >> 2 & 1 == 1 || k & 1 == 1);
///         (x, y)
///     })
///     .collect();
/// let learned = winnow(&points, r(2), r(2), Winnow::Eliminate, 10)?;
/// assert!(learned.converged);
/// // Theorem 7's bound, αk(log_α θ + 1) + n/θ = 2·2·2 + 3/2.
/// assert!(learned.mistakes.len() <= 9);
/// for (x, y) in &points {
///     assert_eq!(decide(&learned.network, x)?, *y);
/// }
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn winnow(
    points: &[Point],
    alpha: Rational,
    theta: Rational,
    variant: Winnow,
    passes: usize,
) -> Result<Learned, Error> {
    const OP: &str = "Winnow";
    if alpha <= Rational::ONE {
        return Err(learning(OP, format!("α = {alpha}; it is above 1")));
    }
    let n = points.first().map_or(0, |(x, _)| x.len());
    if n == 0 && !points.is_empty() {
        return Err(learning(OP, "the points hold no values".into()));
    }
    checked_points(OP, points, n, 2, passes)?;
    for (i, (x, _)) in points.iter().enumerate() {
        if let Some(v) = x
            .iter()
            .find(|v| **v != Rational::ZERO && **v != Rational::ONE)
        {
            return Err(learning(
                OP,
                format!("point {i} has the value {v}; Winnow reads 0 and 1"),
            ));
        }
    }
    let compiled = |w: Vec<Rational>| -> Result<Network<Rational>, Error> {
        let mut all = vec![Rational::ZERO; n];
        all.extend(w);
        let b = vec![Rational::ZERO, theta.checked_neg()?];
        Network::new(vec![Layer::new("L1", 2, n, all, b, Act::Linear)?])
    };
    let below = theta.checked_neg()?;
    let mut w = vec![Rational::ONE; n];
    let start = compiled(w.clone())?;
    let mut mistakes = Vec::new();
    let mut run = 0;
    let mut converged = false;
    for pass in 0..passes {
        run = pass + 1;
        let before = mistakes.len();
        for (i, (x, y)) in points.iter().enumerate() {
            let mut sum = Rational::ZERO;
            for (wi, xi) in w.iter().zip(x) {
                if *xi == Rational::ONE {
                    sum = sum.checked_add(wi)?;
                }
            }
            // As `forward` gives the second output: the sum, then the bias −θ.
            let chosen = usize::from(sum.checked_add(&below)? > Rational::ZERO);
            if chosen == *y {
                continue;
            }
            for (wi, xi) in w.iter_mut().zip(x) {
                if *xi == Rational::ONE {
                    *wi = match (*y, variant) {
                        (1, _) => wi.checked_mul(&alpha)?,
                        (_, Winnow::Eliminate) => Rational::ZERO,
                        (_, Winnow::Demote) => wi.checked_div(&alpha)?,
                    };
                }
            }
            mistakes.push(Mistake {
                pass,
                point: i,
                chosen,
            });
        }
        if mistakes.len() == before {
            converged = true;
            break;
        }
    }
    let network = compiled(w)?;
    Ok(Learned {
        edit: diff(&start, &network)?,
        network,
        mistakes,
        passes: run,
        converged,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::edit::apply;
    use crate::ground::seed::Seed;
    use crate::law::count::Layout;
    use crate::make::build::compile_rules;
    use crate::make::data::{from_rule, Table};
    use crate::make::fault::{plant, Fault};

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn d5() -> (Table, RuleList) {
        let t = from_rule("D5", None).unwrap();
        let spec = RuleList::from_rules(
            &t.rules,
            t.default.unwrap(),
            t.features.len(),
            t.classes.len(),
        )
        .unwrap();
        (t, spec)
    }

    fn faults(d5: &Network<Rational>) -> [Network<Rational>; 4] {
        [
            plant(d5, Fault::HotUnit { unit: 3 }).unwrap(),
            plant(d5, Fault::OutputBias { row: 0 }).unwrap(),
            plant(d5, Fault::SwappedOutputs { rows: (1, 2) }).unwrap(),
            plant(d5, Fault::MirroredInputs { columns: (0, 2) }).unwrap(),
        ]
    }

    #[test]
    fn the_faults_and_the_six_candidates() {
        let (t, spec) = d5();
        let [hot, bias, swapped, mirrored] = faults(&t.reference);
        let agree = |n: &Network<Rational>| grade(&spec, n, &t.domain).unwrap().0;
        assert_eq!(
            [&hot, &bias, &swapped, &mirrored].map(agree),
            [q(7, 16), q(11, 32), q(3, 32), q(55, 256)]
        );
        let scores = |n| {
            invisible_candidates(n)
                .unwrap()
                .iter()
                .map(|(c, _)| agree(c))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            scores(&swapped),
            [
                q(0, 1),
                q(0, 1),
                q(1, 1),
                q(31, 128),
                q(207, 256),
                q(59, 256)
            ]
        );
        assert_eq!(
            scores(&mirrored),
            [
                q(3, 64),
                q(37, 256),
                q(207, 256),
                q(9, 32),
                q(1, 1),
                q(9, 32)
            ]
        );
    }

    #[test]
    fn invisible_repairs_one_transposition() {
        let (t, spec) = d5();
        let d5 = &t.reference;
        let [hot, bias, swapped, mirrored] = faults(d5);
        let r = |n| invisible(n, &spec, &t.domain).unwrap();
        assert_eq!((r(&hot), r(&bias)), (None, None));
        assert_eq!(
            r(&swapped),
            Some((d5.clone(), Some(Move::Outputs(vec![0, 2, 1]))))
        );
        assert_eq!(
            r(&mirrored),
            Some((d5.clone(), Some(Move::Inputs(vec![2, 1, 0]))))
        );
        assert_eq!(r(d5), Some((d5.clone(), None)));
        let both = plant(&swapped, Fault::MirroredInputs { columns: (0, 2) }).unwrap();
        assert_eq!(r(&both), None);
    }

    #[test]
    fn a_reading_names_the_renaming() {
        let (t, spec) = d5();
        let d5 = &t.reference;
        let [hot, bias, swapped, mirrored] = faults(d5);
        let r = |n| from_reading(n, &spec, &t.domain).unwrap();
        assert_eq!((r(&hot), r(&bias)), (None, None));
        assert_eq!(
            r(&swapped),
            Some((d5.clone(), Some(Move::Outputs(vec![0, 2, 1]))))
        );
        assert_eq!(
            r(&mirrored),
            Some((d5.clone(), Some(Move::Inputs(vec![2, 1, 0]))))
        );
        assert_eq!(r(d5), Some((d5.clone(), None)));
        let both = plant(&swapped, Fault::MirroredInputs { columns: (0, 2) }).unwrap();
        assert_eq!(r(&both), None);
        // A cycle of three outputs is beyond one transposition, and is one renaming.
        let cycle = plant(
            &plant(d5, Fault::SwappedOutputs { rows: (0, 1) }).unwrap(),
            Fault::SwappedOutputs { rows: (1, 2) },
        )
        .unwrap();
        assert_eq!(invisible(&cycle, &spec, &t.domain).unwrap(), None);
        let (repaired, how) = r(&cycle).unwrap();
        assert_eq!((repaired == *d5, how.is_some()), (true, true));
    }

    /// A first-layer row of whole numbers holding `i128::MIN`: its common factor is taken without
    /// negating `i128::MIN`, so the repair never panics, in any build. A factor of 2 is taken; a
    /// factor of 2^127 cannot be written in the edit program (`1/2^127` is beyond 128 bits), so
    /// the repair is refused as an overflow.
    #[test]
    fn visible_takes_a_row_holding_i128_min_exactly_or_refuses_it() {
        let rules = RuleList::parse("if x0 >= 1: 1\nelse: 0", 1, 2).unwrap();
        let domain = vec![vec![Rational::ZERO, Rational::ONE]];
        let net = compile_rules(rules.rules(), 0, 2, &domain, Layout::Weighted).unwrap();
        let first = &net.layers()[0];
        let with = |w: i128, b: i128| {
            let mut ws: Vec<Rational> = first.w_iter().copied().collect();
            let mut bs = first.b_all().to_vec();
            ws[0] = Rational::integer(w);
            bs[0] = Rational::integer(b);
            rebuilt(&net, 0, ws, bs).unwrap()
        };
        // The row's factor 2 is taken (it panicked before); halved, it still disagrees, so none.
        assert_eq!(visible(&with(i128::MIN, 2), &rules, &domain).unwrap(), None);
        assert_eq!(
            visible(&with(i128::MIN, 0), &rules, &domain).unwrap_err(),
            Error::Overflow {
                operation: "a visible repair"
            }
        );
    }

    #[test]
    fn visible_rescales_a_hot_unit_and_restores_a_bias() {
        let (t, spec) = d5();
        let d5 = &t.reference;
        let [hot, bias, swapped, mirrored] = faults(d5);
        let r = |n| visible(n, &spec, &t.domain).unwrap();
        let program = "L1.W[3, :] *= 1/20\nL1.b[3] *= 1/20";
        assert_eq!(
            r(&hot),
            Some((d5.clone(), Some(Move::Program(program.into()))))
        );
        assert_eq!(apply(&hot, program).unwrap(), *d5);
        assert_eq!(
            r(&bias),
            Some((d5.clone(), Some(Move::Program("L3.b[0] = 1".into()))))
        );
        assert_eq!((r(&swapped), r(&mirrored)), (None, None));
        // A network that agrees is not touched, though its unit 2·x0 ≥ 4 has a common factor.
        let text = "if 2*x0 >= 4: 1\nelif 3*x1 < 6: 2\nelse: 0";
        let rules = RuleList::parse(text, 2, 3).unwrap();
        let domain: Vec<Vec<Rational>> = vec![(0..5).map(Rational::integer).collect(); 2];
        let net = compile_rules(rules.rules(), 0, 3, &domain, Layout::Weighted).unwrap();
        assert_eq!(
            visible(&net, &rules, &domain).unwrap(),
            Some((net.clone(), None))
        );
        let hot0 = plant(&net, Fault::HotUnit { unit: 0 }).unwrap();
        assert_eq!(grade(&rules, &hot0, &domain).unwrap().0, Rational::ONE);
        assert_eq!(
            visible(&hot0, &rules, &domain).unwrap(),
            Some((hot0.clone(), None))
        );
    }

    fn ints(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|x| Rational::integer(*x)).collect()
    }

    fn zero(rows: usize, cols: usize) -> Network<Rational> {
        let layer = Layer::new(
            "L1",
            rows,
            cols,
            vec![Rational::ZERO; rows * cols],
            vec![Rational::ZERO; rows],
            Act::Linear,
        )
        .unwrap();
        Network::new(vec![layer]).unwrap()
    }

    #[test]
    fn the_perceptron_by_hand() {
        // From 0: point 0 ties at [0, 0] and the lowest class is chosen, a mistake: row 1 gains
        // x and 1, row 0 loses them, so W = [−1, 1] and b = [−1, 1]. Point 1 then scores
        // [1 − 1, −1 + 1] = [0, 0], a tie to class 0, its own. Pass 1 makes no mistake.
        let points = vec![(ints(&[1]), 1), (ints(&[-1]), 0)];
        let start = zero(2, 1);
        let l = perceptron(&start, &points, 10).unwrap();
        assert_eq!(l.network.layers()[0].w_all(), &ints(&[-1, 1])[..]);
        assert_eq!(l.network.layers()[0].b_all(), &ints(&[-1, 1])[..]);
        let made: Vec<(usize, usize, usize)> = l
            .mistakes
            .iter()
            .map(|m| (m.pass, m.point, m.chosen))
            .collect();
        assert_eq!(made, [(0, 0, 0)]);
        assert_eq!((l.passes, l.converged), (2, true));
        assert_eq!(apply(&start, &l.edit).unwrap(), l.network);
        assert_eq!(
            l.edit.to_string(),
            "L1.W[0, 0] = -1\nL1.W[1, 0] = 1\nL1.b[0] = -1\nL1.b[1] = 1"
        );
        // One pass is not enough to see it converge.
        let one = perceptron(&start, &points, 1).unwrap();
        assert_eq!(
            (one.passes, one.converged, one.mistakes.len()),
            (1, false, 1)
        );
    }

    #[test]
    fn the_perceptron_keeps_collins_theorem_1_and_repairs_from_any_start() {
        let mut rng = Seed(11).stream("perceptron");
        let mut draw = |n: u64| rng.below(n).unwrap();
        let mut started_wrong = 0;
        for _ in 0..40 {
            let (d, c) = (1 + draw(4) as usize, 2 + draw(3) as usize);
            // A separator U over the features (x, 1) of each class; points it scores with a
            // unique largest class keep their margin.
            let u: Vec<i128> = (0..c * (d + 1)).map(|_| draw(11) as i128 - 5).collect();
            let score = |x: &[i128], k: usize| -> i128 {
                let row = &u[k * (d + 1)..(k + 1) * (d + 1)];
                row[..d].iter().zip(x).map(|(a, b)| a * b).sum::<i128>() + row[d]
            };
            let mut points = Vec::new();
            let (mut margin, mut radius) = (i128::MAX, 0);
            for _ in 0..30 {
                let x: Vec<i128> = (0..d).map(|_| draw(9) as i128 - 4).collect();
                let s: Vec<i128> = (0..c).map(|k| score(&x, k)).collect();
                let y = (0..c)
                    .max_by_key(|k| (s[*k], std::cmp::Reverse(*k)))
                    .unwrap();
                let gap = (0..c)
                    .filter(|k| *k != y)
                    .map(|k| s[y] - s[k])
                    .min()
                    .unwrap();
                if gap == 0 {
                    continue;
                }
                margin = margin.min(gap);
                // ‖Φ(x, y) − Φ(x, z)‖² = 2(‖x‖² + 1).
                radius = radius.max(2 * (x.iter().map(|v| v * v).sum::<i128>() + 1));
                points.push((ints(&x), y));
            }
            if points.is_empty() {
                continue;
            }
            let start = zero(c, d);
            // Theorem 1: mistakes ≤ R²/δ², δ = margin/‖U‖, so mistakes · margin² ≤ R² · ‖U‖².
            // A pass that does not converge makes a mistake, so bound + 1 passes must converge.
            let norm: i128 = u.iter().map(|v| v * v).sum();
            let bound = radius * norm / (margin * margin);
            let l = perceptron(&start, &points, bound as usize + 1).unwrap();
            assert!(l.converged);
            assert!(l.mistakes.len() as i128 * margin * margin <= radius * norm);
            for (x, y) in &points {
                assert_eq!(crate::ground::net::decide(&l.network, x).unwrap(), *y);
            }
            assert_eq!(apply(&start, &l.edit).unwrap(), l.network);
            // From the network learned, nothing is left to repair.
            let again = perceptron(&l.network, &points, 3).unwrap();
            assert!(again.mistakes.is_empty() && again.edit.is_empty() && again.converged);
            // From a start drawn at random, the run is Figure 2's from there, and its edit
            // carries the start to the end.
            let w0: Vec<Rational> = (0..c * d)
                .map(|_| q(draw(9) as i128 - 4, 1 + draw(3) as i128))
                .collect();
            let b0: Vec<Rational> = (0..c).map(|_| q(draw(9) as i128 - 4, 1)).collect();
            let from = Network::new(vec![Layer::new(
                "L1",
                c,
                d,
                w0.clone(),
                b0.clone(),
                Act::Linear,
            )
            .unwrap()])
            .unwrap();
            let m = perceptron(&from, &points, 50).unwrap();
            let (mut w, mut b, mut made) = (w0, b0, Vec::new());
            for pass in 0..m.passes {
                for (i, (x, y)) in points.iter().enumerate() {
                    let sc: Vec<Rational> = (0..c)
                        .map(|r| {
                            let dot = (0..d).fold(Rational::ZERO, |a, j| {
                                a.checked_add(&w[r * d + j].checked_mul(&x[j]).unwrap())
                                    .unwrap()
                            });
                            dot.checked_add(&b[r]).unwrap()
                        })
                        .collect();
                    let z = (0..c).fold(0, |best, r| if sc[r] > sc[best] { r } else { best });
                    if z != *y {
                        for j in 0..d {
                            w[y * d + j] = w[y * d + j].checked_add(&x[j]).unwrap();
                            w[z * d + j] = w[z * d + j].checked_sub(&x[j]).unwrap();
                        }
                        b[*y] = b[*y].checked_add(&Rational::ONE).unwrap();
                        b[z] = b[z].checked_sub(&Rational::ONE).unwrap();
                        made.push((pass, i, z));
                    }
                }
            }
            let got: Vec<(usize, usize, usize)> = m
                .mistakes
                .iter()
                .map(|k| (k.pass, k.point, k.chosen))
                .collect();
            assert_eq!(got, made);
            assert_eq!(m.network.layers()[0].w_all(), &w[..]);
            assert_eq!(m.network.layers()[0].b_all(), &b[..]);
            assert_eq!(apply(&from, &m.edit).unwrap(), m.network);
            started_wrong += usize::from(!made.is_empty());
        }
        assert!(
            started_wrong > 10,
            "{started_wrong} random starts made a mistake"
        );
    }

    #[test]
    fn the_perceptron_refuses() {
        let outside = |r: Result<Learned, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        let overflow = |r: Result<Learned, Error>| matches!(r, Err(Error::Overflow { .. }));
        let one = |w: Vec<Rational>, act: Act| {
            Network::new(vec![Layer::new("L1", 2, 1, w, ints(&[0, 0]), act).unwrap()]).unwrap()
        };
        let points = vec![(ints(&[1]), 1)];
        for act in [Act::Relu, Act::Tanh] {
            assert!(outside(perceptron(&one(ints(&[0, 0]), act), &points, 1)));
        }
        let two = Network::new(vec![
            zero(2, 1).layers()[0].clone(),
            Layer::new("L2", 2, 2, ints(&[0; 4]), ints(&[0, 0]), Act::Linear).unwrap(),
        ])
        .unwrap();
        assert!(outside(perceptron(&two, &points, 1)));
        assert!(outside(perceptron(&zero(2, 1), &[], 1)));
        assert!(outside(perceptron(&zero(2, 1), &points, 0)));
        assert!(outside(perceptron(&zero(2, 2), &points, 1)));
        assert!(outside(perceptron(&zero(2, 1), &[(ints(&[1]), 2)], 1)));
        let max = Rational::integer(i128::MAX);
        // A tie with class 0 at weights of i128::MAX: adding x to row 1 leaves i128.
        assert!(overflow(perceptron(
            &one(vec![max; 2], Act::Linear),
            &points,
            1
        )));
        // A score: i128::MAX times 2.
        let x2 = vec![(ints(&[2]), 1)];
        assert!(overflow(perceptron(
            &one(vec![max, Rational::ZERO], Act::Linear),
            &x2,
            1
        )));
        // Taking x = −1 from row 0's i128::MAX, after a tie at −i128::MAX chose class 0.
        let minus = vec![(ints(&[-1]), 1)];
        assert!(overflow(perceptron(
            &one(vec![max; 2], Act::Linear),
            &minus,
            1
        )));
        // A bias: 1 taken from class 0's bias of i128::MIN, after a tie at i128::MIN chose class 0.
        let low = Network::new(vec![Layer::new(
            "L1",
            2,
            1,
            ints(&[0, 0]),
            vec![Rational::integer(i128::MIN), Rational::integer(i128::MIN)],
            Act::Linear,
        )
        .unwrap()])
        .unwrap();
        assert!(overflow(perceptron(&low, &[(ints(&[0]), 1)], 1)));
    }

    /// Every point of {0,1}^n, first input slowest.
    fn cube(n: usize) -> Vec<Vec<Rational>> {
        (0..1usize << n)
            .map(|k| {
                (0..n)
                    .map(|i| Rational::integer(((k >> (n - 1 - i)) & 1) as i128))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn winnow_by_hand() {
        // x0 ∨ x1 over three inputs, θ = 2, α = 2. Pass 0: [1,1,1] sums 3 > 2, right; [1,0,0]
        // sums 1, a mistake, w0 = 2; [0,0,1] sums 1, right (class 0); [0,1,0] sums 1, a
        // mistake, w1 = 2; [1,0,1] and [0,1,1] sum 3, right. Pass 1: [1,0,0] and [0,1,0] sum
        // 2 = θ, which chooses 0, so two mistakes more: w0 = w1 = 4. Pass 2 makes none.
        let p = |x: &[i128], y: usize| (ints(x), y);
        let points = vec![
            p(&[1, 1, 1], 1),
            p(&[1, 0, 0], 1),
            p(&[0, 0, 1], 0),
            p(&[0, 1, 0], 1),
            p(&[1, 0, 1], 1),
            p(&[0, 1, 1], 1),
        ];
        let l = winnow(&points, q(2, 1), q(2, 1), Winnow::Eliminate, 5).unwrap();
        let w = l.network.layers()[0].w_all();
        assert_eq!(&w[..3], &ints(&[0, 0, 0])[..]);
        assert_eq!(&w[3..], &ints(&[4, 4, 1])[..]);
        assert_eq!(l.network.layers()[0].b_all(), &ints(&[0, -2])[..]);
        let made: Vec<(usize, usize, usize)> = l
            .mistakes
            .iter()
            .map(|m| (m.pass, m.point, m.chosen))
            .collect();
        assert_eq!(made, [(0, 1, 0), (0, 3, 0), (1, 1, 0), (1, 3, 0)]);
        assert_eq!((l.passes, l.converged), (3, true));
        assert_eq!(l.edit.to_string(), "L1.W[1, 0] = 4\nL1.W[1, 1] = 4");
        // After one pass, w = [2, 2, 1]: [1, 0, 0] sums 2 = θ, and decide's tie to class 0 is
        // the choice that pass 1 then records as a mistake.
        let first = winnow(&points, q(2, 1), q(2, 1), Winnow::Eliminate, 1).unwrap();
        assert_eq!(
            &first.network.layers()[0].w_all()[3..],
            &ints(&[2, 2, 1])[..]
        );
        assert_eq!(
            crate::ground::net::decide(&first.network, &ints(&[1, 0, 0])).unwrap(),
            0
        );
        assert_eq!(
            crate::ground::net::decide(&first.network, &ints(&[0, 1, 0])).unwrap(),
            0
        );
        for (x, _) in &points {
            let s: Rational = x.iter().zip(&w[3..]).fold(Rational::ZERO, |a, (xi, wi)| {
                a.checked_add(&xi.checked_mul(wi).unwrap()).unwrap()
            });
            let want = usize::from(s > q(2, 1));
            assert_eq!(crate::ground::net::decide(&l.network, x).unwrap(), want);
        }
        // A point of class 0 summing above θ: elimination sets its weights of 1 to 0, demotion
        // halves them.
        let wrong = vec![p(&[1, 1, 0], 0)];
        let e = winnow(&wrong, q(2, 1), q(1, 1), Winnow::Eliminate, 1).unwrap();
        assert_eq!(&e.network.layers()[0].w_all()[3..], &ints(&[0, 0, 1])[..]);
        let d = winnow(&wrong, q(2, 1), q(1, 1), Winnow::Demote, 1).unwrap();
        assert_eq!(
            &d.network.layers()[0].w_all()[3..],
            &[q(1, 2), q(1, 2), q(1, 1)][..]
        );
    }

    #[test]
    fn winnow_keeps_littlestones_theorems_7_and_9() {
        let mut rng = Seed(12).stream("winnow");
        let mut draw = |n: u64| rng.below(n).unwrap();
        // Winnow's start: row 0 zero, row 1 all ones, biases [0, −θ].
        let ones = |n: usize, theta: Rational| {
            let mut w = vec![Rational::ZERO; n];
            w.extend(vec![Rational::ONE; n]);
            let b = vec![Rational::ZERO, theta.checked_neg().unwrap()];
            Network::new(vec![Layer::new("L1", 2, n, w, b, Act::Linear).unwrap()]).unwrap()
        };
        let mut converged = 0;
        for round in 0..60 {
            let n = 2 + draw(7) as usize;
            let k = 1 + draw(n as u64) as usize;
            let mut relevant: Vec<usize> = (0..n).collect();
            for top in (1..n).rev() {
                relevant.swap(top, draw(top as u64 + 1) as usize);
            }
            relevant.truncate(k);
            let mut points: Vec<Point> = cube(n)
                .into_iter()
                .map(|x| {
                    let hits = relevant.iter().filter(|i| x[**i] == Rational::ONE).count();
                    (x, hits)
                })
                .collect();
            for top in (1..points.len()).rev() {
                points.swap(top, draw(top as u64 + 1) as usize);
            }
            let nf = n as f64;
            // Theorem 7: the disjunction of the relevant inputs.
            let alpha = [q(2, 1), q(3, 2), q(3, 1)][round % 3];
            let theta = [q(n as i128, 1), q(n as i128, 2), q(1, 1)][(round / 3) % 3];
            let a = alpha.to_f64();
            let t = theta.to_f64();
            let or: Vec<Point> = points
                .iter()
                .map(|(x, h)| (x.clone(), usize::from(*h > 0)))
                .collect();
            let l = winnow(&or, alpha, theta, Winnow::Eliminate, 1_000).unwrap();
            assert!(l.converged);
            let bound = a * k as f64 * (t.ln() / a.ln() + 1.0) + nf / t;
            assert!(
                l.mistakes.len() as f64 <= bound + 1e-9,
                "{} > {bound}",
                l.mistakes.len()
            );
            for (x, y) in &or {
                assert_eq!(crate::ground::net::decide(&l.network, x).unwrap(), *y);
            }
            assert_eq!(apply(&ones(n, theta), &l.edit).unwrap(), l.network);
            // Theorem 9: r of the k relevant inputs, so δ = 1/r and μ_i = 1/r on them.
            let r = 1 + draw(k.min(3) as u64) as usize;
            let delta = 1.0 / r as f64;
            let alpha = q(2 * r as i128 + 1, 2 * r as i128);
            let theta = [q(n as i128, 1), q(1, 1)][round % 2];
            let t = theta.to_f64();
            let rk: Vec<Point> = points
                .iter()
                .map(|(x, h)| (x.clone(), usize::from(*h >= r)))
                .collect();
            let l = winnow(&rk, alpha, theta, Winnow::Demote, 1_000).unwrap();
            let bound = 8.0 / (delta * delta) * (nf / t)
                + (5.0 / delta + 14.0 * t.ln() / (delta * delta)) * (k as f64 / r as f64);
            assert!(
                l.mistakes.len() as f64 <= bound + 1e-9,
                "{} > {bound}",
                l.mistakes.len()
            );
            assert_eq!(apply(&ones(n, theta), &l.edit).unwrap(), l.network);
            if l.converged {
                converged += 1;
                for (x, y) in &rk {
                    assert_eq!(crate::ground::net::decide(&l.network, x).unwrap(), *y);
                }
            }
        }
        assert!(converged > 40, "{converged} of 60 WINNOW2 runs converged");
    }

    #[test]
    fn winnow_refuses() {
        let outside = |r: Result<Learned, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        let overflow = |r: Result<Learned, Error>| matches!(r, Err(Error::Overflow { .. }));
        let points = vec![(ints(&[1, 0]), 1)];
        for alpha in [q(1, 1), q(1, 2), q(-2, 1)] {
            assert!(outside(winnow(&points, alpha, q(1, 1), Winnow::Demote, 1)));
        }
        assert!(outside(winnow(&[], q(2, 1), q(1, 1), Winnow::Demote, 1)));
        assert!(outside(winnow(
            &points,
            q(2, 1),
            q(1, 1),
            Winnow::Demote,
            0
        )));
        assert!(outside(winnow(
            &[(vec![], 1)],
            q(2, 1),
            q(1, 1),
            Winnow::Demote,
            1
        )));
        assert!(outside(winnow(
            &[(ints(&[2, 0]), 1)],
            q(2, 1),
            q(1, 1),
            Winnow::Demote,
            1
        )));
        assert!(outside(winnow(
            &[(ints(&[1, 0]), 2)],
            q(2, 1),
            q(1, 1),
            Winnow::Demote,
            1
        )));
        assert!(outside(winnow(
            &[(ints(&[1, 0]), 1), (ints(&[1]), 1)],
            q(2, 1),
            q(1, 1),
            Winnow::Demote,
            1
        )));
        // Demotion by 7/5 again and again leaves i128.
        let down = vec![(ints(&[1]), 0)];
        assert!(overflow(winnow(
            &down,
            q(7, 5),
            q(-1, 1),
            Winnow::Demote,
            1_000
        )));
        // Promotion: 1 · 2^100 · 2^100 leaves i128.
        let big = Rational::integer(1 << 100);
        let up = vec![(ints(&[1]), 1)];
        assert!(overflow(winnow(
            &up,
            big,
            Rational::integer(i128::MAX),
            Winnow::Eliminate,
            3
        )));
        // The sum: two weights of 2^126 each, after one promotion by 2^126.
        let both = vec![(ints(&[1, 1]), 1)];
        let huge = Rational::integer(1 << 126);
        assert!(overflow(winnow(
            &both,
            huge,
            Rational::integer(i128::MAX),
            Winnow::Eliminate,
            2
        )));
        // s + (−θ): 1 − (−i128::MAX) leaves i128, where s > θ alone would not.
        let tie = vec![(ints(&[1]), 1)];
        assert!(overflow(winnow(
            &tie,
            q(2, 1),
            Rational::integer(-i128::MAX),
            Winnow::Eliminate,
            1
        )));
    }

    #[test]
    fn the_averaged_perceptron_by_hand() {
        // From 0: point 0 (class 0) ties at [0, 0] and class 0 is chosen, its own; point 1 (class
        // 1) ties too, and class 0 is chosen, the one mistake: W = [−1, 1], b = [−1, 1] from step
        // 1 on, and pass 1 makes no mistake. So the parameters are 0 after step 0 and the final
        // ones after every later step: over nT steps the mean is (nT − 1)/nT of the final.
        let points = vec![(ints(&[-1]), 0), (ints(&[1]), 1)];
        let start = zero(2, 1);
        for (passes, mean, run, converged) in [
            (1, q(1, 2), 1, false),
            (2, q(3, 4), 2, true),
            // The run converges after 2 passes; the 8 it does not run hold the final weights.
            (10, q(19, 20), 2, true),
        ] {
            let a = averaged_perceptron(&start, &points, passes).unwrap();
            let plain = perceptron(&start, &points, passes).unwrap();
            let want = |v: &[i128]| -> Vec<Rational> {
                v.iter()
                    .map(|x| Rational::integer(*x).checked_mul(&mean).unwrap())
                    .collect()
            };
            assert_eq!(a.network.layers()[0].w_all(), &want(&[-1, 1])[..]);
            assert_eq!(a.network.layers()[0].b_all(), &want(&[-1, 1])[..]);
            assert_eq!((a.passes, a.converged), (run, converged));
            assert_eq!((plain.passes, plain.converged), (run, converged));
            assert_eq!(a.mistakes, plain.mistakes);
            assert_eq!(apply(&start, &a.edit).unwrap(), a.network);
        }
    }

    #[test]
    fn the_averaged_perceptron_is_the_mean_after_every_point_of_every_pass() {
        let mut rng = Seed(12).stream("averaged perceptron");
        let mut draw = |n: u64| rng.below(n).unwrap();
        let mut averaged_apart = 0;
        for _ in 0..60 {
            let (d, c) = (1 + draw(4) as usize, 2 + draw(3) as usize);
            let points: Vec<Point> = (0..1 + draw(12))
                .map(|_| {
                    let x: Vec<i128> = (0..d).map(|_| draw(7) as i128 - 3).collect();
                    (ints(&x), draw(c as u64) as usize)
                })
                .collect();
            let w0: Vec<Rational> = (0..c * d)
                .map(|_| q(draw(9) as i128 - 4, 1 + draw(3) as i128))
                .collect();
            let b0: Vec<Rational> = (0..c).map(|_| q(draw(5) as i128 - 2, 1)).collect();
            let start = Network::new(vec![Layer::new(
                "L1",
                c,
                d,
                w0.clone(),
                b0.clone(),
                Act::Linear,
            )
            .unwrap()])
            .unwrap();
            let passes = 1 + draw(6) as usize;
            // Collins's γ by its definition: every pass of the T, every point, the parameters
            // after it added whole, then divided by nT.
            let (mut w, mut b) = (w0, b0);
            let (mut sw, mut sb) = (vec![Rational::ZERO; c * d], vec![Rational::ZERO; c]);
            for _ in 0..passes {
                for (x, y) in &points {
                    let sc: Vec<Rational> = (0..c)
                        .map(|r| {
                            let dot = (0..d).fold(Rational::ZERO, |a, j| {
                                a.checked_add(&w[r * d + j].checked_mul(&x[j]).unwrap())
                                    .unwrap()
                            });
                            dot.checked_add(&b[r]).unwrap()
                        })
                        .collect();
                    let z = (0..c).fold(0, |best, r| if sc[r] > sc[best] { r } else { best });
                    if z != *y {
                        for j in 0..d {
                            w[y * d + j] = w[y * d + j].checked_add(&x[j]).unwrap();
                            w[z * d + j] = w[z * d + j].checked_sub(&x[j]).unwrap();
                        }
                        b[*y] = b[*y].checked_add(&Rational::ONE).unwrap();
                        b[z] = b[z].checked_sub(&Rational::ONE).unwrap();
                    }
                    for (s, v) in sw.iter_mut().zip(&w).chain(sb.iter_mut().zip(&b)) {
                        *s = s.checked_add(v).unwrap();
                    }
                }
            }
            let nt = Rational::integer((points.len() * passes) as i128);
            let mean = |s: &[Rational]| -> Vec<Rational> {
                s.iter().map(|v| v.checked_div(&nt).unwrap()).collect()
            };
            let a = averaged_perceptron(&start, &points, passes).unwrap();
            let plain = perceptron(&start, &points, passes).unwrap();
            assert_eq!(a.network.layers()[0].w_all(), &mean(&sw)[..]);
            assert_eq!(a.network.layers()[0].b_all(), &mean(&sb)[..]);
            assert_eq!(
                (&a.mistakes, a.passes, a.converged),
                (&plain.mistakes, plain.passes, plain.converged)
            );
            assert_eq!(apply(&start, &a.edit).unwrap(), a.network);
            averaged_apart += usize::from(a.network != plain.network);
        }
        assert!(
            averaged_apart > 20,
            "{averaged_apart} averages differ from the final"
        );
    }

    #[test]
    fn the_averaged_perceptron_refuses_as_the_perceptron_and_past_2_64_steps() {
        let outside = |r: Result<Learned, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        let overflow = |r: Result<Learned, Error>| matches!(r, Err(Error::Overflow { .. }));
        let points = vec![(ints(&[1]), 1), (ints(&[-1]), 0)];
        assert!(outside(averaged_perceptron(&zero(2, 1), &[], 1)));
        assert!(outside(averaged_perceptron(&zero(2, 1), &points, 0)));
        assert!(outside(averaged_perceptron(&zero(2, 2), &points, 1)));
        assert!(outside(averaged_perceptron(
            &zero(2, 1),
            &[(ints(&[1]), 2)],
            1
        )));
        // Two points a pass for usize::MAX passes: nT passes 2^64. The perceptron itself runs
        // them, and converges in two.
        assert!(overflow(averaged_perceptron(
            &zero(2, 1),
            &points,
            usize::MAX
        )));
        assert!(
            perceptron(&zero(2, 1), &points, usize::MAX)
                .unwrap()
                .converged
        );
    }
}
