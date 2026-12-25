//! `graph`: weighted rows, held exactly and compactly; a fixed number of propagation steps along
//! them, in integers, every floor counted.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - GRAPH-ROWS weighted rows, held exactly and compactly: [`Rows`], implemented
//! - GRAPH-PROPAGATE a fixed number of propagation steps in integers, every floor counted: [`propagate`], [`Propagated`], [`SCALE_BITS`], implemented
//! - GRAPH-ROWS-BYTES weighted rows as ledger fields: [`Rows::record`], [`Rows::read`], [`Rows::digest`], [`rows_record`], [`rows_digest`], [`rows_read`], implemented
//! - GRAPH-COMPONENTS connected parts, online, each node with a parent edge and a depth: [`Components`], [`ComponentsFold`], [`components`], [`components_check`], [`PARTS_FOLD_MAX_NODES`], implemented
//! - GRAPH-STRONG strongly connected parts in an order where every other edge goes forward, and a named cycle where there is one: [`StrongComponents`], [`strong_components`], [`strong_check`], implemented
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
//!
//! **Connected parts.** Read without direction, the edges of a graph part its nodes: two nodes
//! are in one part when a path of edges joins them. [`ComponentsFold`] finds the parts online: it
//! keeps an edge exactly when its two ends are not yet joined by the edges before it, so what it
//! keeps is a forest of edges it was given, and two folds merge by handing over the edges kept.
//! [`Components`] names each part by its least node and roots the part's tree there: every node
//! has a parent edge and a depth. That is the witness Alkassar, Böhme, Mehlhorn & Rizkallah
//! (2014, §4.1) give for a connected graph, a parent edge and a number for each node, the number
//! being what shows that the parent edges form a forest; here there is one such tree for each
//! part. [`components_check`] reads the rows and the witness and nothing else: every parent edge
//! is an edge of the rows, the depths fall by one along the parents, so every node walks to a
//! root of its own label along edges of the graph, and no edge joins two labels.
//!
//! **Strongly connected parts.** Read with direction, two nodes are in one strong part when each
//! reaches the other along edges. [`strong_components`] finds the parts by the depth-first search
//! of Tarjan (1972, §4), its LOWLINK and its stack of points, run with a stack of its own in place
//! of recursion, and numbers them in the reverse of the order the search completes them, so that
//! every edge between two parts goes from a lower number to a higher. [`StrongComponents`] gives
//! each part a tree out of its least node and a tree into it, by shortest paths inside the part,
//! and names a cycle where the graph has one. [`strong_check`] reads the rows and the value and
//! nothing else: the trees are made of edges of the rows and reach every node of their part from
//! the root and back, so each part is strongly connected; no edge goes back to a lower number, so
//! no two parts are; and with no cycle named, every edge goes forward, which is the order
//! McConnell, Mehlhorn, Näher & Schweitzer (2011) name as the certificate that a graph has none.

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

const COMPONENTS: &str = "graph components";
const COMPONENTS_CHECK: &str = "graph components check";

/// A node no part has taken yet, while [`ComponentsFold::finish`] works: no node has this number,
/// rows holding at most `u32::MAX` nodes, each numbered below it.
const UNSEEN: u32 = u32::MAX;

/// The most nodes a [`ComponentsFold`] takes, `2^24`: a fold of that many holds at most 256 MiB.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::{ComponentsFold, PARTS_FOLD_MAX_NODES};
/// assert_eq!(PARTS_FOLD_MAX_NODES, 1 << 24);
/// assert!(ComponentsFold::new(PARTS_FOLD_MAX_NODES + 1).is_err());
/// ```
pub const PARTS_FOLD_MAX_NODES: usize = 1 << 24;

/// The first line of a value's bytes: the text, then the fewest spaces that make the line with
/// its line feed a multiple of 8 bytes, then the line feed.
fn headed(text: String) -> Vec<u8> {
    let mut out = text.into_bytes();
    let spaces = (8 - (out.len() + 1) % 8) % 8;
    out.resize(out.len() + spaces, b' ');
    out.push(b'\n');
    out
}

/// The connected parts of a graph whose edges are read without direction (GRAPH-COMPONENTS), with
/// the witness that they are so: for each node its part's label, which is the part's least node,
/// the other end of its parent edge and its depth. A part's least node is its root: its own
/// parent, at depth 0. Any other node's parent is the next node on its path to the root, and its
/// depth is that path's length.
///
/// The value is its own certificate: [`components_check`] reads it beside the rows and calls
/// nothing that made it.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::{components, components_check, Rows};
///
/// // 0 -> 1 -> 2, and 3 alone: read without direction, two parts.
/// let rows = Rows::from_counts(4, &[(0, 1, 1), (1, 2, 1)])?;
/// let parts = components(&rows);
/// assert_eq!((parts.nodes(), parts.count()), (4, 2));
/// assert_eq!(parts.labels(), &[0, 0, 0, 3]);
/// assert_eq!(parts.parents(), &[0, 0, 1, 3]);
/// assert_eq!(parts.depths(), &[0, 1, 2, 0]);
/// components_check(&rows, &parts)?;
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Components {
    labels: Vec<u32>,
    parents: Vec<u32>,
    depths: Vec<u32>,
    count: usize,
}

impl Components {
    /// Parts from their three lists, a label, a parent and a depth for each node, so that a
    /// witness made elsewhere can be put to [`components_check`]. Refused: lists of unequal
    /// lengths. Nothing else is judged here: the check judges.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::graph::{components, components_check, Components, Rows};
    ///
    /// let rows = Rows::from_counts(2, &[(0, 1, 1)])?;
    /// let made = Components::from_parts(vec![0, 0], vec![0, 0], vec![0, 1])?;
    /// assert_eq!(made, components(&rows));
    /// // A witness that claims two parts where an edge joins them is refused by the check.
    /// let forged = Components::from_parts(vec![0, 1], vec![0, 1], vec![0, 0])?;
    /// assert!(components_check(&rows, &forged).is_err());
    /// assert!(Components::from_parts(vec![0], vec![], vec![0]).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn from_parts(
        labels: Vec<u32>,
        parents: Vec<u32>,
        depths: Vec<u32>,
    ) -> Result<Components, Error> {
        if labels.len() != parents.len() || labels.len() != depths.len() {
            return Err(refuse(
                COMPONENTS,
                format!(
                    "{} labels, {} parents and {} depths: each node has one of each",
                    labels.len(),
                    parents.len(),
                    depths.len()
                ),
            ));
        }
        let count = labels
            .iter()
            .enumerate()
            .filter(|(v, label)| **label as usize == *v)
            .count();
        Ok(Components {
            labels,
            parents,
            depths,
            count,
        })
    }

    /// The number of nodes.
    pub fn nodes(&self) -> usize {
        self.labels.len()
    }

    /// The number of parts: the nodes that are their own label.
    pub fn count(&self) -> usize {
        self.count
    }

    /// For each node the least node of its part.
    pub fn labels(&self) -> &[u32] {
        &self.labels
    }

    /// For each node the other end of its parent edge; itself for a root.
    pub fn parents(&self) -> &[u32] {
        &self.parents
    }

    /// For each node its depth: 0 for a root, else its parent's depth and one.
    pub fn depths(&self) -> &[u32] {
        &self.depths
    }

    /// The canonical bytes: the line `graph-components <n> <count>`, filled with spaces to a
    /// multiple of 8 bytes with its line feed, then the labels, the parents and the depths, each a
    /// `u32` in little-endian order: `12·n` bytes after the line.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::graph::{components, Rows};
    ///
    /// let parts = components(&Rows::from_counts(2, &[(0, 1, 1), (1, 0, 1)])?);
    /// let bytes = parts.bytes();
    /// assert_eq!(&bytes[..24], b"graph-components 2 1   \n");
    /// assert_eq!(&bytes[24..], &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 0]);
    /// assert!(parts.digest().starts_with("80d79032e9f7073f"));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = headed(format!(
            "graph-components {} {}",
            self.labels.len(),
            self.count
        ));
        out.reserve_exact(12 * self.labels.len());
        for list in [&self.labels, &self.parents, &self.depths] {
            for number in list {
                out.extend_from_slice(&number.to_le_bytes());
            }
        }
        out
    }

    /// The SHA-256 of [`Components::bytes`], in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// Connected parts found online (GRAPH-COMPONENTS): edges arrive one at a time, and the fold
/// keeps exactly the edges that joined two parts, so what it keeps is a forest of edges it was
/// given. Two folds over the same nodes merge, and the parts do not depend on the order of the
/// edges or on where the stream was cut.
///
/// It holds two `u32` a node and 8 bytes an edge kept, at most `16·n` bytes. A push walks up two
/// trees to their tops, at most the logarithm of `n` steps up each: the smaller part is hung under
/// the larger.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::ComponentsFold;
///
/// let mut left = ComponentsFold::new(4)?;
/// assert!(left.push(0, 1)?); // joined two parts: kept
/// assert!(!left.push(1, 0)?); // already joined: not kept
/// let mut right = ComponentsFold::new(4)?;
/// assert!(right.push(3, 2)?);
/// assert!(right.push(2, 1)?);
/// left.merge(&right)?;
/// assert_eq!((left.nodes(), left.count()), (4, 1));
/// let parts = left.finish();
/// assert_eq!(parts.labels(), &[0, 0, 0, 0]);
/// assert_eq!(parts.parents(), &[0, 0, 1, 2]);
/// assert_eq!(parts.depths(), &[0, 1, 2, 3]);
/// assert!(left.push(0, 4).is_err()); // no node 4
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct ComponentsFold {
    above: Vec<u32>,
    size: Vec<u32>,
    kept: Vec<(u32, u32)>,
}

impl ComponentsFold {
    /// A fold over `n` nodes, each a part of its own. Refused, before anything is allocated: more
    /// than [`PARTS_FOLD_MAX_NODES`] nodes.
    pub fn new(n: usize) -> Result<ComponentsFold, Error> {
        if n > PARTS_FOLD_MAX_NODES {
            return Err(refuse(
                COMPONENTS,
                format!("{n} nodes, past the {PARTS_FOLD_MAX_NODES} a fold takes"),
            ));
        }
        Ok(Self::over(n))
    }

    /// A fold over `n` nodes, `n` at most `u32::MAX`.
    fn over(n: usize) -> ComponentsFold {
        ComponentsFold {
            above: (0..n as u32).collect(),
            size: vec![1; n],
            kept: Vec::new(),
        }
    }

    /// The number of nodes.
    pub fn nodes(&self) -> usize {
        self.above.len()
    }

    /// The number of parts so far: the nodes less the edges kept.
    pub fn count(&self) -> usize {
        self.above.len() - self.kept.len()
    }

    /// The top of the tree `v` hangs in.
    fn top(&self, mut v: u32) -> u32 {
        while self.above[v as usize] != v {
            v = self.above[v as usize];
        }
        v
    }

    /// Joins the parts of `u` and `v`, the smaller tree under the larger one's top: `true` where
    /// they were two parts, and the edge is then kept.
    fn join(&mut self, u: u32, v: u32) -> bool {
        let (a, b) = (self.top(u), self.top(v));
        if a == b {
            return false;
        }
        let (under, over) = if self.size[a as usize] < self.size[b as usize] {
            (a, b)
        } else {
            (b, a)
        };
        self.above[under as usize] = over;
        self.size[over as usize] += self.size[under as usize];
        if self.kept.len() == self.kept.capacity() {
            // Room for twice the edges kept, and never for more than a forest has, `n - 1`.
            let most = self.above.len() - 1;
            let wanted = (2 * self.kept.len()).clamp(1, most);
            self.kept.reserve_exact(wanted - self.kept.len());
        }
        self.kept.push((u, v));
        true
    }

