//! `bound`: interval propagation; linear relaxation, back-substituted; complete bound by branch and bound; decision safety under rounding; unit status: dead, active, unstable.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - BOUND-INTERVAL interval propagation: [`interval`], [`interval_layers`], [`Range`], implemented
//! - BOUND-LINEAR-RELAXATION linear relaxation, back-substituted: [`linear`], [`linear_layers`], implemented
//! - BOUND-BRANCH-AND-BOUND complete bound by branch and bound: [`complete`], [`query`], [`verify`], [`Certificate`], [`Objective`], [`Node`], [`Answer`], implemented
//! - BOUND-SAFE-DECISION decision safety under rounding: [`decision_safe`], implemented
//! - BOUND-UNIT-STATUS unit status: dead, active, unstable: [`unit_status`], [`Status`], implemented
//!
//! Bounds on a box: one `(lo, hi)` for each input, `lo ≤ hi`. The propagation is in exact
//! rationals, so it rounds nothing and is sound by construction: a unit's bounds are its bias
//! plus, for each input, the weight times the end of that input's range its sign picks. relu maps
//! the ends exactly. tanh, which exact arithmetic refuses, is refused.

use crate::ground::net::{decide, forward, Act, Network};
use crate::ground::num::Rational;
use crate::Error;

/// A closed range `(lo, hi)` of exact numbers.
pub type Range = (Rational, Rational);

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: "a bound",
        reason: reason.into(),
    }
}

/// Checks a box against a network: one range for each input, none reversed, and no tanh layer.
pub(crate) fn check(net: &Network<Rational>, domain: &[Range]) -> Result<(), Error> {
    let inputs = net.widths()[0];
    if domain.len() != inputs {
        return Err(refuse(format!(
            "the box has {} ranges for {inputs} inputs",
            domain.len()
        )));
    }
    if let Some((lo, hi)) = domain.iter().find(|(lo, hi)| lo > hi) {
        return Err(refuse(format!("the range ({lo}, {hi}) is reversed")));
    }
    if net.acts().contains(&Act::Tanh) {
        return Err(refuse("a tanh layer is not bounded exactly"));
    }
    Ok(())
}

fn activate(act: Act, (lo, hi): &Range) -> Range {
    match act {
        Act::Relu => (*lo.max(&Rational::ZERO), *hi.max(&Rational::ZERO)),
        _ => (*lo, *hi),
    }
}

/// The bounds of every layer's pre-activation on the box, layer by layer.
pub fn interval_layers(
    net: &Network<Rational>,
    domain: &[Range],
) -> Result<Vec<Vec<Range>>, Error> {
    check(net, domain)?;
    let mut h: Vec<Range> = domain.to_vec();
    let mut out = Vec::new();
    for l in net.layers() {
        let mut pre = Vec::with_capacity(l.rows());
        for r in 0..l.rows() {
            let (mut lo, mut hi) = (*l.b(r), *l.b(r));
            for (c, (a, b)) in h.iter().enumerate() {
                let w = l.w(r, c);
                let (low, high) = if *w >= Rational::ZERO { (a, b) } else { (b, a) };
                lo = lo.checked_add(&w.checked_mul(low)?)?;
                hi = hi.checked_add(&w.checked_mul(high)?)?;
            }
            pre.push((lo, hi));
        }
        h = pre.iter().map(|r| activate(l.act(), r)).collect();
        out.push(pre);
    }
    Ok(out)
}

/// The bounds of each output on the box: the last layer's pre-activation bounds, through its
/// activation. Every exact output at a point of the box lies inside them.
pub fn interval(net: &Network<Rational>, domain: &[Range]) -> Result<Vec<Range>, Error> {
    let layers = interval_layers(net, domain)?;
    let act = net.acts()[layers.len() - 1];
    Ok(layers[layers.len() - 1]
        .iter()
        .map(|r| activate(act, r))
        .collect())
}

/// What a relu unit does on a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Status {
    /// Its pre-activation is at most 0 everywhere on the box: it outputs 0 there. A proof.
    Dead,
    /// Its pre-activation is at least 0 everywhere: relu is the identity there. A proof.
    Active,
    /// Neither is proven. It may be a false alarm.
    Unstable,
}

impl Status {
    /// `dead`, `active` or `unstable`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Dead => "dead",
            Self::Active => "active",
            Self::Unstable => "unstable",
        }
    }
}

/// The status of every unit of every relu layer on the box, from its interval bounds `[l, u]`:
/// dead when `u ≤ 0`, active when `l ≥ 0`, unstable otherwise. Other layers give `None`.
pub fn unit_status(
    net: &Network<Rational>,
    domain: &[Range],
) -> Result<Vec<Option<Vec<Status>>>, Error> {
    let layers = interval_layers(net, domain)?;
    Ok(layers
        .iter()
        .zip(net.acts())
        .map(|(pre, act)| {
            (act == Act::Relu).then(|| {
                pre.iter()
                    .map(|(lo, hi)| {
                        if *hi <= Rational::ZERO {
                            Status::Dead
                        } else if *lo >= Rational::ZERO {
                            Status::Active
                        } else {
                            Status::Unstable
                        }
                    })
                    .collect()
            })
        })
        .collect())
}

/// A unit's post-activation `h` between two lines in its pre-activation `z`:
/// `lo.0 · z + lo.1 ≤ h ≤ hi.0 · z + hi.1`.
#[derive(Clone, Copy)]
struct Relax {
    lo: (Rational, Rational),
    hi: (Rational, Rational),
}

/// The relaxation of `act` on `[l, u]`. A dead relu is 0, an active one the identity. An unstable
/// one lies under the chord, `u/(u − l) · (z − l)`, and over `α z`, with `α = 1` when `u > −l` and
/// `α = 0` otherwise, a tie going to 0 (Singh et al. 2019).
fn relax(act: Act, (l, u): &Range) -> Result<Relax, Error> {
    let (zero, one) = (Rational::ZERO, Rational::ONE);
    let same = Relax {
        lo: (one, zero),
        hi: (one, zero),
    };
    if act != Act::Relu || *l >= zero {
        return Ok(same);
    }
    if *u <= zero {
        return Ok(Relax {
            lo: (zero, zero),
            hi: (zero, zero),
        });
    }
    let slope = u.checked_div(&u.checked_sub(l)?)?;
    let alpha = if *u > l.checked_neg()? { one } else { zero };
    Ok(Relax {
        lo: (alpha, zero),
        hi: (slope, slope.checked_mul(l)?.checked_neg()?),
    })
}

