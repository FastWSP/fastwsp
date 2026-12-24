//! `graph`: weighted rows, held exactly and compactly; a fixed number of propagation steps along
//! them, in integers, every floor counted.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - GRAPH-ROWS weighted rows, held exactly and compactly: [`Rows`], implemented
//! - GRAPH-PROPAGATE a fixed number of propagation steps in integers, every floor counted: [`propagate`], [`Propagated`], [`SCALE_BITS`], implemented
//! - GRAPH-ROWS-BYTES weighted rows as ledger fields: [`Rows::record`], [`Rows::read`], [`Rows::digest`], [`rows_record`], [`rows_digest`], [`rows_read`], implemented
//!
//! **Rows.** A graph of `n` nodes is held by its rows: for each node the nodes it points to, each
//! with a whole weight, and the row's total. The share of an edge is its weight over its row's
//! total, so the rows read as a matrix `P` with `P[u][v] = w / total(u)`, exactly. A row of no
//! weight has no shares: what reaches it goes no further, so `P` is substochastic. The rows come
//! in as values (whatever counted them, co-occurrence in a window or links between pages, is the
//! caller's); nothing language-specific is here.
//!
//! **Propagation** is `x₀ = v`, `x_{t+1} = d·x_t·P + (1 − d)·v`, row vectors, for a fixed number of
//! steps: the walk that restarts at `v` with probability `1 − d` at each step, stopped after
//! `steps` steps. It is the iteration by which Page, Brin, Motwani & Winograd (1998, §2.6, §6)
//! compute PageRank, with `v` the source of rank, and it is done here in integers at scale `2^62`:
//! every split by `d`, every share and the restart are floored, and what every floor removes is
//! counted. A row's shares sum to its total, so what one row loses to its floors is exactly what
//! it spread less what it gave, a whole number; the split by `d` loses a remainder over `d`'s
//! denominator, counted exactly; the restart loses less than a unit a start node a step, counted
//! as a unit. Nothing is ever rounded up, and mass that a floor removes would only have added
//! to the values, so each true value lies in `[lower, lower + slack]`, one slack for all.

use crate::ground::num::Rational;
use crate::ground::text::{field, fields, hex, sha256, Fields};
use crate::Error;

const ROWS: &str = "graph rows";
const ROWS_BYTES: &str = "rows read from bytes";
const PROPAGATE: &str = "graph propagation";

/// The scale of [`propagate`]: values are whole numbers of `2^-62`.
pub const SCALE_BITS: u32 = 62;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

fn overflow(operation: &'static str) -> Error {
    Error::Overflow { operation }
}

fn gcd(mut a: u128, mut b: u128) -> u128 {
    while b != 0 {
        (a, b) = (b, a % b);
    }
    a
}

/// A row's edges as its field writes them: `<target> SP <weight>` for each, joined by spaces, the
/// empty value for none. `None` where the value is not that.
fn row_edges(value: &str) -> Option<Vec<(u32, u64)>> {
    let mut out = Vec::new();
    let mut parts = value.split(' ').filter(|_| !value.is_empty());
    while let Some(target) = parts.next() {
        out.push((target.parse().ok()?, parts.next()?.parse().ok()?));
    }
    Some(out)
}

/// A weighted graph held by its rows (GRAPH-ROWS): for each node the nodes it points to, in
/// increasing order, each with a whole weight, and the row's total. 20 bytes an edge and 20 a node.
///
/// Repeated edges add; an edge of weight 0 is dropped; an edge from a node to itself is kept.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::Rows;
/// use fastwsp::ground::num::Rational;
///
/// // Three nodes: 0 points to 1 twice as strongly as to 2; 1 points back to 0; 2 points nowhere.
/// let rows = Rows::from_counts(3, &[(0, 1, 2), (0, 2, 1), (1, 0, 5)]).unwrap();
/// assert_eq!((rows.nodes(), rows.edges()), (3, 3));
/// assert_eq!(rows.total(0), 3);
/// assert_eq!(rows.share(0, 1).unwrap(), Rational::new(2, 3).unwrap());
/// assert_eq!(rows.share(1, 0).unwrap(), Rational::ONE);
/// assert_eq!(rows.total(2), 0); // a row of no weight: what reaches 2 goes no further
///
/// // Exact weights: each row is scaled by the least common multiple of its denominators.
/// let half = Rational::new(1, 2).unwrap();
/// let same = Rows::from_weights(3, &[(0, 1, Rational::ONE), (0, 2, half), (1, 0, Rational::ONE)]).unwrap();
/// assert_eq!(same.share(0, 1).unwrap(), Rational::new(2, 3).unwrap());
/// ```
#[derive(Clone, Debug, PartialEq)]
pub struct Rows {
    start: Vec<u32>,
    target: Vec<u32>,
    weight: Vec<u64>,
    total: Vec<u128>,
    share: Vec<f64>,
}

impl Rows {
    /// The rows of `n` nodes from edges `(from, to, count)`. Refused: `n` past `u32::MAX`, a node
    /// not below `n`, more than `u32::MAX` edges of weight; Overflow where a repeated edge's counts
    /// pass `u64`. Built in place: beyond what the rows hold, it takes 4 bytes a node and 16 bytes
    /// an edge of the longest row, and where edges repeat, up to 12 bytes more an edge given.
    pub fn from_counts(n: usize, edges: &[(usize, usize, u64)]) -> Result<Self, Error> {
        if n > u32::MAX as usize {
            return Err(refuse(ROWS, format!("{n} nodes, past u32::MAX")));
        }
        for &(from, to, _) in edges {
            if from >= n || to >= n {
                return Err(refuse(
                    ROWS,
                    format!("the edge ({from}, {to}) names a node not below the {n} nodes"),
                ));
            }
        }
        Self::build(n, || {
            edges
                .iter()
                .filter(|e| e.2 > 0)
                .map(|&(from, to, count)| (from as u32, to as u32, count))
        })
    }