    /// One edge between `u` and `v`, read without direction: `true` where it joined two parts,
    /// and it is then kept; `false` where its ends were already joined, a loop among them.
    /// Refused: a node not below `n`; the fold is then unchanged.
    pub fn push(&mut self, u: usize, v: usize) -> Result<bool, Error> {
        let n = self.above.len();
        if u >= n || v >= n {
            return Err(refuse(
                COMPONENTS,
                format!("the edge ({u}, {v}) names a node not below the {n} nodes"),
            ));
        }
        Ok(self.join(u as u32, v as u32))
    }

    /// Takes in another fold over the same nodes: the edges it kept, in the order it kept them.
    /// Refused: a fold over another number of nodes; this one is then unchanged.
    pub fn merge(&mut self, other: &ComponentsFold) -> Result<(), Error> {
        if other.above.len() != self.above.len() {
            return Err(refuse(
                COMPONENTS,
                format!(
                    "a fold over {} nodes merged into one over {}",
                    other.above.len(),
                    self.above.len()
                ),
            ));
        }
        for &(u, v) in &other.kept {
            self.join(u, v);
        }
        Ok(())
    }

    /// The parts so far, each rooted at its least node, the parent edges being edges the fold
    /// kept. It works in 4 bytes a node, 8 an edge kept and one machine word a node beyond the
    /// fold, and returns `12·n` bytes.
    pub fn finish(&self) -> Components {
        let n = self.above.len();
        // Each node's list of the nodes its kept edges join it to: `list[start[v]..start[v + 1]]`.
        let mut start = vec![0usize; n + 2];
        for &(u, v) in &self.kept {
            start[u as usize + 2] += 1;
            start[v as usize + 2] += 1;
        }
        for i in 2..n + 2 {
            start[i] += start[i - 1];
        }
        let mut list = vec![0u32; 2 * self.kept.len()];
        for &(u, v) in &self.kept {
            for (from, to) in [(u, v), (v, u)] {
                let at = &mut start[from as usize + 1];
                list[*at] = to;
                *at += 1;
            }
        }
        let mut labels = vec![UNSEEN; n];
        let mut parents = vec![0u32; n];
        let mut depths = vec![0u32; n];
        // Every node enters the queue once, a root when no lower node has reached it.
        let mut queue: Vec<u32> = Vec::with_capacity(n);
        let mut head = 0;
        for root in 0..n {
            if labels[root] != UNSEEN {
                continue;
            }
            labels[root] = root as u32;
            parents[root] = root as u32;
            queue.push(root as u32);
            while head < queue.len() {
                let v = queue[head] as usize;
                head += 1;
                for &w in &list[start[v]..start[v + 1]] {
                    if labels[w as usize] == UNSEEN {
                        labels[w as usize] = root as u32;
                        parents[w as usize] = v as u32;
                        depths[w as usize] = depths[v] + 1;
                        queue.push(w);
                    }
                }
            }
        }
        Components {
            labels,
            parents,
            depths,
            count: n - self.kept.len(),
        }
    }
}

/// The connected parts of the rows, their edges read without direction and their weights not at
/// all (GRAPH-COMPONENTS): what a [`ComponentsFold`] gives when it is pushed every edge in row
/// order. It cannot fail, and has no limit beyond that of the rows. Beyond the rows, which are
/// not copied, it peaks at `44·n` bytes where a machine word is 4 bytes and `48·n` where it is 8.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::{components, components_check, Rows};
///
/// // A triangle 0 -> 1 -> 2 -> 0 joined to the pair 3 <-> 4, and 5 pointing at 4.
/// let rows = Rows::from_counts(
///     6,
///     &[(0, 1, 1), (1, 2, 1), (2, 0, 1), (2, 3, 1), (3, 4, 1), (4, 3, 1), (5, 4, 1)],
/// )?;
/// let parts = components(&rows);
/// assert_eq!(parts.count(), 1);
/// assert_eq!(parts.labels(), &[0, 0, 0, 0, 0, 0]);
/// assert_eq!(parts.parents(), &[0, 0, 1, 2, 3, 4]);
/// assert_eq!(parts.depths(), &[0, 1, 2, 3, 4, 5]);
/// components_check(&rows, &parts)?;
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn components(rows: &Rows) -> Components {
    let n = rows.nodes();
    let mut fold = ComponentsFold::over(n);
    for u in 0..n {
        for &v in rows.row(u).0 {
            fold.join(u as u32, v);
        }
    }
    fold.finish()
}

/// Checks parts against the rows, reading both and nothing else (GRAPH-COMPONENTS): `Ok` only
/// where the labels are the connected parts of the rows, each named by its least node. In order:
/// the sizes agree and every label and parent is a node; every parent edge is an edge of the
/// rows, in one direction or the other; a root has depth 0 and its own label, and any other node
/// its parent's depth and one, and its parent's label; no edge of the rows joins two labels; no
/// label is above its node. The depths are what rule out a loop among the parents in one pass.
/// Refused with the first node or edge that fails. It allocates nothing.
///
/// It does not prove that the witness is the one [`components`] gives: another forest of the
/// same parts passes.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::{components, components_check, Components, Rows};
///
/// let rows = Rows::from_counts(3, &[(0, 1, 1), (2, 1, 1)])?;
/// components_check(&rows, &components(&rows))?;
/// // Another true witness of the same parts passes: 2 hung under 1.
/// let other = Components::from_parts(vec![0, 0, 0], vec![0, 0, 1], vec![0, 1, 2])?;
/// components_check(&rows, &other)?;
/// // A parent edge the rows do not hold is refused: 2 hung under 0.
/// let forged = Components::from_parts(vec![0, 0, 0], vec![0, 0, 0], vec![0, 1, 1])?;
/// assert!(components_check(&rows, &forged).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn components_check(rows: &Rows, parts: &Components) -> Result<(), Error> {
    let no = |reason: String| Error::OutsideDomain {
        operation: COMPONENTS_CHECK,
        reason,
    };
    let n = rows.nodes();
    let (labels, parents, depths) = (parts.labels(), parts.parents(), parts.depths());
    if labels.len() != n {
        let held = labels.len();
        return Err(no(format!("parts of {held} nodes, rows of {n}")));
    }
    for v in 0..n {
        if labels[v] as usize >= n || parents[v] as usize >= n {
            return Err(no(format!("node {v}: a label or a parent not below {n}")));
        }
    }
    let edge = |u: usize, v: usize| rows.row(u).0.binary_search(&(v as u32)).is_ok();
    for (v, &p) in parents.iter().enumerate() {
        if p as usize != v && !edge(v, p as usize) && !edge(p as usize, v) {
            return Err(no(format!("node {v}: no edge joins it to its parent {p}")));
        }
    }
    for v in 0..n {
        let p = parents[v] as usize;
        let held = if p == v {
            depths[v] == 0 && labels[v] as usize == v
        } else {
            depths[p].checked_add(1) == Some(depths[v]) && labels[v] == labels[p]
        };
        if !held {
            return Err(no(format!("node {v}: its depth or label does not follow")));
        }
    }
    for (u, &label) in labels.iter().enumerate() {
        for &v in rows.row(u).0 {
            if labels[v as usize] != label {
                return Err(no(format!("the edge ({u}, {v}) joins two parts")));
            }
        }
    }
    for (v, &label) in labels.iter().enumerate() {
        if label as usize > v {
            return Err(no(format!("node {v}: its label {label} is above it")));
        }
    }
    Ok(())
}

const STRONG: &str = "graph strong";
const STRONG_CHECK: &str = "graph strong check";

/// The strongly connected parts of a graph (GRAPH-STRONG), numbered so that every edge between two
/// parts goes from a lower number to a higher, with the witness that they are so. For each node:
/// `part`, its part's number; `out_parent` and `out_depth`, its place in a tree out of the part's
/// least node, by shortest paths inside the part, the parent being the least node of the part one
/// step nearer the root with an edge to it; `in_parent` and `in_depth`, the same in a tree into
/// the least node, the parent being the least node one step nearer with an edge from it. A part's
/// least node is its root, its own parent at depth 0 in both trees. And `cycle`: empty where the
/// graph has no cycle; else, in the part of least number that holds one, the root alone where it
/// has an edge to itself, or else the path of the tree out of the root to the least node with an
/// edge back to it; the edge from the last node to the first closes it.
///
/// The value is its own certificate: [`strong_check`] reads it beside the rows and calls nothing
/// that made it.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::{strong_check, strong_components, Rows};
///
/// // A triangle 0 -> 1 -> 2 -> 0 pointing at the pair 3 <-> 4, and 5 pointing at 4.
/// let rows = Rows::from_counts(
///     6,
///     &[(0, 1, 1), (1, 2, 1), (2, 0, 1), (2, 3, 1), (3, 4, 1), (4, 3, 1), (5, 4, 1)],
/// )?;
/// let parts = strong_components(&rows);
/// assert_eq!((parts.nodes(), parts.count()), (6, 3));
/// assert_eq!(parts.part(), &[1, 1, 1, 2, 2, 0]);
/// assert_eq!(parts.out_parent(), &[0, 0, 1, 3, 3, 5]);
/// assert_eq!(parts.out_depth(), &[0, 1, 2, 0, 1, 0]);
/// assert_eq!(parts.in_parent(), &[0, 2, 0, 3, 3, 5]);
/// assert_eq!(parts.in_depth(), &[0, 2, 1, 0, 1, 0]);
/// assert_eq!(parts.cycle(), &[0, 1, 2]);
/// assert_eq!(parts.order(), vec![5, 0, 1, 2, 3, 4]);
/// strong_check(&rows, &parts)?;
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StrongComponents {
    part: Vec<u32>,
    out_parent: Vec<u32>,
    out_depth: Vec<u32>,
    in_parent: Vec<u32>,
    in_depth: Vec<u32>,
    cycle: Vec<u32>,
    count: usize,
}

