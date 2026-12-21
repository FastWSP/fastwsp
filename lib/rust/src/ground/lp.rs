//! `lp`: linear programs, exact and certified.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - LP-SIMPLEX linear programs, exact and certified: [`maximize`], [`verify`], [`Solution`], [`Row`], implemented
//!
//! A linear program here is `max g · x` subject to rows `a_r · x ≤ β_r`, with `x` free in Qⁿ.
//! Its dual is `min Σ u_r β_r` subject to `Σ u_r a_r = g`, `u ≥ 0`. Each may be feasible or not,
//! and both may be infeasible (Dantzig 1963, §6-3). [`maximize`] tells the cases apart and gives
//! each answer with what proves it:
//! - **optimal**: a point `x` that meets every row, and multipliers `u ≥ 0` with `Σ u_r a_r = g`
//!   and `g · x = Σ u_r β_r`. Every point that meets the rows has `g · x ≤ Σ u_r β_r` (weak
//!   duality), so no point does better;
//! - **unbounded**: a point `x` that meets every row, and a ray along which every row stays met,
//!   `a_r · ray ≤ 0`, and the objective grows, `g · ray > 0`;
//! - **infeasible**: multipliers `y ≥ 0` with `Σ y_r a_r = 0` and `Σ y_r β_r < 0`, so the rows,
//!   added with them, say `0 ≤ Σ y_r β_r < 0` (Farkas), whether or not the dual is feasible.
//!
//! [`verify`] checks an answer's certificate against the rows alone, exactly.
//!
//! **The method** is the simplex method in exact rationals, on the dual: two phases as Dantzig
//! (1963, §5-2) sets them out, each right side made non-negative, one artificial variable a
//! row, Phase I minimizing their sum, artificials left at zero pivoted out and a row with no
//! real entry deleted as redundant. The pivot is Bland's Rule I (1977): the entering column is
//! the first with a negative reduced cost, and among the rows tied at the least ratio the
//! leaving one is that whose basic variable has the least index, so the method cannot cycle.
//! Every pivot is exact, so the ties are exact and the theorem holds as stated. The point `x`
//! solves the rows the final basis holds tight; where they do not fix every coordinate, the free
//! ones are 0, and every such point is optimal.

use crate::ground::num::Rational;
use crate::Error;

/// A row `a · x ≤ β`: its coefficients and its right side.
pub type Row = (Vec<Rational>, Rational);

/// What a linear program `max g · x` subject to rows `a_r · x ≤ β_r` gives, each answer with its
/// certificate. See the module's documentation for what each proves.
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Solution {
    /// The maximum `value`, a point `x` that attains it, and multipliers `u`, one for each row,
    /// whose `Σ u_r β_r` is it.
    Optimal {
        /// The maximum of `g · x`.
        value: Rational,
        /// A point that meets every row and attains it.
        x: Vec<Rational>,
        /// One multiplier for each row: `u ≥ 0` and `Σ u_r a_r = g`.
        u: Vec<Rational>,
    },
    /// A point `x` that meets every row, and a `ray` with `a_r · ray ≤ 0` for every row and
    /// `g · ray > 0`.
    Unbounded {
        /// A point that meets every row.
        x: Vec<Rational>,
        /// A direction every row allows and the objective grows along.
        ray: Vec<Rational>,
    },
    /// Multipliers `y`, one for each row, with `y ≥ 0`, `Σ y_r a_r = 0` and `Σ y_r β_r < 0`.
    Infeasible {
        /// One multiplier for each row.
        y: Vec<Rational>,
    },
}

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: "a linear program",
        reason: reason.into(),
    }
}

/// One pivot of the tableau on `(row, col)`.
fn pivot(
    t: &mut [Vec<Rational>],
    basis: &mut [usize],
    row: usize,
    col: usize,
) -> Result<(), Error> {
    let p = t[row][col];
    for v in t[row].iter_mut() {
        *v = v.checked_div(&p)?;
    }
    let pivot_row = t[row].clone();
    for (i, r) in t.iter_mut().enumerate() {
        let f = r[col];
        if i == row || f == Rational::ZERO {
            continue;
        }
        for (v, q) in r.iter_mut().zip(&pivot_row) {
            *v = v.checked_sub(&f.checked_mul(q)?)?;
        }
    }
    basis[row] = col;
    Ok(())
}

