//! `lp`: linear programs, exact and certified.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - LP-SIMPLEX linear programs, exact and certified: [`maximize`], [`verify`], [`Solution`], [`Row`], implemented
//! - LP-STRICT rows, strict ones included: a point, or multipliers that refute them: [`feasible`], [`verify_feasible`], [`Feasible`], [`feasible_bytes`], [`feasible_read`], [`feasible_digest`], implemented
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
//!
//! **Rows with strict ones.** [`feasible`] takes rows and, beside each, a mark that makes it
//! `a_r · x < β_r`, and says whether one point meets them all. The answer is proved either way:
//! a point with the gap it keeps from every strict row, or multipliers `y ≥ 0` with
//! `Σ y_r a_r = 0` that add the rows to `0 ≤ Σ y_r β_r < 0`, or to `0 < 0` where the sum is 0
//! and a strict row is among those used. Dantzig (1963, §6-4) gives both alternatives in
//! homogeneous form, as Theorems 6 and 8; the form with right sides and marks is derived from
//! [`maximize`]'s certificates. [`verify_feasible`] checks an answer against the rows and the
//! marks alone, and [`Feasible`] has canonical bytes and a digest.

use std::cmp::Ordering;

use crate::ground::num::Rational;
use crate::ground::text::{hex, Sha256};
use crate::ground::wide::{WideInteger, WideRational, MAX_LIMBS};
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

/// What rows `a_r · x ≤ β_r`, some of them marked strict (`a_r · x < β_r`), give: a point that
/// meets them all, or multipliers that refute them. Either is its own proof, and
/// [`verify_feasible`] checks it against the rows and the marks alone.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lp::{feasible, Feasible};
/// use fastwsp::ground::num::Rational;
///
/// // x < 1 and x ≥ 1: the two rows, added, say 0 < 0.
/// let r = Rational::integer;
/// let rows = vec![(vec![r(1)], r(1)), (vec![r(-1)], r(-1))];
/// let answer = feasible(&rows, &[true, false])?;
/// assert_eq!(answer, Feasible::None { y: vec![r(1), r(1)] });
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Feasible {
    /// Every row is met at `x`, the strict ones by at least `gap`, which is above zero.
    Point {
        /// A point that meets every row.
        x: Vec<Rational>,
        /// What every strict row keeps, `a_r · x + gap ≤ β_r`: above zero, and from [`feasible`]
        /// the largest there is up to 1.
        gap: Rational,
    },
    /// No point meets the rows: one multiplier a row, `y ≥ 0`, `Σ y_r a_r = 0`, and
    /// `Σ y_r β_r < 0`, or `Σ y_r β_r = 0` with a strict row among those `y` uses.
    None {
        /// One multiplier for each row.
        y: Vec<Rational>,
    },
}

/// The header line of an answer's bytes, padded with spaces so that the line and its line feed
/// fill a multiple of 8 bytes.
fn feasible_header(word: &str, count: usize) -> String {
    let mut head = format!("feasible {word} {count}");
    while (head.len() + 1) % 8 != 0 {
        head.push(' ');
    }
    head.push('\n');
    head
}

impl Feasible {
    /// The bytes, a piece at a time, so a digest hashes them as they are written.
    fn write(&self, put: &mut impl FnMut(&[u8])) {
        let (word, numbers, gap) = match self {
            Feasible::Point { x, gap } => ("point", x.as_slice(), Some(gap)),
            Feasible::None { y } => ("none", y.as_slice(), None),
        };
        put(feasible_header(word, numbers.len()).as_bytes());
        for r in numbers.iter().chain(gap) {
            put(&r.numerator().to_le_bytes());
            put(&r.denominator().to_le_bytes());
        }
    }

    /// The bytes: a text line, `feasible point <n>` or `feasible none <m>`, padded with spaces
    /// so that the line and its line feed fill a multiple of 8 bytes; then each number in 32
    /// bytes, its numerator and then its denominator, each an `i128`, little-endian, the
    /// fraction in lowest terms with its denominator above zero. A point's numbers are `x` and
    /// then the gap; the others are `y`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::lp::Feasible;
    /// use fastwsp::ground::num::Rational;
    ///
    /// let answer = Feasible::None { y: vec![Rational::ONE, Rational::ONE] };
    /// let bytes = answer.bytes();
    /// assert_eq!((&bytes[..16], bytes.len()), (&b"feasible none 2\n"[..], 80));
    /// assert_eq!(Feasible::read(&bytes)?, answer);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let count = match self {
            Feasible::Point { x, .. } => x.len() + 1,
            Feasible::None { y } => y.len(),
        };
        let mut out = Vec::with_capacity(count.saturating_mul(32).saturating_add(40));
        self.write(&mut |b| out.extend_from_slice(b));
        out
    }

    /// The answer whose bytes these are. Refused with `OutsideDomain` unless they are exactly
    /// what [`Feasible::bytes`] writes for the answer read: a header of another word or
    /// padding, a count with a leading zero or too large to hold, a length that is not the
    /// header's and 32 bytes for each number it promises, and a number not in lowest terms or
    /// with a denominator not above zero are all refused. It does not judge the answer:
    /// [`verify_feasible`] does.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::lp::Feasible;
    /// use fastwsp::ground::num::Rational;
    ///
    /// let answer = Feasible::Point { x: vec![], gap: Rational::ONE };
    /// assert_eq!(Feasible::read(&answer.bytes())?, answer);
    /// assert!(Feasible::read(b"feasible none 1\n").is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(bytes: &[u8]) -> Result<Feasible, Error> {
        let refuse = |reason: &str| Error::OutsideDomain {
            operation: "reading an answer for rows with strict ones",
            reason: reason.into(),
        };
        let lf = bytes
            .iter()
            .position(|&b| b == b'\n')
            .ok_or_else(|| refuse("there is no header line"))?;
        let line =
            std::str::from_utf8(&bytes[..lf]).map_err(|_| refuse("the header is not text"))?;
        let mut words = line.trim_end_matches(' ').split(' ');
        let point = match (words.next(), words.next()) {
            (Some("feasible"), Some("point")) => true,
            (Some("feasible"), Some("none")) => false,
            _ => return Err(refuse("the header names no answer")),
        };
        let count: usize = match (words.next().map(str::parse), words.next()) {
            (Some(Ok(count)), None) => count,
            _ => return Err(refuse("the header's count does not read")),
        };
        // The length is tested before anything is allocated, so a count is never trusted.
        let numbers = if point {
            count.checked_add(1)
        } else {
            Some(count)
        };
        let length = numbers
            .and_then(|k| k.checked_mul(32))
            .and_then(|k| k.checked_add(lf + 1));
        let (Some(numbers), true) = (numbers, length == Some(bytes.len())) else {
            return Err(refuse(
                "the length is not the header's and 32 bytes for each number it promises",
            ));
        };
        let mut values = Vec::with_capacity(numbers);
        for chunk in bytes[lf + 1..].as_chunks::<32>().0 {
            let part = |half: &[u8]| {
                <[u8; 16]>::try_from(half)
                    .map(i128::from_le_bytes)
                    .map_err(|_| refuse("a number is not 32 bytes"))
            };
            let value = Rational::new(part(&chunk[..16])?, part(&chunk[16..])?)
                .map_err(|_| refuse("a number is not a fraction"))?;
            values.push(value);
        }
        let answer = if point {
            let gap = values.pop().ok_or_else(|| refuse("a point has no gap"))?;
            Feasible::Point { x: values, gap }
        } else {
            Feasible::None { y: values }
        };
        // One rule for everything else: what was read writes back these bytes, or is refused.
        let (mut at, mut same) = (0usize, true);
        answer.write(&mut |b| {
            same &= bytes.get(at..at.saturating_add(b.len())) == Some(b);
            at = at.saturating_add(b.len());
        });
        if !same || at != bytes.len() {
            return Err(refuse(
                "the bytes are not the ones the answer they read as is written in",
            ));
        }
        Ok(answer)
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::lp::Feasible;
    ///
    /// let digest = Feasible::None { y: vec![] }.digest();
    /// assert_eq!(digest, "99209302dd1bcae9d29bfd07cf8a64dd4519fea34dbfb12ea64bcaa9817c7b21");
    /// ```
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        self.write(&mut |b| hasher.update(b));
        hex(&hasher.finish())
    }
}