impl StrongComponents {
    /// Strong parts from their six lists, so that a witness made elsewhere can be put to
    /// [`strong_check`]. Refused: the five lists of the nodes of unequal lengths, and a part number
    /// not below the number of nodes, no graph having more parts than nodes. Nothing else is
    /// judged here: the check judges.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::graph::{strong_check, strong_components, Rows, StrongComponents};
    ///
    /// let rows = Rows::from_counts(2, &[(0, 1, 1)])?;
    /// let made = StrongComponents::from_parts(vec![0, 1], vec![0, 1], vec![0, 0], vec![0, 1], vec![0, 0], vec![])?;
    /// assert_eq!(made, strong_components(&rows));
    /// // A witness that numbers the two parts the other way round is refused by the check.
    /// let forged = StrongComponents::from_parts(vec![1, 0], vec![0, 1], vec![0, 0], vec![0, 1], vec![0, 0], vec![])?;
    /// assert!(strong_check(&rows, &forged).is_err());
    /// assert!(StrongComponents::from_parts(vec![0], vec![], vec![], vec![], vec![], vec![]).is_err());
    /// assert!(StrongComponents::from_parts(vec![1], vec![0], vec![0], vec![0], vec![0], vec![]).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn from_parts(
        part: Vec<u32>,
        out_parent: Vec<u32>,
        out_depth: Vec<u32>,
        in_parent: Vec<u32>,
        in_depth: Vec<u32>,
        cycle: Vec<u32>,
    ) -> Result<StrongComponents, Error> {
        let n = part.len();
        let lengths = [
            out_parent.len(),
            out_depth.len(),
            in_parent.len(),
            in_depth.len(),
        ];
        if lengths.iter().any(|&length| length != n) {
            return Err(refuse(
                STRONG,
                format!(
                    "lists of lengths {n}, {}, {}, {} and {} for the part numbers, the parents \
                     and depths out and the parents and depths in: each node has one of each",
                    lengths[0], lengths[1], lengths[2], lengths[3]
                ),
            ));
        }
        if let Some((v, &p)) = part.iter().enumerate().find(|(_, &p)| p as usize >= n) {
            return Err(refuse(
                STRONG,
                format!("node {v}: its part number {p} is not below {n}, the number of nodes"),
            ));
        }
        let count = part.iter().max().map_or(0, |&p| p as usize + 1);
        Ok(StrongComponents {
            part,
            out_parent,
            out_depth,
            in_parent,
            in_depth,
            cycle,
            count,
        })
    }

    /// The number of nodes.
    pub fn nodes(&self) -> usize {
        self.part.len()
    }

    /// The number of parts: 0 for no nodes, else the greatest part number and one.
    pub fn count(&self) -> usize {
        self.count
    }

    /// For each node its part's number.
    pub fn part(&self) -> &[u32] {
        &self.part
    }

    /// For each node the node before it in the tree out of its part's root; itself for the root.
    pub fn out_parent(&self) -> &[u32] {
        &self.out_parent
    }

    /// For each node the length of the shortest path from its part's root to it inside the part.
    pub fn out_depth(&self) -> &[u32] {
        &self.out_depth
    }

    /// For each node the node after it in the tree into its part's root; itself for the root.
    pub fn in_parent(&self) -> &[u32] {
        &self.in_parent
    }

    /// For each node the length of the shortest path from it to its part's root inside the part.
    pub fn in_depth(&self) -> &[u32] {
        &self.in_depth
    }

    /// A cycle of the graph, each node once, the edge from the last back to the first closing it;
    /// empty where the graph has no cycle.
    pub fn cycle(&self) -> &[u32] {
        &self.cycle
    }

    /// The nodes by part number, and by node within a part: every edge goes from a node to itself,
    /// to a node later in this order, or to one of its own part.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::graph::{strong_components, Rows};
    ///
    /// // 2 -> 1 -> 0: each node a part of its own, the order the edges go in.
    /// let parts = strong_components(&Rows::from_counts(3, &[(2, 1, 1), (1, 0, 1)])?);
    /// assert_eq!(parts.part(), &[2, 1, 0]);
    /// assert_eq!(parts.order(), vec![2, 1, 0]);
    /// assert!(parts.cycle().is_empty());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn order(&self) -> Vec<u32> {
        let mut start = vec![0usize; self.count + 1];
        for &p in &self.part {
            start[p as usize + 1] += 1;
        }
        for i in 1..start.len() {
            start[i] += start[i - 1];
        }
        let mut out = vec![0u32; self.part.len()];
        for (v, &p) in self.part.iter().enumerate() {
            out[start[p as usize]] = v as u32;
            start[p as usize] += 1;
        }
        out
    }

    /// The canonical bytes: the line `graph-strong <n> <count> <c>`, `c` the cycle's length,
    /// filled with spaces to a multiple of 8 bytes with its line feed, then the part numbers, the
    /// parents and depths out, the parents and depths in and the cycle, each a `u32` in
    /// little-endian order: `20·n + 4·c` bytes after the line.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::graph::{strong_components, Rows};
    ///
    /// let parts = strong_components(&Rows::from_counts(1, &[(0, 0, 1)])?);
    /// let bytes = parts.bytes();
    /// assert_eq!(&bytes[..24], b"graph-strong 1 1 1     \n");
    /// assert_eq!(bytes.len(), 24 + 20 + 4);
    /// assert!(parts.digest().starts_with("5eac3a7bbad1e302"));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let n = self.part.len();
        let mut out = headed(format!(
            "graph-strong {n} {} {}",
            self.count,
            self.cycle.len()
        ));
        out.reserve_exact(20 * n + 4 * self.cycle.len());
        for list in [
            &self.part,
            &self.out_parent,
            &self.out_depth,
            &self.in_parent,
            &self.in_depth,
            &self.cycle,
        ] {
            for number in list {
                out.extend_from_slice(&number.to_le_bytes());
            }
        }
        out
    }

    /// The SHA-256 of [`StrongComponents::bytes`], in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// The strongly connected parts of the rows, their weights not read (GRAPH-STRONG): Tarjan's
/// depth-first search, the nodes taken in increasing order and each node's edges by increasing
/// target, with a stack of its own in place of recursion, so that no input is too deep for it. The
/// part the search completes `i`-th of `k` is numbered `k - 1 - i`: when the search completes a
/// part, every node its root reaches has been reached, and those outside the part were completed
/// before it, so every edge between two parts goes from a lower number to a higher. Then the two
/// trees of each part by breadth-first search inside it, and the cycle.
///
/// It cannot fail, and has no limit beyond that of the rows. It is linear in the nodes and the
/// edges. Beyond the rows, which are not copied, it works in `24·n` bytes while it searches, then
/// in `4·m + 24·n + 8` while it makes the trees, `m` the edges, and returns `20·n + 4·c`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::{strong_check, strong_components, Rows};
///
/// // 0 <-> 1 -> 2, and 2 -> 2: two parts, the pair first, and the loop at 2 is not the cycle
/// // named, the pair's part having the lower number.
/// let rows = Rows::from_counts(3, &[(0, 1, 1), (1, 0, 1), (1, 2, 1), (2, 2, 1)])?;
/// let parts = strong_components(&rows);
/// assert_eq!(parts.part(), &[0, 0, 1]);
/// assert_eq!(parts.cycle(), &[0, 1]);
/// strong_check(&rows, &parts)?;
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn strong_components(rows: &Rows) -> StrongComponents {
    let n = rows.nodes();
    let targets = |v: usize| rows.row(v).0;
    // The search: `number` is the order a node is reached in, `low` its LOWLINK, and `part` the
    // place of its part among those completed, UNSEEN while the node is on the stack of points.
    let mut number = vec![UNSEEN; n];
    let mut low = vec![0u32; n];
    let mut part = vec![UNSEEN; n];
    let mut points: Vec<u32> = Vec::with_capacity(n);
    // The calls the recursion would make: a node, and the place in its row it has reached.
    let mut calls: Vec<(u32, u32)> = Vec::with_capacity(n);
    let (mut reached, mut completed) = (0u32, 0u32);
    for start in 0..n {
        if number[start] != UNSEEN {
            continue;
        }
        number[start] = reached;
        low[start] = reached;
        reached += 1;
        points.push(start as u32);
        calls.push((start as u32, 0));
        while let Some(&(v, at)) = calls.last() {
            let v = v as usize;
            if let Some(&w) = targets(v).get(at as usize) {
                let top = calls.len() - 1;
                calls[top].1 += 1;
                let w = w as usize;
                if number[w] == UNSEEN {
                    // A tree arc: the search goes on from w.
                    number[w] = reached;
                    low[w] = reached;
                    reached += 1;
                    points.push(w as u32);
                    calls.push((w as u32, 0));
                } else if part[w] == UNSEEN {
                    // A frond or a cross-link to a point still on the stack.
                    low[v] = low[v].min(number[w]);
                }
            } else {
                calls.pop();
                if low[v] == number[v] {
                    // v is the root of a part: the points from v up are that part.
                    while let Some(w) = points.pop() {
                        part[w as usize] = completed;
                        if w as usize == v {
                            break;
                        }
                    }
                    completed += 1;
                }
                if let Some(&(u, _)) = calls.last() {
                    low[u as usize] = low[u as usize].min(low[v]);
                }
            }
        }
    }
    drop((number, low, points, calls));
    for p in part.iter_mut() {
        *p = completed - 1 - *p;
    }
    // The edges inside each part, by target, each target's sources increasing:
    // `inside[into[v]..into[v + 1]]`. A part holds a cycle exactly when it holds an edge.
    let mut into = vec![0u32; n + 2];
    let mut holding: Option<u32> = None;
    for u in 0..n {
        for &v in targets(u) {
            if part[v as usize] == part[u] {
                into[v as usize + 2] += 1;
                holding = Some(holding.map_or(part[u], |p| p.min(part[u])));
            }
        }
    }
    for i in 2..n + 2 {
        into[i] += into[i - 1];
    }
    let mut inside = vec![0u32; into[n + 1] as usize];
    for u in 0..n {
        for &v in targets(u) {
            if part[v as usize] == part[u] {
                let at = &mut into[v as usize + 1];
                inside[*at as usize] = u as u32;
                *at += 1;
            }
        }
    }
    let sources = |v: usize| &inside[into[v] as usize..into[v + 1] as usize];
    // The tree out of each root, then the tree into it, by breadth-first search inside the part.
    // A node not yet reached when the nodes are taken in increasing order is its part's least.
    let mut queue: Vec<u32> = Vec::with_capacity(n);
    let mut out_depth = vec![UNSEEN; n];
    let mut in_depth = vec![UNSEEN; n];
    for (depth, forward) in [(&mut out_depth, true), (&mut in_depth, false)] {
        queue.clear();
        for root in 0..n {
            if depth[root] != UNSEEN {
                continue;
            }
            depth[root] = 0;
            let mut head = queue.len();
            queue.push(root as u32);
            while head < queue.len() {
                let v = queue[head] as usize;
                head += 1;
                let next = if forward { targets(v) } else { sources(v) };
                for &w in next {
                    let w = w as usize;
                    if part[w] == part[v] && depth[w] == UNSEEN {
                        depth[w] = depth[v] + 1;
                        queue.push(w as u32);
                    }
                }
            }
        }
    }
    drop(queue);
    // Each parent is the least node one step nearer the root: the lists are increasing.
    let mut out_parent: Vec<u32> = (0..n as u32).collect();
    let mut in_parent: Vec<u32> = (0..n as u32).collect();
    for v in 0..n {
        let one_less = |depth: &[u32], p: &u32| depth[*p as usize] + 1 == depth[v];
        if out_depth[v] > 0 {
            if let Some(&p) = sources(v).iter().find(|p| one_less(&out_depth, p)) {
                out_parent[v] = p;
            }
        }
        if in_depth[v] > 0 {
            let same = |p: &&u32| part[**p as usize] == part[v] && one_less(&in_depth, p);
            if let Some(&p) = targets(v).iter().find(same) {
                in_parent[v] = p;
            }
        }
    }
    drop((into, inside));
    let cycle = match holding {
        None => Vec::new(),
        Some(holder) => {
            let root = part.iter().position(|&p| p == holder).unwrap_or(0);
            if targets(root).binary_search(&(root as u32)).is_ok() {
                vec![root as u32]
            } else {
                let at = |v: &usize| part[*v] == holder && in_depth[*v] == 1;
                let mut v = (0..n).find(at).unwrap_or(root);
                let mut path = Vec::with_capacity(out_depth[v] as usize + 1);
                path.push(v as u32);
                while v != root {
                    v = out_parent[v] as usize;
                    path.push(v as u32);
                }
                path.reverse();
                path
            }
        }
    };
    StrongComponents {
        part,
        out_parent,
        out_depth,
        in_parent,
        in_depth,
        cycle,
        count: completed as usize,
    }
}