    /// The rows of `n` nodes from edges `(from, to, weight)` of exact non-negative weights: each
    /// row is scaled by the least common multiple of its weights' denominators, which keeps every
    /// share. Refused as `from_counts`, and a negative weight; Overflow where a row's multiple or
    /// a scaled weight passes `u64`.
    pub fn from_weights(n: usize, edges: &[(usize, usize, Rational)]) -> Result<Self, Error> {
        if n > u32::MAX as usize {
            return Err(refuse(ROWS, format!("{n} nodes, past u32::MAX")));
        }
        let mut list: Vec<(u32, u32, Rational)> = Vec::with_capacity(edges.len());
        for (from, to, w) in edges {
            if *from >= n || *to >= n {
                return Err(refuse(
                    ROWS,
                    format!("the edge ({from}, {to}) names a node not below the {n} nodes"),
                ));
            }
            if w.numerator() < 0 {
                return Err(refuse(
                    ROWS,
                    format!("the edge ({from}, {to}) has a negative weight"),
                ));
            }
            if w.numerator() > 0 {
                list.push((*from as u32, *to as u32, *w));
            }
        }
        list.sort_unstable_by_key(|e| (e.0, e.1));
        let mut counts = Vec::with_capacity(list.len());
        let mut i = 0;
        while i < list.len() {
            let mut j = i;
            let mut multiple: u128 = 1;
            while j < list.len() && list[j].0 == list[i].0 {
                let den = list[j].2.denominator() as u128;
                multiple = (multiple / gcd(multiple, den))
                    .checked_mul(den)
                    .filter(|m| *m <= u64::MAX as u128)
                    .ok_or_else(|| overflow(ROWS))?;
                j += 1;
            }
            for (from, to, w) in &list[i..j] {
                let scaled = (w.numerator() as u128)
                    .checked_mul(multiple / w.denominator() as u128)
                    .filter(|s| *s <= u64::MAX as u128)
                    .ok_or_else(|| overflow(ROWS))?;
                counts.push((*from, *to, scaled as u64));
            }
            i = j;
        }
        drop(list);
        Self::build(n, || counts.iter().copied())
    }

    /// The rows from edges of weight, each node below `n`, read twice: once to count each row's
    /// edges, once to place them; then each row is sorted and its repeats added, in place.
    fn build<I: Iterator<Item = (u32, u32, u64)>>(
        n: usize,
        edges: impl Fn() -> I,
    ) -> Result<Self, Error> {
        let mut start = vec![0u32; n + 1];
        let mut m: usize = 0;
        for (from, _, _) in edges() {
            m += 1;
            if m > u32::MAX as usize {
                return Err(refuse(ROWS, "more than u32::MAX edges"));
            }
            start[from as usize + 1] += 1;
        }
        for u in 0..n {
            start[u + 1] += start[u];
        }
        let mut target = vec![0u32; m];
        let mut weight = vec![0u64; m];
        let mut cursor: Vec<u32> = start[..n].to_vec();
        for (from, to, w) in edges() {
            let at = &mut cursor[from as usize];
            target[*at as usize] = to;
            weight[*at as usize] = w;
            *at += 1;
        }
        drop(cursor);
        // Each row sorted by target and its repeats added, written back from the row's first
        // place on: what is written never passes what is still to be read.
        let mut total = vec![0u128; n];
        let longest = (0..n).map(|u| start[u + 1] - start[u]).max().unwrap_or(0);
        let mut row: Vec<(u32, u64)> = Vec::with_capacity(longest as usize);
        let mut out = 0usize;
        for u in 0..n {
            let span = start[u] as usize..start[u + 1] as usize;
            row.clear();
            row.extend(
                target[span.clone()]
                    .iter()
                    .copied()
                    .zip(weight[span].iter().copied()),
            );
            row.sort_unstable_by_key(|e| e.0);
            start[u] = out as u32;
            let mut i = 0;
            while i < row.len() {
                let (to, mut w) = row[i];
                i += 1;
                while i < row.len() && row[i].0 == to {
                    w = w.checked_add(row[i].1).ok_or_else(|| overflow(ROWS))?;
                    i += 1;
                }
                (target[out], weight[out]) = (to, w);
                total[u] += w as u128;
                out += 1;
            }
        }
        start[n] = out as u32;
        drop(row);
        if out < m {
            target.truncate(out);
            target.shrink_to_fit();
            weight.truncate(out);
            weight.shrink_to_fit();
        }
        let mut share = vec![0f64; out];
        for u in 0..n {
            for e in start[u] as usize..start[u + 1] as usize {
                share[e] = weight[e] as f64 / total[u] as f64;
            }
        }
        Ok(Self {
            start,
            target,
            weight,
            total,
            share,
        })
    }

    /// The number of nodes.
    pub fn nodes(&self) -> usize {
        self.total.len()
    }

    /// The number of edges, repeated ones counted once.
    pub fn edges(&self) -> usize {
        self.target.len()
    }

    /// Row `u`: the nodes it points to, in increasing order, and their weights. Empty from `n` on.
    pub fn row(&self, u: usize) -> (&[u32], &[u64]) {
        match self.range(u) {
            Some(r) => (&self.target[r.clone()], &self.weight[r]),
            None => (&[], &[]),
        }
    }

    /// Row `u`'s total weight: 0 for a row of no weight, or a node not below `n`.
    pub fn total(&self, u: usize) -> u128 {
        self.total.get(u).copied().unwrap_or(0)
    }

    /// `P[u][v]`, the share of the edge from `u` to `v` in `u`'s row, exactly: 0 where there is no
    /// such edge. Overflow where the row's total passes `i128`.
    pub fn share(&self, u: usize, v: usize) -> Result<Rational, Error> {
        let (targets, weights) = self.row(u);
        match targets.binary_search(&(v as u32)) {
            Ok(i) if v <= u32::MAX as usize => {
                let total = i128::try_from(self.total[u]).map_err(|_| overflow(ROWS))?;
                Rational::new(weights[i] as i128, total)
            }
            _ => Ok(Rational::ZERO),
        }
    }