/// The canonical bytes of an answer: [`Feasible::bytes`], as a function of the module, which is
/// how the Python and JavaScript packages carry it.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lp::{feasible_bytes, Feasible};
///
/// assert_eq!(feasible_bytes(&Feasible::None { y: vec![] }), b"feasible none 0\n");
/// ```
pub fn feasible_bytes(answer: &Feasible) -> Vec<u8> {
    answer.bytes()
}

/// The answer whose canonical bytes these are: [`Feasible::read`], as a function of the module,
/// with its refusals.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lp::{feasible_read, Feasible};
///
/// assert_eq!(feasible_read(b"feasible none 0\n")?, Feasible::None { y: vec![] });
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn feasible_read(bytes: &[u8]) -> Result<Feasible, Error> {
    Feasible::read(bytes)
}

/// The SHA-256 of an answer's canonical bytes, in lowercase hex: [`Feasible::digest`], as a
/// function of the module.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lp::{feasible_bytes, feasible_digest, feasible_read, Feasible};
/// use fastwsp::ground::num::Rational;
///
/// let answer = Feasible::Point { x: vec![], gap: Rational::ONE };
/// assert_eq!(feasible_digest(&feasible_read(&feasible_bytes(&answer))?), answer.digest());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn feasible_digest(answer: &Feasible) -> String {
    answer.digest()
}

/// The most numbers [`feasible`] lets its program and the tableau that solves it hold.
const STRICT_CELLS: usize = 1_048_576;

/// The bits a number is written in: those of its numerator's magnitude and of its denominator.
fn written_bits(v: &Rational) -> u32 {
    let magnitude = v.numerator().unsigned_abs();
    (128 - magnitude.leading_zeros()) + (128 - v.denominator().unsigned_abs().leading_zeros())
}

/// The order [`feasible`] takes rows in: by the bits their numbers are written in, fewest first,
/// so that the simplex method's first pivots are on the smallest numbers; then by the numbers
/// themselves, the coefficients in turn and the right side, least first; then a row that is not
/// strict before the same row strict. Rows that are the same in all three keep the order they
/// were given in, and are the same row twice.
fn canonical_order(rows: &[Row], strict: &[bool]) -> Vec<usize> {
    let size = |(a, b): &Row| -> u64 {
        a.iter()
            .chain(std::iter::once(b))
            .map(|v| u64::from(written_bits(v)))
            .sum()
    };
    let sizes: Vec<u64> = rows.iter().map(size).collect();
    let mut order: Vec<usize> = (0..rows.len()).collect();
    order.sort_by(|&r, &s| {
        sizes[r]
            .cmp(&sizes[s])
            .then_with(|| rows[r].0.cmp(&rows[s].0))
            .then_with(|| rows[r].1.cmp(&rows[s].1))
            .then_with(|| strict[r].cmp(&strict[s]))
    });
    order
}

/// Whether one point meets rows `a_r · x ≤ β_r`, those marked in `strict` as `a_r · x < β_r`,
/// with what proves the answer: [`Feasible::Point`], a point and the gap it keeps from every
/// strict row, or [`Feasible::None`], multipliers that combine the rows to `0 ≤ a negative
/// number` or to `0 < 0`.
///
/// The rows are decided by one linear program in exact rationals, which widens a gap `δ` that
/// every strict row must keep, `a_r · x + δ ≤ β_r`, up to 1: a largest gap above zero gives the
/// point, and otherwise the program's own certificate, cut to the rows, is the refutation. So
/// the gap is the largest there is up to 1, and it is 1 where no row is strict.
///
/// The rows are taken in one order of their own: by the bits their numbers are written in,
/// fewest first, so that the first pivots are on the smallest numbers; then by the numbers, the
/// coefficients in turn and the right side; then a row not strict before the same row strict. So
/// the same rows given in any order get the same answer, its multipliers following their rows,
/// or the same refusal. A row given twice is one row: which copy carries its multiplier may
/// follow the order.
///
/// Refused with `OutsideDomain` when the marks are not as many as the rows, when a row's width
/// is not the first row's, and when `m` rows of `n` numbers need more than 1,048,576 numbers,
/// counted as `(m + 1)(n + 2) + (n + 1)(m + n + 3)`; and with `Overflow` when a number of the
/// program's solution, or of a step to it, needs more than 128 bits, as [`maximize`] refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lp::{feasible, verify_feasible, Feasible};
/// use fastwsp::ground::num::Rational;
///
/// // 0 < x < 1: the point half way, which keeps a half from both rows.
/// let r = Rational::integer;
/// let rows = vec![(vec![r(1)], r(1)), (vec![r(-1)], r(0))];
/// let half = Rational::new(1, 2)?;
/// let answer = feasible(&rows, &[true, true])?;
/// assert_eq!(answer, Feasible::Point { x: vec![half], gap: half });
/// assert!(verify_feasible(&rows, &[true, true], &answer)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn feasible(rows: &[Row], strict: &[bool]) -> Result<Feasible, Error> {
    let refuse = |reason: String| Error::OutsideDomain {
        operation: "rows with strict ones",
        reason,
    };
    let m = rows.len();
    if strict.len() != m {
        return Err(refuse(format!("{m} rows and {} marks", strict.len())));
    }
    let n = rows.first().map_or(0, |(a, _)| a.len());
    if let Some(r) = rows.iter().position(|(a, _)| a.len() != n) {
        return Err(refuse(format!(
            "row {r} has {} coefficients for {n} variables",
            rows[r].0.len()
        )));
    }
    let cells = || {
        let program = m.checked_add(1)?.checked_mul(n.checked_add(2)?)?;
        let tableau = n
            .checked_add(1)?
            .checked_mul(m.checked_add(n)?.checked_add(3)?)?;
        program.checked_add(tableau)
    };
    if !matches!(cells(), Some(c) if c <= STRICT_CELLS) {
        return Err(refuse(format!(
            "{m} rows of {n} numbers need more than {STRICT_CELLS} cells"
        )));
    }
    // The rows in one order of their own, so that the order they are given in decides nothing.
    let order = canonical_order(rows, strict);
    // The gap program: each row with the gap's column, 1 where it is strict; the cap δ ≤ 1;
    // and the objective δ.
    let mut program: Vec<Row> = Vec::with_capacity(m + 1);
    for &r in &order {
        let (a, b) = &rows[r];
        let mut wide = Vec::with_capacity(n + 1);
        wide.extend_from_slice(a);
        wide.push(if strict[r] {
            Rational::ONE
        } else {
            Rational::ZERO
        });
        program.push((wide, *b));
    }
    // The multipliers of the rows taken in that order, given back in the rows' own.
    let given_back = |taken: &[Rational]| {
        let mut y = vec![Rational::ZERO; m];
        for (k, &r) in order.iter().enumerate() {
            y[r] = taken[k];
        }
        y
    };
    let mut g = Vec::with_capacity(n + 1);
    g.resize(n, Rational::ZERO);
    g.push(Rational::ONE);
    program.push((g.clone(), Rational::ONE));
    match maximize(&program, &g)? {
        // The gap's column of Σ y_r a_r = 0 leaves the cap and every strict row at 0.
        Solution::Infeasible { y } => Ok(Feasible::None { y: given_back(&y) }),
        Solution::Optimal { value, mut x, .. } if value > Rational::ZERO => {
            x.truncate(n);
            Ok(Feasible::Point { x, gap: value })
        }
        // No gap above zero: Σ u_r a_r = 0 over the rows, and Σ u_r β_r is the value less the
        // cap's multiplier, so below zero, or zero with the strict multipliers summing to 1.
        Solution::Optimal { u, .. } => Ok(Feasible::None { y: given_back(&u) }),
        // The cap row forbids it: a ray would need δ ≤ 0 from the cap and δ > 0 from the objective.
        Solution::Unbounded { .. } => Err(refuse(
            "the gap is capped, so its program cannot be unbounded, which cannot happen".into(),
        )),
    }
}