/// Checks strong parts against the rows, reading both and nothing else (GRAPH-STRONG): `Ok` only
/// where the parts are the strongly connected parts of the rows, every edge between two goes to a
/// higher number, and the cycle, where one is named, is a cycle of the rows, or else the rows have
/// none. In order: the sizes agree and every parent and every node of the cycle is a node; every
/// parent edge and every step of the cycle, the closing step too, is an edge of the rows; in both
/// trees a node at depth 0 is its own parent and any other node's parent is of its part, at one
/// less depth; every part has exactly one root, the same in both trees; no edge goes from a part
/// to a lower number; with no cycle named, every edge goes to a higher number, and else no node is
/// twice in the cycle; no node is below its part's root. Refused with the first node or edge that
/// fails. It holds `4·count + 8·⌈n/64⌉` bytes: a root for each part and a mark for each node, the
/// marks in words of 64.
///
/// It does not prove that the depths are the shortest, the parents the least, the numbering the
/// search's or the cycle the one [`strong_components`] names: another witness of the same parts
/// passes.
///
/// # Example
///
/// ```
/// use fastwsp::ground::graph::{strong_check, strong_components, Rows, StrongComponents};
///
/// let rows = Rows::from_counts(3, &[(0, 1, 1), (1, 2, 1), (2, 0, 1)])?;
/// strong_check(&rows, &strong_components(&rows))?;
/// // Another true witness passes: the tree out of 0 is 0 -> 1 -> 2 either way, and the cycle
/// // may be named from any of its nodes.
/// let other = StrongComponents::from_parts(vec![0; 3], vec![0, 0, 1], vec![0, 1, 2], vec![0, 2, 0], vec![0, 2, 1], vec![1, 2, 0])?;
/// strong_check(&rows, &other)?;
/// // A cycle with a step the rows do not hold is refused.
/// let forged = StrongComponents::from_parts(vec![0; 3], vec![0, 0, 1], vec![0, 1, 2], vec![0, 2, 0], vec![0, 2, 1], vec![0, 2, 1])?;
/// assert!(strong_check(&rows, &forged).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn strong_check(rows: &Rows, parts: &StrongComponents) -> Result<(), Error> {
    let no = |reason: String| Error::OutsideDomain {
        operation: STRONG_CHECK,
        reason,
    };
    let n = rows.nodes();
    let (part, cycle, count) = (parts.part(), parts.cycle(), parts.count());
    let out = (parts.out_parent(), parts.out_depth(), "out");
    let inward = (parts.in_parent(), parts.in_depth(), "in");
    if part.len() != n {
        let held = part.len();
        return Err(no(format!("nodes: {held} in the value, {n} in the rows")));
    }
    for (v, ((&p, &q), &a)) in out.0.iter().zip(inward.0).zip(part).enumerate() {
        if p as usize >= n || q as usize >= n || a as usize >= count {
            return Err(no(format!(
                "node {v}: a parent or its part number is out of range"
            )));
        }
    }
    if let Some((i, c)) = cycle.iter().enumerate().find(|(_, &c)| c as usize >= n) {
        return Err(no(format!(
            "the cycle's node {c}, at {i}, is not below {n}"
        )));
    }
    let edge = |u: usize, v: usize| rows.row(u).0.binary_search(&(v as u32)).is_ok();
    for v in 0..n {
        let (p, q) = (out.0[v] as usize, inward.0[v] as usize);
        if out.1[v] > 0 && !edge(p, v) {
            return Err(no(format!(
                "node {v}: no edge from its parent {p} in the tree out"
            )));
        }
        if inward.1[v] > 0 && !edge(v, q) {
            return Err(no(format!(
                "node {v}: no edge to its parent {q} in the tree in"
            )));
        }
    }
    for (i, &u) in cycle.iter().enumerate() {
        let v = cycle[(i + 1) % cycle.len()];
        if !edge(u as usize, v as usize) {
            return Err(no(format!("the cycle's step ({u}, {v}) is no edge")));
        }
    }
    for (parents, depths, tree) in [out, inward] {
        for v in 0..n {
            let p = parents[v] as usize;
            let held = if depths[v] == 0 {
                p == v
            } else {
                part[p] == part[v] && depths[p].checked_add(1) == Some(depths[v])
            };
            if !held {
                return Err(no(format!(
                    "node {v}: its place in the tree {tree} does not follow"
                )));
            }
        }
    }
    let mut roots = vec![u32::MAX; count];
    for v in 0..n {
        let root = &mut roots[part[v] as usize];
        if out.1[v] == 0 && *root != u32::MAX {
            return Err(no(format!("part {}: two roots, {root} and {v}", part[v])));
        } else if out.1[v] == 0 {
            *root = v as u32;
        }
    }
    if let Some(p) = roots.iter().position(|&root| root == u32::MAX) {
        return Err(no(format!("part {p}: no root")));
    }
    for v in 0..n {
        if (inward.1[v] == 0) != (roots[part[v] as usize] as usize == v) {
            return Err(no(format!(
                "node {v}: its trees in and out have other roots"
            )));
        }
    }
    for u in 0..n {
        for &v in rows.row(u).0 {
            let (a, b) = (part[u], part[v as usize]);
            if a > b {
                return Err(no(format!(
                    "the edge ({u}, {v}) goes back from part {a} to {b}"
                )));
            } else if a == b && cycle.is_empty() {
                return Err(no(format!(
                    "the edge ({u}, {v}) lies in part {a}, and no cycle is named"
                )));
            }
        }
    }
    let mut marks = vec![0u64; n.div_ceil(64)];
    for &c in cycle {
        let (word, bit) = (c as usize / 64, c % 64);
        if marks[word] >> bit & 1 == 1 {
            return Err(no(format!("the cycle holds {c} twice")));
        }
        marks[word] |= 1 << bit;
    }
    for v in 0..n {
        let root = roots[part[v] as usize];
        if root as usize > v {
            return Err(no(format!("node {v}: below its part's root {root}")));
        }
    }
    Ok(())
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

#[cfg(test)]
mod components_tests {
    use super::*;

    const REFUSED: &str = "graph components";

    fn rows(n: usize, edges: &[(usize, usize)]) -> Rows {
        let counted: Vec<(usize, usize, u64)> = edges.iter().map(|&(u, v)| (u, v, 1)).collect();
        Rows::from_counts(n, &counted).unwrap()
    }

    fn fold(n: usize, edges: &[(usize, usize)]) -> ComponentsFold {
        let mut fold = ComponentsFold::new(n).unwrap();
        for &(u, v) in edges {
            fold.push(u, v).unwrap();
        }
        fold
    }

    fn merged(n: usize, pieces: &[&[(usize, usize)]]) -> ComponentsFold {
        let mut all = ComponentsFold::new(n).unwrap();
        for piece in pieces {
            all.merge(&fold(n, piece)).unwrap();
        }
        all
    }

    /// Galler & Fisher 1964: the statement (2) of p. 301 and its groups G1 to G6 of p. 302, the
    /// names numbered in the order they enter the table, X, Y, Q, J, K, Z, U, V, M, N as 0 to 9,
    /// each group a run of pairs. Every pair joins two trees, and the two classes are
    /// {X, Y, Q, J, K, Z} and {U, V, M, N}, each named by its first name in the table, as their
    /// roots are ("the root of any tree is always the first element encountered in a scan of the
    /// table", p. 303).
    #[test]
    fn the_example_of_galler_and_fisher_has_their_two_classes() {
        let pairs = [
            (0, 1),
            (2, 3),
            (3, 4),
            (1, 5),
            (6, 7),
            (1, 2),
            (6, 8),
            (8, 9),
        ];
        let mut made = ComponentsFold::new(10).unwrap();
        for &(u, v) in &pairs {
            assert!(made.push(u, v).unwrap(), "({u}, {v})");
        }
        // A pair inside one class joins nothing: V and M.
        assert!(!made.push(7, 8).unwrap());
        let parts = made.finish();
        assert_eq!(parts.labels(), &[0, 0, 0, 0, 0, 0, 6, 6, 6, 6]);
        assert_eq!((parts.nodes(), parts.count(), made.count()), (10, 2, 2));
        let graph = rows(10, &pairs);
        assert_eq!(components(&graph).labels(), parts.labels());
        components_check(&graph, &parts).unwrap();
        // Their trees link a root to a root, not along a pair: Q, the root of {Q, J, K}, is put
        // under X when (Y, Q) is read (p. 303), and J, K and Z under the root of the tree they
        // join. Taken as a witness, such a tree is refused here, the pair (X, Q) being no edge.
        let theirs = Components::from_parts(
            vec![0, 0, 0, 0, 0, 0, 6, 6, 6, 6],
            vec![0, 0, 0, 2, 2, 0, 6, 6, 6, 6],
            vec![0, 1, 1, 2, 2, 1, 0, 1, 1, 1],
        )
        .unwrap();
        assert_eq!(
            reason(components_check(&graph, &theirs)),
            "node 2: no edge joins it to its parent 0"
        );
    }

    /// The reason the check gives, which must be its own refusal.
    fn reason(result: Result<(), Error>) -> String {
        match result {
            Err(Error::OutsideDomain {
                operation: "graph components check",
                reason,
            }) => reason,
            other => panic!("not a refusal of the check: {other:?}"),
        }
    }

    /// The parts by closure, apart from the fold: each node's label is the least node of the set
    /// that edges, read without direction, join it to. For 32 nodes at most.
    fn closure(n: usize, edges: &[(usize, usize)]) -> Vec<u32> {
        let mut joined: Vec<u32> = (0..n).map(|v| 1 << v).collect();
        loop {
            let before = joined.clone();
            for &(u, v) in edges {
                let both = joined[u] | joined[v];
                (joined[u], joined[v]) = (both, both);
            }
            if joined == before {
                break;
            }
        }
        joined.iter().map(|set| set.trailing_zeros()).collect()
    }

    /// Nodes, edges, then the labels, the parents, the depths and the first sixteen hex digits of
    /// the digest.
    type Example = (
        usize,
        &'static [(usize, usize)],
        &'static [u32],
        &'static [u32],
        &'static [u32],
        &'static str,
    );

    const TRIANGLE_PAIR_TAIL: &[(usize, usize)] =
        &[(0, 1), (1, 2), (2, 0), (2, 3), (3, 4), (4, 3), (5, 4)];

    const EXAMPLES: &[Example] = &[
        (0, &[], &[], &[], &[], "d6f865101e067110"),
        (1, &[], &[0], &[0], &[0], "6b5cd16e753159f0"),
        (1, &[(0, 0)], &[0], &[0], &[0], "6b5cd16e753159f0"),
        (
            2,
            &[(0, 1), (1, 0)],
            &[0, 0],
            &[0, 0],
            &[0, 1],
            "80d79032e9f7073f",
        ),
        (
            4,
            &[(0, 1), (1, 2)],
            &[0, 0, 0, 3],
            &[0, 0, 1, 3],
            &[0, 1, 2, 0],
            "f03e5b8818514ddd",
        ),
        (
            6,
            TRIANGLE_PAIR_TAIL,
            &[0, 0, 0, 0, 0, 0],
            &[0, 0, 1, 2, 3, 4],
            &[0, 1, 2, 3, 4, 5],
            "c51acd91801c0861",
        ),
        (
            6,
            &[(0, 5), (5, 3), (3, 5), (3, 4), (4, 2), (2, 4), (1, 1)],
            &[0, 1, 0, 0, 0, 0],
            &[0, 1, 4, 5, 3, 0],
            &[0, 0, 4, 2, 3, 1],
            "3bee04df14d06080",
        ),
        (
            5,
            &[(3, 1), (4, 1), (2, 0)],
            &[0, 1, 0, 1, 1],
            &[0, 1, 0, 1, 1],
            &[0, 0, 1, 1, 1],
            "568bd32cca5ecc05",
        ),
        (
            8,
            &[
                (0, 1),
                (1, 2),
                (1, 7),
                (2, 3),
                (2, 6),
                (3, 4),
                (4, 2),
                (4, 5),
                (6, 3),
                (6, 5),
                (7, 0),
                (7, 6),
            ],
            &[0, 0, 0, 0, 0, 0, 0, 0],
            &[0, 0, 1, 2, 3, 4, 2, 1],
            &[0, 1, 2, 3, 4, 5, 3, 2],
            "a53d70c0d7edff52",
        ),
    ];