/// One bound of `a · h + c`, where `h` is layer `k − 1`'s output (the input when `k = 0`),
/// substituted back through every earlier layer's relaxation to the input and concretized over the
/// box by each coefficient's sign: the upper bound when `upper`, else the lower.
fn back(
    net: &Network<Rational>,
    relaxed: &[Vec<Relax>],
    k: usize,
    mut a: Vec<Rational>,
    mut c: Rational,
    upper: bool,
    domain: &[Range],
) -> Result<Rational, Error> {
    for j in (0..k).rev() {
        // Through layer j's activation, to its pre-activation z_j.
        let mut az = Vec::with_capacity(a.len());
        for (ai, r) in a.iter().zip(&relaxed[j]) {
            let (slope, int) = if (*ai >= Rational::ZERO) == upper {
                r.hi
            } else {
                r.lo
            };
            az.push(ai.checked_mul(&slope)?);
            c = c.checked_add(&ai.checked_mul(&int)?)?;
        }
        // Through z_j = W_j h + b_j.
        let l = &net.layers()[j];
        let mut ah = vec![Rational::ZERO; l.cols()];
        for (r, ar) in az.iter().enumerate() {
            if *ar == Rational::ZERO {
                continue;
            }
            c = c.checked_add(&ar.checked_mul(l.b(r))?)?;
            for (col, v) in ah.iter_mut().enumerate() {
                *v = v.checked_add(&ar.checked_mul(l.w(r, col))?)?;
            }
        }
        a = ah;
    }
    for (ai, (lo, hi)) in a.iter().zip(domain) {
        let end = if (*ai >= Rational::ZERO) == upper {
            hi
        } else {
            lo
        };
        c = c.checked_add(&ai.checked_mul(end)?)?;
    }
    Ok(c)
}

/// The bounds of every layer's pre-activation on the box by linear relaxation, back-substituted to
/// the input (the DeepPoly form, Singh et al. 2019), each intersected with the interval step from
/// the layer before, so it is never looser than [`interval_layers`] and equals it on the first
/// layer.
pub fn linear_layers(net: &Network<Rational>, domain: &[Range]) -> Result<Vec<Vec<Range>>, Error> {
    check(net, domain)?;
    let mut out: Vec<Vec<Range>> = Vec::new();
    let mut relaxed: Vec<Vec<Relax>> = Vec::new();
    let mut h: Vec<Range> = domain.to_vec();
    for (k, l) in net.layers().iter().enumerate() {
        let mut pre = Vec::with_capacity(l.rows());
        for r in 0..l.rows() {
            let row: Vec<Rational> = (0..l.cols()).map(|c| *l.w(r, c)).collect();
            let lo = back(net, &relaxed, k, row.clone(), *l.b(r), false, domain)?;
            let hi = back(net, &relaxed, k, row, *l.b(r), true, domain)?;
            // The interval step from the previous layer's bounds.
            let (mut ilo, mut ihi) = (*l.b(r), *l.b(r));
            for (c, (a, b)) in h.iter().enumerate() {
                let w = l.w(r, c);
                let (low, high) = if *w >= Rational::ZERO { (a, b) } else { (b, a) };
                ilo = ilo.checked_add(&w.checked_mul(low)?)?;
                ihi = ihi.checked_add(&w.checked_mul(high)?)?;
            }
            pre.push((lo.max(ilo), hi.min(ihi)));
        }
        relaxed.push(
            pre.iter()
                .map(|b| relax(l.act(), b))
                .collect::<Result<_, _>>()?,
        );
        h = pre.iter().map(|b| activate(l.act(), b)).collect();
        out.push(pre);
    }
    Ok(out)
}

/// The bounds of each output on the box by linear relaxation: the last layer's pre-activation
/// bounds from [`linear_layers`], through its activation. Inside [`interval`]'s, and as sound.
pub fn linear(net: &Network<Rational>, domain: &[Range]) -> Result<Vec<Range>, Error> {
    let layers = linear_layers(net, domain)?;
    let act = net.acts()[layers.len() - 1];
    Ok(layers[layers.len() - 1]
        .iter()
        .map(|r| activate(act, r))
        .collect())
}

/// Whether the decision at `x` survives rounding every weight and bias by at most `delta` (NB
/// §9.4). A unit whose input lies in the intervals `h` moves by at most `delta · (‖h‖₁ + 1)`, with
/// `‖h‖₁ = Σ max(|lo|, |hi|)`; that widening is carried through the layers as intervals, relu
/// applied to the ends. The decision is the exact one at `x`, a tie going to the lowest index, and
/// it is safe when its output's lower bound is **strictly** above every other output's upper
/// bound, so an exact tie is never safe. Refused for a point of the wrong length, a negative
/// `delta`, or a tanh layer.
pub fn decision_safe(
    net: &Network<Rational>,
    x: &[Rational],
    delta: &Rational,
) -> Result<bool, Error> {
    let point: Vec<Range> = x.iter().map(|v| (*v, *v)).collect();
    check(net, &point)?;
    if *delta < Rational::ZERO {
        return Err(refuse(format!("delta {delta} is negative")));
    }
    let best = decide(net, x)?;
    let mut h = point;
    for l in net.layers() {
        let mut norm = Rational::ONE;
        for (lo, hi) in &h {
            norm = norm.checked_add(&lo.checked_abs()?.max(hi.checked_abs()?))?;
        }
        let spread = delta.checked_mul(&norm)?;
        let mut next = Vec::with_capacity(l.rows());
        for r in 0..l.rows() {
            let (mut lo, mut hi) = (*l.b(r), *l.b(r));
            for (c, (a, b)) in h.iter().enumerate() {
                let w = l.w(r, c);
                let (low, high) = if *w >= Rational::ZERO { (a, b) } else { (b, a) };
                lo = lo.checked_add(&w.checked_mul(low)?)?;
                hi = hi.checked_add(&w.checked_mul(high)?)?;
            }
            next.push(activate(
                l.act(),
                &(lo.checked_sub(&spread)?, hi.checked_add(&spread)?),
            ));
        }
        h = next;
    }
    let floor = h[best].0;
    Ok(h.iter()
        .enumerate()
        .all(|(j, (_, hi))| j == best || floor > *hi))
}

// ---- An exact linear program -------------------------------------------------------------

/// A row `a · x ≤ β`.
type Row = (Vec<Rational>, Rational);