/// A sum of products of fractions, held exactly past 128 bits for the checker: `N / E`, `E` the
/// least common multiple of the products' denominators, each a whole number of at most
/// [`MAX_LIMBS`] limbs. A product is added in time linear in the limbs held, since the wide
/// numbers are only multiplied and divided by numbers of at most four limbs.
struct Exact {
    numerator: WideInteger,
    denominator: WideInteger,
}

impl Exact {
    fn wide(value: i128) -> Result<WideInteger, Error> {
        WideInteger::new(value, MAX_LIMBS)
    }

    fn zero() -> Result<Self, Error> {
        Ok(Self {
            numerator: Self::wide(0)?,
            denominator: Self::wide(1)?,
        })
    }

    /// Adds `u · v`. A product with a zero in it adds nothing.
    fn add(&mut self, u: &Rational, v: &Rational) -> Result<(), Error> {
        if *u == Rational::ZERO || *v == Rational::ZERO {
            return Ok(());
        }
        let w = Self::wide;
        let top = w(u.numerator())?.checked_mul(&w(v.numerator())?)?;
        let bottom = w(u.denominator())?.checked_mul(&w(v.denominator())?)?;
        let shared = self.denominator.gcd(&bottom)?;
        let widen = bottom.div_rem(&shared)?.quotient;
        let share = self.denominator.div_rem(&shared)?.quotient;
        self.numerator = self
            .numerator
            .checked_mul(&widen)?
            .checked_add(&top.checked_mul(&share)?)?;
        self.denominator = self.denominator.checked_mul(&widen)?;
        Ok(())
    }

    /// How the sum stands to `b`.
    fn cmp(&self, b: &Rational) -> Result<Ordering, Error> {
        let left = self.numerator.checked_mul(&Self::wide(b.denominator())?)?;
        let right = Self::wide(b.numerator())?.checked_mul(&self.denominator)?;
        Ok(left.cmp(&right))
    }

    /// The sum in lowest terms, written as a fraction is written.
    fn text(&self) -> Result<String, Error> {
        Ok(WideRational::new(&self.numerator, &self.denominator)?.to_string())
    }
}