    #[test]
    fn the_examples_give_their_parts_their_bytes_and_their_digests() {
        for &(n, edges, labels, parents, depths, digest) in EXAMPLES {
            let rows = rows(n, edges);
            let parts = components(&rows);
            assert_eq!(parts.nodes(), n);
            assert_eq!(parts.labels(), labels, "{edges:?}");
            assert_eq!(parts.parents(), parents, "{edges:?}");
            assert_eq!(parts.depths(), depths, "{edges:?}");
            let mut distinct = labels.to_vec();
            distinct.sort_unstable();
            distinct.dedup();
            assert_eq!(parts.count(), distinct.len(), "{edges:?}");
            let line = format!("graph-components {n} {}", distinct.len());
            let bytes = parts.bytes();
            assert_eq!(bytes.len(), (line.len() + 1).div_ceil(8) * 8 + 12 * n);
            assert!(bytes.starts_with(line.as_bytes()));
            assert_eq!(&parts.digest()[..16], digest, "{edges:?}");
            assert_eq!(parts.digest(), hex(&sha256(&bytes)));
            components_check(&rows, &parts).unwrap();
            let made =
                Components::from_parts(labels.to_vec(), parents.to_vec(), depths.to_vec()).unwrap();
            assert_eq!(made, parts);
            assert_eq!(made.bytes(), bytes);
        }
    }

    #[test]
    fn the_bytes_of_two_joined_nodes_are_the_forty_eight_written_out() {
        let parts = components(&rows(2, &[(0, 1), (1, 0)]));
        let written: Vec<String> = parts.bytes().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            written.concat(),
            "67726170682d636f6d706f6e656e7473203220312020200a\
             000000000000000000000000000000000000000001000000"
        );
        // The first line is filled to a multiple of 8 bytes with its line feed, 40 at the most.
        assert_eq!(headed("1234567".into()), b"1234567\n");
        assert_eq!(headed("12345678".into()), b"12345678       \n");
        let widest = headed("graph-components 4294967295 4294967295".into());
        assert_eq!((widest.len(), widest[38], widest[39]), (40, b' ', b'\n'));
        assert_eq!(
            components(&rows(0, &[])).bytes(),
            b"graph-components 0 0   \n"
        );
    }

    #[test]
    fn a_stream_of_edges_is_folded_cut_and_merged() {
        let stream = [(5, 4), (0, 1), (4, 3), (1, 2), (2, 0), (2, 3)];
        let mut whole = ComponentsFold::new(6).unwrap();
        let kept: Vec<bool> = stream
            .iter()
            .map(|&(u, v)| whole.push(u, v).unwrap())
            .collect();
        assert_eq!(kept, [true, true, true, true, false, true]);
        assert_eq!((whole.nodes(), whole.count()), (6, 1));
        let parts = whole.finish();
        assert_eq!(parts.labels(), &[0, 0, 0, 0, 0, 0]);
        assert_eq!(parts.parents(), &[0, 0, 1, 2, 3, 4]);
        assert_eq!(parts.depths(), &[0, 1, 2, 3, 4, 5]);
        let cut = merged(6, &[&stream[..3], &stream[3..]]);
        assert_eq!(cut.finish(), parts);
        components_check(&rows(6, &stream), &cut.finish()).unwrap();
        // A new fold changes nothing on either side, and neither does a copy of the fold itself.
        let mut same = whole.clone();
        same.merge(&ComponentsFold::new(6).unwrap()).unwrap();
        same.merge(&whole).unwrap();
        assert_eq!((same.count(), same.finish()), (1, parts.clone()));
        let mut onto_new = ComponentsFold::new(6).unwrap();
        onto_new.merge(&whole).unwrap();
        assert_eq!((onto_new.count(), onto_new.finish()), (1, parts));
        // A loop joins nothing, and no edge is no part joined.
        let mut alone = ComponentsFold::new(3).unwrap();
        assert!(!alone.push(1, 1).unwrap());
        assert_eq!(alone.count(), 3);
        assert_eq!(alone.finish().labels(), &[0, 1, 2]);
        assert_eq!(alone.finish().depths(), &[0, 0, 0]);
    }

    #[test]
    fn every_graph_of_up_to_four_nodes_has_its_parts_and_passes_the_check() {
        for n in 0..=4usize {
            for mask in 0u32..1 << (n * n) {
                let edges: Vec<(usize, usize)> = (0..n * n)
                    .filter(|i| (mask >> i) & 1 == 1)
                    .map(|i| (i / n, i % n))
                    .collect();
                let rows = rows(n, &edges);
                let parts = components(&rows);
                assert_eq!(parts.labels(), closure(n, &edges), "{edges:?}");
                let roots = (0..n).filter(|&v| parts.labels()[v] as usize == v);
                assert_eq!(parts.count(), roots.count(), "{edges:?}");
                components_check(&rows, &parts).unwrap();
                // The edges above are in row order: the fold pushed with them gives the same value.
                assert_eq!(parts, fold(n, &edges).finish(), "{edges:?}");
            }
        }
    }

    #[test]
    fn every_sequence_of_up_to_four_edges_on_three_nodes_folds_the_same_at_every_cut() {
        for length in 0..=4u32 {
            for code in 0..9usize.pow(length) {
                let sequence: Vec<(usize, usize)> = (0..length)
                    .map(|at| code / 9usize.pow(at) % 9)
                    .map(|pair| (pair / 3, pair % 3))
                    .collect();
                let whole = fold(3, &sequence);
                let labels = whole.finish().labels().to_vec();
                assert_eq!(labels, closure(3, &sequence), "{sequence:?}");
                let mut counted = ComponentsFold::new(3).unwrap();
                let kept = sequence
                    .iter()
                    .filter(|&&(u, v)| counted.push(u, v).unwrap())
                    .count();
                assert_eq!(whole.count(), 3 - kept);
                assert_eq!(whole.count(), whole.finish().count());
                // Neither the order of the pushes nor the direction of an edge is read.
                let turned: Vec<(usize, usize)> =
                    sequence.iter().rev().map(|&(u, v)| (v, u)).collect();
                assert_eq!(fold(3, &turned).finish().labels(), labels);
                let rows = rows(3, &sequence);
                for cut in 0..=sequence.len() {
                    let (first, second) = sequence.split_at(cut);
                    for pieces in [[first, second], [second, first]] {
                        let both = merged(3, &pieces);
                        assert_eq!(both.finish().labels(), labels, "{sequence:?} at {cut}");
                        assert_eq!(both.count(), whole.count());
                        components_check(&rows, &both.finish()).unwrap();
                    }
                    for second_cut in cut..=sequence.len() {
                        let (a, b, c) =
                            (first, &sequence[cut..second_cut], &sequence[second_cut..]);
                        let mut left = fold(3, a);
                        left.merge(&fold(3, b)).unwrap();
                        left.merge(&fold(3, c)).unwrap();
                        let mut right = fold(3, a);
                        right.merge(&merged(3, &[b, c])).unwrap();
                        assert_eq!(left.finish().labels(), right.finish().labels());
                        assert_eq!(left.finish().labels(), labels);
                    }
                }
            }
        }
    }

    #[test]
    fn what_is_refused_is_refused_and_leaves_the_fold_as_it_was() {
        let refused = |result: Result<bool, Error>| {
            matches!(
                result,
                Err(Error::OutsideDomain {
                    operation: REFUSED,
                    ..
                })
            )
        };
        for n in [PARTS_FOLD_MAX_NODES + 1, usize::MAX] {
            let new = ComponentsFold::new(n);
            assert!(matches!(
                new,
                Err(Error::OutsideDomain {
                    operation: REFUSED,
                    ..
                })
            ));
        }
        let mut two = fold(2, &[]);
        for (u, v) in [(0, 2), (2, 0), (2, 2), (usize::MAX, 0), (0, usize::MAX)] {
            assert!(refused(two.push(u, v)), "({u}, {v})");
        }
        assert_eq!((two.count(), two.finish()), (2, fold(2, &[]).finish()));
        let mut none = fold(0, &[]);
        assert!(refused(none.push(0, 0)));
        assert_eq!(
            (none.nodes(), none.count(), none.finish().nodes()),
            (0, 0, 0)
        );
        assert!(two.push(1, 0).unwrap());
        let other = two.merge(&fold(3, &[(1, 2)]));
        assert!(matches!(
            other,
            Err(Error::OutsideDomain {
                operation: REFUSED,
                ..
            })
        ));
        assert_eq!((two.count(), two.finish().labels()), (1, &[0u32, 0][..]));
        for (labels, parents, depths) in [(1, 0, 1), (1, 1, 0), (0, 1, 1), (2, 1, 1)] {
            let made = Components::from_parts(vec![0; labels], vec![0; parents], vec![0; depths]);
            assert!(matches!(
                made,
                Err(Error::OutsideDomain {
                    operation: REFUSED,
                    ..
                })
            ));
        }
    }

    #[test]
    fn the_check_refuses_a_witness_that_is_not_true_and_passes_the_true_one() {
        let rows6 = rows(6, TRIANGLE_PAIR_TAIL);
        let truth = components(&rows6);
        components_check(&rows6, &truth).unwrap();
        type Lists<'a> = (&'a mut Vec<u32>, &'a mut Vec<u32>, &'a mut Vec<u32>);
        let forged = |change: &dyn Fn(Lists)| {
            let mut labels = truth.labels().to_vec();
            let mut parents = truth.parents().to_vec();
            let mut depths = truth.depths().to_vec();
            change((&mut labels, &mut parents, &mut depths));
            reason(components_check(
                &rows6,
                &Components::from_parts(labels, parents, depths).unwrap(),
            ))
        };
        // Sizes first: a node too few, a label and a parent that are no node.
        let shorter = |(l, p, d): Lists| {
            l.pop();
            p.pop();
            d.pop();
        };
        assert_eq!(forged(&shorter), "parts of 5 nodes, rows of 6");
        assert!(forged(&|(l, _, _)| l[4] = u32::MAX).starts_with("node 4: a label or a parent"));
        assert!(forged(&|(_, p, _)| p[5] = 6).starts_with("node 5: a label or a parent"));
        // A parent that no edge of the rows joins to its node: 3 hung under 0, at the right depth.
        let no_edge = |(_, p, d): Lists| {
            p[3] = 0;
            d[3] = 1;
        };
        assert_eq!(forged(&no_edge), "node 3: no edge joins it to its parent 0");
        // A depth lowered.
        assert!(forged(&|(_, _, d)| d[2] = 1).starts_with("node 2: its depth or label"));
        // Two nodes made each other's parent, their depths exchanged: the depths cannot close.
        let mutual = |(_, p, d): Lists| {
            (p[3], p[4]) = (4, 3);
            d.swap(3, 4);
        };
        assert!(forged(&mutual).starts_with("node 4: its depth or label"));
        // A depth past the last whole number is refused, not wrapped: 0 under 1 at depth u32::MAX.
        let past = |(_, p, d): Lists| {
            (p[0], p[1]) = (1, 1);
            (d[0], d[1]) = (0, u32::MAX);
        };
        assert!(forged(&past).starts_with("node 0: its depth or label"));
        // A part split in two, each with a tree of its own: an edge of the rows joins them.
        let split = |(l, p, d): Lists| {
            l[3..].fill(3);
            p[3] = 3;
            d[3..].copy_from_slice(&[0, 1, 2]);
        };
        assert_eq!(forged(&split), "the edge (2, 3) joins two parts");
        // Two parts given one label, and a part named by a node that is not its least.
        let rows4 = rows(4, &[(0, 1), (1, 2)]);
        components_check(&rows4, &components(&rows4)).unwrap();
        let joined = Components::from_parts(vec![0; 4], vec![0, 0, 1, 3], vec![0, 1, 2, 0]);
        let said = reason(components_check(&rows4, &joined.unwrap()));
        assert!(said.starts_with("node 3: its depth or label"), "{said}");
        let named = Components::from_parts(vec![1, 1, 1, 3], vec![1, 1, 1, 3], vec![1, 0, 1, 0]);
        let said = reason(components_check(&rows4, &named.unwrap()));
        assert_eq!(said, "node 0: its label 1 is above it");
        // The check reads the rows it is given: the true parts of other rows are refused.
        let said = reason(components_check(&rows(6, &[(0, 1)]), &truth));
        assert_eq!(said, "node 2: no edge joins it to its parent 1");
    }

    #[test]
    fn a_path_and_a_ring_of_two_hundred_thousand_nodes_are_one_part_each() {
        let n = 200_000usize;
        let mut edges: Vec<(usize, usize, u64)> = (1..n).map(|v| (v - 1, v, 1)).collect();
        let path = Rows::from_counts(n, &edges).unwrap();
        let parts = components(&path);
        assert_eq!((parts.nodes(), parts.count()), (n, 1));
        let depths = parts.depths().iter().enumerate();
        assert!(depths.clone().all(|(v, &depth)| depth as usize == v));
        let parents = parts.parents().iter().enumerate();
        assert!(parents
            .clone()
            .all(|(v, &parent)| parent as usize == v.saturating_sub(1)));
        components_check(&path, &parts).unwrap();
        edges.push((n - 1, 0, 1));
        let ring = Rows::from_counts(n, &edges).unwrap();
        assert_eq!(components(&ring), parts);
        components_check(&ring, &parts).unwrap();
        // The same path pushed from its far end, every edge turned round.
        let mut far = ComponentsFold::new(n).unwrap();
        for v in (1..n).rev() {
            assert!(far.push(v, v - 1).unwrap());
        }
        assert!(!far.push(0, n - 1).unwrap());
        assert_eq!((far.count(), far.finish()), (1, parts));
    }

    #[test]
    fn no_weight_is_read_and_an_edge_of_no_weight_is_no_edge() {
        let weighted = [(0, 1, 7), (1, 2, u64::MAX), (3, 3, 5), (2, 3, 0), (4, 3, 0)];
        let heavy = Rows::from_counts(5, &weighted).unwrap();
        let light = rows(5, &[(0, 1), (1, 2), (3, 3)]);
        assert_eq!(components(&heavy), components(&light));
        assert_eq!(components(&heavy).labels(), &[0, 0, 0, 3, 4]);
        components_check(&heavy, &components(&light)).unwrap();
    }

    #[test]
    fn the_walk_to_the_top_of_a_tree_is_never_longer_than_the_logarithm_of_the_nodes() {
        let n = 1usize << 12;
        let longest = |fold: &ComponentsFold| {
            let walk = |mut v: u32| {
                let mut steps = 0;
                while fold.above[v as usize] != v {
                    v = fold.above[v as usize];
                    steps += 1;
                }
                steps
            };
            (0..n as u32).map(walk).max().unwrap()
        };
        // A path through every node, pushed in three orders: the smaller tree goes under the larger.
        for step in [1, 7, 1001] {
            let mut path = ComponentsFold::new(n).unwrap();
            for v in 1..n {
                assert!(path.push((v - 1) * step % n, v * step % n).unwrap());
            }
            assert_eq!(path.count(), 1);
            assert!(longest(&path) <= 12, "{}", longest(&path));
        }
        // Equal trees joined pair by pair reach the bound and do not pass it.
        let mut pairs = ComponentsFold::new(n).unwrap();
        let mut width = 1;
        while width < n {
            for first in (0..n).step_by(2 * width) {
                assert!(pairs.push(first + width, first).unwrap());
            }
            width *= 2;
        }
        assert_eq!((pairs.count(), longest(&pairs)), (1, 12));
    }

    #[test]
    fn a_push_walks_at_most_the_logarithm_of_the_nodes_up_each_of_two_trees() {
        let n = 1usize << 12;
        let depth = |fold: &ComponentsFold, mut v: u32| {
            let mut steps = 0u32;
            while fold.above[v as usize] != v {
                v = fold.above[v as usize];
                steps += 1;
            }
            steps
        };
        // Two equal trees of n / 2 nodes, each made pair by pair: each has a node 11 steps down.
        let mut two = ComponentsFold::new(n).unwrap();
        let mut width = 1;
        while width < n / 2 {
            for first in (0..n).step_by(2 * width) {
                assert!(two.push(first + width, first).unwrap());
            }
            width *= 2;
        }
        assert_eq!(two.count(), 2);
        let half = (n / 2) as u32;
        let deepest = |part: std::ops::Range<u32>| part.max_by_key(|&v| depth(&two, v)).unwrap();
        let (u, v) = (deepest(0..half), deepest(half..2 * half));
        // The push of (u, v) walks 22 steps in all, more than the logarithm of n, which is 12,
        // and no more than it up each of the two trees.
        assert_eq!((depth(&two, u), depth(&two, v)), (11, 11));
        assert!(depth(&two, u) + depth(&two, v) > n.ilog2());
        assert!(two.push(u as usize, v as usize).unwrap());
        assert_eq!(two.count(), 1);
    }

    #[test]
    fn a_fold_never_holds_room_for_more_edges_than_a_forest_has() {
        for n in 0..=70usize {
            let mut path = ComponentsFold::new(n).unwrap();
            assert_eq!(path.kept.capacity(), 0);
            for v in 1..n {
                assert!(path.push(v - 1, v).unwrap());
                let room = path.kept.capacity();
                assert!(room < n, "{n} nodes: room for {room} edges");
            }
            // Two `u32` a node and 8 bytes an edge kept: at most 16 bytes a node.
            let held =
                4 * path.above.capacity() + 4 * path.size.capacity() + 8 * path.kept.capacity();
            assert!(held <= 16 * n, "{n} nodes hold {held} bytes");
        }
    }

    #[test]
    fn a_fold_of_the_most_nodes_is_taken() {
        // Sixteen million nodes, 128 MiB: left to the release build.
        if cfg!(debug_assertions) {
            return;
        }
        let mut most = ComponentsFold::new(PARTS_FOLD_MAX_NODES).unwrap();
        assert!(most.push(0, PARTS_FOLD_MAX_NODES - 1).unwrap());
        assert!(!most.push(PARTS_FOLD_MAX_NODES - 1, 0).unwrap());
        assert_eq!(most.nodes() - most.count(), 1);
    }
}

