//! `repair`: visible faults by structure; invisible faults by class enumeration; repair guided by a reading.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - REPAIR-VISIBLE visible faults by structure: [`visible`], implemented
//! - REPAIR-INVISIBLE invisible faults by class enumeration: [`invisible`], [`invisible_candidates`], implemented
//! - REPAIR-BY-READING repair guided by a reading: [`from_reading`], implemented
//!
//! Three repairs that need no model. Each takes the faulty network, the specification as a
//! [`RuleList`] and the domain it holds on, and is judged by one rule: **a repair agrees with the
//! specification at every point of the domain**. Each answers:
//! - `Some((net, None))` when the network already agrees: it is returned unchanged, with no move;
//! - `Some((repaired, Some(move)))` when it repairs, with the [`Move`] it made;
//! - `None` when it cannot repair.

use crate::ground::net::{Layer, Network};
use crate::ground::num::Rational;
use crate::know::read::{by_structure, grade, RuleList};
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

fn gcd(a: i128, b: i128) -> i128 {
    if b == 0 {
        a.abs()
    } else {
        gcd(b, a % b)
    }
}

/// The repair of a visible fault by structure. A network that agrees is left as it is. Else it
/// makes two kinds of change, and keeps them only if the result agrees fully:
/// - every first-layer unit whose weights and bias are whole, with a common factor `g > 1`, is
///   divided by `g`;
/// - every output bias is set to the margin law's value (NB §3.4): 1 on the specification's
///   default, 0 elsewhere.
///
/// The move is the edit program of the changes made.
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
        let g = whole.map_or(1, |v| v.iter().fold(0, |g, &x| gcd(g, x)));
        if g > 1 {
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::edit::apply;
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
}