    /// The bytes the rows hold: 20 an edge and 20 a node, and the struct itself.
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>()
            + self.start.len() * 4
            + self.target.len() * 4
            + self.weight.len() * 8
            + self.total.len() * 16
            + self.share.len() * 8
    }

    /// The rows as ledger fields (GRAPH-ROWS-BYTES), each `<name> SP <byte length> LF <value>
    /// LF`, in this order: `record rows`; `nodes`, the number of nodes `n`; and exactly `n`
    /// fields `row`, node 0 first, each `<target> SP <weight>` for every edge of the row,
    /// ascending by target and joined by spaces, the empty value for a row of no edges. The
    /// totals and the shares are functions of the weights and are not written. Two rows are
    /// equal exactly when their records are: [`Rows::read`] reads the record back.
    /// ([`Rows::bytes`] is the bytes the rows hold in memory, a number.)
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::graph::Rows;
    ///
    /// let rows = Rows::from_counts(3, &[(0, 1, 2), (0, 2, 1), (1, 0, 5)])?;
    /// let record = rows.record();
    /// assert_eq!(record, b"record 4\nrows\nnodes 1\n3\nrow 7\n1 2 2 1\nrow 3\n0 5\nrow 0\n\n");
    /// assert_eq!(Rows::read(&record)?, rows);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn record(&self) -> Vec<u8> {
        let n = self.nodes();
        let mut out = field("record", "rows");
        out.extend(field("nodes", &n.to_string()));
        for u in 0..n {
            let (targets, weights) = self.row(u);
            let edges: Vec<String> = targets
                .iter()
                .zip(weights)
                .map(|(target, weight)| format!("{target} {weight}"))
                .collect();
            out.extend(field("row", &edges.join(" ")));
        }
        out
    }

    /// The SHA-256 of [`Rows::record`], in lowercase hex: the rows' name in a record.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::graph::Rows;
    ///
    /// let rows = Rows::from_counts(3, &[(0, 1, 2), (0, 2, 1), (1, 0, 5)])?;
    /// assert_eq!(
    ///     rows.digest(),
    ///     "2fca9e7ae237a96cc2f226e58b08f9c13bfa27c16fde51fe72b9529a6e60e7ae"
    /// );
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        hex(&sha256(&self.record()))
    }

    /// Rows read back from [`Rows::record`]: the same rows, which write the same record. It
    /// reads the bytes alone and trusts none of them: every field in its place and every row
    /// checked before anything is built, so no number written in a record sizes memory, which
    /// stays within a constant times the record's length; then the rows are built as
    /// [`Rows::from_counts`] builds them, and last compared with the bytes they write.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`], naming the first field that does not read: bytes that are not
    /// ledger fields; a field missing, out of place or past the end; a number that does not
    /// read; more than `u32::MAX` nodes or edges; a number of `row` fields that is not `nodes`;
    /// a row that is not targets and weights; a target not below `nodes`, out of order or
    /// twice; a weight of 0; and bytes that are not the one canonical spelling.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::graph::Rows;
    ///
    /// let rows = Rows::read(b"record 4\nrows\nnodes 1\n2\nrow 3\n1 7\nrow 0\n\n")?;
    /// assert_eq!((rows.nodes(), rows.edges(), rows.total(0)), (2, 1, 7));
    /// // A record that names more nodes than it holds rows is refused before anything is built.
    /// assert!(Rows::read(b"record 4\nrows\nnodes 10\n4294967295\n").is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, ROWS_BYTES)?;
        f.header("rows")?;
        let nodes: u64 = f.number("nodes")?;
        if nodes > u64::from(u32::MAX) {
            return Err(f.unread(format!("`nodes` is {nodes}, past u32::MAX")));
        }
        // Every row is read and judged before anything is built, and nothing is sized by `nodes`
        // until that many `row` fields have been counted.
        let (mut rows, mut edges): (u64, u64) = (0, 0);
        while let Some(value) = f.maybe("row") {
            let Some(row) = row_edges(&value) else {
                return Err(f.unread(format!("row {rows} is not targets and weights: {value:?}")));
            };
            for (i, &(target, weight)) in row.iter().enumerate() {
                if u64::from(target) >= nodes {
                    return Err(f.unread(format!(
                        "row {rows} names the node {target}, not below the {nodes} nodes"
                    )));
                }
                if i > 0 && row[i - 1].0 >= target {
                    return Err(f.unread(format!(
                        "row {rows} names the node {target} out of order or twice"
                    )));
                }
                if weight == 0 {
                    return Err(
                        f.unread(format!("row {rows} gives the node {target} a weight of 0"))
                    );
                }
            }
            rows += 1;
            edges += row.len() as u64;
        }
        f.end()?;
        if rows != nodes {
            return Err(f.unread(format!(
                "`nodes` is {nodes}; the record holds {rows} `row` fields"
            )));
        }
        if edges > u64::from(u32::MAX) {
            return Err(f.unread("more than u32::MAX edges"));
        }
        // The fields are let go before the rows are built, and read again as the edges are
        // counted and placed: no list of edges is held beside the rows.
        drop(f);
        let read = Self::build(nodes as usize, || {
            fields(bytes)
                .unwrap_or_default()
                .into_iter()
                .skip(2)
                .zip(0u32..)
                .flat_map(|((_, value), from)| {
                    row_edges(&value)
                        .unwrap_or_default()
                        .into_iter()
                        .map(move |(to, weight)| (from, to, weight))
                })
        })?;
        if read.record() != bytes {
            return Err(refuse(
                ROWS_BYTES,
                "it does not write back to the same bytes",
            ));
        }
        Ok(read)
    }

    fn range(&self, u: usize) -> Option<std::ops::Range<usize>> {
        (u < self.nodes()).then(|| self.start[u] as usize..self.start[u + 1] as usize)
    }

    /// Row `u`'s edges, as positions in the crate's internal arrays.
    pub(crate) fn span(&self, u: usize) -> std::ops::Range<usize> {
        self.start[u] as usize..self.start[u + 1] as usize
    }

    /// Each edge's target, by position.
    pub(crate) fn targets(&self) -> &[u32] {
        &self.target
    }

    /// Each edge's weight, by position.
    pub(crate) fn weights(&self) -> &[u64] {
        &self.weight
    }

    /// Each edge's share by position, as `weight as f64 / total as f64`: the nearest double to the
    /// exact share when weight and total are both below `2^53`, a few units from it past that.
    pub(crate) fn shares(&self) -> &[f64] {
        &self.share
    }
}

/// A distribution over `n` nodes, from pairs `(node, weight)` of exact non-negative weights that
/// sum to 1, repeated nodes adding. Shared by [`propagate`] and the crate's PageRank.
pub(crate) fn distribution(
    operation: &'static str,
    n: usize,
    pairs: &[(usize, Rational)],
) -> Result<Vec<(usize, Rational)>, Error> {
    let mut sum = Rational::ZERO;
    let mut out: Vec<(usize, Rational)> = Vec::with_capacity(pairs.len());
    for (node, w) in pairs {
        if *node >= n {
            return Err(refuse(
                operation,
                format!("node {node} is not below the {n} nodes"),
            ));
        }
        if w.numerator() < 0 {
            return Err(refuse(
                operation,
                format!("node {node} has a negative weight"),
            ));
        }
        sum = sum.checked_add(w)?;
        if w.numerator() > 0 {
            out.push((*node, *w));
        }
    }
    if sum != Rational::ONE {
        return Err(refuse(
            operation,
            format!("the weights sum to {sum}, not 1"),
        ));
    }
    out.sort_unstable_by_key(|e| e.0);
    let mut merged: Vec<(usize, Rational)> = Vec::with_capacity(out.len());
    for (node, w) in out {
        match merged.last_mut() {
            Some(last) if last.0 == node => last.1 = last.1.checked_add(&w)?,
            _ => merged.push((node, w)),
        }
    }
    Ok(merged)
}