/// What a linear program `max g · x` subject to rows `a_r · x ≤ β_r` gives.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Lp {
    /// The maximum, the multipliers `u ≥ 0` with `Σ u_r a_r = g` whose `Σ u_r β_r` is it, and a
    /// point `x` attaining it.
    Optimal {
        value: Rational,
        u: Vec<Rational>,
        x: Vec<Rational>,
    },
    /// No point satisfies the rows.
    Infeasible,
    /// No multipliers combine to `g`: unbounded when a point exists.
    Unbounded,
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
/// rule. `Ok(false)` when the minimum is unbounded below.
fn simplex(
    t: &mut [Vec<Rational>],
    basis: &mut [usize],
    cost: &[Rational],
    allowed: usize,
) -> Result<bool, Error> {
    let rhs = t[0].len() - 1;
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
        let Some(j) = enter else { return Ok(true) };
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
            return Ok(false);
        };
        pivot(t, basis, i, j)?;
    }
}

/// Solves `x` in `a_r · x = β_r` for the `n` rows `rows`, by exact elimination.
fn solve(rows: &[&Row]) -> Result<Vec<Rational>, Error> {
    let n = rows.len();
    let mut m: Vec<Vec<Rational>> = rows
        .iter()
        .map(|(a, b)| [a.clone(), vec![*b]].concat())
        .collect();
    for c in 0..n {
        let p = (c..n)
            .find(|&r| m[r][c] != Rational::ZERO)
            .ok_or_else(|| refuse("the rows do not fix a point"))?;
        m.swap(c, p);
        let pv = m[c][c];
        for v in m[c].iter_mut() {
            *v = v.checked_div(&pv)?;
        }
        let pr = m[c].clone();
        for (r, row) in m.iter_mut().enumerate() {
            let f = row[c];
            if r != c && f != Rational::ZERO {
                for (v, q) in row.iter_mut().zip(&pr) {
                    *v = v.checked_sub(&f.checked_mul(q)?)?;
                }
            }
        }
    }
    Ok(m.into_iter().map(|r| r[n]).collect())
}

/// `max g · x` subject to `rows`, solved on its dual `min Σ β_r u_r` subject to `Σ u_r a_r = g`,
/// `u ≥ 0`, by two-phase simplex in exact rationals. The point is read from the final basis, whose
/// rows hold with equality: the rows must have full column rank, as a box gives them.
fn lp_max(rows: &[Row], g: &[Rational]) -> Result<Lp, Error> {
    let (n, m) = (g.len(), rows.len());
    // n equations over m multipliers and n artificials, each right side made non-negative.
    let mut t: Vec<Vec<Rational>> = Vec::with_capacity(n);
    for (i, gi) in g.iter().enumerate() {
        let sign = if *gi < Rational::ZERO {
            Rational::integer(-1)
        } else {
            Rational::ONE
        };
        let mut r: Vec<Rational> = rows
            .iter()
            .map(|(a, _)| a[i].checked_mul(&sign))
            .collect::<Result<_, _>>()?;
        r.extend((0..n).map(|k| {
            if k == i {
                Rational::ONE
            } else {
                Rational::ZERO
            }
        }));
        r.push(gi.checked_mul(&sign)?);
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
        return Ok(Lp::Unbounded);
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
    if !simplex(&mut t, &mut basis, &cost, m)? {
        return Ok(Lp::Infeasible);
    }
    let mut u = vec![Rational::ZERO; m];
    for (r, b) in t.iter().zip(&basis) {
        u[*b] = r[m + n];
    }
    let mut value = Rational::ZERO;
    for (ur, (_, b)) in u.iter().zip(rows) {
        value = value.checked_add(&ur.checked_mul(b)?)?;
    }
    if basis.len() < n {
        return Err(refuse("the rows do not fix a point"));
    }
    let tight: Vec<&Row> = basis.iter().map(|b| &rows[*b]).collect();
    let x = solve(&tight)?;
    Ok(Lp::Optimal { value, u, x })
}

// ---- Branch and bound ----------------------------------------------------------------------

/// An affine function `c · x + d` of the input.
type Affine = (Vec<Rational>, Rational);

/// The objective `g · y + g0`: one coefficient per output, and a constant.
pub type Objective = (Vec<Rational>, Rational);

/// A node of a branch-and-bound tree. Units are decided in a fixed order, every relu unit of
/// every layer, layer by layer and unit by unit, so a node does not name its unit. A multiplier
/// list has one entry per row of its node: the box's uppers `x_i ≤ hi_i`, its lowers
/// `−x_i ≤ −lo_i`, then the branch rows on the path, in path order.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Node {
    /// Every unit decided: multipliers proving the objective's bound on this leaf.
    Leaf(Vec<Rational>),
    /// The unit is inactive on the node, with multipliers proving `max z ≤ 0`; then the rest.
    Inactive(Vec<Rational>, Box<Node>),
    /// The unit is active on the node, with multipliers proving `max −z ≤ 0`; then the rest.
    Active(Vec<Rational>, Box<Node>),
    /// The unit is split: the active side, which adds the row `z ≥ 0`, then the inactive side,
    /// which adds `z ≤ 0`.
    Branch(Box<Node>, Box<Node>),
}

impl Node {
    fn count(&self, out: &mut [usize; 3]) {
        match self {
            Self::Leaf(_) => out[0] += 1,
            Self::Inactive(_, c) | Self::Active(_, c) => {
                out[2] += 1;
                c.count(out);
            }
            Self::Branch(a, b) => {
                out[1] += 1;
                a.count(out);
                b.count(out);
            }
        }
    }
}

/// The answer of [`complete`]: the exact maximum `bound`, a point `x` of the box attaining it, and
/// the tree whose multipliers prove that nothing on the box exceeds it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Certificate {
    /// The exact maximum.
    pub bound: Rational,
    /// A point of the box where the objective is `bound`.
    pub x: Vec<Rational>,
    /// The proof.
    pub tree: Node,
}

impl Certificate {
    /// `(leaves, branches, fixed)`: the tree's size. It depends only on the network and the box.
    pub fn size(&self) -> (usize, usize, usize) {
        let mut out = [0; 3];
        self.tree.count(&mut out);
        (out[0], out[1], out[2])
    }
}

/// The answer to "is the objective at most `c` on the box".
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// Yes, and the exact maximum, which is at most `c`.
    Proven(Rational),
    /// No: a point of the box where the objective exceeds `c`.
    Counterexample(Vec<Rational>),
}

fn box_rows(domain: &[Range]) -> Result<Vec<Row>, Error> {
    let n = domain.len();
    let unit = |i: usize, v: i128| -> Vec<Rational> {
        (0..n)
            .map(|k| Rational::integer(if k == i { v } else { 0 }))
            .collect()
    };
    let uppers = domain
        .iter()
        .enumerate()
        .map(|(i, (_, hi))| (unit(i, 1), *hi));
    let lowers = domain
        .iter()
        .enumerate()
        .map(|(i, (lo, _))| Ok((unit(i, -1), lo.checked_neg()?)));
    uppers.map(Ok).chain(lowers).collect()
}

