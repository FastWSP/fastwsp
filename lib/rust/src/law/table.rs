//! `table`: exhaustive table; functional equality on a domain; agreement, score, majority floor.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - TABLE-EXHAUSTIVE exhaustive table: [`tabulate`], implemented
//! - TABLE-SAME-FUNCTION functional equality on a domain: [`same_function`], implemented
//! - TABLE-AGREEMENT agreement, score, majority floor: `table::agreement, table::majority_floor`, planned
//!
//! A domain gives each input a finite list of values. Its points are every combination, in
//! lexicographic order: the first input changes slowest, as in Python's `itertools.product`. Every
//! point is evaluated exactly, so a table has no sampling error (NB §4.1).

use crate::ground::net::{forward, Network};
use crate::ground::num::Rational;
use crate::Error;

/// Every point of a domain, first input slowest. Each input needs at least one value, and the
/// number of points must fit in `usize`.
fn points(domain: &[Vec<Rational>], inputs: usize) -> Result<Vec<Vec<Rational>>, Error> {
    let refuse = |reason: String| Error::OutsideDomain {
        operation: "a table",
        reason,
    };
    if domain.len() != inputs {
        return Err(refuse(format!(
            "the domain gives {} inputs and the network reads {inputs}",
            domain.len()
        )));
    }
    if let Some(i) = domain.iter().position(Vec::is_empty) {
        return Err(refuse(format!("input {i} has no values")));
    }
    let count = domain
        .iter()
        .try_fold(1usize, |n, v| n.checked_mul(v.len()))
        .ok_or(Error::Overflow {
            operation: "a table",
        })?;
    let mut out = Vec::with_capacity(count);
    let mut at = vec![0usize; domain.len()];
    loop {
        out.push(at.iter().zip(domain).map(|(&i, v)| v[i]).collect());
        // Advance the last input fastest, carrying leftward.
        let mut k = domain.len();
        loop {
            if k == 0 {
                return Ok(out);
            }
            k -= 1;
            at[k] += 1;
            if at[k] < domain[k].len() {
                break;
            }
            at[k] = 0;
        }
    }
}

/// One row of a table: a point and the network's exact outputs there.
pub type Row = (Vec<Rational>, Vec<Rational>);

/// The whole table of a network on a domain: each point with its exact outputs, first input
/// slowest (NB §4.1).
///
/// ```
/// use corewsp::ground::{num::Rational, text::parse};
/// use corewsp::law::table::tabulate;
/// let and = parse("arch 2-1-1 relu linear\nL1.W[:, :] = [1, 1]\nL1.b[:] = [-1]\nL2.W[:, :] = [1]")?;
/// let bits = vec![vec![Rational::ZERO, Rational::ONE]; 2];
/// let outs: Vec<Rational> = tabulate(&and, &bits)?.into_iter().map(|(_, y)| y[0]).collect();
/// assert_eq!(outs, [0, 0, 0, 1].map(Rational::integer));
/// # Ok::<(), corewsp::Error>(())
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
            reason: format!("one network reads {} inputs and the other {}", wa[0], wb[0]),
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::text::parse;

    fn ints(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|&n| Rational::integer(n)).collect()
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
}