#[cfg(test)]
mod strong_tests {
    use super::*;

    fn rows(n: usize, edges: &[(usize, usize)]) -> Rows {
        let counted: Vec<(usize, usize, u64)> = edges.iter().map(|&(u, v)| (u, v, 1)).collect();
        Rows::from_counts(n, &counted).unwrap()
    }

    /// The reason the check gives, which must be its own refusal.
    fn reason(result: Result<(), Error>) -> String {
        match result {
            Err(Error::OutsideDomain {
                operation: "graph strong check",
                reason,
            }) => reason,
            other => panic!("not a refusal of the check: {other:?}"),
        }
    }

    /// Each node's reach, by closure apart from the search: bit `w` of `reach[v]` where `v`
    /// reaches `w` along one edge or more. For 32 nodes at most.
    fn reach(n: usize, edges: &[(usize, usize)]) -> Vec<u32> {
        let mut reach = vec![0u32; n];
        for &(u, v) in edges {
            reach[u] |= 1 << v;
        }
        loop {
            let before = reach.clone();
            for v in 0..n {
                for w in 0..n {
                    if reach[v] >> w & 1 == 1 {
                        reach[v] |= reach[w];
                    }
                }
            }
            if reach == before {
                return reach;
            }
        }
    }

    /// The length of the shortest path inside the part of `from` from it to each node (`forward`)
    /// or from each node to it, by rounds over the edges; `u32::MAX` where there is none.
    fn distances(edges: &[(usize, usize)], part: &[u32], from: usize, forward: bool) -> Vec<u32> {
        let mut far = vec![u32::MAX; part.len()];
        far[from] = 0;
        for round in 0..part.len() as u32 {
            for &(u, v) in edges {
                let (near, next) = if forward { (u, v) } else { (v, u) };
                if part[u] == part[v] && far[near] == round && far[next] == u32::MAX {
                    far[next] = round + 1;
                }
            }
        }
        far
    }