/// The values of a fixed number of propagation steps (GRAPH-PROPAGATE): for each node a lower end
/// in whole units of `2^-62`, and one slack for all, so each true value lies in
/// `[lower, lower + slack]`. [`propagate`]'s example reads one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Propagated {
    value: Vec<u64>,
    slack: u128,
}

impl Propagated {
    /// Node `v`'s lower end, `value / 2^62`, exactly. 0 from `n` on.
    pub fn lower(&self, v: usize) -> Result<Rational, Error> {
        let x = self.value.get(v).copied().unwrap_or(0);
        Rational::new(x as i128, 1i128 << SCALE_BITS)
    }

    /// Node `v`'s upper end, `(value + slack) / 2^62`, exactly. Overflow where it passes `i128`.
    pub fn upper(&self, v: usize) -> Result<Rational, Error> {
        let x = self.value.get(v).copied().unwrap_or(0) as u128;
        let top = x
            .checked_add(self.slack)
            .ok_or_else(|| overflow(PROPAGATE))?;
        let top = i128::try_from(top).map_err(|_| overflow(PROPAGATE))?;
        Rational::new(top, 1i128 << SCALE_BITS)
    }

    /// The slack, `slack / 2^62`, exactly: every true value lies at most this above its lower end.
    pub fn slack(&self) -> Result<Rational, Error> {
        let s = i128::try_from(self.slack).map_err(|_| overflow(PROPAGATE))?;
        Rational::new(s, 1i128 << SCALE_BITS)
    }

    /// Each node's lower end, in whole units of `2^-62`.
    pub fn scaled(&self) -> &[u64] {
        &self.value
    }

    /// The slack, in whole units of `2^-62`.
    pub fn scaled_slack(&self) -> u128 {
        self.slack
    }

    /// The `k` highest nodes, in order, as groups: two neighbours are in different groups when the
    /// first's lower end is above the second's upper end, so every member of a group is above every
    /// member of the groups after it. The last group runs on past the `k`-th node for as long as
    /// each next node is not separated from the one before it, so every node left out is below
    /// every node given. A tie in the lower ends goes to the lower index.
    pub fn top(&self, k: usize) -> Vec<Vec<usize>> {
        let mut order: Vec<usize> = (0..self.value.len()).collect();
        order.sort_unstable_by(|&a, &b| self.value[b].cmp(&self.value[a]).then(a.cmp(&b)));
        let separated =
            |a: usize, b: usize| self.value[a] as u128 > self.value[b] as u128 + self.slack;
        groups(&order, k, separated)
    }
}

/// The first `k` of `order` as groups by `separated`, the last extended by its ties.
pub(crate) fn groups(
    order: &[usize],
    k: usize,
    separated: impl Fn(usize, usize) -> bool,
) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = Vec::new();
    for (i, &v) in order.iter().enumerate() {
        let joins = i > 0 && !separated(order[i - 1], v);
        if i >= k && !joins {
            break;
        }
        match out.last_mut() {
            Some(g) if joins => g.push(v),
            _ => out.push(vec![v]),
        }
    }
    out
}

/// `steps` steps of `x_{t+1} = d·x_t·P + (1 − d)·v` from `x₀ = v`, in integers at scale `2^62`,
/// every floor counted (GRAPH-PROPAGATE). `start` is `v`: pairs `(node, weight)` of exact
/// non-negative weights summing to 1. Refused: a node not below `n`, a negative weight, weights not
/// summing to 1, `d` outside `[0, 1]`; Overflow where a denominator of `d` or of `v` passes `2^64`,
/// so every product stays in `u128`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::{propagate, Rows};
/// use fastwsp::ground::num::Rational;
///
/// // A path 0 → 1 → 2, restarting at 0, damping 1/2, two steps.
/// let rows = Rows::from_counts(3, &[(0, 1, 1), (1, 2, 1)]).unwrap();
/// let half = Rational::new(1, 2).unwrap();
/// let p = propagate(&rows, &[(0, Rational::ONE)], &half, 2).unwrap();
/// // Exactly: x₂ = (1/2, 1/4, 1/4). Here every floor is exact, so the slack is 0.
/// assert_eq!(p.lower(0).unwrap(), half);
/// assert_eq!(p.upper(1).unwrap(), Rational::new(1, 4).unwrap());
/// assert_eq!(p.slack().unwrap(), Rational::ZERO);
/// // Nodes 1 and 2 are tied exactly, and are given as one group.
/// assert_eq!(p.top(2), vec![vec![0], vec![1, 2]]);
/// ```
pub fn propagate(
    rows: &Rows,
    start: &[(usize, Rational)],
    d: &Rational,
    steps: u32,
) -> Result<Propagated, Error> {
    let n = rows.nodes();
    if d.numerator() < 0 || d.numerator() > d.denominator() {
        return Err(refuse(
            PROPAGATE,
            format!("the damping {d} is outside [0, 1]"),
        ));
    }
    let limit = 1i128 << 64;
    if d.denominator() > limit {
        return Err(overflow(PROPAGATE));
    }
    let v = distribution(PROPAGATE, n, start)?;
    if v.iter().any(|(_, w)| w.denominator() > limit) {
        return Err(overflow(PROPAGATE));
    }
    let scale: u128 = 1 << SCALE_BITS;
    let dn = d.numerator() as u128;
    let dd = d.denominator() as u128;
    // x₀ = ⌊2^62 · v⌋; the restart term ⌊x₀ · (1 − d)⌋, the same each step.
    let mut lost_units: u128 = 0; // floors counted a unit each
    let mut lost_over_dd: u128 = 0; // remainders of the split by d, over dd
    let mut x = vec![0u64; n];
    let mut restart: Vec<(usize, u64, u128)> = Vec::with_capacity(v.len());
    let mut start_floors: u128 = 0;
    for (node, w) in &v {
        let num = w.numerator() as u128;
        let den = w.denominator() as u128;
        let x0 = scale * num / den;
        if !(scale * num).is_multiple_of(den) {
            start_floors += 1;
        }
        x[*node] = x0 as u64;
        let r = x0 * (dd - dn);
        restart.push((*node, (r / dd) as u64, r % dd));
    }
    for _ in 0..steps {
        let mut next = vec![0u64; n];
        // The restart, ⌊x₀·(1 − d)⌋: its remainder is counted over dd, and what x₀'s own floor
        // removed, below a unit a start node, is counted as a unit a start node.
        for &(node, r, rem) in &restart {
            next[node] += r;
            lost_over_dd += rem;
        }
        if dn < dd {
            lost_units += start_floors;
        }
        for (u, &xu) in x.iter().enumerate() {
            if xu == 0 {
                continue;
            }
            let total = rows.total[u];
            if total == 0 {
                continue; // a row of no weight: the mass leaves, as it does in the exact walk
            }
            let spread = xu as u128 * dn / dd;
            lost_over_dd += xu as u128 * dn - spread * dd;
            let mut given: u128 = 0;
            for e in rows.span(u) {
                let inc = spread * rows.weight[e] as u128 / total;
                next[rows.target[e] as usize] += inc as u64;
                given += inc;
            }
            lost_units += spread - given;
        }
        // Whole units of the remainders go to the units each step, so the remainder stays below
        // dd·(2n + 1) and nothing passes u128; the slack is the same.
        lost_units += lost_over_dd / dd;
        lost_over_dd %= dd;
        x = next;
    }
    let slack = lost_units + lost_over_dd.div_ceil(dd) + start_floors;
    Ok(Propagated { value: x, slack })
}