/// Minimizes `cost · v` over the tableau's columns `allowed`, from a feasible basis, by Bland's
/// rule. `Ok(None)` at the minimum; `Ok(Some(j))` when it is unbounded below along column `j`,
/// which has no positive entry.
fn simplex(
    t: &mut [Vec<Rational>],
    basis: &mut [usize],
    cost: &[Rational],
    allowed: usize,
) -> Result<Option<usize>, Error> {
    // With no rows there is no right side to read; nothing then leaves, so it is never read.
    let rhs = t.first().map_or(0, |r| r.len() - 1);
    loop {
        let mut enter = None;
        for j in 0..allowed {
            if basis.contains(&j) {
                continue;
            }
            let mut d = cost[j];
            for (i, b) in basis.iter().enumerate() {
                d = d.checked_sub(&cost[*b].checked_mul(&t[i][j])?)?;
            }
            if d < Rational::ZERO {
                enter = Some(j);
                break;
            }
        }
        let Some(j) = enter else { return Ok(None) };
        let mut leave: Option<(usize, Rational)> = None;
        for i in 0..t.len() {
            if t[i][j] > Rational::ZERO {
                let ratio = t[i][rhs].checked_div(&t[i][j])?;
                let better = match &leave {
                    None => true,
                    Some((k, r)) => ratio < *r || (ratio == *r && basis[i] < basis[*k]),
                };
                if better {
                    leave = Some((i, ratio));
                }
            }
        }
        let Some((i, _)) = leave else {
            return Ok(Some(j));
        };
        pivot(t, basis, i, j)?;
    }
}

/// A solution of `a_r · x = β_r` over `n` coordinates for linearly independent rows, by exact
/// elimination; a coordinate no row fixes is 0.
fn solve(rows: &[&Row], n: usize) -> Result<Vec<Rational>, Error> {
    let mut m: Vec<Vec<Rational>> = rows
        .iter()
        .map(|(a, b)| [a.clone(), vec![*b]].concat())
        .collect();
    let mut fixed = Vec::with_capacity(m.len());
    for c in 0..n {
        let r = fixed.len();
        if r == m.len() {
            break;
        }
        let Some(p) = (r..m.len()).find(|&i| m[i][c] != Rational::ZERO) else {
            continue;
        };
        m.swap(r, p);
        let pv = m[r][c];
        for v in m[r].iter_mut() {
            *v = v.checked_div(&pv)?;
        }
        let pr = m[r].clone();
        for (i, row) in m.iter_mut().enumerate() {
            let f = row[c];
            if i != r && f != Rational::ZERO {
                for (v, q) in row.iter_mut().zip(&pr) {
                    *v = v.checked_sub(&f.checked_mul(q)?)?;
                }
            }
        }
        fixed.push(c);
    }
    let mut x = vec![Rational::ZERO; n];
    for (r, c) in fixed.into_iter().enumerate() {
        x[c] = m[r][n];
    }
    Ok(x)
}

/// What the dual `min Σ u_r β_r` subject to `Σ u_r a_r = g`, `u ≥ 0` gives.
enum Dual {
    /// Its minimum, its multipliers and the rows its basis holds tight.
    Optimal {
        value: Rational,
        u: Vec<Rational>,
        tight: Vec<usize>,
    },
    /// No multipliers combine to `g`: a ray `d` with `a_r · d ≤ 0` for every row and `g · d > 0`.
    Infeasible(Vec<Rational>),
    /// Unbounded below along `y ≥ 0` with `Σ y_r a_r = 0` and `Σ y_r β_r < 0`.
    Unbounded(Vec<Rational>),
}