/// The pre-activation of unit `r` of `layer`, affine in `x`, from the previous outputs' forms.
fn pre(
    layer: &crate::ground::net::Layer<Rational>,
    r: usize,
    prev: &[Affine],
    n: usize,
) -> Result<Affine, Error> {
    let (mut c, mut d) = (vec![Rational::ZERO; n], *layer.b(r));
    for (col, (pc, pd)) in prev.iter().enumerate() {
        let w = layer.w(r, col);
        if *w == Rational::ZERO {
            continue;
        }
        for (ci, p) in c.iter_mut().zip(pc) {
            *ci = ci.checked_add(&w.checked_mul(p)?)?;
        }
        d = d.checked_add(&w.checked_mul(pd)?)?;
    }
    Ok((c, d))
}

fn negate((c, d): &Affine) -> Result<Affine, Error> {
    Ok((
        c.iter()
            .map(Rational::checked_neg)
            .collect::<Result<_, _>>()?,
        d.checked_neg()?,
    ))
}

fn zero_form(n: usize) -> Affine {
    (vec![Rational::ZERO; n], Rational::ZERO)
}

/// The objective as a form in `x`, from the outputs' forms.
fn objective_form((g, g0): &Objective, outputs: &[Affine], n: usize) -> Result<Affine, Error> {
    let (mut c, mut d) = (vec![Rational::ZERO; n], *g0);
    for (gi, (oc, od)) in g.iter().zip(outputs) {
        for (ci, p) in c.iter_mut().zip(oc) {
            *ci = ci.checked_add(&gi.checked_mul(p)?)?;
        }
        d = d.checked_add(&gi.checked_mul(od)?)?;
    }
    Ok((c, d))
}

struct Search<'a> {
    net: &'a Network<Rational>,
    objective: &'a Objective,
    n: usize,
    cap: usize,
    leaves: usize,
}

type Best = (Rational, Vec<Rational>);

fn optimal(
    rows: &[Row],
    c: &[Rational],
) -> Result<(Rational, Vec<Rational>, Vec<Rational>), Error> {
    match lp_max(rows, c)? {
        Lp::Optimal { value, u, x } => Ok((value, u, x)),
        _ => Err(refuse(
            "a node of the search has no point, which cannot happen",
        )),
    }
}

impl Search<'_> {
    fn walk(
        &mut self,
        k: usize,
        r: usize,
        prev: &[Affine],
        cur: &mut Vec<Affine>,
        rows: &mut Vec<Row>,
    ) -> Result<(Node, Best), Error> {
        let layers = self.net.layers();
        if k == layers.len() {
            self.leaves += 1;
            if self.leaves > self.cap {
                return Err(refuse(format!(
                    "the search needs more than {} leaves",
                    self.cap
                )));
            }
            let (c, d) = objective_form(self.objective, prev, self.n)?;
            let (v, u, x) = optimal(rows, &c)?;
            return Ok((Node::Leaf(u), (v.checked_add(&d)?, x)));
        }
        let layer = &layers[k];
        if r == layer.rows() {
            return self.walk(k + 1, 0, &std::mem::take(cur), &mut Vec::new(), rows);
        }
        let z = pre(layer, r, prev, self.n)?;
        if layer.act() != Act::Relu {
            cur.push(z);
            return self.walk(k, r + 1, prev, cur, rows);
        }
        let (hi, u, _) = optimal(rows, &z.0)?;
        if hi.checked_add(&z.1)? <= Rational::ZERO {
            cur.push(zero_form(self.n));
            let (child, best) = self.walk(k, r + 1, prev, cur, rows)?;
            return Ok((Node::Inactive(u, Box::new(child)), best));
        }
        let neg = negate(&z)?;
        let (lo, u, _) = optimal(rows, &neg.0)?;
        if lo.checked_add(&neg.1)? <= Rational::ZERO {
            cur.push(z);
            let (child, best) = self.walk(k, r + 1, prev, cur, rows)?;
            return Ok((Node::Active(u, Box::new(child)), best));
        }
        let saved = cur.clone();
        rows.push((neg.0.clone(), z.1));
        cur.push(z.clone());
        let active = self.walk(k, r + 1, prev, cur, rows);
        rows.pop();
        let (a, best_a) = active?;
        *cur = saved;
        rows.push((z.0.clone(), neg.1));
        cur.push(zero_form(self.n));
        let inactive = self.walk(k, r + 1, prev, cur, rows);
        rows.pop();
        let (i, best_i) = inactive?;
        let best = if best_i.0 > best_a.0 { best_i } else { best_a };
        Ok((Node::Branch(Box::new(a), Box::new(i)), best))
    }
}

fn check_objective(net: &Network<Rational>, objective: &Objective) -> Result<(), Error> {
    let outputs = *net.widths().last().unwrap_or(&0);
    if objective.0.len() != outputs {
        return Err(refuse(format!(
            "the objective has {} coefficients for {outputs} outputs",
            objective.0.len()
        )));
    }
    Ok(())
}

/// The exact maximum of `g · y + g0` over the box, where `y` is the network's output, by branch
/// and bound (Land & Doig 1960; Bunel et al. 2018). Every relu unit is decided in order: fixed
/// inactive when its pre-activation's maximum over the node is at most 0, fixed active when its
/// minimum is at least 0, both shown by an exact linear program, and split otherwise. A leaf is
/// linear, and its maximum is an exact linear program. Each side of a split holds the point where
/// the unit reaches its maximum or its minimum, so no leaf is empty. Refused past `cap` leaves,
/// never answered in part, and as the bounds are refused.
pub fn complete(
    net: &Network<Rational>,
    domain: &[Range],
    objective: &Objective,
    cap: usize,
) -> Result<Certificate, Error> {
    check(net, domain)?;
    check_objective(net, objective)?;
    let n = domain.len();
    let mut search = Search {
        net,
        objective,
        n,
        cap,
        leaves: 0,
    };
    let inputs: Vec<Affine> = (0..n)
        .map(|i| {
            (
                (0..n)
                    .map(|k| Rational::integer(i128::from(k == i)))
                    .collect(),
                Rational::ZERO,
            )
        })
        .collect();
    let mut rows = box_rows(domain)?;
    let (tree, (bound, x)) = search.walk(0, 0, &inputs, &mut Vec::new(), &mut rows)?;
    Ok(Certificate { bound, x, tree })
}

