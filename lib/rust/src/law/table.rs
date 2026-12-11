//! `table`: exhaustive table; functional equality on a domain; agreement, score, majority floor.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - TABLE-EXHAUSTIVE exhaustive table: [`tabulate`], implemented
//! - TABLE-SAME-FUNCTION functional equality on a domain: [`same_function`], implemented
//! - TABLE-AGREEMENT agreement, score, majority floor: [`agreement`], [`score`], [`majority_floor`], implemented
//!
//! A domain gives each input a finite list of values. Its points are every combination, in
//! lexicographic order: the first input changes slowest, as in Python's `itertools.product`. Every
//! point is evaluated exactly, so a table has no sampling error (NB §4.1).

use crate::error::amount;
use crate::ground::net::{decide, forward, grid, to_float, Mode, Network};
use crate::ground::num::Float;
use crate::ground::num::Rational;
use crate::Error;

fn points(domain: &[Vec<Rational>], inputs: usize) -> Result<Vec<Vec<Rational>>, Error> {
    grid(domain, inputs)
}

/// One row of a table: a point and the network's exact outputs there.
pub type Row = (Vec<Rational>, Vec<Rational>);

/// The whole table of a network on a domain: each point with its exact outputs, first input
/// slowest (NB §4.1).
///
/// ```
/// use fastwsp::ground::{num::Rational, text::parse};
/// use fastwsp::law::table::tabulate;
/// let and = parse("arch 2-1-1 relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-1]\nL2.W[:, :] = [1]")?;
/// let bits = vec![vec![Rational::ZERO, Rational::ONE]; 2];
/// let outs: Vec<Rational> = tabulate(&and, &bits)?.into_iter().map(|(_, y)| y[0]).collect();
/// assert_eq!(outs, [0, 0, 0, 1].map(Rational::integer));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn tabulate(net: &Network<Rational>, domain: &[Vec<Rational>]) -> Result<Vec<Row>, Error> {
    let inputs = net.widths()[0];
    points(domain, inputs)?
        .into_iter()
        .map(|x| forward(net, &x).map(|y| (x, y)))
        .collect()
}

/// True when the two networks give exactly the same outputs at every point of the domain
/// (NB P3, §14.3). Networks with different numbers of outputs are different functions.
///
/// This decides equality on the domain only, and exactly. It says nothing about points outside it.
pub fn same_function(
    a: &Network<Rational>,
    b: &Network<Rational>,
    domain: &[Vec<Rational>],
) -> Result<bool, Error> {
    let (wa, wb) = (a.widths(), b.widths());
    if wa[0] != wb[0] {
        return Err(Error::OutsideDomain {
            operation: "functional equality",
            reason: format!(
                "one network reads {} and the other {}",
                amount(wa[0], "input"),
                wb[0]
            ),
        });
    }
    if wa.last() != wb.last() {
        return Ok(false);
    }
    for x in points(domain, wa[0])? {
        if forward(a, &x)? != forward(b, &x)? {
            return Ok(false);
        }
    }
    Ok(true)
}

/// A labelled point: an input and the class it should be decided as.
pub type Point = (Vec<Rational>, usize);

fn no_points(operation: &'static str) -> Error {
    Error::OutsideDomain {
        operation,
        reason: "there are no points".into(),
    }
}

/// The share of the points the network decides right: `#{(x, y) : decide(net, x) = y} / n`,
/// exactly (NB P1, §14.1). In `Mode::Float` the decisions are taken in `f64`.
pub fn agreement(net: &Network<Rational>, points: &[Point], mode: Mode) -> Result<Rational, Error> {
    if points.is_empty() {
        return Err(no_points("agreement"));
    }
    let right = match mode {
        Mode::Exact => points.iter().try_fold(0usize, |n, (x, y)| {
            Ok::<_, Error>(n + usize::from(decide(net, x)? == *y))
        })?,
        Mode::Float => {
            let f = to_float(net);
            points.iter().try_fold(0usize, |n, (x, y)| {
                let x: Vec<Float> = x.iter().map(|v| Float(v.to_f64())).collect();
                Ok::<_, Error>(n + usize::from(decide(&f, &x)? == *y))
            })?
        }
        Mode::Interval(_) => {
            return Err(Error::OutsideDomain {
                operation: "agreement",
                reason: "intervals decide nothing; use exact or float mode".into(),
            })
        }
    };
    share(right, points.len(), "agreement")
}

/// The score of a network on a table of values: the share of the rows `(x, y)` where its outputs
/// equal `y` exactly (NB §4.1). On the table of a curve a score of 1 is an error of exactly 0.
pub fn score(net: &Network<Rational>, rows: &[Row]) -> Result<Rational, Error> {
    if rows.is_empty() {
        return Err(no_points("a score"));
    }
    let right = rows.iter().try_fold(0usize, |n, (x, y)| {
        Ok::<_, Error>(n + usize::from(forward(net, x)? == *y))
    })?;
    share(right, rows.len(), "a score")
}

/// The majority floor: the share of the commonest label among the points, the score of always
/// answering it (NB P1, §14.1).
pub fn majority_floor(points: &[Point]) -> Result<Rational, Error> {
    if points.is_empty() {
        return Err(no_points("the majority floor"));
    }
    let mut counts: std::collections::BTreeMap<usize, usize> = std::collections::BTreeMap::new();
    for (_, y) in points {
        *counts.entry(*y).or_default() += 1;
    }
    let most = counts.values().copied().max().unwrap_or(0);
    share(most, points.len(), "the majority floor")
}