/// The dual of `max g · x` subject to `rows`, by two-phase simplex in exact rationals.
fn dual(rows: &[Row], g: &[Rational]) -> Result<Dual, Error> {
    let (n, m) = (g.len(), rows.len());
    // n equations over m multipliers and n artificials, each right side made non-negative.
    let signs: Vec<Rational> = g
        .iter()
        .map(|gi| {
            if *gi < Rational::ZERO {
                Rational::integer(-1)
            } else {
                Rational::ONE
            }
        })
        .collect();
    let mut t: Vec<Vec<Rational>> = Vec::with_capacity(n);
    for (i, (gi, sign)) in g.iter().zip(&signs).enumerate() {
        let mut r: Vec<Rational> = rows
            .iter()
            .map(|(a, _)| a[i].checked_mul(sign))
            .collect::<Result<_, _>>()?;
        r.extend((0..n).map(|k| {
            if k == i {
                Rational::ONE
            } else {
                Rational::ZERO
            }
        }));
        r.push(gi.checked_mul(sign)?);
        t.push(r);
    }
    let mut basis: Vec<usize> = (m..m + n).collect();
    let phase1: Vec<Rational> = (0..m + n)
        .map(|j| if j < m { Rational::ZERO } else { Rational::ONE })
        .collect();
    simplex(&mut t, &mut basis, &phase1, m + n)?;
    if t.iter()
        .zip(&basis)
        .any(|(r, b)| *b >= m && r[m + n] != Rational::ZERO)
    {
        // Phase I's multipliers π, read from the artificial columns, where the basis's inverse
        // stands; d = S·π has a_r · d ≤ 0 (each real column's reduced cost) and g · d = w > 0.
        let mut d = Vec::with_capacity(n);
        for (k, sign) in signs.iter().enumerate() {
            let mut pi = Rational::ZERO;
            for (r, b) in t.iter().zip(&basis) {
                if *b >= m {
                    pi = pi.checked_add(&r[m + k])?;
                }
            }
            d.push(pi.checked_mul(sign)?);
        }
        return Ok(Dual::Infeasible(d));
    }
    // Artificials left at zero leave the basis; a row with no real column is redundant.
    let mut i = 0;
    while i < t.len() {
        if basis[i] >= m {
            match (0..m).find(|&j| t[i][j] != Rational::ZERO) {
                Some(j) => pivot(&mut t, &mut basis, i, j)?,
                None => {
                    t.remove(i);
                    basis.remove(i);
                    continue;
                }
            }
        }
        i += 1;
    }
    let cost: Vec<Rational> = rows
        .iter()
        .map(|(_, b)| *b)
        .chain((0..n).map(|_| Rational::ZERO))
        .collect();
    if let Some(j) = simplex(&mut t, &mut basis, &cost, m)? {
        // The ray of column j: 1 on it, and -t[i][j] ≥ 0 on each basic multiplier.
        let mut y = vec![Rational::ZERO; m];
        y[j] = Rational::ONE;
        for (r, b) in t.iter().zip(&basis) {
            y[*b] = r[j].checked_neg()?;
        }
        return Ok(Dual::Unbounded(y));
    }
    let mut u = vec![Rational::ZERO; m];
    for (r, b) in t.iter().zip(&basis) {
        u[*b] = r[m + n];
    }
    let mut value = Rational::ZERO;
    for (ur, (_, b)) in u.iter().zip(rows) {
        value = value.checked_add(&ur.checked_mul(b)?)?;
    }
    Ok(Dual::Optimal {
        value,
        u,
        tight: basis,
    })
}

/// The width of the rows, which must be `g`'s.
fn check(rows: &[Row], g: &[Rational]) -> Result<(), Error> {
    match rows.iter().position(|(a, _)| a.len() != g.len()) {
        Some(r) => Err(refuse(format!(
            "row {r} has {} coefficients for {} variables",
            rows[r].0.len(),
            g.len()
        ))),
        None => Ok(()),
    }
}