/// The reasons `answer` does not hold for `rows` and the marks `strict`, checked exactly
/// against them alone; empty when it holds. It never runs [`feasible`], nor anything that
/// decides a program: it multiplies, adds and compares.
///
/// A [`Feasible::Point`] holds when `x` has one entry a variable, the gap is above zero, and
/// every row is met at `x`, a strict one with the gap added. A [`Feasible::None`] holds when
/// `y` has one entry a row, none negative, `Σ y_r a_r = 0`, and `Σ y_r β_r` is below zero, or
/// is zero while a strict row has a multiplier above zero. A vector of the wrong length is a
/// reason, given alone.
///
/// Refused with `OutsideDomain` when the marks are not as many as the rows or a row's width is
/// not the first row's. Every sum is exact: each `a_r · x`, each column of `Σ y_r a_r`, and
/// `Σ y_r β_r` is added over the least common multiple of its products' denominators in whole
/// numbers of up to [`MAX_LIMBS`] (4,096) limbs of 64 bits, so no product and no part of a sum is
/// cut to 128 bits. Past that ceiling the check ends in `Overflow`, the reasons found before it
/// not given, and no answer [`feasible`] gives comes near it: a system it decides has at most
/// 1,020 variables, so its `x` and its gap are at most 1,021 numbers, and its `y` has at most
/// `n + 2` entries other than zero, one for each row of the simplex tableau and one for the
/// column that entered. A sum of `k` products of two numbers of 128 bits, compared with a third,
/// needs at most `254·(k + 1) + 137` bits, which for `k ≤ 1,022` is 259,979, under the ceiling's
/// 262,144. So every answer [`feasible`] gives is passed.
///
/// # Example
///
/// ```
/// use fastwsp::ground::lp::{verify_feasible, Feasible};
/// use fastwsp::ground::num::Rational;
///
/// // x ≤ 1 and x ≥ 1 have the point 1, so multipliers that only add them to 0 ≤ 0 prove nothing.
/// let r = Rational::integer;
/// let rows = vec![(vec![r(1)], r(1)), (vec![r(-1)], r(-1))];
/// let forged = Feasible::None { y: vec![r(1), r(1)] };
/// assert_eq!(
///     verify_feasible(&rows, &[false, false], &forged)?,
///     ["Σ y_r β_r = 0 and y uses no strict row"]
/// );
/// // With the first row strict the same multipliers say 0 < 0, and they hold.
/// assert!(verify_feasible(&rows, &[true, false], &forged)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_feasible(
    rows: &[Row],
    strict: &[bool],
    answer: &Feasible,
) -> Result<Vec<String>, Error> {
    let refuse = |reason: String| Error::OutsideDomain {
        operation: "rows with strict ones",
        reason,
    };
    // A number past the ceiling ends the check: the reasons found before it are not given.
    let past = |_: Error| Error::Overflow {
        operation: "rows with strict ones",
    };
    let sum = |pairs: &mut dyn Iterator<Item = (&Rational, &Rational)>| {
        let mut total = Exact::zero()?;
        for (u, v) in pairs {
            total.add(u, v)?;
        }
        Ok::<Exact, Error>(total)
    };
    let m = rows.len();
    if strict.len() != m {
        return Err(refuse(format!("{m} rows and {} marks", strict.len())));
    }
    let n = rows.first().map_or(0, |(a, _)| a.len());
    if let Some(r) = rows.iter().position(|(a, _)| a.len() != n) {
        let width = rows[r].0.len();
        return Err(refuse(format!(
            "row {r} has {width} coefficients for {n} variables"
        )));
    }
    let mut reasons = Vec::new();
    match answer {
        Feasible::Point { x, gap } => {
            if x.len() != n {
                return Ok(vec![format!("x has {} entries for {n} variables", x.len())]);
            }
            if *gap <= Rational::ZERO {
                reasons.push(format!("the gap {gap} is not above zero"));
            }
            for (r, ((a, b), mark)) in rows.iter().zip(strict).enumerate() {
                let mut ax = sum(&mut a.iter().zip(x)).map_err(past)?;
                if ax.cmp(b).map_err(past)? == Ordering::Greater {
                    let ax = ax.text().map_err(past)?;
                    reasons.push(format!("x does not meet row {r}: a · x = {ax} > {b}"));
                } else if *mark {
                    ax.add(gap, &Rational::ONE).map_err(past)?;
                    if ax.cmp(b).map_err(past)? == Ordering::Greater {
                        let kept = ax.text().map_err(past)?;
                        reasons.push(format!(
                            "x does not meet strict row {r} by the gap: a · x + gap = {kept} > {b}"
                        ));
                    }
                }
            }
        }
        Feasible::None { y } => {
            if y.len() != m {
                return Ok(vec![format!("y has {} entries for {m} rows", y.len())]);
            }
            for (r, v) in y.iter().enumerate() {
                if *v < Rational::ZERO {
                    reasons.push(format!("y[{r}] = {v} is negative"));
                }
            }
            // Σ y_r a_r, a column at a time, and then Σ y_r β_r, the rows in order.
            let mut cancels = true;
            for j in 0..n {
                let column =
                    sum(&mut y.iter().zip(rows.iter().map(|(a, _)| &a[j]))).map_err(past)?;
                cancels &= column.numerator.signum() == 0;
            }
            if !cancels {
                reasons.push("the rows combined by y are not 0".into());
            }
            let t = sum(&mut y.iter().zip(rows.iter().map(|(_, b)| b))).map_err(past)?;
            let used = |(v, mark): (&Rational, &bool)| *mark && *v > Rational::ZERO;
            match t.numerator.signum() {
                1 => {
                    let t = t.text().map_err(past)?;
                    reasons.push(format!("Σ y_r β_r = {t} is above zero"));
                }
                0 if !y.iter().zip(strict).any(used) => {
                    reasons.push("Σ y_r β_r = 0 and y uses no strict row".into());
                }
                _ => {}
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

#[cfg(test)]
mod strict_tests {
    use super::*;
    use crate::ground::seed::Seed;
    use crate::ground::wide::WideInteger;

    const MAX: i128 = i128::MAX;
    const MIN: i128 = i128::MIN;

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

    fn point(x: Vec<Rational>, gap: Rational) -> Feasible {
        Feasible::Point { x, gap }
    }

    fn none(y: Vec<Rational>) -> Feasible {
        Feasible::None { y }
    }

    /// The answer, after the checker has passed it.
    fn decided(r: &[Row], strict: &[bool]) -> Feasible {
        let answer = feasible(r, strict).unwrap();
        assert_eq!(
            verify_feasible(r, strict, &answer).unwrap(),
            Vec::<String>::new(),
            "{r:?} {strict:?} {answer:?}"
        );
        answer
    }

    fn is_point(answer: &Feasible) -> bool {
        matches!(answer, Feasible::Point { .. })
    }

    #[test]
    fn the_one_system_the_source_states_has_no_point() {
        // Dantzig 1963, p. 144, problem 7, asks the reader to show that x1 − x2 ≥ 2,
        // −x1 + x2 ≥ −1, x1 ≥ 0, x2 ≥ 0 has no point. Each relation multiplied by −1 is a row here.
        let r = rows(&[(&[-1, 1], -2), (&[1, -1], 1), (&[-1, 0], 0), (&[0, -1], 0)]);
        assert_eq!(decided(&r, &[false; 4]), none(ints(&[1, 1, 0, 0])));
        let half = q(1, 2);
        assert_eq!(
            decided(&r, &[true; 4]),
            none(vec![half, half, Rational::ZERO, Rational::ZERO])
        );
    }

    #[test]
    fn small_systems_give_the_answers_worked_for_them() {
        let (one, half) = (Rational::ONE, q(1, 2));
        // Two rows that leave nothing between them: 0 ≤ −7.
        let r = rows(&[(&[1], 25), (&[-1], -32)]);
        assert_eq!(decided(&r, &[false, false]), none(ints(&[1, 1])));
        // x ≤ 1 and x ≥ 1: a point; one row strict, or both: 0 < 0.
        let r = rows(&[(&[1], 1), (&[-1], -1)]);
        assert_eq!(decided(&r, &[false, false]), point(ints(&[1]), one));
        assert_eq!(decided(&r, &[true, false]), none(ints(&[1, 1])));
        assert_eq!(decided(&r, &[true, true]), none(vec![half, half]));
        // 0 < x < 1: half way, a half from both.
        let r = rows(&[(&[1], 1), (&[-1], 0)]);
        assert_eq!(decided(&r, &[true, true]), point(vec![half], half));
        // No rows, and rows of no variables: 0 ≤ 0 holds, 0 < 0 and 0 ≤ −1 do not.
        assert_eq!(decided(&[], &[]), point(vec![], one));
        assert_eq!(decided(&rows(&[(&[], 0)]), &[true]), none(ints(&[1])));
        assert_eq!(decided(&rows(&[(&[], 0)]), &[false]), point(vec![], one));
        assert_eq!(decided(&rows(&[(&[], -1)]), &[false]), none(ints(&[1])));
        assert_eq!(decided(&rows(&[(&[0], 0)]), &[true]), none(ints(&[1])));
        // x + y ≤ 2, x ≥ 1, y ≥ 1: the one point (1, 1), and none once the first row is strict.
        let r = rows(&[(&[1, 1], 2), (&[-1, 0], -1), (&[0, -1], -1)]);
        assert_eq!(decided(&r, &[false; 3]), point(ints(&[1, 1]), one));
        assert_eq!(decided(&r, &[true, false, false]), none(ints(&[1, 1, 1])));
        // x < 0 and x > 1: 0 ≤ −1/2 by halves.
        let r = rows(&[(&[1], 0), (&[-1], -1)]);
        assert_eq!(decided(&r, &[true, true]), none(vec![half, half]));
        // 1/4 < x < 1/3: the middle, 7/24, a twenty-fourth from both.
        let r: Vec<Row> = vec![(ints(&[1]), q(1, 3)), (ints(&[-1]), q(-1, 4))];
        assert_eq!(decided(&r, &[true, true]), point(vec![q(7, 24)], q(1, 24)));
    }

    #[test]
    fn the_gap_is_the_largest_up_to_one() {
        // Above zero and at most 1; 1 where no row is strict; and where it is below 1,
        // the strict rows lowered by a little more than it have no point.
        let lowered = |r: &[Row], strict: &[bool], gap: Rational| -> Vec<Row> {
            let by = gap.checked_add(&q(1, 1000)).unwrap();
            r.iter()
                .zip(strict)
                .map(|((a, b), mark)| {
                    let b = if *mark {
                        b.checked_sub(&by).unwrap()
                    } else {
                        *b
                    };
                    (a.clone(), b)
                })
                .collect()
        };
        let cases: Vec<(Vec<Row>, Vec<bool>)> = vec![
            (rows(&[(&[1], 1), (&[-1], 0)]), vec![true, true]),
            (
                vec![(ints(&[1]), q(1, 3)), (ints(&[-1]), q(-1, 4))],
                vec![true, true],
            ),
        ];
        for (r, strict) in cases {
            let Feasible::Point { gap, .. } = decided(&r, &strict) else {
                panic!("a point");
            };
            assert!(gap > Rational::ZERO && gap < Rational::ONE, "{gap}");
            let none_strict = vec![false; r.len()];
            assert_eq!(
                decided(&lowered(&r, &strict, gap), &none_strict),
                none(ints(&[1, 1]))
            );
        }
    }

    #[test]
    fn a_forged_answer_is_given_its_reasons_word_for_word() {
        let e1 = rows(&[(&[1], 25), (&[-1], -32)]);
        let e3 = rows(&[(&[1], 1), (&[-1], -1)]);
        let no = [false, false];
        let first = [true, false];
        let check = |r: &[Row], strict: &[bool], answer: Feasible| -> Vec<String> {
            verify_feasible(r, strict, &answer).unwrap()
        };
        assert_eq!(
            check(&e1, &no, none(ints(&[-1, -1]))),
            [
                "y[0] = -1 is negative",
                "y[1] = -1 is negative",
                "Σ y_r β_r = 7 is above zero"
            ]
        );
        assert_eq!(
            check(&e1, &no, none(ints(&[1, 2]))),
            ["the rows combined by y are not 0"]
        );
        assert_eq!(
            check(&rows(&[(&[1], 1), (&[-1], 0)]), &no, none(ints(&[1, 1]))),
            ["Σ y_r β_r = 1 is above zero"]
        );
        // The same multipliers after the rows changed, and multipliers that use no row at all.
        assert_eq!(
            check(&e3, &no, none(ints(&[1, 1]))),
            ["Σ y_r β_r = 0 and y uses no strict row"]
        );
        assert_eq!(
            check(&e3, &first, none(ints(&[0, 0]))),
            ["Σ y_r β_r = 0 and y uses no strict row"]
        );
        assert_eq!(
            check(&e1, &no, point(ints(&[25]), Rational::ONE)),
            ["x does not meet row 1: a · x = -25 > -32"]
        );
        assert_eq!(
            check(&e3, &first, point(ints(&[1]), Rational::ONE)),
            ["x does not meet strict row 0 by the gap: a · x + gap = 2 > 1"]
        );
        assert_eq!(
            check(&e3, &no, point(ints(&[1]), Rational::ZERO)),
            ["the gap 0 is not above zero"]
        );
        assert_eq!(
            check(&e3, &no, point(ints(&[1]), q(-1, 2))),
            ["the gap -1/2 is not above zero"]
        );
        // A vector of the wrong length is the one reason, before any arithmetic.
        assert_eq!(
            check(&e3, &no, point(ints(&[1, 1]), Rational::ZERO)),
            ["x has 2 entries for 1 variables"]
        );
        assert_eq!(
            check(&e3, &no, none(ints(&[1]))),
            ["y has 1 entries for 2 rows"]
        );
        // Controls: multipliers scaled, and a point with a smaller gap, still hold.
        assert_eq!(check(&e1, &no, none(ints(&[2, 2]))), Vec::<String>::new());
        assert_eq!(
            check(
                &rows(&[(&[1], 1), (&[-1], 0)]),
                &[true, true],
                point(vec![q(1, 4)], q(1, 4))
            ),
            Vec::<String>::new()
        );
        // A mark flipped under a fixed answer: the point at the edge no longer keeps its gap.
        assert_eq!(
            check(&e3, &[false, true], point(ints(&[1]), Rational::ONE)),
            ["x does not meet strict row 1 by the gap: a · x + gap = 0 > -1"]
        );
    }

    #[test]
    fn marks_and_rows_that_do_not_fit_are_refused_by_the_method_and_by_the_checker() {
        let outside = |e: Error, words: &str| match e {
            Error::OutsideDomain { operation, reason } => {
                assert_eq!(
                    (operation, reason.as_str()),
                    ("rows with strict ones", words)
                );
            }
            other => panic!("{other:?}"),
        };
        let answer = none(vec![]);
        // The marks are not as many as the rows.
        let r = rows(&[(&[1], 1)]);
        outside(feasible(&r, &[]).unwrap_err(), "1 rows and 0 marks");
        outside(
            verify_feasible(&r, &[], &answer).unwrap_err(),
            "1 rows and 0 marks",
        );
        outside(feasible(&[], &[true]).unwrap_err(), "0 rows and 1 marks");
        outside(
            verify_feasible(&[], &[true], &answer).unwrap_err(),
            "0 rows and 1 marks",
        );
        // A row's width is not the first row's.
        let r = rows(&[(&[1], 1), (&[1, 1], 1)]);
        let words = "row 1 has 2 coefficients for 1 variables";
        outside(feasible(&r, &[false, false]).unwrap_err(), words);
        outside(
            verify_feasible(&r, &[false, false], &answer).unwrap_err(),
            words,
        );
        // The marks are counted before the widths.
        outside(feasible(&r, &[false]).unwrap_err(), "2 rows and 1 marks");
        outside(
            verify_feasible(&r, &[false], &answer).unwrap_err(),
            "2 rows and 1 marks",
        );
    }

    #[test]
    fn a_program_past_the_limit_is_refused_and_the_largest_under_it_is_decided() {
        // One row of 1,021 zeros needs 1,049,596 numbers; one of 1,020 needs 1,047,548.
        let wide = |n: usize| vec![(vec![Rational::ZERO; n], Rational::ZERO)];
        match feasible(&wide(1021), &[false]).unwrap_err() {
            Error::OutsideDomain { operation, reason } => assert_eq!(
                (operation, reason.as_str()),
                (
                    "rows with strict ones",
                    "1 rows of 1021 numbers need more than 1048576 cells"
                )
            ),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            decided(&wide(1020), &[false]),
            point(vec![Rational::ZERO; 1020], Rational::ONE)
        );
        // The checker has no such limit: it holds one number a variable.
        assert_eq!(
            verify_feasible(
                &wide(1021),
                &[false],
                &point(vec![Rational::ZERO; 1021], Rational::ONE)
            )
            .unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn extreme_numbers_are_exact_or_refused_as_overflow() {
        let one = Rational::ONE;
        let int = Rational::integer;
        // Exact at the ends of i128.
        let r: Vec<Row> = vec![(ints(&[MAX]), int(MAX))];
        assert_eq!(decided(&r, &[true]), point(vec![q(MAX - 1, MAX)], one));
        let r: Vec<Row> = vec![(ints(&[1]), int(MAX)), (ints(&[-1]), int(-MAX))];
        assert_eq!(decided(&r, &[false, false]), point(ints(&[MAX]), one));
        assert_eq!(decided(&r, &[true, false]), none(ints(&[1, 1])));
        let r: Vec<Row> = vec![(ints(&[1]), int(MIN))];
        assert_eq!(decided(&r, &[false]), point(ints(&[MIN]), one));
        let r: Vec<Row> = vec![(ints(&[2]), int(MAX)), (ints(&[-2]), int(-MAX))];
        assert_eq!(decided(&r, &[false, false]), point(vec![q(MAX, 2)], one));
        // A step of the program past 128 bits is refused, never wrapped.
        let overflow = |e: Error| assert!(matches!(e, Error::Overflow { .. }), "{e:?}");
        let r: Vec<Row> = vec![(ints(&[MIN]), Rational::ZERO)];
        overflow(feasible(&r, &[true]).unwrap_err());
        let r = rows(&[(&[MAX, 0], 1), (&[0, MAX], 1), (&[-1, -1], -1)]);
        overflow(feasible(&r, &[false, false, true]).unwrap_err());
        // The checker's sums are exact past 128 bits: a part past them is compared, never refused.
        let said = |r: &[Row], marks: &[bool], answer: &Feasible| {
            verify_feasible(r, marks, answer).unwrap_or_else(|e| panic!("{r:?} {answer:?}: {e:?}"))
        };
        let r: Vec<Row> = vec![(ints(&[MAX]), Rational::ZERO)];
        assert_eq!(
            said(&r, &[false], &point(ints(&[2]), one)),
            ["x does not meet row 0: a · x = 340282366920938463463374607431768211454 > 0"]
        );
        let r = rows(&[(&[MAX], 0), (&[MAX], 0)]);
        assert_eq!(
            said(&r, &[false, false], &none(ints(&[1, 1]))),
            [
                "the rows combined by y are not 0",
                "Σ y_r β_r = 0 and y uses no strict row"
            ]
        );
        let r: Vec<Row> = vec![(ints(&[1]), int(MAX))];
        assert_eq!(
            said(&r, &[true], &point(ints(&[MAX]), one)),
            [format!(
                "x does not meet strict row 0 by the gap: a · x + gap = {} > {MAX}",
                1_u128 << 127
            )]
        );
        // A part of a sum may pass 128 bits where the whole fits: the whole is what is compared.
        let r: Vec<Row> = vec![(ints(&[MAX, MAX, -MAX]), int(MAX))];
        assert!(said(&r, &[false], &point(ints(&[1, 1, 1]), one)).is_empty());
        assert!(said(&r, &[false], &point(ints(&[1, -1, 1]), one)).is_empty());
        // Every reason is given, in the checker's order.
        let r = rows(&[(&[MAX], 0), (&[MAX], 0)]);
        assert_eq!(
            said(&r, &[false, false], &none(ints(&[-1, -1]))),
            [
                "y[0] = -1 is negative",
                "y[1] = -1 is negative",
                "the rows combined by y are not 0",
                "Σ y_r β_r = 0 and y uses no strict row"
            ]
        );
        let r: Vec<Row> = vec![(ints(&[1]), int(MAX)), (ints(&[1]), int(MAX))];
        assert_eq!(
            said(&r, &[false, false], &none(ints(&[1, 1]))),
            [
                "the rows combined by y are not 0".to_string(),
                format!("Σ y_r β_r = {} is above zero", 2 * (MAX as u128))
            ]
        );
    }

    #[test]
    fn the_bytes_and_digests_are_the_ones_stated() {
        let half = q(1, 2);
        let cases = [
            (
                none(ints(&[1, 1])),
                80,
                "feasible none 2\n",
                "f4a52b0fb2b43aaad7ff344dd02c1cd624585dd13be1d69d09f9ba653703c76c",
            ),
            (
                point(vec![half], half),
                88,
                "feasible point 1       \n",
                "d42f7d5b353a9a950d47f8981253e23a8e03c6cdc452a3e7d802025cf5e3b7db",
            ),
            (
                point(vec![], Rational::ONE),
                56,
                "feasible point 0       \n",
                "c67006a67b6f584bd15ae8e84bf9589106e1db8d40c338a74ce6d47d602120cd",
            ),
            (
                point(ints(&[MIN]), Rational::ONE),
                88,
                "feasible point 1       \n",
                "3446534c41ceb30648cb9ef472e739a9b713e72cbf4e96e397fbe95a803edf69",
            ),
            (
                none(vec![]),
                16,
                "feasible none 0\n",
                "99209302dd1bcae9d29bfd07cf8a64dd4519fea34dbfb12ea64bcaa9817c7b21",
            ),
        ];
        for (answer, length, header, digest) in cases {
            let bytes = answer.bytes();
            assert_eq!(bytes.len(), length, "{answer:?}");
            assert_eq!(&bytes[..header.len()], header.as_bytes(), "{answer:?}");
            assert_eq!(answer.digest(), digest, "{answer:?}");
            assert_eq!(Feasible::read(&bytes).unwrap(), answer);
            // The module's three functions are the value's own.
            assert_eq!(feasible_bytes(&answer), bytes);
            assert_eq!(feasible_digest(&answer), digest);
            assert_eq!(feasible_read(&bytes).unwrap(), answer);
        }
        // The second, whole: the header, then 1, 2, 1, 2, each in 16 bytes, little-endian.
        let mut whole = b"feasible point 1       \n".to_vec();
        for v in [1u8, 2, 1, 2] {
            whole.push(v);
            whole.extend([0u8; 15]);
        }
        assert_eq!(point(vec![half], half).bytes(), whole);
    }

    #[test]
    fn bytes_that_are_not_exactly_an_answers_are_refused() {
        let refused = |bytes: &[u8]| match Feasible::read(bytes) {
            Err(Error::OutsideDomain { operation, .. }) => {
                assert_eq!(operation, "reading an answer for rows with strict ones")
            }
            other => panic!("{other:?}"),
        };
        refused(b"");
        assert!(matches!(
            feasible_read(b""),
            Err(Error::OutsideDomain { .. })
        ));
        refused(b"feasible none 1\n");
        refused(b"feasible none 99999999999999999999999\n");
        refused(b"feasible none 18446744073709551615     \n");
        refused(b"feasible point 18446744073709551615    \n");
        refused(b"feasible none 0 \n");
        refused(b"feasible none 00\n");
        refused(b"feasible none +0\n");
        refused(b"feasible some 0\n");
        refused(b"feasible none 0 0      \n");
        refused(b"feasible none\n");
        refused(b"\xff\xfe\n");
        // A number not in lowest terms, with a zero denominator, with a negative one, and one
        // no fraction holds: each in the place of the first number of a true answer.
        let half = q(1, 2);
        let good = point(vec![half], half).bytes();
        let with = |num: i128, den: i128| {
            let mut b = good.clone();
            b[24..40].copy_from_slice(&num.to_le_bytes());
            b[40..56].copy_from_slice(&den.to_le_bytes());
            b
        };
        assert_eq!(
            Feasible::read(&with(1, 2)).unwrap(),
            point(vec![half], half)
        );
        for (num, den) in [
            (2, 4),
            (1, 0),
            (-1, -2),
            (MIN, -1),
            (MIN, MIN),
            (0, 2),
            (0, -1),
        ] {
            refused(&with(num, den));
        }
        // No single changed byte reads as an answer written in other bytes.
        for at in 0..good.len() {
            for value in 0..=255u8 {
                let mut changed = good.clone();
                if changed[at] == value {
                    continue;
                }
                changed[at] = value;
                if let Ok(answer) = Feasible::read(&changed) {
                    assert_eq!(answer.bytes(), changed, "byte {at} as {value}");
                }
            }
        }
        // A byte cut off or added is a wrong length.
        refused(&good[..good.len() - 1]);
        refused(&[good.clone(), vec![0]].concat());
    }

    /// A bound on the one variable, and whether it is strict; none when no row sets one.
    type Edge = Option<(Rational, bool)>;

    /// Whether rows of one variable have a point, by the bounds they set and nothing else.
    fn one_variable_has_a_point(r: &[Row], strict: &[bool]) -> bool {
        // (the bound, whether it is strict): x below `hi`, above `lo`.
        let (mut lo, mut hi): (Edge, Edge) = (None, None);
        for ((a, b), mark) in r.iter().zip(strict) {
            let c = a[0];
            if c == Rational::ZERO {
                if *b < Rational::ZERO || (*mark && *b == Rational::ZERO) {
                    return false;
                }
                continue;
            }
            let bound = b.checked_div(&c).unwrap();
            let side = if c > Rational::ZERO { &mut hi } else { &mut lo };
            let tighter = match side {
                None => true,
                Some((old, was)) => {
                    let inside = if c > Rational::ZERO {
                        bound < *old
                    } else {
                        bound > *old
                    };
                    inside || (bound == *old && *mark && !*was)
                }
            };
            if tighter {
                *side = Some((bound, *mark));
            }
        }
        match (lo, hi) {
            (Some((l, ls)), Some((h, hs))) => l < h || (l == h && !ls && !hs),
            _ => true,
        }
    }

    #[test]
    fn every_system_of_one_variable_and_up_to_three_small_rows_is_decided_rightly() {
        // Every row (c, β, mark) with c and β in −1, 0, 1: 18 rows, so 18 + 18² + 18³ systems,
        // each answer checked and its kind held to the bounds read directly.
        let all: Vec<(Row, bool)> = (-1..=1)
            .flat_map(|c| (-1..=1).map(move |b| (c, b)))
            .flat_map(|(c, b)| [false, true].map(|mark| ((ints(&[c]), Rational::integer(b)), mark)))
            .collect();
        assert_eq!(all.len(), 18);
        let mut seen = [0usize; 2];
        for m in 1..=3u32 {
            for code in 0..18usize.pow(m) {
                let picked: Vec<&(Row, bool)> =
                    (0..m).map(|k| &all[code / 18usize.pow(k) % 18]).collect();
                let r: Vec<Row> = picked.iter().map(|(row, _)| row.clone()).collect();
                let strict: Vec<bool> = picked.iter().map(|(_, mark)| *mark).collect();
                let answer = decided(&r, &strict);
                assert_eq!(
                    is_point(&answer),
                    one_variable_has_a_point(&r, &strict),
                    "{r:?} {strict:?} {answer:?}"
                );
                seen[usize::from(is_point(&answer))] += 1;
            }
        }
        assert_eq!(seen[0] + seen[1], 18 + 324 + 5832);
        assert!(seen.iter().all(|&k| k > 1000), "{seen:?}");
    }

    #[test]
    fn random_systems_keep_the_laws() {
        // 1 to 3 variables, 0 to 6 rows, coefficients in −3..=3, right sides in −4..=4.
        let mut s = Seed(20_261_224).stream("lp.strict");
        let mut seen = [0usize; 2];
        for _ in 0..2000 {
            let n = 1 + s.below(3).unwrap() as usize;
            let m = s.below(7).unwrap() as usize;
            let mut draw = |k: u64, lo: i128| Rational::integer(s.below(k).unwrap() as i128 + lo);
            let r: Vec<Row> = (0..m)
                .map(|_| ((0..n).map(|_| draw(7, -3)).collect(), draw(9, -4)))
                .collect();
            let extra: Row = ((0..n).map(|_| draw(7, -3)).collect(), draw(9, -4));
            let strict: Vec<bool> = (0..m).map(|_| s.below(2).unwrap() == 1).collect();
            let answer = decided(&r, &strict);
            seen[usize::from(is_point(&answer))] += 1;
            match &answer {
                // The gap is above zero and at most 1, and 1 where no row is strict.
                Feasible::Point { x, gap } => {
                    // With no row there is no variable: the width is the first row's.
                    assert_eq!(x.len(), if m == 0 { 0 } else { n });
                    assert!(*gap > Rational::ZERO && *gap <= Rational::ONE, "{gap}");
                    if !strict.contains(&true) {
                        assert_eq!(*gap, Rational::ONE);
                    }
                }
                // One multiplier a row, none negative, not all zero.
                Feasible::None { y } => {
                    assert_eq!(y.len(), m);
                    assert!(y.iter().all(|v| *v >= Rational::ZERO), "{y:?}");
                    assert!(y.iter().any(|v| *v > Rational::ZERO), "{y:?}");
                }
            }
            // The rows turned round with their marks, and each scaled, decide the same.
            let turned: Vec<Row> = r.iter().rev().cloned().collect();
            let marks: Vec<bool> = strict.iter().rev().copied().collect();
            assert_eq!(is_point(&decided(&turned, &marks)), is_point(&answer));
            let scaled: Vec<Row> = r
                .iter()
                .enumerate()
                .map(|(i, (a, b))| {
                    let by = q(i as i128 + 2, 3);
                    let a = a.iter().map(|c| c.checked_mul(&by).unwrap()).collect();
                    (a, b.checked_mul(&by).unwrap())
                })
                .collect();
            assert_eq!(is_point(&decided(&scaled, &strict)), is_point(&answer));
            // A row added, or a row marked strict, never turns no point into a point.
            let more: Vec<Row> = r.iter().cloned().chain([extra]).collect();
            let more_marks: Vec<bool> = strict.iter().copied().chain([false]).collect();
            let all_strict = vec![true; m];
            for other in [decided(&more, &more_marks), decided(&r, &all_strict)] {
                assert!(is_point(&answer) || !is_point(&other), "{r:?} {strict:?}");
            }
            // The answer's bytes read back.
            assert_eq!(Feasible::read(&answer.bytes()).unwrap(), answer);
        }
        assert!(seen.iter().all(|&k| k > 100), "{seen:?}");
    }

    #[test]
    fn a_sum_is_exact_where_its_parts_over_a_common_denominator_pass_128_bits() {
        // x < MAX and x ≥ MAX. By a half and one, the right sides add to MAX/2 − MAX = −MAX/2,
        // which fits; over the common denominator 2 it is MAX − 2·MAX, which does not, and is
        // still exact. The column, 1/2 − 1, is not 0.
        let r = rows(&[(&[1], MAX), (&[-1], -MAX)]);
        let marks = [true, false];
        let forged = none(vec![q(1, 2), Rational::ONE]);
        assert_eq!(
            verify_feasible(&r, &marks, &forged).unwrap(),
            ["the rows combined by y are not 0"]
        );
        // By two halves both sums fit both ways, and the rows are refuted: 0 < 0.
        let halves = none(vec![q(1, 2), q(1, 2)]);
        assert_eq!(
            verify_feasible(&r, &marks, &halves).unwrap(),
            Vec::<String>::new()
        );
        // A product is taken in lowest terms: (MAX/2) · (2/MAX) is 1, and is not refused.
        let slope = vec![(vec![q(MAX, 2)], Rational::ONE)];
        let at = point(vec![q(2, MAX)], Rational::ONE);
        assert_eq!(
            verify_feasible(&slope, &[false], &at).unwrap(),
            Vec::<String>::new()
        );
    }

    /// Whole numbers at and beside both ends of 128 bits, and around zero.
    const ENDS: [i128; 7] = [MIN, MIN + 1, -1, 0, 1, MAX - 1, MAX];

    /// A whole number wider than 128 bits, for working the checker's answers apart from it.
    fn wide(v: i128) -> WideInteger {
        WideInteger::new(v, 8).unwrap()
    }

    /// The checker's result beside one worked apart: the same reasons.
    fn same(got: Result<Vec<String>, Error>, want: Vec<String>, what: &str) {
        assert_eq!(
            got.unwrap_or_else(|e| panic!("{what}: {e:?}")),
            want,
            "{what}"
        );
    }

    #[test]
    fn the_checker_at_the_ends_of_128_bits_says_what_exact_whole_numbers_say() {
        // One row a · x ≤ β in one variable, every number from the ends, the row strict and not:
        // what the checker must say is worked here in whole numbers wider than 128 bits, by
        // multiplying, adding and comparing, apart from it.
        for (a, b, x, gap) in ENDS
            .iter()
            .flat_map(|&a| ENDS.iter().map(move |&b| (a, b)))
            .flat_map(|(a, b)| ENDS.iter().map(move |&x| (a, b, x)))
            .flat_map(|(a, b, x)| ENDS.iter().map(move |&gap| (a, b, x, gap)))
        {
            for mark in [false, true] {
                let mut want = Vec::new();
                if gap <= 0 {
                    want.push(format!("the gap {gap} is not above zero"));
                }
                let ax = wide(a).checked_mul(&wide(x)).unwrap();
                if ax > wide(b) {
                    want.push(format!("x does not meet row 0: a · x = {ax} > {b}"));
                } else if mark {
                    let kept = ax.checked_add(&wide(gap)).unwrap();
                    if kept > wide(b) {
                        want.push(format!(
                            "x does not meet strict row 0 by the gap: a · x + gap = {kept} > {b}"
                        ));
                    }
                }
                let answer = point(ints(&[x]), Rational::integer(gap));
                let got = verify_feasible(&rows(&[(&[a], b)]), &[mark], &answer);
                same(
                    got,
                    want,
                    &format!("{a} x ≤ {b}, strict {mark}, at {x} with {gap}"),
                );
            }
        }
        // Two rows in one variable and two multipliers, from the ends and around zero.
        let few = [MIN, -1, 0, 1, MAX];
        let pairs = || few.iter().flat_map(|&u| few.iter().map(move |&v| (u, v)));
        for ((a0, a1), (b0, b1)) in pairs().flat_map(|a| pairs().map(move |b| (a, b))) {
            for (y0, y1) in pairs() {
                for marks in [[false, false], [true, false], [false, true]] {
                    let mut want = Vec::new();
                    for (r, y) in [y0, y1].into_iter().enumerate() {
                        if y < 0 {
                            want.push(format!("y[{r}] = {y} is negative"));
                        }
                    }
                    let sum = |u: i128, v: i128| {
                        let first = wide(y0).checked_mul(&wide(u)).unwrap();
                        first
                            .checked_add(&wide(y1).checked_mul(&wide(v)).unwrap())
                            .unwrap()
                    };
                    let (column, t) = (sum(a0, a1), sum(b0, b1));
                    let used = (marks[0] && y0 > 0) || (marks[1] && y1 > 0);
                    if column.signum() != 0 {
                        want.push("the rows combined by y are not 0".into());
                    }
                    if t.signum() > 0 {
                        want.push(format!("Σ y_r β_r = {t} is above zero"));
                    } else if t.signum() == 0 && !used {
                        want.push("Σ y_r β_r = 0 and y uses no strict row".into());
                    }
                    let got = verify_feasible(
                        &rows(&[(&[a0], b0), (&[a1], b1)]),
                        &marks,
                        &none(ints(&[y0, y1])),
                    );
                    same(
                        got,
                        want,
                        &format!("{a0} x ≤ {b0}, {a1} x ≤ {b1}, {marks:?}, by {y0} and {y1}"),
                    );
                }
            }
        }
    }

    #[test]
    fn the_method_at_the_ends_of_128_bits_gives_a_proved_answer_or_refuses_with_overflow() {
        // Every system of one or two rows in one variable with its numbers from the ends, and of
        // one or two rows in two variables from the ends and around zero: an answer that its
        // checker passes, or `Overflow`; never another refusal, never a panic. And the same rows
        // turned round give the same answer, the multipliers turned round with them.
        let few = [MIN, -1, 0, 1, MAX];
        let ones: Vec<(Vec<i128>, i128, bool)> = ENDS
            .iter()
            .flat_map(|&a| ENDS.iter().map(move |&b| (a, b)))
            .flat_map(|(a, b)| [false, true].map(|mark| (vec![a], b, mark)))
            .collect();
        let twos: Vec<(Vec<i128>, i128, bool)> = few
            .iter()
            .flat_map(|&a| few.iter().map(move |&c| (a, c)))
            .flat_map(|(a, c)| few.iter().map(move |&b| (a, c, b)))
            .flat_map(|(a, c, b)| [false, true].map(|mark| (vec![a, c], b, mark)))
            .collect();
        let (mut answered, mut refused) = (0_usize, 0_usize);
        for width in [&ones, &twos] {
            let singles = width.iter().map(|one| vec![one]);
            let doubles = width
                .iter()
                .flat_map(|one| width.iter().map(move |two| vec![one, two]));
            for system in singles.chain(doubles) {
                let r: Vec<Row> = system
                    .iter()
                    .map(|(a, b, _)| (ints(a), Rational::integer(*b)))
                    .collect();
                let marks: Vec<bool> = system.iter().map(|(_, _, mark)| *mark).collect();
                // A row given twice is one row: which copy carries its multiplier may follow the order.
                let (given, back) = (feasible(&r, &marks), turned(&r, &marks));
                if system.len() < 2 || system[0] != system[1] {
                    assert_eq!(back, given, "{r:?} {marks:?}");
                } else {
                    let kind =
                        |answer: &Result<Feasible, Error>| answer.as_ref().map(is_point).ok();
                    assert_eq!(kind(&back), kind(&given), "{r:?} {marks:?}");
                }
                match feasible(&r, &marks) {
                    Ok(answer) => {
                        answered += 1;
                        match verify_feasible(&r, &marks, &answer) {
                            Ok(reasons) => {
                                assert!(reasons.is_empty(), "{r:?} {marks:?} {answer:?}")
                            }
                            Err(other) => panic!("{r:?} {marks:?} {answer:?}: {other:?}"),
                        }
                        assert_eq!(Feasible::read(&answer.bytes()).unwrap(), answer);
                    }
                    Err(Error::Overflow { .. }) => refused += 1,
                    Err(other) => panic!("{r:?} {marks:?}: {other:?}"),
                }
            }
        }
        assert!(answered > 10_000 && refused > 1_000, "{answered} {refused}");
    }

    /// The answer to the same rows given the other way round, its multipliers turned back.
    fn turned(r: &[Row], marks: &[bool]) -> Result<Feasible, Error> {
        let back: Vec<Row> = r.iter().rev().cloned().collect();
        let back_marks: Vec<bool> = marks.iter().rev().copied().collect();
        Ok(match feasible(&back, &back_marks)? {
            Feasible::None { y } => none(y.into_iter().rev().collect()),
            answer => answer,
        })
    }

    #[test]
    fn every_answer_feasible_gives_is_passed_even_where_a_term_passes_128_bits() {
        // x_1 ≤ MIN and 2^126 x_0 − x_1 < MAX: the point (−1/2^125, MIN) keeps the gap 1 exactly,
        // and the checker forms (−1) · MIN = 2^127 on the way.
        let r = rows(&[(&[0, 1], MIN), (&[1 << 126, -1], MAX)]);
        let answer = feasible(&r, &[false, true]).unwrap();
        assert_eq!(
            answer,
            point(vec![q(-1, 1 << 125), Rational::integer(MIN)], Rational::ONE)
        );
        assert_eq!(
            verify_feasible(&r, &[false, true], &answer).unwrap(),
            Vec::<String>::new()
        );
        // 2^62 (x_0 + x_1) ≤ 2^62 and MAX x_0 ≤ 2^64 − 1: a product with no lowest terms in 128
        // bits, its sum exact.
        let r = rows(&[(&[1 << 62, 1 << 62], 1 << 62), (&[MAX, 0], (1 << 64) - 1)]);
        assert!(is_point(&decided(&r, &[false, false])));
    }

    #[test]
    fn rows_turned_round_are_decided_the_same() {
        // Decided in one order and refused in the other before 0.9.6: the rows are now taken in
        // one order of their own, so the order they are given in decides nothing.
        let r = rows(&[(&[1], 0), (&[MIN], 0)]);
        assert_eq!(
            decided(&r, &[false, false]),
            point(ints(&[0]), Rational::ONE)
        );
        let back = rows(&[(&[MIN], 0), (&[1], 0)]);
        assert_eq!(
            decided(&back, &[false, false]),
            point(ints(&[0]), Rational::ONE)
        );
        let r = rows(&[
            (&[0], MIN),
            (&[0], MIN),
            (&[-(1 << 64)], 1 << 126),
            (&[0], 1 << 100),
        ]);
        let marks = [false, true, false, true];
        assert_eq!(turned(&r, &marks), feasible(&r, &marks));
        let answer = decided(&r, &marks);
        assert!(!is_point(&answer), "{answer:?}");
        // Every order of three rows gives the one answer, its multipliers following their rows.
        let r = rows(&[(&[1, 1], 2), (&[-1, 0], -3), (&[0, -1], 0)]);
        let marks = [true, false, true];
        let first = decided(&r, &marks);
        for order in [
            [0, 1, 2],
            [0, 2, 1],
            [1, 0, 2],
            [1, 2, 0],
            [2, 0, 1],
            [2, 1, 0],
        ] {
            let taken: Vec<Row> = order.iter().map(|&k| r[k].clone()).collect();
            let taken_marks: Vec<bool> = order.iter().map(|&k| marks[k]).collect();
            let answer = match decided(&taken, &taken_marks) {
                Feasible::None { y } => {
                    let mut back = vec![Rational::ZERO; 3];
                    for (k, v) in order.iter().zip(y) {
                        back[*k] = v;
                    }
                    none(back)
                }
                answer => answer,
            };
            assert_eq!(answer, first, "{order:?}");
        }
    }

    /// The first `count` primes, by a sieve.
    fn primes(count: usize) -> Vec<i128> {
        let mut composite = vec![false; 20_000];
        let mut out = Vec::new();
        for p in 2..composite.len() {
            if !composite[p] {
                out.push(p as i128);
                for k in (p * p..composite.len()).step_by(p) {
                    composite[k] = true;
                }
            }
        }
        assert!(out.len() >= count);
        out.truncate(count);
        out
    }

    #[test]
    fn the_checker_is_exact_where_a_thousand_denominators_share_no_factor() {
        // 1,020 variables, the most a system that feasible decides has, and every number the
        // largest power of a prime of its own up to 2^126, so that no two denominators share a
        // factor: each sum runs to about 254 · 1,021 bits, under the ceiling of 4,096 limbs.
        let n = 1_020;
        let power = |p: i128| {
            let mut v = p;
            while let Some(next) = v.checked_mul(p).filter(|w| *w <= 1 << 126) {
                v = next;
            }
            v
        };
        let m = n + 2;
        let ps = primes(2 * m + 1);
        let x: Vec<Rational> = (0..n).map(|j| q(1, power(ps[j]))).collect();
        let a: Vec<Rational> = (0..n).map(|j| q(1, power(ps[n + j]))).collect();
        let gap = q(1, power(ps[2 * n]));
        let r = vec![(a.clone(), Rational::ONE)];
        assert!(verify_feasible(&r, &[true], &point(x.clone(), gap))
            .unwrap()
            .is_empty());
        // The same sum is above 0: −a · x ≤ 0 holds, exactly.
        let below: Vec<Rational> = a.iter().map(|v| v.checked_neg().unwrap()).collect();
        assert!(
            verify_feasible(&[(below, Rational::ZERO)], &[false], &point(x, gap))
                .unwrap()
                .is_empty()
        );
        // 1,022 multipliers, the most a refutation feasible gives can use, on rows of one
        // variable, each a power of a prime of its own: the column and the right sides exact.
        let ys: Vec<Rational> = (0..m).map(|k| q(1, power(ps[k]))).collect();
        let rows_of: Vec<Row> = (0..m)
            .map(|k| (vec![q(1, power(ps[m + k]))], Rational::ZERO))
            .collect();
        assert_eq!(
            verify_feasible(&rows_of, &vec![false; m], &none(ys)).unwrap(),
            [
                "the rows combined by y are not 0",
                "Σ y_r β_r = 0 and y uses no strict row"
            ]
        );
    }
}