    /// Nodes, edges, then the count, the part numbers, the parents and depths out, the parents
    /// and depths in, the cycle, the order and the first sixteen hex digits of the digest.
    type Example = (
        usize,
        &'static [(usize, usize)],
        usize,
        &'static [u32],
        [&'static [u32]; 4],
        &'static [u32],
        &'static [u32],
        &'static str,
    );

    const TRIANGLE_PAIR_TAIL: &[(usize, usize)] =
        &[(0, 1), (1, 2), (2, 0), (2, 3), (3, 4), (4, 3), (5, 4)];

    /// Tarjan 1972, Fig. 3 (a), p. 158, its vertices 1 to 8 numbered 0 to 7: the twelve edges
    /// 1 -> 2, 2 -> 3, 2 -> 8, 3 -> 4, 3 -> 7, 4 -> 5, 5 -> 3, 5 -> 6, 7 -> 4, 7 -> 6, 8 -> 1 and
    /// 8 -> 7, each read off the figure with its arrowhead.
    const TARJAN_FIGURE_3: &[(usize, usize)] = &[
        (0, 1),
        (1, 2),
        (1, 7),
        (2, 3),
        (2, 6),
        (3, 4),
        (4, 2),
        (4, 5),
        (6, 3),
        (6, 5),
        (7, 0),
        (7, 6),
    ];

    const EXAMPLES: &[Example] = &[
        (
            0,
            &[],
            0,
            &[],
            [&[], &[], &[], &[]],
            &[],
            &[],
            "6002bb0229edf4c9",
        ),
        (
            1,
            &[],
            1,
            &[0],
            [&[0], &[0], &[0], &[0]],
            &[],
            &[0],
            "a3396a733908f66f",
        ),
        (
            1,
            &[(0, 0)],
            1,
            &[0],
            [&[0], &[0], &[0], &[0]],
            &[0],
            &[0],
            "5eac3a7bbad1e302",
        ),
        (
            2,
            &[(0, 1), (1, 0)],
            1,
            &[0, 0],
            [&[0, 0], &[0, 1], &[0, 0], &[0, 1]],
            &[0, 1],
            &[0, 1],
            "37c839947b430aff",
        ),
        (
            4,
            &[(0, 1), (1, 2)],
            4,
            &[1, 2, 3, 0],
            [&[0, 1, 2, 3], &[0; 4], &[0, 1, 2, 3], &[0; 4]],
            &[],
            &[3, 0, 1, 2],
            "899643760b20d672",
        ),
        (
            6,
            TRIANGLE_PAIR_TAIL,
            3,
            &[1, 1, 1, 2, 2, 0],
            [
                &[0, 0, 1, 3, 3, 5],
                &[0, 1, 2, 0, 1, 0],
                &[0, 2, 0, 3, 3, 5],
                &[0, 2, 1, 0, 1, 0],
            ],
            &[0, 1, 2],
            &[5, 0, 1, 2, 3, 4],
            "d86b6c94f07db3e7",
        ),
        (
            6,
            &[(0, 5), (5, 3), (3, 5), (3, 4), (4, 2), (2, 4), (1, 1)],
            4,
            &[1, 0, 3, 2, 3, 2],
            [
                &[0, 1, 2, 3, 2, 3],
                &[0, 0, 0, 0, 1, 1],
                &[0, 1, 2, 3, 2, 3],
                &[0, 0, 0, 0, 1, 1],
            ],
            &[1],
            &[1, 0, 3, 5, 2, 4],
            "59abe5bb1bfb44ed",
        ),
        (
            5,
            &[(3, 1), (4, 1), (2, 0)],
            5,
            &[4, 3, 2, 1, 0],
            [&[0, 1, 2, 3, 4], &[0; 5], &[0, 1, 2, 3, 4], &[0; 5]],
            &[],
            &[4, 3, 2, 1, 0],
            "4d46a35292c5ed0a",
        ),
        (
            8,
            TARJAN_FIGURE_3,
            3,
            &[0, 0, 1, 1, 1, 2, 1, 0],
            [
                &[0, 0, 2, 2, 3, 5, 2, 1],
                &[0, 1, 0, 1, 2, 0, 1, 2],
                &[0, 7, 2, 4, 2, 5, 3, 0],
                &[0, 2, 0, 2, 1, 0, 3, 1],
            ],
            &[0, 1, 7],
            &[0, 1, 7, 2, 3, 4, 6, 5],
            "fdfafebc7a088858",
        ),
    ];

    #[test]
    fn the_examples_give_their_parts_their_trees_their_cycles_and_their_digests() {
        for &(n, edges, count, part, trees, cycle, order, digest) in EXAMPLES {
            let rows = rows(n, edges);
            let parts = strong_components(&rows);
            assert_eq!((parts.nodes(), parts.count()), (n, count), "{edges:?}");
            assert_eq!(parts.part(), part, "{edges:?}");
            assert_eq!(parts.out_parent(), trees[0], "{edges:?}");
            assert_eq!(parts.out_depth(), trees[1], "{edges:?}");
            assert_eq!(parts.in_parent(), trees[2], "{edges:?}");
            assert_eq!(parts.in_depth(), trees[3], "{edges:?}");
            assert_eq!(parts.cycle(), cycle, "{edges:?}");
            assert_eq!(parts.order(), order, "{edges:?}");
            let line = format!("graph-strong {n} {count} {}", cycle.len());
            let bytes = parts.bytes();
            let head = (line.len() + 1).div_ceil(8) * 8;
            assert_eq!(bytes.len(), head + 20 * n + 4 * cycle.len());
            assert!(bytes.starts_with(line.as_bytes()));
            assert_eq!(&parts.digest()[..16], digest, "{edges:?}");
            assert_eq!(parts.digest(), hex(&sha256(&bytes)));
            strong_check(&rows, &parts).unwrap();
            let lists = trees.map(|list| list.to_vec());
            let [a, b, c, d] = lists;
            let made =
                StrongComponents::from_parts(part.to_vec(), a, b, c, d, cycle.to_vec()).unwrap();
            assert_eq!(made, parts);
            assert_eq!(made.bytes(), bytes);
        }
    }

    /// Tarjan 1972, Fig. 3, p. 158: the graph of (a) has the strongly connected components of (c),
    /// {1, 2, 8}, {3, 4, 5, 7} and {6}, and their roots, the vertices marked in (b), are 1, 3 and
    /// 6, "v is the root of some strongly connected component of G if and only if LOWLINK (v) = v"
    /// (Lemma 12, p. 156). The search reaches the vertices in the order of their names, as (b)
    /// numbers them, so each root is its component's least vertex; {6} is completed first and
    /// {1, 2, 8} last, so they are numbered 2 and 0.
    #[test]
    fn the_graph_of_tarjans_figure_three_has_its_three_components() {
        let rows = rows(8, TARJAN_FIGURE_3);
        let parts = strong_components(&rows);
        let named = |p: u32| -> Vec<u32> {
            let members = (0..8u32).filter(|&v| parts.part()[v as usize] == p);
            members.map(|v| v + 1).collect()
        };
        assert_eq!(parts.count(), 3);
        assert_eq!(
            [named(0), named(1), named(2)],
            [vec![1, 2, 8], vec![3, 4, 5, 7], vec![6]]
        );
        let roots: Vec<usize> = (0..8).filter(|&v| parts.out_depth()[v] == 0).collect();
        assert_eq!(roots, [0, 2, 5]);
        strong_check(&rows, &parts).unwrap();
    }

    #[test]
    fn the_bytes_of_a_loop_are_the_forty_eight_written_out() {
        let parts = strong_components(&rows(1, &[(0, 0)]));
        let written: Vec<String> = parts.bytes().iter().map(|b| format!("{b:02x}")).collect();
        assert_eq!(
            written.concat(),
            "67726170682d7374726f6e6720312031203120202020200a\
             0000000000000000000000000000000000000000\
             00000000"
        );
        // The line is 24, 32, 40 or 48 bytes with its line feed.
        assert_eq!(
            strong_components(&rows(0, &[])).bytes(),
            b"graph-strong 0 0 0     \n"
        );
        for (line, width) in [
            ("graph-strong 9999999 9 0", 32),
            ("graph-strong 4294967295 4294967295 0", 40),
            ("graph-strong 4294967295 4294967295 4294967295", 48),
        ] {
            assert_eq!(headed(line.into()).len(), width, "{line}");
        }
    }

    #[test]
    fn every_graph_of_up_to_four_nodes_keeps_the_laws_and_passes_the_check() {
        for n in 0..=4usize {
            for mask in 0u32..1 << (n * n) {
                let edges: Vec<(usize, usize)> = (0..n * n)
                    .filter(|i| (mask >> i) & 1 == 1)
                    .map(|i| (i / n, i % n))
                    .collect();
                let rows = rows(n, &edges);
                let parts = strong_components(&rows);
                let part = parts.part();
                let reach = reach(n, &edges);
                let mutual = |u: usize, v: usize| reach[u] >> v & reach[v] >> u & 1 == 1;
                for u in 0..n {
                    for v in 0..n {
                        assert_eq!(part[u] == part[v], u == v || mutual(u, v), "{edges:?}");
                    }
                }
                // Every edge goes forward or stays in its part; the order holds every node once.
                assert!(edges.iter().all(|&(u, v)| part[u] <= part[v]), "{edges:?}");
                let mut order = parts.order();
                assert!(order
                    .windows(2)
                    .all(|w| (part[w[0] as usize], w[0]) < (part[w[1] as usize], w[1])));
                order.sort_unstable();
                assert_eq!(order, (0..n as u32).collect::<Vec<_>>());
                let numbers: std::collections::BTreeSet<u32> = part.iter().copied().collect();
                assert_eq!(numbers.len(), parts.count());
                assert!(numbers.iter().enumerate().all(|(i, &p)| p as usize == i));
                // The trees by shortest paths inside the part, each parent the least it may be.
                for v in 0..n {
                    let root = (0..n).find(|&r| part[r] == part[v]).unwrap();
                    let out = distances(&edges, part, root, true);
                    let inward = distances(&edges, part, root, false);
                    assert_eq!(parts.out_depth()[v], out[v], "{edges:?} {v}");
                    assert_eq!(parts.in_depth()[v], inward[v], "{edges:?} {v}");
                    let least = |far: &[u32], forward: bool| {
                        let step = |p: usize| if forward { (p, v) } else { (v, p) };
                        (0..n)
                            .find(|&p| {
                                part[p] == part[v]
                                    && edges.contains(&step(p))
                                    && far[p].checked_add(1) == Some(far[v])
                            })
                            .unwrap_or(v)
                    };
                    assert_eq!(
                        parts.out_parent()[v] as usize,
                        least(&out, true),
                        "{edges:?}"
                    );
                    assert_eq!(
                        parts.in_parent()[v] as usize,
                        least(&inward, false),
                        "{edges:?}"
                    );
                }
                // The cycle: empty exactly where there is none, else the one the definition names.
                let cyclic = (0..n).any(|v| reach[v] >> v & 1 == 1);
                assert_eq!(parts.cycle().is_empty(), !cyclic, "{edges:?}");
                if cyclic {
                    let holder = edges
                        .iter()
                        .filter(|&&(u, v)| part[u] == part[v])
                        .map(|&(u, _)| part[u])
                        .min()
                        .unwrap();
                    let root = (0..n).find(|&r| part[r] == holder).unwrap();
                    let named = if edges.contains(&(root, root)) {
                        vec![root as u32]
                    } else {
                        let last = (0..n).find(|&v| part[v] == holder && parts.in_depth()[v] == 1);
                        let mut path = vec![last.unwrap() as u32];
                        while path[path.len() - 1] as usize != root {
                            path.push(parts.out_parent()[path[path.len() - 1] as usize]);
                        }
                        path.reverse();
                        path
                    };
                    assert_eq!(parts.cycle(), named, "{edges:?}");
                    let cycle = parts.cycle();
                    for (i, &u) in cycle.iter().enumerate() {
                        let v = cycle[(i + 1) % cycle.len()];
                        assert!(edges.contains(&(u as usize, v as usize)));
                        assert!(cycle[..i].iter().all(|&w| w != u));
                        assert!(u >= cycle[0]);
                    }
                }
                strong_check(&rows, &parts).unwrap();
                // Strong parts refine connected parts.
                let labels = components(&rows);
                for u in 0..n {
                    for v in 0..n {
                        if part[u] == part[v] {
                            assert_eq!(labels.labels()[u], labels.labels()[v]);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn what_is_refused_is_refused() {
        let refused = |made: Result<StrongComponents, Error>| match made {
            Err(Error::OutsideDomain {
                operation: "graph strong",
                reason,
            }) => reason,
            other => panic!("not refused: {other:?}"),
        };
        for short in 0..5 {
            let mut lists = vec![vec![0u32; 2]; 5];
            lists[short].pop();
            let [a, b, c, d, e]: [Vec<u32>; 5] = lists.try_into().unwrap();
            let said = refused(StrongComponents::from_parts(a, b, c, d, e, vec![]));
            assert!(said.ends_with("each node has one of each"), "{said}");
        }
        let said = refused(StrongComponents::from_parts(
            vec![0],
            vec![],
            vec![0],
            vec![0],
            vec![0],
            vec![],
        ));
        assert_eq!(
            said,
            "lists of lengths 1, 0, 1, 1 and 1 for the part numbers, the parents and depths out \
             and the parents and depths in: each node has one of each"
        );
        for (part, at, number) in [
            (vec![1], 0, 1),
            (vec![0, 0, 3], 2, 3),
            (vec![u32::MAX], 0, u32::MAX),
        ] {
            let n = part.len();
            let said = refused(StrongComponents::from_parts(
                part,
                vec![0; n],
                vec![0; n],
                vec![0; n],
                vec![0; n],
                vec![],
            ));
            assert_eq!(
                said,
                format!(
                    "node {at}: its part number {number} is not below {n}, the number of nodes"
                )
            );
        }
        // The cycle and the parents are not judged here, and an empty value is a value.
        let wide = StrongComponents::from_parts(
            vec![0],
            vec![u32::MAX],
            vec![u32::MAX],
            vec![u32::MAX],
            vec![u32::MAX],
            vec![u32::MAX; 3],
        )
        .unwrap();
        assert_eq!((wide.nodes(), wide.count(), wide.cycle().len()), (1, 1, 3));
        let empty = StrongComponents::from_parts(vec![], vec![], vec![], vec![], vec![], vec![]);
        assert_eq!(empty.unwrap(), strong_components(&rows(0, &[])));
    }

    #[test]
    fn the_check_refuses_a_witness_that_is_not_true_and_passes_the_true_one() {
        let rows6 = rows(6, TRIANGLE_PAIR_TAIL);
        let truth = strong_components(&rows6);
        strong_check(&rows6, &truth).unwrap();
        type Lists<'a> = (&'a mut [Vec<u32>; 5], &'a mut Vec<u32>);
        let forged = |change: &dyn Fn(Lists)| {
            let mut lists = [
                truth.part().to_vec(),
                truth.out_parent().to_vec(),
                truth.out_depth().to_vec(),
                truth.in_parent().to_vec(),
                truth.in_depth().to_vec(),
            ];
            let mut cycle = truth.cycle().to_vec();
            change((&mut lists, &mut cycle));
            let [a, b, c, d, e] = lists;
            reason(strong_check(
                &rows6,
                &StrongComponents::from_parts(a, b, c, d, e, cycle).unwrap(),
            ))
        };
        // Sizes: a node too few; a parent that is no node; a node of the cycle that is no node.
        let shorter = |(l, _): Lists| {
            l.iter_mut().for_each(|list| {
                list.pop();
            })
        };
        assert_eq!(forged(&shorter), "nodes: 5 in the value, 6 in the rows");
        let said = forged(&|(l, _): Lists| l[1][4] = 6);
        assert_eq!(said, "node 4: a parent or its part number is out of range");
        let said = forged(&|(l, _): Lists| l[3][2] = u32::MAX);
        assert_eq!(said, "node 2: a parent or its part number is out of range");
        let said = forged(&|(_, c): Lists| c[1] = 6);
        assert_eq!(said, "the cycle's node 6, at 1, is not below 6");
        // A tree edge reversed: 1 hung under 2 in the tree out, where the edge is 1 -> 2.
        let reversed = |(l, _): Lists| {
            (l[1][1], l[1][2]) = (2, 0);
            (l[2][1], l[2][2]) = (2, 1);
        };
        assert_eq!(
            forged(&reversed),
            "node 1: no edge from its parent 2 in the tree out"
        );
        let said = forged(&|(l, _): Lists| l[3][1] = 0);
        assert_eq!(said, "node 1: no edge to its parent 0 in the tree in");
        // A cycle with a step that is no edge, and one that does not close.
        let said = forged(&|(_, c): Lists| c.swap(1, 2));
        assert_eq!(said, "the cycle's step (0, 2) is no edge");
        let said = forged(&|(_, c): Lists| {
            c.pop();
        });
        assert_eq!(said, "the cycle's step (1, 0) is no edge");
        // A depth lowered; a root that is not its own parent; a parent in another part.
        let said = forged(&|(l, _): Lists| l[2][2] = 1);
        assert_eq!(said, "node 2: its place in the tree out does not follow");
        let said = forged(&|(l, _): Lists| l[3][3] = 4);
        assert_eq!(said, "node 3: its place in the tree in does not follow");
        let across = |(l, _): Lists| {
            (l[3][2], l[4][2]) = (3, 1);
        };
        assert_eq!(
            forged(&across),
            "node 2: its place in the tree in does not follow"
        );
        // A depth past the last whole number is refused, not wrapped.
        let looped = rows(1, &[(0, 0)]);
        let past = StrongComponents::from_parts(
            vec![0],
            vec![0],
            vec![u32::MAX],
            vec![0],
            vec![0],
            vec![0],
        );
        let said = reason(strong_check(&looped, &past.unwrap()));
        assert_eq!(said, "node 0: its place in the tree out does not follow");
        // Two parts merged into one number: two roots. A part number with no node: no root.
        let merged = |(l, _): Lists| l[0][3..5].fill(1);
        assert_eq!(forged(&merged), "part 1: two roots, 0 and 3");
        let gap = |(l, _): Lists| {
            l[0] = vec![2, 2, 2, 3, 3, 0];
        };
        assert_eq!(forged(&gap), "part 1: no root");
        // The tree in rooted elsewhere than the tree out.
        let elsewhere = |(l, _): Lists| {
            l[3] = vec![1, 1, 0, 3, 3, 5];
            l[4] = vec![1, 0, 2, 0, 1, 0];
        };
        assert_eq!(
            forged(&elsewhere),
            "node 0: its trees in and out have other roots"
        );
        // The part numbers of two parts swapped: an edge goes back.
        let swapped = |(l, _): Lists| {
            l[0] = vec![2, 2, 2, 1, 1, 0];
        };
        assert_eq!(
            forged(&swapped),
            "the edge (2, 3) goes back from part 2 to 1"
        );
        // No cycle named where the rows have one.
        let said = forged(&|(_, c): Lists| c.clear());
        assert_eq!(
            said,
            "the edge (0, 1) lies in part 1, and no cycle is named"
        );
        // A cycle that holds a node twice, every step an edge.
        let twice = |(_, c): Lists| {
            *c = vec![3, 4, 3, 4];
        };
        assert_eq!(forged(&twice), "the cycle holds 3 twice");
        // A part rooted at a node that is not its least.
        let pair = rows(2, &[(0, 1), (1, 0)]);
        let high = StrongComponents::from_parts(
            vec![0, 0],
            vec![1, 1],
            vec![1, 0],
            vec![1, 1],
            vec![1, 0],
            vec![0, 1],
        );
        let said = reason(strong_check(&pair, &high.unwrap()));
        assert_eq!(said, "node 0: below its part's root 1");
        // The check reads the rows it is given: the true parts of other rows are refused.
        let said = reason(strong_check(&rows(6, &[(0, 1)]), &truth));
        assert_eq!(said, "node 1: no edge to its parent 2 in the tree in");
    }

    #[test]
    fn a_path_and_a_ring_of_two_hundred_thousand_nodes_need_no_recursion() {
        let n = 200_000usize;
        let mut edges: Vec<(usize, usize, u64)> = (1..n).map(|v| (v - 1, v, 1)).collect();
        let path = Rows::from_counts(n, &edges).unwrap();
        let parts = strong_components(&path);
        // Every node its own part, numbered as the path goes; no cycle.
        assert_eq!((parts.nodes(), parts.count()), (n, n));
        assert!(parts
            .part()
            .iter()
            .enumerate()
            .all(|(v, &p)| p as usize == v));
        assert!(parts.out_depth().iter().all(|&depth| depth == 0));
        assert!(parts.cycle().is_empty());
        strong_check(&path, &parts).unwrap();
        // Closed into a ring: one part of all the nodes, and the cycle is the whole ring.
        edges.push((n - 1, 0, 1));
        let ring = Rows::from_counts(n, &edges).unwrap();
        let parts = strong_components(&ring);
        assert_eq!(parts.count(), 1);
        assert!(parts.part().iter().all(|&p| p == 0));
        let out = parts.out_depth().iter().enumerate();
        assert!(out.clone().all(|(v, &depth)| depth as usize == v));
        let inward = parts.in_depth().iter().enumerate();
        assert!(inward
            .clone()
            .all(|(v, &depth)| depth as usize == (n - v) % n));
        assert_eq!(parts.cycle(), (0..n as u32).collect::<Vec<_>>());
        strong_check(&ring, &parts).unwrap();
        // The ring turned round: the search goes from 0 straight to n - 1.
        let turned: Vec<(usize, usize, u64)> = edges.iter().map(|&(u, v, w)| (v, u, w)).collect();
        let back = Rows::from_counts(n, &turned).unwrap();
        let parts = strong_components(&back);
        assert_eq!((parts.count(), parts.cycle().len()), (1, n));
        assert_eq!(parts.cycle()[..3], [0, n as u32 - 1, n as u32 - 2]);
        strong_check(&back, &parts).unwrap();
    }

    #[test]
    fn no_weight_is_read_and_an_edge_of_no_weight_is_no_edge() {
        let weighted = [(0, 1, 7), (1, 0, u64::MAX), (3, 3, 5), (2, 3, 0), (4, 3, 0)];
        let heavy = Rows::from_counts(5, &weighted).unwrap();
        let light = rows(5, &[(0, 1), (1, 0), (3, 3)]);
        assert_eq!(strong_components(&heavy), strong_components(&light));
        assert_eq!(strong_components(&heavy).part(), &[3, 3, 2, 1, 0]);
        strong_check(&heavy, &strong_components(&light)).unwrap();
    }

    #[test]
    fn a_loop_in_a_part_of_several_nodes_is_named_alone_at_its_root() {
        // 0 <-> 1 with a loop at 0: the cycle is [0]; with the loop at 1 it is [0, 1].
        let at_root = strong_components(&rows(2, &[(0, 0), (0, 1), (1, 0)]));
        assert_eq!(at_root.cycle(), &[0]);
        let at_other = strong_components(&rows(2, &[(1, 1), (0, 1), (1, 0)]));
        assert_eq!(at_other.cycle(), &[0, 1]);
        // A loop in a part of a lower number is named before a longer cycle after it.
        let first = strong_components(&rows(3, &[(0, 0), (0, 1), (1, 2), (2, 1)]));
        assert_eq!(
            (first.part(), first.cycle()),
            (&[0u32, 1, 1][..], &[0u32][..])
        );
        // The cycle runs the tree out to the least node with an edge back to the root.
        let long = strong_components(&rows(4, &[(0, 1), (1, 2), (2, 3), (3, 0), (2, 0)]));
        assert_eq!(long.cycle(), &[0, 1, 2]);
    }

    /// The source of `name`, from `pub fn name(` to the line that closes it.
    fn body<'a>(source: &'a str, name: &str) -> &'a str {
        let start = source.find(&format!("pub fn {name}(")).unwrap();
        let close = if source.contains("\r\n") {
            "\r\n}"
        } else {
            "\n}"
        };
        let end = start + source[start..].find(close).unwrap() + close.len();
        &source[start..end]
    }

    /// What makes the strong parts, and what it calls in the module: none of it is the check's.
    const METHOD_ITEMS: [&str; 9] = [
        "strong_components(",
        "headed(",
        "refuse(",
        "UNSEEN",
        "STRONG",
        "from_parts(",
        "order(",
        "components(",
        "Self::",
    ];

    /// Whether `text` names `item` as a word of its own, or calls it where it ends in `(`.
    fn names(text: &str, item: &str) -> bool {
        let word = |c: char| c.is_alphanumeric() || c == '_';
        text.match_indices(item).any(|(at, _)| {
            let before = text[..at].chars().next_back();
            let after = text[at + item.len()..].chars().next();
            let whole = item.ends_with('(') || !after.is_some_and(word);
            !before.is_some_and(|c| word(c) || c == '.') && whole
        })
    }

    #[test]
    fn the_check_is_short_and_written_apart_from_the_method() {
        let source = include_str!("graph.rs");
        for text in [source.to_string(), source.replace('\n', "\r\n")] {
            let checker = body(&text, "strong_check");
            assert!(
                checker.lines().count() <= 110,
                "{} lines",
                checker.lines().count()
            );
            assert!(checker.ends_with('}') && checker.contains("Ok(())"));
            for item in METHOD_ITEMS {
                assert!(!names(checker, item), "the check reaches {item}");
            }
        }
        // The rule finds an item planted in the check, and passes what only looks like one.
        let checker = body(source, "strong_check");
        for (planted, item) in [
            ("let x = strong_components(rows);", "strong_components("),
            ("let x = UNSEEN;", "UNSEEN"),
            ("let x = STRONG;", "STRONG"),
            ("let x = headed(String::new());", "headed("),
        ] {
            let forged = checker.replacen("let n =", &format!("{planted}\n    let n ="), 1);
            assert!(names(&forged, item), "{planted}");
        }
        assert!(!names("STRONG_CHECK", "STRONG") && !names("parts.order()", "order("));
    }
}