/// `max g · x` subject to `a_r · x ≤ β_r` for each row, `x` free: optimal, unbounded or
/// infeasible, each with its certificate (see the module's documentation).
///
/// Refused with `OutsideDomain` when a row's width is not `g`'s, and with `Overflow` when a
/// number of the solution, or of a step to it, needs more than 128 bits.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lp::{maximize, Solution};
/// use fastwsp::ground::num::Rational;
///
/// // max x + y subject to x ≤ 1 and y ≤ 2.
/// let r = Rational::integer;
/// let rows = vec![(vec![r(1), r(0)], r(1)), (vec![r(0), r(1)], r(2))];
/// let Solution::Optimal { value, x, .. } = maximize(&rows, &[r(1), r(1)])? else {
///     panic!("the program is feasible and bounded");
/// };
/// assert_eq!((value, x), (r(3), vec![r(1), r(2)]));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn maximize(rows: &[Row], g: &[Rational]) -> Result<Solution, Error> {
    check(rows, g)?;
    let point = |tight: &[usize]| {
        let tight: Vec<&Row> = tight.iter().map(|b| &rows[*b]).collect();
        solve(&tight, g.len())
    };
    match dual(rows, g)? {
        Dual::Optimal { value, u, tight } => Ok(Solution::Optimal {
            value,
            x: point(&tight)?,
            u,
        }),
        Dual::Unbounded(y) => Ok(Solution::Infeasible { y }),
        // The dual is infeasible, so the primal is unbounded if it has a point at all. Whether it
        // has one is the program with g = 0, whose dual u = 0 always meets.
        Dual::Infeasible(ray) => match dual(rows, &vec![Rational::ZERO; g.len()])? {
            Dual::Optimal { tight, .. } => Ok(Solution::Unbounded {
                x: point(&tight)?,
                ray,
            }),
            Dual::Unbounded(y) => Ok(Solution::Infeasible { y }),
            Dual::Infeasible(_) => Err(refuse(
                "the dual of a zero objective has no multipliers, which cannot happen",
            )),
        },
    }
}

fn dot(a: &[Rational], b: &[Rational]) -> Result<Rational, Error> {
    let mut s = Rational::ZERO;
    for (x, y) in a.iter().zip(b) {
        s = s.checked_add(&x.checked_mul(y)?)?;
    }
    Ok(s)
}

/// `Σ w_r a_r`, the rows combined by `w`.
fn combined(rows: &[Row], w: &[Rational], n: usize) -> Result<Vec<Rational>, Error> {
    let mut sum = vec![Rational::ZERO; n];
    for (wr, (a, _)) in w.iter().zip(rows) {
        for (s, ar) in sum.iter_mut().zip(a) {
            *s = s.checked_add(&wr.checked_mul(ar)?)?;
        }
    }
    Ok(sum)
}

/// The reasons `x` does not meet the rows.
fn unmet(rows: &[Row], x: &[Rational], name: &str) -> Result<Vec<String>, Error> {
    let mut reasons = Vec::new();
    for (r, (a, b)) in rows.iter().enumerate() {
        let ax = dot(a, x)?;
        if ax > *b {
            reasons.push(format!(
                "{name} does not meet row {r}: a · {name} = {ax} > {b}"
            ));
        }
    }
    Ok(reasons)
}

/// The reasons a multiplier is negative.
fn negative(w: &[Rational], name: &str) -> Vec<String> {
    w.iter()
        .enumerate()
        .filter(|(_, v)| **v < Rational::ZERO)
        .map(|(r, v)| format!("{name}[{r}] = {v} is negative"))
        .collect()
}