fn share(k: usize, n: usize, operation: &'static str) -> Result<Rational, Error> {
    let to = |v: usize| i128::try_from(v).map_err(|_| Error::Overflow { operation });
    Rational::new(to(k)?, to(n)?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::text::parse;

    fn ints(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|&n| Rational::integer(n)).collect()
    }

    const N0: &str = "arch 3-4-4-2 relu relu linear\n\
        L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n\
        L1.b[:] = [1/2, -1, 1/4, 0]\n\
        L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n\
        L2.b[:] = [-1/4, 1/2, 0, 3/4]\n\
        L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n\
        L3.b[:] = [0, 1/4]";

    #[test]
    fn the_n0_table_and_its_agreement() {
        let n0 = parse(N0).unwrap();
        let cube = vec![ints(&[-2, -1, 0, 1, 2]); 3];
        let t = tabulate(&n0, &cube).unwrap();
        assert_eq!(t.len(), 125);
        let q = |n, d| Rational::new(n, d).unwrap();
        assert_eq!(t[0], (ints(&[-2, -2, -2]), vec![q(-9, 8), q(15, 8)]));
        assert_eq!(t[1], (ints(&[-2, -2, -1]), vec![q(-7, 32), q(3, 4)]));
        let points: Vec<Point> = t
            .iter()
            .map(|(x, _)| (x.clone(), decide(&n0, x).unwrap()))
            .collect();
        assert_eq!(agreement(&n0, &points, Mode::Exact).unwrap(), Rational::ONE);
        assert_eq!(agreement(&n0, &points, Mode::Float).unwrap(), Rational::ONE);
        assert_eq!(majority_floor(&points).unwrap(), q(3, 5));
        let flipped: Vec<Point> = points
            .iter()
            .enumerate()
            .map(|(i, (x, y))| (x.clone(), if i % 5 == 0 { 1 - y } else { *y }))
            .collect();
        assert_eq!(agreement(&n0, &flipped, Mode::Exact).unwrap(), q(4, 5));
        assert_eq!(majority_floor(&flipped).unwrap(), q(69, 125));
        assert_eq!(
            agreement(&n0, &[], Mode::Exact).unwrap_err().name(),
            "OutsideDomain"
        );
        assert_eq!(majority_floor(&[]).unwrap_err().name(), "OutsideDomain");
    }

    #[test]
    fn points_run_first_input_slowest() {
        let net = parse("arch 2-1 linear\nL1.W[:, :] = [10, 1]").unwrap();
        let t = tabulate(&net, &[ints(&[0, 1]), ints(&[0, 1, 2])]).unwrap();
        let xs: Vec<Vec<Rational>> = t.iter().map(|(x, _)| x.clone()).collect();
        let ys: Vec<Rational> = t.iter().map(|(_, y)| y[0]).collect();
        assert_eq!(xs.len(), 6);
        assert_eq!(xs[1], ints(&[0, 1]));
        assert_eq!(xs[3], ints(&[1, 0]));
        assert_eq!(ys, ints(&[0, 1, 2, 10, 11, 12]));
    }

    #[test]
    fn a_domain_must_fit_the_network() {
        let net = parse("arch 2-1 linear").unwrap();
        for d in [vec![ints(&[0])], vec![ints(&[0]), vec![]]] {
            assert_eq!(tabulate(&net, &d).unwrap_err().name(), "OutsideDomain");
        }
    }

    #[test]
    fn same_function_is_exact_on_the_domain() {
        // relu(x) + relu(-x) - |x| ... two writings of |x|, and one of x.
        let abs_a =
            parse("arch 1-2-1 relu linear\nL1.W[:, :] = [1, -1]\nL2.W[:, :] = [1, 1]").unwrap();
        let abs_b =
            parse("arch 1-2-1 relu linear\nL1.W[:, :] = [-2, 2]\nL2.W[:, :] = [1/2, 1/2]").unwrap();
        let ident =
            parse("arch 1-2-1 relu linear\nL1.W[:, :] = [1, -1]\nL2.W[:, :] = [1, -1]").unwrap();
        let d = [ints(&[-3, -2, -1, 0, 1, 2, 3])];
        assert!(same_function(&abs_a, &abs_b, &d).unwrap());
        assert!(!same_function(&abs_a, &ident, &d).unwrap());
        // On the non-negative inputs alone, |x| and x are the same function.
        assert!(same_function(&abs_a, &ident, &[ints(&[0, 1, 2])]).unwrap());
        let two_out = parse("arch 1-2 linear").unwrap();
        assert!(!same_function(&abs_a, &two_out, &d).unwrap());
    }

    #[test]
    fn a_score_counts_the_rows_matched_exactly() {
        let abs =
            parse("arch 1-2-1 relu linear\nL1.W[:, :] = [1, -1]\nL2.W[:, :] = [1, 1]").unwrap();
        let rows: Vec<Row> = [(-2, 2), (-1, 1), (0, 0), (1, 1), (2, 3)]
            .iter()
            .map(|&(x, y)| (ints(&[x]), ints(&[y])))
            .collect();
        assert_eq!(score(&abs, &rows).unwrap(), Rational::new(4, 5).unwrap());
        assert_eq!(score(&abs, &[]).unwrap_err().name(), "OutsideDomain");
    }

    #[test]
    fn networks_that_read_different_inputs_are_not_compared() {
        let (one, two) = (
            parse("arch 1-1 linear").unwrap(),
            parse("arch 2-1 linear").unwrap(),
        );
        match same_function(&one, &two, &[ints(&[0, 1])]) {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, "functional equality");
                assert_eq!(reason, "one network reads 1 input and the other 2");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn intervals_give_no_agreement() {
        let net = parse("arch 1-1 linear").unwrap();
        match agreement(&net, &[(ints(&[0]), 0)], Mode::Interval(Rational::ZERO)) {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, "agreement");
                assert_eq!(reason, "intervals decide nothing; use exact or float mode");
            }
            other => panic!("{other:?}"),
        }
    }
}