/// Whether the objective is at most `c` everywhere on the box: [`Answer::Proven`] with the exact
/// maximum when it is, the boundary included, and otherwise a point that exceeds `c`.
pub fn query(
    net: &Network<Rational>,
    domain: &[Range],
    objective: &Objective,
    c: &Rational,
    cap: usize,
) -> Result<Answer, Error> {
    let cert = complete(net, domain, objective, cap)?;
    Ok(if cert.bound <= *c {
        Answer::Proven(cert.bound)
    } else {
        Answer::Counterexample(cert.x)
    })
}

/// Checks multipliers `u` against `rows`: one per row, none negative, combining to `c` exactly,
/// with `Σ u β + d ≤ claim`.
fn multipliers(
    u: &[Rational],
    rows: &[Row],
    (c, d): &Affine,
    claim: &Rational,
    at: &str,
    reasons: &mut Vec<String>,
) -> Result<(), Error> {
    if u.len() != rows.len() {
        reasons.push(format!(
            "{at}: {} multipliers for {} rows",
            u.len(),
            rows.len()
        ));
        return Ok(());
    }
    if let Some(i) = u.iter().position(|v| *v < Rational::ZERO) {
        reasons.push(format!("{at}: multiplier {i} is negative"));
        return Ok(());
    }
    let mut sum = vec![Rational::ZERO; c.len()];
    let mut value = *d;
    for (ur, (a, b)) in u.iter().zip(rows) {
        for (s, ai) in sum.iter_mut().zip(a) {
            *s = s.checked_add(&ur.checked_mul(ai)?)?;
        }
        value = value.checked_add(&ur.checked_mul(b)?)?;
    }
    if sum != *c {
        reasons.push(format!("{at}: the multipliers do not combine to the form"));
    } else if value > *claim {
        reasons.push(format!(
            "{at}: the multipliers bound it by {value}, above {claim}"
        ));
    }
    Ok(())
}

struct Verify<'a> {
    net: &'a Network<Rational>,
    objective: &'a Objective,
    bound: Rational,
    n: usize,
    reasons: Vec<String>,
}

impl Verify<'_> {
    fn walk(
        &mut self,
        node: &Node,
        (k, r): (usize, usize),
        prev: &[Affine],
        cur: &mut Vec<Affine>,
        rows: &mut Vec<Row>,
        path: &str,
    ) -> Result<(), Error> {
        // The path as a reason shows it: `root` and the side taken at each split, `a` or `i`.
        let shown = path.trim_end();
        let layers = self.net.layers();
        if k == layers.len() {
            let form = objective_form(self.objective, prev, self.n)?;
            match node {
                Node::Leaf(u) => multipliers(
                    u,
                    rows,
                    &form,
                    &self.bound,
                    &format!("leaf {shown}"),
                    &mut self.reasons,
                )?,
                _ => self.reasons.push(format!(
                    "at {shown}: every unit is decided, so this must be a leaf"
                )),
            }
            return Ok(());
        }
        let layer = &layers[k];
        if r == layer.rows() {
            return self.walk(
                node,
                (k + 1, 0),
                &std::mem::take(cur),
                &mut Vec::new(),
                rows,
                path,
            );
        }
        let z = pre(layer, r, prev, self.n)?;
        if layer.act() != Act::Relu {
            cur.push(z);
            return self.walk(node, (k, r + 1), prev, cur, rows, path);
        }
        let at = format!("{} unit {r} at {shown}", layer.name());
        let zero = Rational::ZERO;
        match node {
            Node::Leaf(_) => self
                .reasons
                .push(format!("{at}: a leaf before every unit is decided")),
            Node::Inactive(u, child) => {
                multipliers(
                    u,
                    rows,
                    &z,
                    &zero,
                    &format!("{at}, fixed inactive"),
                    &mut self.reasons,
                )?;
                cur.push(zero_form(self.n));
                self.walk(child, (k, r + 1), prev, cur, rows, path)?;
            }
            Node::Active(u, child) => {
                multipliers(
                    u,
                    rows,
                    &negate(&z)?,
                    &zero,
                    &format!("{at}, fixed active"),
                    &mut self.reasons,
                )?;
                cur.push(z);
                self.walk(child, (k, r + 1), prev, cur, rows, path)?;
            }
            Node::Branch(a, i) => {
                let neg = negate(&z)?;
                let saved = cur.clone();
                rows.push((neg.0.clone(), z.1));
                cur.push(z.clone());
                let active = self.walk(a, (k, r + 1), prev, cur, rows, &format!("{path}a"));
                rows.pop();
                active?;
                *cur = saved;
                rows.push((z.0.clone(), neg.1));
                cur.push(zero_form(self.n));
                let inactive = self.walk(i, (k, r + 1), prev, cur, rows, &format!("{path}i"));
                rows.pop();
                inactive?;
            }
        }
        Ok(())
    }
}