/// The reasons `solution`'s certificate does not hold for `max g · x` subject to `rows`, checked
/// exactly against the rows alone; empty when it holds. A vector of the wrong length is a reason.
///
/// Refused as [`maximize`] refuses a program, and with `Overflow` when a sum needs more than 128
/// bits.
pub fn verify(rows: &[Row], g: &[Rational], solution: &Solution) -> Result<Vec<String>, Error> {
    check(rows, g)?;
    let (n, m) = (g.len(), rows.len());
    let length = |v: &[Rational], name: &str, want: usize, of: &str| {
        (v.len() != want).then(|| format!("{name} has {} entries for {want} {of}", v.len()))
    };
    let mut reasons = Vec::new();
    match solution {
        Solution::Optimal { value, x, u } => {
            reasons.extend(length(x, "x", n, "variables"));
            reasons.extend(length(u, "u", m, "rows"));
            if !reasons.is_empty() {
                return Ok(reasons);
            }
            reasons.extend(unmet(rows, x, "x")?);
            reasons.extend(negative(u, "u"));
            if combined(rows, u, n)? != g {
                reasons.push("the rows combined by u are not g".into());
            }
            let gx = dot(g, x)?;
            if gx != *value {
                reasons.push(format!("g · x = {gx}, not the value {value}"));
            }
            let ub = dot(u, &rows.iter().map(|(_, b)| *b).collect::<Vec<_>>())?;
            if ub != *value {
                reasons.push(format!("Σ u_r β_r = {ub}, not the value {value}"));
            }
        }
        Solution::Unbounded { x, ray } => {
            reasons.extend(length(x, "x", n, "variables"));
            reasons.extend(length(ray, "the ray", n, "variables"));
            if !reasons.is_empty() {
                return Ok(reasons);
            }
            reasons.extend(unmet(rows, x, "x")?);
            for (r, (a, _)) in rows.iter().enumerate() {
                let ad = dot(a, ray)?;
                if ad > Rational::ZERO {
                    reasons.push(format!("the ray leaves row {r}: a · ray = {ad} > 0"));
                }
            }
            let gd = dot(g, ray)?;
            if gd <= Rational::ZERO {
                reasons.push(format!("g · ray = {gd}, not positive"));
            }
        }
        Solution::Infeasible { y } => {
            reasons.extend(length(y, "y", m, "rows"));
            if !reasons.is_empty() {
                return Ok(reasons);
            }
            reasons.extend(negative(y, "y"));
            if combined(rows, y, n)?.iter().any(|v| *v != Rational::ZERO) {
                reasons.push("the rows combined by y are not 0".into());
            }
            let yb = dot(y, &rows.iter().map(|(_, b)| *b).collect::<Vec<_>>())?;
            if yb >= Rational::ZERO {
                reasons.push(format!("Σ y_r β_r = {yb}, not negative"));
            }
        }
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::seed::Seed;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn ints(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|x| Rational::integer(*x)).collect()
    }

    fn rows(r: &[(&[i128], i128)]) -> Vec<Row> {
        r.iter()
            .map(|(a, b)| (ints(a), Rational::integer(*b)))
            .collect()
    }

    /// The answer, after its certificate is checked.
    fn solved(r: &[Row], g: &[Rational]) -> Solution {
        let s = maximize(r, g).unwrap();
        assert_eq!(verify(r, g, &s).unwrap(), Vec::<String>::new(), "{s:?}");
        s
    }

    #[test]
    fn the_four_cases_of_primal_and_dual_are_told_apart() {
        // (a) Both feasible: max x0 + x1 with x0 + 2 x1 <= 4, 3 x0 + x1 <= 6, x >= 0.
        let r = rows(&[(&[1, 2], 4), (&[3, 1], 6), (&[-1, 0], 0), (&[0, -1], 0)]);
        assert_eq!(
            solved(&r, &ints(&[1, 1])),
            Solution::Optimal {
                value: q(14, 5),
                x: vec![q(8, 5), q(6, 5)],
                u: vec![q(2, 5), q(1, 5), Rational::ZERO, Rational::ZERO],
            }
        );
        // (b) The primal feasible, the dual not: max x0 with x0 >= 0.
        let s = solved(&rows(&[(&[-1], 0)]), &ints(&[1]));
        assert!(matches!(s, Solution::Unbounded { .. }), "{s:?}");
        // (c) The primal infeasible, the dual feasible: x0 <= -1 and x0 >= 0, max x0.
        let r = rows(&[(&[1], -1), (&[-1], 0)]);
        assert_eq!(
            solved(&r, &ints(&[1])),
            Solution::Infeasible { y: ints(&[1, 1]) }
        );
        // (d) Both infeasible: the same rows, and g = (0, 1) on a variable no row holds.
        let r = rows(&[(&[1, 0], -1), (&[-1, 0], 0)]);
        assert_eq!(
            solved(&r, &ints(&[0, 1])),
            Solution::Infeasible { y: ints(&[1, 1]) }
        );
    }

    #[test]
    fn a_minimum_is_the_maximum_of_the_negated_objective() {
        // min x0 + 2 x1 with x0 + x1 >= 2, x0 <= 3, x >= 0: at (2, 0), the value 2.
        let r = rows(&[(&[-1, -1], -2), (&[1, 0], 3), (&[-1, 0], 0), (&[0, -1], 0)]);
        match solved(&r, &ints(&[-1, -2])) {
            Solution::Optimal { value, x, .. } => assert_eq!((value, x), (q(-2, 1), ints(&[2, 0]))),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_coordinate_no_row_fixes_is_zero_at_the_optimum() {
        // max x0 with 0 <= x0 <= 1, x1 in no row: the maximum 1, at (1, 0).
        let r = rows(&[(&[1, 0], 1), (&[-1, 0], 0)]);
        assert_eq!(
            solved(&r, &ints(&[1, 0])),
            Solution::Optimal {
                value: Rational::ONE,
                x: ints(&[1, 0]),
                u: ints(&[1, 0]),
            }
        );
        // Repeated and dependent rows: x0 + x1 <= 2 three ways, max x0 + x1.
        let r = rows(&[(&[1, 1], 2), (&[2, 2], 4), (&[1, 1], 2), (&[-1, 0], 0)]);
        match solved(&r, &ints(&[1, 1])) {
            Solution::Optimal { value, .. } => assert_eq!(value, q(2, 1)),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn no_variables_or_no_rows_is_still_one_of_the_three() {
        // No variables: the rows say 0 <= β, true or not.
        assert_eq!(
            solved(&rows(&[(&[], 0), (&[], 3)]), &[]),
            Solution::Optimal {
                value: Rational::ZERO,
                x: vec![],
                u: ints(&[0, 0]),
            }
        );
        assert_eq!(
            solved(&rows(&[(&[], 3), (&[], -1)]), &[]),
            Solution::Infeasible { y: ints(&[0, 1]) }
        );
        // No rows: unbounded along g's signs, or 0 when g is 0.
        assert_eq!(
            solved(&[], &ints(&[2, -3, 0])),
            Solution::Unbounded {
                x: ints(&[0, 0, 0]),
                ray: ints(&[1, -1, 1]),
            }
        );
        assert_eq!(
            solved(&[], &ints(&[0, 0])),
            Solution::Optimal {
                value: Rational::ZERO,
                x: ints(&[0, 0]),
                u: vec![],
            }
        );
        assert_eq!(
            solved(&[], &[]),
            Solution::Optimal {
                value: Rational::ZERO,
                x: vec![],
                u: vec![],
            }
        );
    }

    #[test]
    fn a_row_of_the_wrong_width_is_refused() {
        for e in [
            maximize(&rows(&[(&[1, 0], 1), (&[1], 1)]), &ints(&[1, 1])).unwrap_err(),
            verify(
                &rows(&[(&[1], 1)]),
                &ints(&[1, 1]),
                &Solution::Infeasible { y: vec![] },
            )
            .unwrap_err(),
        ] {
            assert!(
                matches!(
                    e,
                    Error::OutsideDomain {
                        operation: "a linear program",
                        ..
                    }
                ),
                "{e:?}"
            );
        }
    }

    #[test]
    fn a_certificate_that_does_not_hold_is_given_its_reasons() {
        let r = rows(&[(&[1, 2], 4), (&[3, 1], 6), (&[-1, 0], 0), (&[0, -1], 0)]);
        let g = ints(&[1, 1]);
        let Solution::Optimal { value, x, u } = maximize(&r, &g).unwrap() else {
            panic!("optimal");
        };
        let check = |s: Solution| verify(&r, &g, &s).unwrap();
        // A point past a row, a negative multiplier, the wrong value, a vector of the wrong length.
        let past = check(Solution::Optimal {
            value,
            x: ints(&[4, 0]),
            u: u.clone(),
        });
        assert!(
            past.iter().any(|m| m.starts_with("x does not meet row 1")),
            "{past:?}"
        );
        let mut minus = u.clone();
        minus[2] = q(-1, 1);
        assert!(check(Solution::Optimal {
            value,
            x: x.clone(),
            u: minus
        })
        .iter()
        .any(|m| m == "u[2] = -1 is negative"));
        let wrong = check(Solution::Optimal {
            value: q(3, 1),
            x: x.clone(),
            u: u.clone(),
        });
        assert_eq!(wrong.len(), 2, "{wrong:?}");
        assert_eq!(
            check(Solution::Optimal {
                value,
                x: vec![],
                u: u.clone()
            }),
            ["x has 0 entries for 2 variables"]
        );
        // A ray every row does not allow, and multipliers that do not prove infeasibility.
        let leaves = check(Solution::Unbounded {
            x: x.clone(),
            ray: ints(&[1, 0]),
        });
        assert!(
            leaves.iter().any(|m| m.starts_with("the ray leaves row 0")),
            "{leaves:?}"
        );
        let zero = check(Solution::Infeasible {
            y: ints(&[0, 0, 0, 0]),
        });
        assert_eq!(zero, ["Σ y_r β_r = 0, not negative"]);
        let unbalanced = check(Solution::Infeasible {
            y: ints(&[1, 0, 0, 0]),
        });
        assert!(unbalanced.contains(&"the rows combined by y are not 0".to_string()));
    }

    #[test]
    fn every_answer_over_random_programs_carries_a_certificate_that_holds() {
        // Small programs of every kind: 1 to 3 variables, 0 to 5 rows, entries in -3..=3,
        // right sides in -4..=4, so infeasible, unbounded and optimal all occur.
        let mut s = Seed(20_261_220).stream("lp.random");
        let mut seen = [0usize; 3];
        for _ in 0..3000 {
            let n = 1 + s.below(3).unwrap() as usize;
            let m = s.below(6).unwrap() as usize;
            let mut draw = |k: u64, lo: i128| Rational::integer(s.below(k).unwrap() as i128 + lo);
            let r: Vec<Row> = (0..m)
                .map(|_| ((0..n).map(|_| draw(7, -3)).collect(), draw(9, -4)))
                .collect();
            let g: Vec<Rational> = (0..n).map(|_| draw(7, -3)).collect();
            match solved(&r, &g) {
                Solution::Optimal { .. } => seen[0] += 1,
                Solution::Unbounded { .. } => seen[1] += 1,
                Solution::Infeasible { .. } => seen[2] += 1,
            }
        }
        assert!(seen.iter().all(|&k| k > 100), "{seen:?}");
    }

    #[test]
    fn extreme_numbers_are_exact_or_refused_as_overflow() {
        let (max, min) = (i128::MAX, i128::MIN + 1);
        // max x0 with x0 <= i128::MAX, -x0 <= 0: exact at the largest i128.
        let r: Vec<Row> = vec![
            (ints(&[1]), Rational::integer(max)),
            (ints(&[-1]), Rational::ZERO),
        ];
        match solved(&r, &ints(&[1])) {
            Solution::Optimal { value, x, .. } => {
                assert_eq!((value, x), (Rational::integer(max), ints(&[max])))
            }
            other => panic!("{other:?}"),
        }
        // A step whose product passes 128 bits is refused, never wrapped.
        let r: Vec<Row> = vec![
            (ints(&[max, 1]), Rational::integer(max)),
            (ints(&[1, max]), Rational::integer(max)),
            (ints(&[-1, 0]), Rational::ZERO),
            (ints(&[0, -1]), Rational::ZERO),
        ];
        match maximize(&r, &ints(&[min, max])) {
            Ok(s) => assert_eq!(
                verify(&r, &ints(&[min, max]), &s).unwrap(),
                Vec::<String>::new()
            ),
            Err(e) => assert!(matches!(e, Error::Overflow { .. }), "{e:?}"),
        }
    }
}