/// [`Rows::record`] as a function of the module (GRAPH-ROWS-BYTES), under the name it has in
/// Python, where the rows' record is a function of the rows; JavaScript's is its camel case.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::{rows_digest, rows_read, rows_record, Rows};
///
/// let rows = Rows::from_counts(2, &[(0, 1, 7)])?;
/// let record = rows_record(&rows);
/// assert_eq!(record, rows.record());
/// assert_eq!(rows_read(&record)?, rows);
/// assert_eq!(rows_digest(&rows), rows.digest());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn rows_record(rows: &Rows) -> Vec<u8> {
    rows.record()
}

/// [`Rows::digest`] as a function of the module (GRAPH-ROWS-BYTES).
pub fn rows_digest(rows: &Rows) -> String {
    rows.digest()
}

/// [`Rows::read`] as a function of the module (GRAPH-ROWS-BYTES), with its refusals.
pub fn rows_read(bytes: &[u8]) -> Result<Rows, Error> {
    Rows::read(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn r(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    /// The exact steps, in rationals, for small graphs.
    fn exact(rows: &Rows, v: &[(usize, Rational)], d: &Rational, steps: u32) -> Vec<Rational> {
        let n = rows.nodes();
        let mut vv = vec![Rational::ZERO; n];
        for (node, w) in v {
            vv[*node] = vv[*node].checked_add(w).unwrap();
        }
        let one_minus = Rational::ONE.checked_sub(d).unwrap();
        let mut x = vv.clone();
        for _ in 0..steps {
            let mut next: Vec<Rational> = vv
                .iter()
                .map(|w| w.checked_mul(&one_minus).unwrap())
                .collect();
            for (u, xu) in x.iter().enumerate() {
                let (targets, _) = rows.row(u);
                for &t in targets {
                    let add = d
                        .checked_mul(xu)
                        .unwrap()
                        .checked_mul(&rows.share(u, t as usize).unwrap())
                        .unwrap();
                    next[t as usize] = next[t as usize].checked_add(&add).unwrap();
                }
            }
            x = next;
        }
        x
    }

    #[test]
    fn rows_merge_drop_and_order() {
        let rows =
            Rows::from_counts(3, &[(2, 0, 1), (0, 2, 4), (0, 1, 1), (0, 2, 2), (1, 1, 0)]).unwrap();
        assert_eq!(rows.row(0), (&[1u32, 2][..], &[1u64, 6][..]));
        assert_eq!(rows.row(1), (&[][..], &[][..]));
        assert_eq!(rows.total(0), 7);
        assert_eq!(rows.share(0, 2).unwrap(), r(6, 7));
        assert_eq!(rows.share(0, 0).unwrap(), Rational::ZERO);
        assert_eq!(rows.edges(), 3);
        assert_eq!(rows.row(9), (&[][..], &[][..]));
    }

    #[test]
    fn rows_are_the_edges_added_by_pair_in_any_order() {
        // Built in place, rows are compacted over the places of earlier rows' repeats: held to a
        // plain map of the pairs over graphs of many repeats, zero counts and empty rows.
        let mut rng = crate::ground::seed::Seed(31).stream("rows");
        for round in 0..300u64 {
            let n = 1 + rng.below(12).unwrap() as usize;
            let m = rng.below(60).unwrap() as usize;
            let edges: Vec<(usize, usize, u64)> = (0..m)
                .map(|_| {
                    let from = rng.below(n as u64).unwrap() as usize;
                    let to = rng.below(n as u64).unwrap() as usize;
                    let w = match round % 3 {
                        0 => rng.below(4).unwrap(),
                        1 => 1 + rng.below(1 << 40).unwrap(),
                        _ => rng.below(u64::MAX / 64).unwrap(),
                    };
                    (from, to, w)
                })
                .collect();
            let mut want = std::collections::BTreeMap::new();
            for &(from, to, w) in &edges {
                if w > 0 {
                    *want.entry((from, to)).or_insert(0u64) += w;
                }
            }
            let rows = Rows::from_counts(n, &edges).unwrap();
            assert_eq!(rows.edges(), want.len());
            let mut got = std::collections::BTreeMap::new();
            for u in 0..n {
                let (targets, weights) = rows.row(u);
                assert!(targets.windows(2).all(|t| t[0] < t[1]));
                assert_eq!(
                    rows.total(u),
                    weights.iter().map(|&w| w as u128).sum::<u128>()
                );
                let shares = &rows.shares()[rows.span(u)];
                for (i, (&t, &w)) in targets.iter().zip(weights).enumerate() {
                    got.insert((u, t as usize), w);
                    assert_eq!(shares[i], w as f64 / rows.total(u) as f64);
                }
            }
            assert_eq!(got, want);
            let mut shuffled = edges.clone();
            shuffled.reverse();
            assert_eq!(Rows::from_counts(n, &shuffled).unwrap(), rows);
        }
    }

    #[test]
    fn rows_refusals_and_extremes() {
        assert!(matches!(
            Rows::from_counts(2, &[(0, 2, 1)]),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            Rows::from_counts(2, &[(0, 1, u64::MAX), (0, 1, 1)]),
            Err(Error::Overflow { .. })
        ));
        let big = Rows::from_counts(2, &[(0, 0, u64::MAX), (0, 1, u64::MAX)]).unwrap();
        assert_eq!(big.total(0), 2 * u64::MAX as u128);
        assert_eq!(big.share(0, 1).unwrap(), r(1, 2));
        assert!(matches!(
            Rows::from_weights(2, &[(0, 1, r(-1, 2))]),
            Err(Error::OutsideDomain { .. })
        ));
        // Denominators whose multiple passes u64.
        let p1 = (1i128 << 61) - 1; // a Mersenne prime
        let p2 = (1i128 << 31) - 1;
        assert!(matches!(
            Rows::from_weights(2, &[(0, 0, r(1, p1)), (0, 1, r(1, p2))]),
            Err(Error::Overflow { .. })
        ));
        // A row's multiple past u128 before it is reduced: refused, never wrapped.
        let wide = (1i128 << 126) + 1;
        assert!(matches!(
            Rows::from_weights(2, &[(0, 0, r(1, 4)), (0, 1, r(1, wide))]),
            Err(Error::Overflow { .. })
        ));
        let w =
            Rows::from_weights(2, &[(0, 0, r(1, 3)), (0, 1, r(1, 6)), (0, 1, r(1, 6))]).unwrap();
        assert_eq!(w.share(0, 1).unwrap(), r(1, 2));
        assert_eq!(w.row(0).1, &[2u64, 2][..]);
    }

    #[test]
    fn propagate_matches_exact_and_encloses() {
        // A small graph with a cycle, a self-edge, a row of no weight and uneven weights.
        let rows = Rows::from_counts(
            5,
            &[
                (0, 1, 3),
                (0, 2, 1),
                (1, 0, 1),
                (1, 3, 2),
                (2, 2, 1),
                (2, 4, 5),
                (3, 1, 7),
            ],
        )
        .unwrap();
        for (d, steps) in [
            (r(13, 20), 3),
            (r(17, 20), 9),
            (r(1, 3), 5),
            (Rational::ZERO, 2),
            (Rational::ONE, 4),
        ] {
            for v in [vec![(0, Rational::ONE)], vec![(1, r(1, 3)), (3, r(2, 3))]] {
                let p = propagate(&rows, &v, &d, steps).unwrap();
                let x = exact(&rows, &v, &d, steps);
                for (node, xv) in x.iter().enumerate() {
                    assert!(p.lower(node).unwrap() <= *xv, "{d} {steps} {node}");
                    assert!(*xv <= p.upper(node).unwrap(), "{d} {steps} {node}");
                }
                assert!(p.scaled_slack() < 1000);
            }
        }
        // Every loss lands on one node: the slack is reached there exactly.
        let funnel = Rows::from_counts(2, &[(0, 0, 1)]).unwrap();
        let third = r(1, 3);
        let p = propagate(&funnel, &[(0, Rational::ONE)], &third, 1).unwrap();
        assert_eq!(p.scaled_slack(), 1);
        assert_eq!(p.upper(0).unwrap(), Rational::ONE);
        assert!(p.lower(0).unwrap() < Rational::ONE);
        // Before any step, the start's own floors are the slack.
        let v = [(0, third), (1, r(2, 3))];
        let p = propagate(&funnel, &v, &third, 0).unwrap();
        assert_eq!(p.scaled_slack(), 2);
        assert!(p.lower(0).unwrap() < third && third <= p.upper(0).unwrap());
    }

    #[test]
    fn one_step_slack_is_the_mass_lost() {
        // Rows with no row of no weight keep all mass, so from an exact start one step loses exactly
        // what its floors removed, and the slack, a whole number, must be that loss exactly.
        let rows = Rows::from_counts(
            4,
            &[
                (0, 1, 3),
                (0, 2, 4),
                (1, 0, 1),
                (1, 3, 2),
                (2, 2, 5),
                (2, 3, 6),
                (3, 0, 9),
            ],
        )
        .unwrap();
        let v = [(0, r(1, 2)), (1, r(1, 4)), (3, r(1, 4))];
        for d in [
            r(13, 20),
            r(1, 3),
            r(17, 20),
            r(u64::MAX as i128 - 2, u64::MAX as i128),
        ] {
            let p = propagate(&rows, &v, &d, 1).unwrap();
            let kept: u128 = p.scaled().iter().map(|&x| x as u128).sum();
            assert_eq!(p.scaled_slack(), (1u128 << SCALE_BITS) - kept, "{d}");
            assert!(p.scaled_slack() > 0, "{d}");
        }
    }

    #[test]
    fn propagate_ties_and_refusals() {
        // Two twins, 1 and 2, under 0: tied exactly, given as one group.
        let rows = Rows::from_counts(3, &[(0, 1, 1), (0, 2, 1), (1, 0, 1), (2, 0, 1)]).unwrap();
        let p = propagate(&rows, &[(0, Rational::ONE)], &r(13, 20), 3).unwrap();
        assert_eq!(p.top(2), vec![vec![0], vec![1, 2]]);
        assert_eq!(p.top(0), Vec::<Vec<usize>>::new());
        let one = [(0, Rational::ONE)];
        assert!(matches!(
            propagate(&rows, &one, &r(3, 2), 1),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            propagate(&rows, &one, &r(-1, 2), 1),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            propagate(&rows, &[(0, r(1, 2))], &r(1, 2), 1),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            propagate(&rows, &[(5, Rational::ONE)], &r(1, 2), 1),
            Err(Error::OutsideDomain { .. })
        ));
        let wide = r(1, (1i128 << 66) + 1);
        assert!(matches!(
            propagate(&rows, &one, &wide, 1),
            Err(Error::Overflow { .. })
        ));
        // Repeated start nodes add.
        let p = propagate(&rows, &[(0, r(1, 2)), (0, r(1, 2))], &r(1, 2), 0).unwrap();
        assert_eq!(p.lower(0).unwrap(), Rational::ONE);
    }

    #[test]
    fn groups_extend_at_the_boundary() {
        let order = [5, 4, 3, 2, 1, 0];
        // 4 and 3 are not separated, nor 2 and 1.
        let sep = |a: usize, b: usize| !(a == 4 && b == 3) && !(a == 2 && b == 1);
        assert_eq!(groups(&order, 2, sep), vec![vec![5], vec![4, 3]]);
        assert_eq!(
            groups(&order, 4, sep),
            vec![vec![5], vec![4, 3], vec![2, 1]]
        );
        assert_eq!(
            groups(&order, 9, sep),
            vec![vec![5], vec![4, 3], vec![2, 1], vec![0]]
        );
        assert_eq!(groups(&order, usize::MAX, sep).len(), 4);
    }

    #[test]
    fn the_last_group_runs_on_through_its_neighbours() {
        // Lower ends 10, 8, 6 and 0 with slack 2: 10 is above 6 + 2, but 8 is not above 6 + 2, so 6
        // joins through 8, and 0 is left out, below every node given.
        let p = Propagated {
            value: vec![8, 0, 10, 6],
            slack: 2,
        };
        assert_eq!(p.top(1), vec![vec![2, 0, 3]]);
        assert_eq!(p.slack().unwrap(), r(1, 1i128 << 61));
        assert_eq!(p.top(4), vec![vec![2, 0, 3], vec![1]]);
        assert_eq!(p.top(usize::MAX), vec![vec![2, 0, 3], vec![1]]);
        assert_eq!(p.top(0), Vec::<Vec<usize>>::new());
    }
}

#[cfg(test)]
mod rows_record_tests {
    use super::*;

    const E7: &[u8] = b"record 4\nrows\nnodes 1\n3\nrow 7\n1 2 2 1\nrow 3\n0 5\nrow 0\n\n";
    const E8: &[u8] = b"record 4\nrows\nnodes 1\n0\n";
    const E9: &[u8] = b"record 4\nrows\nnodes 1\n1\nrow 22\n0 18446744073709551615\n";
    const READ: &str = "rows read from bytes";

    /// A record written here, apart from the crate's writer.
    fn rec(nodes: &str, rows: &[&str]) -> Vec<u8> {
        let mut out = format!("record 4\nrows\nnodes {}\n{nodes}\n", nodes.len()).into_bytes();
        for row in rows {
            out.extend(format!("row {}\n{row}\n", row.len()).into_bytes());
        }
        out
    }

    fn reason(read: Result<Rows, Error>) -> String {
        match read {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, READ, "{reason}");
                reason
            }
            other => panic!("not refused as outside the domain: {other:?}"),
        }
    }

    #[test]
    fn the_examples_are_written_byte_for_byte_and_named_by_their_digests() {
        let rows = Rows::from_counts(3, &[(0, 1, 2), (0, 2, 1), (1, 0, 5)]).expect("rows");
        assert_eq!(rows.record(), E7);
        assert_eq!(E7.len(), 55);
        assert_eq!(
            rows.digest(),
            "2fca9e7ae237a96cc2f226e58b08f9c13bfa27c16fde51fe72b9529a6e60e7ae"
        );
        assert_eq!(rows.digest(), hex(&sha256(E7)));
        let read = Rows::read(E7).expect("read");
        assert_eq!(read, rows);
        // The functions of the module are the methods, under the names the bindings carry.
        assert_eq!(rows_record(&rows), E7);
        assert_eq!(rows_digest(&rows), rows.digest());
        assert_eq!(rows_read(E7).expect("read"), rows);
        assert_eq!(rows_read(b"record"), Rows::read(b"record"));
        assert_eq!(
            read.share(0, 1).expect("a share"),
            Rational::new(2, 3).expect("2/3")
        );
        // The bytes the rows hold are still a number: 4 a start, 4 a target, 8 a weight, 16 a
        // total and 8 a share.
        assert_eq!(
            rows.bytes(),
            std::mem::size_of::<Rows>() + 16 + 12 + 24 + 48 + 24
        );
        assert_eq!(read.bytes(), rows.bytes());

        // Exact weights: each row scaled by the least common multiple of its denominators.
        let half = Rational::new(1, 2).expect("1/2");
        let weighted = Rows::from_weights(
            3,
            &[(0, 1, Rational::ONE), (0, 2, half), (1, 0, Rational::ONE)],
        )
        .expect("rows");
        assert_eq!(weighted.record(), rec("3", &["1 2 2 1", "0 1", ""]));
        assert_eq!(
            weighted.digest(),
            "b5f8d9f39fe6f5577c9d4e8e34f91c37fbc2e95a7b41c23715704d33e8fc92af"
        );
        assert_eq!(Rows::read(&weighted.record()).expect("read"), weighted);
        // A row is not divided by a common factor: the weights are the value, not only the shares.
        let doubled = Rows::from_counts(3, &[(0, 1, 4), (0, 2, 2), (1, 0, 5)]).expect("rows");
        assert_ne!(doubled, rows);
        assert_ne!(doubled.record(), rows.record());
        assert_ne!(doubled.digest(), rows.digest());

        let none = Rows::from_counts(0, &[]).expect("rows");
        assert_eq!(none.record(), E8);
        assert_eq!(E8.len(), 24);
        assert_eq!(
            none.digest(),
            "61c893edf4b0a09e1771fca480e3f523c38ab9aa6c19689f9f6ada743f12bc59"
        );
        assert_eq!(Rows::read(E8).expect("read"), none);

        let most = Rows::from_counts(1, &[(0, 0, u64::MAX)]).expect("rows");
        assert_eq!(most.record(), E9);
        assert_eq!(E9.len(), 54);
        assert_eq!(
            most.digest(),
            "3d6a7e0f74333ac802b4df245b56e2eaf4c72efeda2a9f324801dd888f2ed742"
        );
        let read = Rows::read(E9).expect("read");
        assert_eq!(read, most);
        assert_eq!(read.total(0), u128::from(u64::MAX));
        assert_eq!(read.share(0, 0).expect("a share"), Rational::ONE);
    }

    #[test]
    fn every_small_graph_is_read_back_and_distinct_rows_have_distinct_digests() {
        // Every graph on at most 3 nodes with weights 0, 1 and 2: 1 + 3 + 81 + 19,683.
        let mut seen = 0usize;
        for n in 0..=3usize {
            let places = n * n;
            let mut digests = std::collections::BTreeSet::new();
            for code in 0..3usize.pow(places as u32) {
                let mut edges = Vec::new();
                let mut rest = code;
                for place in 0..places {
                    edges.push((place / n, place % n, (rest % 3) as u64));
                    rest /= 3;
                }
                let rows = Rows::from_counts(n, &edges).expect("rows");
                let record = rows.record();
                let read = Rows::read(&record).expect("read");
                assert_eq!(read, rows, "{edges:?}");
                assert_eq!(read.record(), record);
                assert!(digests.insert(rows.digest()), "{edges:?}");
                seen += 1;
            }
            assert_eq!(digests.len(), 3usize.pow(places as u32));
        }
        assert_eq!(seen, 19_768);
    }

    #[test]
    fn seeded_rows_of_counts_and_of_exact_weights_are_read_back() {
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = move || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..300 {
            let n = (next() % 9) as usize;
            let m = if n == 0 { 0 } else { (next() % 40) as usize };
            let edges: Vec<(usize, usize, u64)> = (0..m)
                .map(|_| {
                    let weight = match next() % 5 {
                        0 => 0,
                        1 => u64::MAX / 64,
                        _ => next() % 1000,
                    };
                    (
                        (next() % n as u64) as usize,
                        (next() % n as u64) as usize,
                        weight,
                    )
                })
                .collect();
            let rows = Rows::from_counts(n, &edges).expect("rows");
            let read = Rows::read(&rows.record()).expect("read");
            assert_eq!(read, rows, "{edges:?}");
            for u in 0..n {
                assert_eq!(read.row(u), rows.row(u));
                assert_eq!(read.total(u), rows.total(u));
            }
            let weights: Vec<(usize, usize, Rational)> = edges
                .iter()
                .map(|&(a, b, w)| {
                    (
                        a,
                        b,
                        Rational::new((w % 7) as i128, 1 + (w % 5) as i128).expect("a weight"),
                    )
                })
                .collect();
            let rows = Rows::from_weights(n, &weights).expect("rows");
            assert_eq!(
                Rows::read(&rows.record()).expect("read"),
                rows,
                "{weights:?}"
            );
        }
    }

    #[test]
    fn a_record_pays_for_what_its_reader_builds() {
        // 34 bytes that name four thousand million nodes and hold no row: refused before
        // anything of that size is asked for.
        let bytes = b"record 4\nrows\nnodes 10\n4294967295\n";
        assert_eq!(bytes.len(), 34);
        assert!(reason(Rows::read(bytes))
            .contains("`nodes` is 4294967295; the record holds 0 `row` fields"));
        assert!(reason(Rows::read(&rec("4294967296", &[])))
            .contains("`nodes` is 4294967296, past u32::MAX"));
        assert!(reason(Rows::read(&rec("18446744073709551615", &[]))).contains("past u32::MAX"));
        assert!(reason(Rows::read(&rec("18446744073709551616", &[])))
            .contains("`nodes` is not a whole number"));
        assert!(reason(Rows::read(&rec("2", &[""])))
            .contains("`nodes` is 2; the record holds 1 `row` fields"));
        assert!(
            reason(Rows::read(&rec("1", &["", ""]))).contains("where the end belongs")
                || reason(Rows::read(&rec("1", &["", ""]))).contains("`row` fields")
        );
    }

    #[test]
    fn what_rows_read_from_bytes_refuse() {
        for bytes in [&b"record"[..], b"record 4\nrows", b"record 1\n\xff\n"] {
            assert_eq!(reason(Rows::read(bytes)), "its bytes are not ledger fields");
        }
        assert_eq!(
            reason(Rows::read(
                b"record 10\ncollection\ndocuments 1\n0\nlength 1\n0\n"
            )),
            "its first field is not `record rows`"
        );
        assert!(reason(Rows::read(b"record 4\nrows\n")).contains("it ends where `nodes` belongs"));
        assert!(reason(Rows::read(b"record 4\nrows\nrow 0\n\n")).contains("`nodes` belongs"));
        let mut past = E7.to_vec();
        past.extend(b"x 1\ny\n");
        assert!(reason(Rows::read(&past)).contains("where the end belongs"));
        // A row that is not targets and weights.
        for row in [
            "0",
            "0 1 1",
            "x 1",
            "0 x",
            "0  1",
            " 0 1",
            "0 1 ",
            "-1 1",
            "0 -1",
            "4294967296 1",
            "0 18446744073709551616",
        ] {
            assert!(
                reason(Rows::read(&rec("1", &[row]))).contains("row 0 is not targets and weights"),
                "{row:?}"
            );
        }
        // A target not below the nodes; out of order or twice; a weight of 0.
        assert!(reason(Rows::read(&rec("1", &["1 1"])))
            .contains("row 0 names the node 1, not below the 1 nodes"));
        assert!(reason(Rows::read(&rec("2", &["", "2 1"])))
            .contains("row 1 names the node 2, not below the 2 nodes"));
        assert!(reason(Rows::read(&rec("2", &["1 1 0 1", ""])))
            .contains("row 0 names the node 0 out of order or twice"));
        assert!(reason(Rows::read(&rec("2", &["1 1 1 1", ""])))
            .contains("row 0 names the node 1 out of order or twice"));
        assert!(reason(Rows::read(&rec("1", &["0 0"])))
            .contains("row 0 gives the node 0 a weight of 0"));
        // Not the one spelling.
        assert_eq!(
            reason(Rows::read(&rec("01", &[""]))),
            "it does not write back to the same bytes"
        );
        assert_eq!(
            reason(Rows::read(&rec("1", &["00 1"]))),
            "it does not write back to the same bytes"
        );
        assert_eq!(
            reason(Rows::read(&rec("1", &["0 +1"]))),
            "it does not write back to the same bytes"
        );
        // The controls.
        assert!(Rows::read(&rec("2", &["0 1 1 1", "1 9"])).is_ok());
        assert!(Rows::read(&rec("2", &["", ""])).is_ok());
    }

    #[test]
    fn every_one_byte_change_and_every_truncation_is_refused_or_reads_to_those_bytes() {
        let total = |bytes: &[u8]| match Rows::read(bytes) {
            Ok(rows) => assert_eq!(rows.record(), bytes),
            Err(Error::OutsideDomain { operation, .. }) => assert_eq!(operation, READ),
            Err(e) => panic!("{e:?}"),
        };
        for example in [E7, E8, E9] {
            for at in 0..example.len() {
                total(&example[..at]);
                let mut changed = example.to_vec();
                for value in 0..=255u8 {
                    if value != example[at] {
                        changed[at] = value;
                        total(&changed);
                    }
                }
            }
        }
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        for round in 0..2000 {
            let mut bytes = if round % 2 == 0 {
                Vec::new()
            } else {
                E7[..24].to_vec()
            };
            for _ in 0..(round % 61) {
                state ^= state << 13;
                state ^= state >> 7;
                state ^= state << 17;
                bytes.push(b"row 3\n0 1row 0\n\nrow 7\n1 2 2 1\n59"[(state % 32) as usize]);
            }
            total(&bytes);
        }
    }
}