/// Checks a [`Certificate`] against the network alone, independent of the search that made it,
/// in time linear in its size. Every row is rebuilt from the network and the path. Each fixed
/// unit's and each leaf's multipliers must be one per row, none negative, combine exactly to the
/// form, and bound it by 0, or by the certificate's `bound` at a leaf. `x` must lie in the box and
/// give exactly `bound`, so the bound is attained. Multipliers are not unique: they are verified,
/// never compared with a stored answer. The reasons it fails, none when it holds.
pub fn verify(
    net: &Network<Rational>,
    domain: &[Range],
    objective: &Objective,
    cert: &Certificate,
) -> Result<Vec<String>, Error> {
    check(net, domain)?;
    check_objective(net, objective)?;
    let n = domain.len();
    let mut v = Verify {
        net,
        objective,
        bound: cert.bound,
        n,
        reasons: Vec::new(),
    };
    let inside = cert.x.len() == n
        && cert
            .x
            .iter()
            .zip(domain)
            .all(|(x, (lo, hi))| lo <= x && x <= hi);
    if inside {
        let y = forward(net, &cert.x)?;
        let (g, g0) = objective;
        let mut value = *g0;
        for (gi, yi) in g.iter().zip(&y) {
            value = value.checked_add(&gi.checked_mul(yi)?)?;
        }
        if value != cert.bound {
            v.reasons
                .push(format!("x gives {value}, not the bound {}", cert.bound));
        }
    } else {
        v.reasons.push("x is not a point of the box".into());
    }
    let inputs: Vec<Affine> = (0..n)
        .map(|i| {
            (
                (0..n)
                    .map(|k| Rational::integer(i128::from(k == i)))
                    .collect(),
                Rational::ZERO,
            )
        })
        .collect();
    let mut rows = box_rows(domain)?;
    v.walk(
        &cert.tree,
        (0, 0),
        &inputs,
        &mut Vec::new(),
        &mut rows,
        "root ",
    )?;
    Ok(v.reasons)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::net::forward;
    use crate::ground::text::parse;
    use crate::law::count::Layout;
    use crate::make::build::compile_rules;
    use crate::make::data::from_rule;

    pub(crate) const N0: &str = "arch 3-4-4-2 relu relu linear\n\
        L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n\
        L1.b[:] = [1/2, -1, 1/4, 0]\n\
        L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n\
        L2.b[:] = [-1/4, 1/2, 0, 3/4]\n\
        L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\n\
        L3.b[:] = [0, 1/4]";

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn cube(lo: i128, hi: i128, n: usize) -> Vec<Range> {
        vec![(Rational::integer(lo), Rational::integer(hi)); n]
    }

    fn grid(lo: i128, hi: i128, n: usize) -> Vec<Vec<Rational>> {
        let mut out = vec![vec![]];
        for _ in 0..n {
            out = out
                .into_iter()
                .flat_map(|p| {
                    (lo..=hi).map(move |v| [p.clone(), vec![Rational::integer(v)]].concat())
                })
                .collect();
        }
        out
    }

    fn d5() -> Network<Rational> {
        let t = from_rule("D5", None).unwrap();
        let domain: Vec<Vec<Rational>> = vec![(0..8).map(Rational::integer).collect(); 3];
        compile_rules(&t.rules, t.default.unwrap(), 3, &domain, Layout::Weighted).unwrap()
    }

    #[test]
    fn interval_bounds_hold_every_point() {
        let n0 = parse(N0).unwrap();
        assert_eq!(
            interval(&n0, &cube(-2, 2, 3)).unwrap(),
            [(q(-133, 8), q(243, 16)), (q(-235, 32), q(193, 8))]
        );
        let d5 = d5();
        let one = Rational::ONE;
        assert_eq!(
            interval(&d5, &cube(0, 7, 3)).unwrap(),
            [
                (one, one),
                (Rational::ZERO, Rational::integer(62)),
                (Rational::ZERO, Rational::integer(52))
            ]
        );
        for (net, lo, hi) in [(&n0, -2, 2), (&d5, 0, 7)] {
            let b = interval(net, &cube(lo, hi, 3)).unwrap();
            for x in grid(lo, hi, 3) {
                let y = forward(net, &x).unwrap();
                assert!(y.iter().zip(&b).all(|(v, (l, h))| l <= v && v <= h));
            }
        }
        let x = [Rational::ONE, Rational::ZERO, Rational::integer(-1)];
        let point: Vec<Range> = x.iter().map(|v| (*v, *v)).collect();
        let y = forward(&n0, &x).unwrap();
        assert_eq!(
            interval(&n0, &point).unwrap(),
            y.iter().map(|v| (*v, *v)).collect::<Vec<_>>()
        );
    }

    #[test]
    fn unit_status_and_refusals() {
        use Status::{Active, Unstable};
        let n0 = parse(N0).unwrap();
        assert_eq!(
            unit_status(&n0, &cube(-2, 2, 3)).unwrap(),
            [Some(vec![Unstable; 4]), Some(vec![Unstable; 4]), None]
        );
        let origin = unit_status(&n0, &cube(0, 0, 3)).unwrap();
        assert!(origin.iter().flatten().flatten().all(|s| *s != Unstable));
        assert_eq!(
            unit_status(&d5(), &cube(0, 7, 3)).unwrap(),
            [
                Some(vec![
                    Unstable, Unstable, Active, Unstable, Unstable, Unstable
                ]),
                Some(vec![Unstable; 3]),
                None
            ]
        );
        let outside = |r: Result<Vec<Range>, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        assert!(outside(interval(&n0, &cube(-2, 2, 2))));
        assert!(outside(interval(&n0, &cube(2, -2, 3))));
        assert!(outside(interval(
            &parse(&N0.replace("relu relu", "tanh tanh")).unwrap(),
            &cube(-2, 2, 3)
        )));
    }

    fn eighths(lo: i128, hi: i128, n: usize) -> Vec<Vec<Rational>> {
        let span = 64 * (hi - lo) + 1;
        (0..200)
            .map(|i| {
                (0..n as i128)
                    .map(|j| q(64 * lo + (i * 37 + j * 11 + i * j) % span, 64))
                    .collect()
            })
            .collect()
    }

    #[test]
    fn linear_bounds_are_tighter_and_hold_every_point() {
        let n0 = parse(N0).unwrap();
        assert_eq!(
            linear(&n0, &cube(-2, 2, 3)).unwrap(),
            [(q(-133, 8), q(1297, 112)), (q(-1241, 224), q(193, 8))]
        );
        let d5 = d5();
        let z = Rational::integer;
        assert_eq!(
            linear(&d5, &cube(0, 7, 3)).unwrap(),
            [(z(1), z(1)), (z(0), z(18)), (z(0), z(28))]
        );
        for (net, lo, hi) in [(&n0, -2, 2), (&d5, 0, 7)] {
            let b = cube(lo, hi, 3);
            let (lin, int) = (linear(net, &b).unwrap(), interval(net, &b).unwrap());
            for x in grid(lo, hi, 3).into_iter().chain(eighths(lo, hi, 3)) {
                let y = forward(net, &x).unwrap();
                assert!(y.iter().zip(&lin).all(|(v, (l, h))| l <= v && v <= h));
            }
            assert!(lin
                .iter()
                .zip(&int)
                .all(|((a, b), (c, d))| c <= a && b <= d));
            assert_eq!(
                linear_layers(net, &b).unwrap()[0],
                interval_layers(net, &b).unwrap()[0]
            );
        }
        let x = [Rational::ONE, Rational::ZERO, Rational::integer(-1)];
        let point: Vec<Range> = x.iter().map(|v| (*v, *v)).collect();
        let y: Vec<Range> = forward(&n0, &x).unwrap().iter().map(|v| (*v, *v)).collect();
        assert_eq!(linear(&n0, &point).unwrap(), y);
        // A tie, u = -l, gives alpha = 0: 2 relu(x) - relu(x) on [-1, 1].
        let tie =
            parse("arch 1-2-1 relu linear\nL1.W[:, 0] = [1, 1]\nL2.W[0, :] = [2, -1]").unwrap();
        assert_eq!(linear(&tie, &cube(-1, 1, 1)).unwrap(), [(z(-1), z(2))]);
    }

    #[test]
    fn a_decision_is_safe_only_strictly() {
        let line = parse("arch 1-2 linear\nL1.W[:, 0] = [1, 0]\nL1.b[:] = [0, 1]").unwrap();
        let (one, two) = ([Rational::ONE], [Rational::integer(2)]);
        assert!(!decision_safe(&line, &one, &Rational::ZERO).unwrap());
        assert!(decision_safe(&line, &two, &q(1, 7)).unwrap());
        assert!(!decision_safe(&line, &two, &q(1, 6)).unwrap());
        let d5 = d5();
        let points = grid(0, 7, 3);
        let safe = |d: Rational| {
            points
                .iter()
                .filter(|x| !decision_safe(&d5, x, &d).unwrap())
                .cloned()
                .collect::<Vec<_>>()
        };
        for d in [Rational::ZERO, q(5, 10000), q(17, 10000)] {
            assert!(safe(d).is_empty(), "{d}");
        }
        let fails = safe(q(18, 10000));
        assert_eq!(fails[0], [7, 7, 4].map(Rational::integer));
        let outside = |r: Result<bool, Error>| matches!(r, Err(Error::OutsideDomain { .. }));
        assert!(outside(decision_safe(&line, &[], &Rational::ZERO)));
        assert!(outside(decision_safe(&line, &two, &q(-1, 2))));
    }

    fn rows(rs: &[(&[i128], i128)]) -> Vec<Row> {
        rs.iter()
            .map(|(a, b)| {
                (
                    a.iter().map(|v| Rational::integer(*v)).collect(),
                    Rational::integer(*b),
                )
            })
            .collect()
    }

    fn ints(v: &[i128]) -> Vec<Rational> {
        v.iter().map(|x| Rational::integer(*x)).collect()
    }

    #[test]
    fn the_linear_program_is_exact() {
        let opt = |r: &[Row], g: &[i128]| match lp_max(r, &ints(g)).unwrap() {
            Lp::Optimal { value, x, u } => {
                let mut sum = vec![Rational::ZERO; g.len()];
                for (ur, (a, _)) in u.iter().zip(r) {
                    assert!(*ur >= Rational::ZERO);
                    for (s, ai) in sum.iter_mut().zip(a) {
                        *s = s.checked_add(&ur.checked_mul(ai).unwrap()).unwrap();
                    }
                }
                assert_eq!(sum, ints(g));
                (value, x)
            }
            other => panic!("{other:?}"),
        };
        let r = rows(&[(&[1, 2], 4), (&[3, 1], 6), (&[-1, 0], 0), (&[0, -1], 0)]);
        assert_eq!(opt(&r, &[1, 1]), (q(14, 5), vec![q(8, 5), q(6, 5)]));
        let r = rows(&[(&[-1, -1], -2), (&[1, 0], 3), (&[-1, 0], 0), (&[0, -1], 0)]);
        assert_eq!(opt(&r, &[-1, -2]), (q(-2, 1), ints(&[2, 0])));
        assert_eq!(
            lp_max(&rows(&[(&[1], -1), (&[-1], 0)]), &ints(&[1])).unwrap(),
            Lp::Infeasible
        );
        assert_eq!(
            lp_max(&rows(&[(&[-1], 0)]), &ints(&[1])).unwrap(),
            Lp::Unbounded
        );
        // max 2x - y on [0, 1]^2 with x + y <= 1: rows are upper x, upper y, lower x, lower y, given.
        let mut r = box_rows(&cube(0, 1, 2)).unwrap();
        r.extend(rows(&[(&[1, 1], 1)]));
        assert_eq!(opt(&r, &[2, -1]), (q(2, 1), ints(&[1, 0])));
        let form = (ints(&[2, -1]), Rational::ZERO);
        let reasons = |u: &[i128]| {
            let mut out = Vec::new();
            multipliers(&ints(u), &r, &form, &q(2, 1), "box", &mut out).unwrap();
            out
        };
        assert!(reasons(&[2, 0, 0, 1, 0]).is_empty());
        assert!(reasons(&[1, 0, 0, 2, 1]).is_empty());
        assert_eq!(
            reasons(&[1, 0, -1, 1, 0]),
            ["box: multiplier 2 is negative"]
        );
    }

    fn objective(g: &[i128]) -> Objective {
        (ints(g), Rational::ZERO)
    }

    fn map_leaves(node: &Node, f: &dyn Fn(&[Rational]) -> Vec<Rational>) -> Node {
        match node {
            Node::Leaf(u) => Node::Leaf(f(u)),
            Node::Inactive(u, c) => Node::Inactive(u.clone(), Box::new(map_leaves(c, f))),
            Node::Active(u, c) => Node::Active(u.clone(), Box::new(map_leaves(c, f))),
            Node::Branch(a, b) => {
                Node::Branch(Box::new(map_leaves(a, f)), Box::new(map_leaves(b, f)))
            }
        }
    }

    /// The tree with its first split declared fixed, keeping the side `active` names.
    fn unsplit(node: &Node, active: bool) -> Node {
        match node {
            Node::Leaf(_) => node.clone(),
            Node::Inactive(u, c) => Node::Inactive(u.clone(), Box::new(unsplit(c, active))),
            Node::Active(u, c) => Node::Active(u.clone(), Box::new(unsplit(c, active))),
            Node::Branch(a, _) if active => Node::Active(vec![Rational::ZERO; 6], a.clone()),
            Node::Branch(_, b) => Node::Inactive(vec![Rational::ZERO; 6], b.clone()),
        }
    }

    #[test]
    fn branch_and_bound_finds_the_exact_maximum_with_a_proof() {
        let n0 = parse(N0).unwrap();
        let b = cube(-2, 2, 3);
        let at = |v: [i128; 3]| ints(&v);
        for (g, bound, x) in [
            ([1, 0], q(9, 1), at([2, -2, 2])),
            ([-1, 0], q(583, 64), at([-2, 2, -2])),
            ([0, 1], q(219, 16), at([-2, 2, -2])),
            ([0, -1], q(17, 4), at([2, -2, 2])),
            ([1, -1], q(53, 4), at([2, -2, 2])),
        ] {
            let cert = complete(&n0, &b, &objective(&g), 4096).unwrap();
            assert_eq!((cert.bound, &cert.x), (bound, &x), "{g:?}");
            assert_eq!(cert.size(), (71, 70, 74));
            assert!(verify(&n0, &b, &objective(&g), &cert).unwrap().is_empty());
        }
        let d5 = d5();
        for (o, max) in [(0, 1), (1, 10), (2, 4)] {
            let mut g = [0; 3];
            g[o] = 1;
            let cert = complete(&d5, &cube(0, 7, 3), &objective(&g), 4096).unwrap();
            assert_eq!(cert.bound, Rational::integer(max));
            assert_eq!(cert.size(), (19, 18, 60));
            assert!(verify(&d5, &cube(0, 7, 3), &objective(&g), &cert)
                .unwrap()
                .is_empty());
        }
        let y0 = objective(&[1, 0]);
        match query(&n0, &b, &y0, &q(8, 1), 4096).unwrap() {
            Answer::Counterexample(x) => assert_eq!(forward(&n0, &x).unwrap()[0], q(9, 1)),
            other => panic!("{other:?}"),
        }
        assert_eq!(
            query(&n0, &b, &y0, &q(9, 1), 4096).unwrap(),
            Answer::Proven(q(9, 1))
        );
        assert!(matches!(
            complete(&n0, &b, &y0, 2),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            complete(&n0, &b, &objective(&[1]), 4096),
            Err(Error::OutsideDomain { .. })
        ));
    }

    #[test]
    fn the_checker_refuses_every_forgery() {
        let n0 = parse(N0).unwrap();
        let (b, y0) = (cube(-2, 2, 3), objective(&[1, 0]));
        let cert = complete(&n0, &b, &y0, 4096).unwrap();
        let refused = |c: &Certificate| !verify(&n0, &b, &y0, c).unwrap().is_empty();
        let lowered = Certificate {
            bound: q(8999, 1000),
            ..cert.clone()
        };
        assert!(refused(&lowered));
        let done = std::cell::Cell::new(false);
        let flip = |u: &[Rational]| {
            let mut u = u.to_vec();
            if let Some(i) = u
                .iter()
                .position(|v| *v != Rational::ZERO)
                .filter(|_| !done.get())
            {
                u[i] = u[i].checked_neg().unwrap();
                done.set(true);
            }
            u
        };
        let flipped = Certificate {
            tree: map_leaves(&cert.tree, &flip),
            ..cert.clone()
        };
        assert!(done.get());
        assert!(refused(&flipped));
        let cancel = |u: &[Rational]| {
            let mut u = u.to_vec();
            u[0] = u[0].checked_sub(&Rational::ONE).unwrap();
            u[3] = u[3].checked_sub(&Rational::ONE).unwrap();
            u
        };
        let cancelled = Certificate {
            bound: q(5, 1),
            tree: map_leaves(&cert.tree, &cancel),
            ..cert.clone()
        };
        assert!(verify(&n0, &b, &y0, &cancelled)
            .unwrap()
            .iter()
            .any(|r| r.contains("negative")));
        let inactive = Certificate {
            bound: q(647, 192),
            tree: unsplit(&cert.tree, false),
            ..cert.clone()
        };
        assert!(verify(&n0, &b, &y0, &inactive)
            .unwrap()
            .iter()
            .any(|r| r.contains("fixed inactive")));
        let active = Certificate {
            tree: unsplit(&cert.tree, true),
            ..cert.clone()
        };
        assert!(verify(&n0, &b, &y0, &active)
            .unwrap()
            .iter()
            .any(|r| r.contains("fixed active")));
    }

    #[test]
    fn a_variable_no_row_holds_has_a_maximum_but_no_point() {
        // max x0 with 0 <= x0 <= 1 and x1 in no row: the maximum is 1, at no one point.
        let free = rows(&[(&[1, 0], 1), (&[-1, 0], 0)]);
        match lp_max(&free, &ints(&[1, 0])) {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(
                    (operation, reason.as_str()),
                    ("a bound", "the rows do not fix a point")
                );
            }
            other => panic!("{other:?}"),
        }
        // A box holds every variable, so the same objective is attained at a vertex.
        let boxed = box_rows(&cube(0, 1, 2)).unwrap();
        match lp_max(&boxed, &ints(&[1, 0])).unwrap() {
            Lp::Optimal { value, x, .. } => {
                assert_eq!(value, Rational::ONE);
                assert_eq!(x[0], Rational::ONE);
            }
            other => panic!("{other:?}"),
        }
        assert_eq!(
            [Status::Dead, Status::Active, Status::Unstable].map(Status::name),
            ["dead", "active", "unstable"]
        );
    }

    /// The tree with one more fixed unit below each leaf, past the last unit there is.
    fn deepen(node: &Node) -> Node {
        match node {
            Node::Leaf(_) => Node::Inactive(Vec::new(), Box::new(node.clone())),
            Node::Inactive(u, c) => Node::Inactive(u.clone(), Box::new(deepen(c))),
            Node::Active(u, c) => Node::Active(u.clone(), Box::new(deepen(c))),
            Node::Branch(a, i) => Node::Branch(Box::new(deepen(a)), Box::new(deepen(i))),
        }
    }

    #[test]
    fn the_checker_names_each_forgery_of_its_point_and_its_tree() {
        let n0 = parse(N0).unwrap();
        let (b, y0) = (cube(-2, 2, 3), objective(&[1, 0]));
        let cert = complete(&n0, &b, &y0, 4096).unwrap();
        let (leaves, _, _) = cert.size();
        let reasons = |c: Certificate| verify(&n0, &b, &y0, &c).unwrap();
        assert!(reasons(cert.clone()).is_empty());
        let outside = ["x is not a point of the box"];
        for x in [ints(&[0, 0]), ints(&[3, 0, 0]), ints(&[0, 0, -3])] {
            assert_eq!(reasons(Certificate { x, ..cert.clone() }), outside);
        }
        // A lowered bound: x does not give it, and the leaf that holds the maximum exceeds it.
        let lowered = reasons(Certificate {
            bound: q(8999, 1000),
            ..cert.clone()
        });
        assert_eq!(lowered[0], "x gives 9, not the bound 8999/1000");
        assert!(lowered.len() > 1);
        assert!(lowered[1..].iter().all(|r| r.starts_with("leaf root ")
            && r.ends_with(": the multipliers bound it by 9, above 8999/1000")));
        // A tree that stops at the root, one that goes past the last unit, and leaves short of
        // one multiplier, each named at its place.
        assert_eq!(
            reasons(Certificate {
                tree: Node::Leaf(Vec::new()),
                ..cert.clone()
            }),
            ["L1 unit 0 at root: a leaf before every unit is decided"]
        );
        let deep = reasons(Certificate {
            tree: deepen(&cert.tree),
            ..cert.clone()
        });
        assert_eq!(deep.len(), leaves);
        assert!(deep.iter().all(|r| r.starts_with("at root ")
            && r.ends_with(": every unit is decided, so this must be a leaf")));
        let short = reasons(Certificate {
            tree: map_leaves(&cert.tree, &|u| u[1..].to_vec()),
            ..cert.clone()
        });
        assert_eq!(short.len(), leaves);
        for r in &short {
            let (_, counts) = r.split_once(": ").unwrap();
            let (given, rows) = counts.split_once(" multipliers for ").unwrap();
            let given: usize = given.parse().unwrap();
            assert_eq!(rows, format!("{} rows", given + 1));
        }
    }
}
