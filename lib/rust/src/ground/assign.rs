//! `assign`: a largest pairing of a two-sided relation with a cover of its size, and a cheapest
//! one-to-one assignment with its prices.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - ASSIGN-MATCHING a largest pairing of a two-sided relation, proved by a cover of its size: [`matching`], [`verify_matching`], [`Matching`], [`MAX_NODES`], [`MAX_PAIRS`], implemented
//! - ASSIGN-COST a cheapest one-to-one assignment with its prices, and whether it is the only one: [`cheapest`], [`verify_cheapest`], [`Cheapest`], [`Assignment`], [`Only`], [`cheapest_bytes`], [`cheapest_read`], [`cheapest_digest`], [`MAX_SIDE`], [`MAX_COST`], [`MAX_PRICE`], implemented
//!
//! **A largest pairing.** A relation has left nodes `0..left` and right nodes `0..right`, two
//! numberings of their own, and a set of pairs `(left node, right node)`. A pairing is a set of
//! its pairs no two of which share a node; a cover is a set of nodes that holds an end of every
//! pair. Every pair of a pairing needs a node of the cover of its own, so no pairing is larger
//! than any cover. [`matching`] gives a pairing and a cover of the same size, which proves both:
//! no pairing is larger and no cover is smaller. The pairing is grown by augmenting paths, found
//! in passes that each take the shortest ones that share no node, until a pass finds none; that
//! last pass reaches, from the left nodes left without a partner, a set of nodes whose right
//! nodes and whose unreached left nodes are the cover. The cover holds exactly the left nodes
//! that some smallest cover holds and the right nodes that every smallest cover holds, so it is
//! the same whichever largest pairing was found; which largest pairing is given is the method's.
//!
//! **A cheapest assignment.** A square table of whole-number costs, a cell `None` where a row may
//! not take a column. An assignment gives each row one allowed column and no column twice; its
//! total is the sum of its cells. [`cheapest`] gives a cheapest assignment with prices, one a
//! row and one a column, whose two sum to at most the cost of every allowed cell and to exactly
//! the cost of every chosen cell: then every assignment costs at least the sum of all prices,
//! which the chosen one costs. Of several cheapest the least in order of the rows' columns is
//! given, with the prices that put every row's as high as it can be while none is above zero.
//! Whether no other assignment costs as little is proved either way: by an order of the rows in
//! which every allowed cell off the assignment whose prices meet its cost has its column's row
//! first, or by a second cheapest assignment. Where the allowed cells cannot seat every row, the
//! answer is a largest pairing of them with its cover, smaller than the side.
//!
//! **Each answer is checked apart.** [`verify_matching`] and [`verify_cheapest`] read the input
//! and the answer and nothing of the method: they test that every pair or cell the answer uses
//! belongs to the input before any count or sum. Each value has one byte form, written by
//! `bytes`, named by `digest` (the SHA-256 of the bytes) and read back by `read`, which accepts
//! exactly what `bytes` writes: a head line of ASCII ended by one line feed, then little-endian
//! fields, every count and node 8 bytes wide and every cost, price and total 16 bytes, two's
//! complement.

use crate::error::amount;
use crate::ground::text::{hex, sha256};
use crate::Error;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// The most nodes on one side of a relation, `2^20`.
pub const MAX_NODES: usize = 1 << 20;

/// The most pairs a relation may be given as, a repeated pair counted each time, `2^20`.
pub const MAX_PAIRS: usize = 1 << 20;

/// The most rows, and columns, of a table of costs, `2^10`.
pub const MAX_SIDE: usize = 1 << 10;

/// The bound of an allowed cost: `-MAX_COST <= c <= MAX_COST`, `MAX_COST = 2^100`. Within it no
/// total, price or sum leaves 128 bits.
pub const MAX_COST: i128 = 1 << 100;

/// The bound of a price of an [`Assignment`]: `-MAX_PRICE <= p <= MAX_PRICE`, `MAX_PRICE = 2^112`.
pub const MAX_PRICE: i128 = 1 << 112;

const MATCHING_HEADER: &str = "assign-matching 1\n";
const CHEAPEST_HEADER: &str = "assign-cheapest 1\n";
const SHORT_HEADER: &str = "assign-short 1\n";

const OP_PAIRING: &str = "a pairing";
const OP_COST: &str = "a cheapest assignment";
const OP_READ_PAIRING: &str = "reading a pairing";
const OP_READ_COST: &str = "reading a cheapest assignment";

/// No node: a left node without a partner, a right node without a partner.
const NONE: u32 = u32::MAX;
/// A left node no pass reached.
const FAR: u32 = u32::MAX;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// A count, a node or a column as its 8 bytes, little-endian.
fn put(out: &mut Vec<u8>, v: usize) {
    out.extend_from_slice(&(v as u64).to_le_bytes());
}

/// A cost, a price or a total as its 16 bytes, little-endian, two's complement.
fn put_wide(out: &mut Vec<u8>, v: i128) {
    out.extend_from_slice(&v.to_le_bytes());
}

/// The fields of a byte form, read in order; every refusal is `OutsideDomain`.
struct Fields<'a> {
    rest: &'a [u8],
    operation: &'static str,
}

impl<'a> Fields<'a> {
    fn open(bytes: &'a [u8], header: &str, operation: &'static str) -> Result<Self, Error> {
        match bytes.strip_prefix(header.as_bytes()) {
            Some(rest) => Ok(Self { rest, operation }),
            None => Err(refuse(operation, format!("the header is not {header:?}"))),
        }
    }

    fn take<const N: usize>(&mut self, field: &str) -> Result<[u8; N], Error> {
        if self.rest.len() < N {
            return Err(refuse(
                self.operation,
                format!("the bytes end inside {field}"),
            ));
        }
        let (head, rest) = self.rest.split_at(N);
        self.rest = rest;
        let mut out = [0u8; N];
        out.copy_from_slice(head);
        Ok(out)
    }

    fn u64(&mut self, field: &str) -> Result<u64, Error> {
        self.take::<8>(field).map(u64::from_le_bytes)
    }

    fn wide(&mut self, field: &str) -> Result<i128, Error> {
        self.take::<16>(field).map(i128::from_le_bytes)
    }

    /// A node or a column, which is below `2^32`.
    fn node(&mut self, field: &str) -> Result<u32, Error> {
        let v = self.u64(field)?;
        u32::try_from(v)
            .map_err(|_| refuse(self.operation, format!("{field} is {v}, past 2^32 - 1")))
    }

    /// A count of entries of `width` bytes each that the bytes still to come can hold, as a
    /// `usize`: tested before anything is allocated for them.
    fn count(&mut self, field: &str, width: usize) -> Result<usize, Error> {
        let v = self.u64(field)?;
        match usize::try_from(v) {
            Ok(n) if n <= self.rest.len() / width => Ok(n),
            _ => Err(refuse(
                self.operation,
                format!("{field} is {v}, more than the bytes that follow hold"),
            )),
        }
    }

    fn close(&self) -> Result<(), Error> {
        if self.rest.is_empty() {
            Ok(())
        } else {
            Err(refuse(
                self.operation,
                format!(
                    "the last field is followed by {}",
                    amount(self.rest.len(), "byte")
                ),
            ))
        }
    }
}

// ASSIGN-MATCHING

/// A pairing of a two-sided relation and a cover (ASSIGN-MATCHING): its two sides, its pairs, by
/// left node, increasing, and the cover's left and right nodes, each increasing.
/// [`matching`] gives one whose cover is as large as its pairing, which proves the pairing
/// largest; any other can be built to be checked, and [`verify_matching`] gives its reasons.
///
/// # Example
///
/// ```
/// use fastwsp::ground::assign::Matching;
///
/// let m = Matching::new(1, 1, vec![(0, 0)], vec![0], vec![])?;
/// assert_eq!((m.left(), m.right(), m.size()), (1, 1, 1));
/// assert_eq!((m.pairs(), m.cover_left()), (&[(0, 0)][..], &[0][..]));
/// assert!(m.cover_right().is_empty());
/// assert_eq!(m.bytes().len(), 82);
/// assert_eq!(Matching::read(&m.bytes())?, m);
/// assert_eq!(m.digest(), "9a28d9077b592ca83b0df749b5f9bb0830ad52f75c076e67695bbe4f986fc4a4");
/// assert!(Matching::new(2, 2, vec![(1, 0), (0, 1)], vec![], vec![]).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Matching {
    left: usize,
    right: usize,
    pairs: Vec<(u32, u32)>,
    cover_left: Vec<u32>,
    cover_right: Vec<u32>,
}

impl Matching {
    /// A pairing and a cover as given. It tests structure only: whether the pairs belong to a
    /// relation, share a right node or match the cover in number is the checker's question.
    ///
    /// Refused with `OutsideDomain`: a side above [`MAX_NODES`]; pairs not strictly increasing by
    /// left node; a node of a pair or of the cover outside its side; a list of the cover not
    /// strictly increasing.
    pub fn new(
        left: usize,
        right: usize,
        pairs: Vec<(u32, u32)>,
        cover_left: Vec<u32>,
        cover_right: Vec<u32>,
    ) -> Result<Self, Error> {
        Self::build(left, right, pairs, cover_left, cover_right, OP_PAIRING)
    }

    fn build(
        left: usize,
        right: usize,
        pairs: Vec<(u32, u32)>,
        cover_left: Vec<u32>,
        cover_right: Vec<u32>,
        op: &'static str,
    ) -> Result<Self, Error> {
        if left > MAX_NODES || right > MAX_NODES {
            return Err(refuse(op, format!(
                "the sides are {left} and {right}, where a side holds at most MAX_NODES, {MAX_NODES}, nodes"
            )));
        }
        if let Some(w) = pairs.windows(2).find(|w| w[0].0 >= w[1].0) {
            return Err(refuse(op, format!(
                "the pairs are not strictly increasing by left node: ({}, {}) comes before ({}, {})",
                w[0].0, w[0].1, w[1].0, w[1].1
            )));
        }
        if let Some(&(a, b)) = pairs
            .iter()
            .find(|&&(a, b)| a as usize >= left || b as usize >= right)
        {
            return Err(refuse(
                op,
                format!("the pair ({a}, {b}) has a node outside the sides {left} and {right}"),
            ));
        }
        for (list, side, name) in [(&cover_left, left, "left"), (&cover_right, right, "right")] {
            if let Some(&v) = list.iter().find(|&&v| v as usize >= side) {
                return Err(refuse(
                    op,
                    format!("the cover's {name} node {v} is outside its side of {side}"),
                ));
            }
            if let Some(w) = list.windows(2).find(|w| w[0] >= w[1]) {
                return Err(refuse(
                    op,
                    format!(
                        "the cover's {name} nodes are not strictly increasing: {} comes before {}",
                        w[0], w[1]
                    ),
                ));
            }
        }
        Ok(Self {
            left,
            right,
            pairs,
            cover_left,
            cover_right,
        })
    }

    /// The number of left nodes.
    pub fn left(&self) -> usize {
        self.left
    }

    /// The number of right nodes.
    pub fn right(&self) -> usize {
        self.right
    }

    /// The pairs, by left node, increasing.
    pub fn pairs(&self) -> &[(u32, u32)] {
        &self.pairs
    }

    /// The number of pairs.
    pub fn size(&self) -> usize {
        self.pairs.len()
    }

    /// The left nodes of the cover, increasing.
    pub fn cover_left(&self) -> &[u32] {
        &self.cover_left
    }

    /// The right nodes of the cover, increasing.
    pub fn cover_right(&self) -> &[u32] {
        &self.cover_right
    }

    /// The bytes: the line `assign-matching 1`, the two sides and the number of pairs, each pair's
    /// left and right node, then the number of left nodes of the cover and each, and the number
    /// of right nodes and each; every number 8 bytes, little-endian. `58 + 16 k + 8 (a + b)`
    /// bytes for `k` pairs and a cover of `a` and `b` nodes.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(
            58 + 16 * self.pairs.len() + 8 * (self.cover_left.len() + self.cover_right.len()),
        );
        out.extend_from_slice(MATCHING_HEADER.as_bytes());
        put(&mut out, self.left);
        put(&mut out, self.right);
        put(&mut out, self.pairs.len());
        for &(a, b) in &self.pairs {
            put(&mut out, a as usize);
            put(&mut out, b as usize);
        }
        for list in [&self.cover_left, &self.cover_right] {
            put(&mut out, list.len());
            for &v in list {
                put(&mut out, v as usize);
            }
        }
        out
    }

    /// The SHA-256 of [`Matching::bytes`], in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The pairing whose bytes these are. It reads structure, not truth: whether the pairing is
    /// largest for some relation is [`verify_matching`]'s question.
    ///
    /// Refused with `OutsideDomain`: bytes [`Matching::bytes`] would not write, a count that does
    /// not fit a `usize` or that promises more than the bytes hold included, and every refusal
    /// of [`Matching::new`].
    pub fn read(bytes: &[u8]) -> Result<Matching, Error> {
        Self::read_as(bytes, OP_READ_PAIRING)
    }

    fn read_as(bytes: &[u8], op: &'static str) -> Result<Matching, Error> {
        let mut f = Fields::open(bytes, MATCHING_HEADER, op)?;
        let left = f.u64("the left side")?;
        let right = f.u64("the right side")?;
        if left > MAX_NODES as u64 || right > MAX_NODES as u64 {
            return Err(refuse(op, format!(
                "the sides are {left} and {right}, where a side holds at most MAX_NODES, {MAX_NODES}, nodes"
            )));
        }
        let k = f.count("the number of pairs", 16)?;
        let mut pairs = Vec::with_capacity(k);
        for _ in 0..k {
            pairs.push((f.node("a left node")?, f.node("a right node")?));
        }
        let mut covers = [Vec::new(), Vec::new()];
        for cover in &mut covers {
            let n = f.count("the number of nodes of the cover", 8)?;
            cover.reserve_exact(n);
            for _ in 0..n {
                cover.push(f.node("a node of the cover")?);
            }
        }
        f.close()?;
        let [cover_left, cover_right] = covers;
        Self::build(
            left as usize,
            right as usize,
            pairs,
            cover_left,
            cover_right,
            op,
        )
    }
}

/// The search of [`matching`]: the relation as an index of right ends grouped by left node, each
/// group increasing and each pair once, and the state of the passes.
struct Search {
    start: Vec<u32>,
    ends: Vec<u32>,
    mate_left: Vec<u32>,
    mate_right: Vec<u32>,
    dist: Vec<u32>,
    queue: Vec<u32>,
    stack: Vec<u32>,
    next: Vec<u32>,
}

impl Search {
    fn new(left: usize, right: usize, pairs: &[(u32, u32)]) -> Self {
        let mut start = vec![0u32; left + 1];
        for &(a, _) in pairs {
            start[a as usize + 1] += 1;
        }
        for a in 0..left {
            start[a + 1] += start[a];
        }
        let mut next = start[..left].to_vec();
        let mut ends = vec![0u32; pairs.len()];
        for &(a, b) in pairs {
            ends[next[a as usize] as usize] = b;
            next[a as usize] += 1;
        }
        // Each group in order, a repeated pair kept once: the answer depends on the set.
        let (mut kept, mut from) = (0usize, 0usize);
        for a in 0..left {
            let to = start[a + 1] as usize;
            ends[from..to].sort_unstable();
            start[a] = kept as u32;
            for k in from..to {
                if k == from || ends[k] != ends[k - 1] {
                    ends[kept] = ends[k];
                    kept += 1;
                }
            }
            from = to;
        }
        start[left] = kept as u32;
        ends.truncate(kept);
        Self {
            start,
            ends,
            mate_left: vec![NONE; left],
            mate_right: vec![NONE; right],
            dist: vec![FAR; left],
            queue: Vec::with_capacity(left),
            stack: Vec::with_capacity(left),
            next,
        }
    }

    fn group(&self, a: usize) -> std::ops::Range<usize> {
        self.start[a] as usize..self.start[a + 1] as usize
    }

    /// One pass's layers: from every left node without a partner, along pairs to right nodes and
    /// back along the pairing. The length of the shortest augmenting path, or `None` when there
    /// is none; then the nodes reached are the set the cover is read from.
    fn layers(&mut self) -> Option<u32> {
        self.queue.clear();
        for (a, d) in self.dist.iter_mut().enumerate() {
            *d = if self.mate_left[a] == NONE { 0 } else { FAR };
            if *d == 0 {
                self.queue.push(a as u32);
            }
        }
        let mut found = FAR;
        let mut head = 0;
        while head < self.queue.len() {
            let a = self.queue[head] as usize;
            head += 1;
            let d = self.dist[a];
            if d >= found {
                continue;
            }
            for k in self.group(a) {
                let w = self.mate_right[self.ends[k] as usize];
                if w == NONE {
                    found = found.min(d + 1);
                } else if self.dist[w as usize] == FAR {
                    self.dist[w as usize] = d + 1;
                    self.queue.push(w);
                }
            }
        }
        (found != FAR).then_some(found)
    }

    /// One pass's paths: from each left node without a partner, a search along the layers with
    /// a stack of its own; each path that reaches a free right node at the shortest length is
    /// turned, and its nodes are not used again in the pass.
    fn augment(&mut self, found: u32) {
        let left = self.mate_left.len();
        for a in 0..left {
            self.next[a] = self.start[a];
        }
        for root in 0..left {
            if self.mate_left[root] != NONE || self.dist[root] != 0 {
                continue;
            }
            self.stack.clear();
            self.stack.push(root as u32);
            while let Some(&top) = self.stack.last() {
                let a = top as usize;
                let (d, end) = (self.dist[a], self.start[a + 1]);
                let mut moved = false;
                while self.next[a] < end {
                    let b = self.ends[self.next[a] as usize];
                    let w = self.mate_right[b as usize];
                    if w == NONE && d + 1 == found {
                        for &x in &self.stack {
                            let y = self.ends[self.next[x as usize] as usize];
                            self.mate_left[x as usize] = y;
                            self.mate_right[y as usize] = x;
                            self.dist[x as usize] = FAR;
                        }
                        self.stack.clear();
                        moved = true;
                        break;
                    }
                    if w != NONE && d + 1 < found && self.dist[w as usize] == d + 1 {
                        self.stack.push(w);
                        moved = true;
                        break;
                    }
                    self.next[a] += 1;
                }
                if !moved {
                    self.dist[a] = FAR;
                    self.stack.pop();
                    if let Some(&parent) = self.stack.last() {
                        self.next[parent as usize] += 1;
                    }
                }
            }
        }
    }

    /// The pairing and the cover: the left nodes no pass reached and the right nodes it did.
    fn answer(self, left: usize, right: usize) -> Matching {
        let size = self.mate_left.iter().filter(|&&b| b != NONE).count();
        let mut pairs = Vec::with_capacity(size);
        let mut cover_left = Vec::new();
        let mut cover_right = Vec::new();
        let reached_right = self
            .mate_right
            .iter()
            .filter(|&&w| w != NONE && self.dist[w as usize] != FAR)
            .count();
        cover_left.reserve_exact(size.saturating_sub(reached_right));
        cover_right.reserve_exact(reached_right);
        for (a, &b) in self.mate_left.iter().enumerate() {
            if b != NONE {
                pairs.push((a as u32, b));
            }
            if self.dist[a] == FAR {
                cover_left.push(a as u32);
            }
        }
        for (b, &w) in self.mate_right.iter().enumerate() {
            if w != NONE && self.dist[w as usize] != FAR {
                cover_right.push(b as u32);
            }
        }
        Matching {
            left,
            right,
            pairs,
            cover_left,
            cover_right,
        }
    }
}

/// A largest pairing of the relation `pairs` between `left` and `right` nodes, with a cover of
/// its size (ASSIGN-MATCHING). The cover holds every left node that some smallest cover holds
/// and every right node that all of them hold, so it is fixed by the relation; which largest
/// pairing is given is the method's, the same on every platform. A repeated pair, and the order
/// of the pairs, change nothing.
///
/// The work is at most `size + 1` passes, each linear in the pairs and the nodes; memory beyond
/// the input and the answer is at most `4 p + 24 l + 4 r + 4` bytes for `p` pairs and sides `l`
/// and `r`, and no search recurses.
///
/// Refused with `OutsideDomain`, in this order: a side above [`MAX_NODES`]; more than
/// [`MAX_PAIRS`] pairs; a pair with a node outside its side.
///
/// # Example
///
/// ```
/// use fastwsp::ground::assign::{matching, verify_matching};
///
/// let pairs = [(0, 0), (0, 1), (1, 0), (2, 0)];
/// let m = matching(3, 3, &pairs)?;
/// assert_eq!((m.size(), m.cover_left(), m.cover_right()), (2, &[0][..], &[0][..]));
/// assert!(verify_matching(3, 3, &pairs, &m)?.is_empty());
/// assert!(matching(1, 1, &[(0, 1)]).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn matching(left: usize, right: usize, pairs: &[(u32, u32)]) -> Result<Matching, Error> {
    if left > MAX_NODES || right > MAX_NODES {
        return Err(refuse(OP_PAIRING, format!(
            "the sides are {left} and {right}, where a side holds at most MAX_NODES, {MAX_NODES}, nodes"
        )));
    }
    if pairs.len() > MAX_PAIRS {
        return Err(refuse(
            OP_PAIRING,
            format!(
                "{} pairs are given, where at most MAX_PAIRS, {MAX_PAIRS}, are taken",
                pairs.len()
            ),
        ));
    }
    if let Some(&(a, b)) = pairs
        .iter()
        .find(|&&(a, b)| a as usize >= left || b as usize >= right)
    {
        return Err(refuse(
            OP_PAIRING,
            format!("the pair ({a}, {b}) has a node outside the sides {left} and {right}"),
        ));
    }
    let mut search = Search::new(left, right, pairs);
    while let Some(found) = search.layers() {
        search.augment(found);
    }
    Ok(search.answer(left, right))
}

/// The reasons `answer` is not a largest pairing of the relation `pairs` proved by its cover,
/// checked against the relation alone; empty when it holds. It tests that the sides agree, then
/// that every pair of the answer is a pair of the relation, before it counts: no right node in
/// two pairs, every pair of the relation with an end in the cover, and as many pairs as nodes
/// of the cover. It calls nothing of [`matching`], in two passes over the relation, holding
/// `4 left` bytes and two bits a node.
///
/// Refused as [`matching`] refuses a relation.
///
/// # Example
///
/// ```
/// use fastwsp::ground::assign::{matching, verify_matching, Matching};
///
/// let pairs = [(0, 0), (1, 0)];
/// assert!(verify_matching(2, 1, &pairs, &matching(2, 1, &pairs)?)?.is_empty());
/// let two = Matching::new(2, 1, vec![(0, 0), (1, 0)], vec![], vec![0])?;
/// assert!(!verify_matching(2, 1, &pairs, &two)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_matching(
    left: usize,
    right: usize,
    pairs: &[(u32, u32)],
    answer: &Matching,
) -> Result<Vec<String>, Error> {
    let outside = |reason: &str| Error::OutsideDomain {
        operation: "a pairing",
        reason: reason.into(),
    };
    if left > 1 << 20 || right > 1 << 20 {
        let sides = format!("a side passes 2^20: the sides are {left} and {right}");
        return Err(outside(&sides));
    }
    if pairs.len() > 1 << 20 {
        let count = format!("the number of pairs, {}, passes 2^20", pairs.len());
        return Err(outside(&count));
    }
    let off = |p: &&(u32, u32)| p.0 as usize >= left || p.1 as usize >= right;
    if let Some(p) = pairs.iter().find(off) {
        return Err(outside(&format!("the pair {p:?} leaves the sides")));
    }
    let (l, r) = (answer.left, answer.right);
    if (l, r) != (left, right) {
        return Ok(vec![format!("the answer's sides are {l} and {r}")]);
    }
    let mut want = vec![u32::MAX; left];
    answer.pairs.iter().for_each(|&(a, b)| want[a as usize] = b);
    let bits = |n: usize| vec![0u64; n.div_ceil(64)];
    let has = |set: &[u64], v: u32| set[v as usize / 64] & 1 << (v % 64) != 0;
    let mark = |set: &mut [u64], v: u32| set[v as usize / 64] |= 1 << (v % 64);
    let (mut met, mut used) = (bits(left), bits(right));
    let (mut in_left, mut in_right) = (bits(left), bits(right));
    for &(a, b) in pairs {
        if want[a as usize] == b {
            mark(&mut met, a);
        }
    }
    let mut reasons = Vec::new();
    if let Some(p) = answer.pairs.iter().find(|p| !has(&met, p.0)) {
        reasons.push(format!("the pair {p:?} is not in the relation"));
    }
    for &(_, b) in &answer.pairs {
        if has(&used, b) {
            reasons.push(format!("the right node {b} is in two pairs"));
            break;
        }
        mark(&mut used, b);
    }
    for (set, list) in [
        (&mut in_left, &answer.cover_left),
        (&mut in_right, &answer.cover_right),
    ] {
        list.iter().for_each(|&v| mark(set, v));
    }
    let open = |p: &&(u32, u32)| !has(&in_left, p.0) && !has(&in_right, p.1);
    if let Some(p) = pairs.iter().find(open) {
        reasons.push(format!("the cover holds neither end of {p:?}"));
    }
    let k = answer.pairs.len();
    let cover = answer.cover_left.len() + answer.cover_right.len();
    if k != cover {
        reasons.push(format!("the pairing's size is {k} and the cover's {cover}"));
    }
    Ok(reasons)
}

// ASSIGN-COST

/// Whether a cheapest assignment is the only one, with what proves it (ASSIGN-COST).
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Only {
    /// No other assignment is as cheap: every row once, in an order in which, for every allowed
    /// cell off the assignment whose prices sum to its cost, the row that holds its column comes
    /// first. Of all such orders, the least.
    Yes {
        /// The rows, in that order.
        order: Vec<u32>,
    },
    /// Another assignment is as cheap: the least in order of those other than the one given.
    No {
        /// Its column for each row.
        second: Vec<u32>,
    },
}

/// A cheapest assignment with its prices and whether it is the only one (ASSIGN-COST): the
/// column of each row, the total, a price for each row and for each column, and an [`Only`].
/// [`cheapest`] gives one that its prices prove cheapest; any other can be built to be checked,
/// and [`verify_cheapest`] gives its reasons.
///
/// # Example
///
/// ```
/// use fastwsp::ground::assign::{Assignment, Only};
///
/// let a = Assignment::new(vec![0], 7, vec![0], vec![7], Only::Yes { order: vec![0] })?;
/// assert_eq!((a.side(), a.columns(), a.total(), a.only()), (1, &[0][..], 7, true));
/// assert_eq!((a.row_prices(), a.column_prices()), (&[0][..], &[7][..]));
/// assert_eq!((a.order(), a.second()), (Some(&[0][..]), None));
/// assert_eq!(a.bytes().len(), 91);
/// assert_eq!(Assignment::read(&a.bytes())?, a);
/// assert_eq!(a.digest(), "e2f35541fa04650a92c11ab3f5269d402745dee04efe75558a65ba61823eafc0");
/// assert!(Assignment::new(vec![2], 0, vec![0], vec![0], Only::Yes { order: vec![0] }).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Assignment {
    columns: Vec<u32>,
    total: i128,
    row_prices: Vec<i128>,
    column_prices: Vec<i128>,
    only: Only,
}

impl Assignment {
    /// An assignment as given. It tests structure only: whether the columns are a permutation,
    /// the cells allowed, the total their sum and the prices and the [`Only`] true is the
    /// checker's question. Any total is taken.
    ///
    /// Refused with `OutsideDomain`: more than [`MAX_SIDE`] rows; prices of rows or of columns,
    /// or the list inside `only`, not as long as `columns`; a column or a row not below the
    /// side; a price above [`MAX_PRICE`] or below `-MAX_PRICE`.
    pub fn new(
        columns: Vec<u32>,
        total: i128,
        row_prices: Vec<i128>,
        column_prices: Vec<i128>,
        only: Only,
    ) -> Result<Self, Error> {
        Self::build(columns, total, row_prices, column_prices, only, OP_COST)
    }

    fn build(
        columns: Vec<u32>,
        total: i128,
        row_prices: Vec<i128>,
        column_prices: Vec<i128>,
        only: Only,
        op: &'static str,
    ) -> Result<Self, Error> {
        let n = columns.len();
        if n > MAX_SIDE {
            return Err(refuse(
                op,
                format!("{n} rows are given, where a table has at most MAX_SIDE, {MAX_SIDE}"),
            ));
        }
        let (list, what) = match &only {
            Only::Yes { order } => (order, "the order"),
            Only::No { second } => (second, "the second assignment"),
        };
        for (len, name) in [
            (row_prices.len(), "the prices of the rows"),
            (column_prices.len(), "the prices of the columns"),
            (list.len(), what),
        ] {
            if len != n {
                return Err(refuse(
                    op,
                    format!("the length of {name} is {len}, not the number of rows, {n}"),
                ));
            }
        }
        for (values, name) in [(&columns, "a column"), (list, "an entry of the list")] {
            if let Some(&v) = values.iter().find(|&&v| v as usize >= n) {
                return Err(refuse(
                    op,
                    format!("{name}, {v}, is not below the side {n}"),
                ));
            }
        }
        if let Some(&p) = row_prices
            .iter()
            .chain(&column_prices)
            .find(|p| p.unsigned_abs() > MAX_PRICE as u128)
        {
            return Err(refuse(
                op,
                format!("the price {p} lies past MAX_PRICE, 2^112, in size"),
            ));
        }
        Ok(Self {
            columns,
            total,
            row_prices,
            column_prices,
            only,
        })
    }

    /// The number of rows, and of columns.
    pub fn side(&self) -> usize {
        self.columns.len()
    }

    /// The column of each row.
    pub fn columns(&self) -> &[u32] {
        &self.columns
    }

    /// The total, as given.
    pub fn total(&self) -> i128 {
        self.total
    }

    /// The price of each row.
    pub fn row_prices(&self) -> &[i128] {
        &self.row_prices
    }

    /// The price of each column.
    pub fn column_prices(&self) -> &[i128] {
        &self.column_prices
    }

    /// Whether it is the only cheapest assignment, as its [`Only`] says.
    pub fn only(&self) -> bool {
        matches!(self.only, Only::Yes { .. })
    }

    /// The order of the rows that shows it the only one; `Some` exactly when [`Assignment::only`].
    pub fn order(&self) -> Option<&[u32]> {
        match &self.only {
            Only::Yes { order } => Some(order),
            Only::No { .. } => None,
        }
    }

    /// The second assignment, its column for each row; `Some` exactly when not
    /// [`Assignment::only`].
    pub fn second(&self) -> Option<&[u32]> {
        match &self.only {
            Only::No { second } => Some(second),
            Only::Yes { .. } => None,
        }
    }

    /// The bytes: the line `assign-cheapest 1`, the side, each row's column, the total, each
    /// row's price and then each column's, one byte `01` for the only one or `00`, and the order
    /// or the second assignment; a count, a row and a column 8 bytes, a total and a price 16
    /// bytes, two's complement, every number little-endian. `43 + 48 n` bytes for side `n`.
    pub fn bytes(&self) -> Vec<u8> {
        let n = self.columns.len();
        let mut out = Vec::with_capacity(43 + 48 * n);
        out.extend_from_slice(CHEAPEST_HEADER.as_bytes());
        put(&mut out, n);
        for &j in &self.columns {
            put(&mut out, j as usize);
        }
        put_wide(&mut out, self.total);
        for &p in self.row_prices.iter().chain(&self.column_prices) {
            put_wide(&mut out, p);
        }
        let (flag, list) = match &self.only {
            Only::Yes { order } => (1u8, order),
            Only::No { second } => (0u8, second),
        };
        out.push(flag);
        for &v in list {
            put(&mut out, v as usize);
        }
        out
    }

    /// The SHA-256 of [`Assignment::bytes`], in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The assignment whose bytes these are. It reads structure, not truth: whether it is a
    /// cheapest assignment of some table is [`verify_cheapest`]'s question.
    ///
    /// Refused with `OutsideDomain`: bytes [`Assignment::bytes`] would not write, a side above
    /// [`MAX_SIDE`] or a length other than `43 + 48 n` included, and every refusal of
    /// [`Assignment::new`].
    pub fn read(bytes: &[u8]) -> Result<Assignment, Error> {
        Self::read_as(bytes, OP_READ_COST)
    }

    fn read_as(bytes: &[u8], op: &'static str) -> Result<Assignment, Error> {
        let mut f = Fields::open(bytes, CHEAPEST_HEADER, op)?;
        let n = f.u64("the side")?;
        if n > MAX_SIDE as u64 {
            return Err(refuse(
                op,
                format!("the side is {n}, where a table has at most MAX_SIDE, {MAX_SIDE}, rows"),
            ));
        }
        let n = n as usize;
        if f.rest.len() != 17 + 48 * n {
            return Err(refuse(
                op,
                format!(
                    "the bytes are {} long, where a side of {n} has {}",
                    CHEAPEST_HEADER.len() + 8 + f.rest.len(),
                    43 + 48 * n
                ),
            ));
        }
        let columns = (0..n)
            .map(|_| f.node("a column"))
            .collect::<Result<Vec<_>, _>>()?;
        let total = f.wide("the total")?;
        let mut prices = [Vec::with_capacity(n), Vec::with_capacity(n)];
        for list in &mut prices {
            for _ in 0..n {
                list.push(f.wide("a price")?);
            }
        }
        let flag = f.take::<1>("the mark of the only one")?[0];
        let list = (0..n)
            .map(|_| f.node("an entry of the list"))
            .collect::<Result<Vec<_>, _>>()?;
        f.close()?;
        let only = match flag {
            1 => Only::Yes { order: list },
            0 => Only::No { second: list },
            other => {
                return Err(refuse(
                    op,
                    format!("the mark of the only one is {other}, not 0 or 1"),
                ))
            }
        };
        let [row_prices, column_prices] = prices;
        Self::build(columns, total, row_prices, column_prices, only, op)
    }
}

/// The answer of [`cheapest`] (ASSIGN-COST): a cheapest assignment, or, where the allowed cells
/// cannot seat every row, a largest pairing of them with its cover.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Cheapest {
    /// A cheapest assignment, proved by its prices.
    Found(Assignment),
    /// The allowed cells cannot seat every row: a largest pairing of them and its cover, smaller
    /// than the side.
    Short(Matching),
}

impl Cheapest {
    /// The bytes: an assignment's own, or the line `assign-short 1` and then the pairing's.
    pub fn bytes(&self) -> Vec<u8> {
        match self {
            Cheapest::Found(a) => a.bytes(),
            Cheapest::Short(m) => {
                let mut out = SHORT_HEADER.as_bytes().to_vec();
                out.extend_from_slice(&m.bytes());
                out
            }
        }
    }

    /// The SHA-256 of [`Cheapest::bytes`], in lowercase hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The answer whose bytes these are, refused with `OutsideDomain` as [`Assignment::read`] and
    /// [`Matching::read`] refuse.
    pub fn read(bytes: &[u8]) -> Result<Cheapest, Error> {
        match bytes.strip_prefix(SHORT_HEADER.as_bytes()) {
            Some(rest) => Matching::read_as(rest, OP_READ_COST).map(Cheapest::Short),
            None => Assignment::read_as(bytes, OP_READ_COST).map(Cheapest::Found),
        }
    }
}

/// The bytes of an answer of [`cheapest`], [`Cheapest::bytes`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::assign::{cheapest, cheapest_bytes, cheapest_digest, cheapest_read};
///
/// let short = cheapest(1, &[None])?;
/// assert_eq!(cheapest_bytes(&short).len(), 73);
/// assert_eq!(cheapest_read(&cheapest_bytes(&short))?, short);
/// assert_eq!(
///     cheapest_digest(&short),
///     "d1ee18e78bf44f98e4d97637bf02767d6e943ddac3784adced958167cb0eeaa3"
/// );
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn cheapest_bytes(answer: &Cheapest) -> Vec<u8> {
    answer.bytes()
}

/// The answer whose bytes these are, [`Cheapest::read`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::assign::{cheapest, cheapest_bytes, cheapest_read};
///
/// let found = cheapest(1, &[Some(7)])?;
/// assert_eq!(cheapest_read(&cheapest_bytes(&found))?, found);
/// assert!(cheapest_read(b"").is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn cheapest_read(bytes: &[u8]) -> Result<Cheapest, Error> {
    Cheapest::read(bytes)
}

/// The SHA-256 of an answer's bytes, [`Cheapest::digest`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::assign::{cheapest, cheapest_digest};
///
/// assert_eq!(
///     cheapest_digest(&cheapest(1, &[Some(7)])?),
///     "e2f35541fa04650a92c11ab3f5269d402745dee04efe75558a65ba61823eafc0"
/// );
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn cheapest_digest(answer: &Cheapest) -> String {
    answer.digest()
}

fn add(a: i128, b: i128) -> Result<i128, Error> {
    a.checked_add(b)
        .ok_or(Error::Overflow { operation: OP_COST })
}

fn sub(a: i128, b: i128) -> Result<i128, Error> {
    a.checked_sub(b)
        .ok_or(Error::Overflow { operation: OP_COST })
}

/// A table of costs as the search reads it: each allowed cost less the least, so that every
/// cost it works on lies in `0..=hi - lo`.
struct Table<'a> {
    n: usize,
    costs: &'a [Option<i128>],
    lo: i128,
}

impl Table<'_> {
    fn cell(&self, i: usize, j: usize) -> Option<i128> {
        self.costs[i * self.n + j].map(|c| c - self.lo)
    }

    /// A cheapest assignment by shortest paths, one row at a time, over costs less a row's and a
    /// column's potential, which the potentials keep at zero or more; with the potentials of the
    /// rows. A forbidden cell is never read as a number. Every potential lies within
    /// `±(n + 1)(hi - lo)`, below `2^112` in size.
    fn search(&self) -> Result<(Vec<u32>, Vec<i128>), Error> {
        let n = self.n;
        let far = i128::MAX;
        let (mut u, mut v, mut minv) = (vec![0i128; n + 1], vec![0i128; n + 1], vec![far; n + 1]);
        let (mut holder, mut way, mut used) =
            (vec![0u32; n + 1], vec![0u32; n + 1], vec![false; n + 1]);
        for i in 1..=n {
            holder[0] = i as u32;
            let mut j0 = 0usize;
            minv.fill(far);
            used.fill(false);
            loop {
                used[j0] = true;
                let i0 = holder[j0] as usize;
                let (mut delta, mut j1) = (far, 0usize);
                for j in 1..=n {
                    if used[j] {
                        continue;
                    }
                    if let Some(c) = self.cell(i0 - 1, j - 1) {
                        let reduced = sub(sub(c, u[i0])?, v[j])?;
                        if reduced < minv[j] {
                            minv[j] = reduced;
                            way[j] = j0 as u32;
                        }
                    }
                    if minv[j] < delta {
                        (delta, j1) = (minv[j], j);
                    }
                }
                if delta == far {
                    return Err(refuse(OP_COST, "no free column is reached"));
                }
                for j in 0..=n {
                    if used[j] {
                        let r = holder[j] as usize;
                        u[r] = add(u[r], delta)?;
                        v[j] = sub(v[j], delta)?;
                    } else if minv[j] != far {
                        minv[j] = sub(minv[j], delta)?;
                    }
                }
                j0 = j1;
                if holder[j0] == 0 {
                    break;
                }
            }
            while j0 != 0 {
                let j1 = way[j0] as usize;
                holder[j0] = holder[j1];
                j0 = j1;
            }
        }
        let mut columns = vec![0u32; n];
        for j in 1..=n {
            columns[holder[j] as usize - 1] = (j - 1) as u32;
        }
        u.remove(0);
        Ok((columns, u))
    }

    /// The greatest prices of the rows with none above zero that the cheapest assignment
    /// `columns` allows: row `i`'s price is the least total of `cost(i, columns[k]) - cost(k,
    /// columns[k])` along a path of rows ending at `i`, or 0 if that is less. Found by shortest
    /// paths over those differences made non-negative by `potential`, the search's own prices.
    fn greatest(&self, columns: &[u32], potential: &[i128]) -> Result<Vec<i128>, Error> {
        let n = self.n;
        let top = potential.iter().copied().max().unwrap_or(0);
        let mut dist = Vec::with_capacity(n);
        for &p in potential {
            dist.push(sub(top, p)?);
        }
        let mut done = vec![false; n];
        for _ in 0..n {
            let Some(k) = (0..n).filter(|&k| !done[k]).min_by_key(|&k| (dist[k], k)) else {
                break;
            };
            done[k] = true;
            let j = columns[k] as usize;
            let own = self.cell(k, j).unwrap_or(0);
            for i in 0..n {
                if done[i] {
                    continue;
                }
                if let Some(c) = self.cell(i, j) {
                    let step = sub(add(sub(c, own)?, potential[k])?, potential[i])?;
                    let through = add(dist[k], step)?;
                    if through < dist[i] {
                        dist[i] = through;
                    }
                }
            }
        }
        let mut prices = Vec::with_capacity(n);
        for i in 0..n {
            prices.push(add(sub(dist[i], top)?, potential[i])?);
        }
        Ok(prices)
    }
}

/// The prices of a table, read to tell a tight cell: one whose row's and column's prices sum to
/// its cost.
struct Tight<'a> {
    n: usize,
    costs: &'a [Option<i128>],
    rows: &'a [i128],
    columns: &'a [i128],
}

impl Tight<'_> {
    fn tight(&self, i: usize, j: usize) -> bool {
        match self.costs[i * self.n + j] {
            Some(c) => self.rows[i].checked_add(self.columns[j]) == Some(c),
            None => false,
        }
    }

    /// The assignment `s` made the least in order among the cheapest that agree with it on the
    /// rows before `from`: each row in turn takes the least column it can while the rows before
    /// it keep theirs, by turning a cycle of tight cells among the rows not yet fixed.
    fn least(&self, s: &mut [u32], from: usize) {
        let n = self.n;
        let mut holder = vec![0u32; n];
        for (i, &j) in s.iter().enumerate() {
            holder[j as usize] = i as u32;
        }
        let (mut seen, mut parent, mut queue) =
            (vec![false; n], vec![0u32; n], Vec::with_capacity(n));
        for i in from..n {
            let own = s[i] as usize;
            let lower = |c: usize| holder[c] as usize > i && self.tight(i, c);
            if (0..own).any(lower) {
                self.reach(s, i, i, &mut seen, &mut parent, &mut queue);
                if let Some(c) = (0..own).find(|&c| lower(c) && seen[holder[c] as usize]) {
                    let k = holder[c] as usize;
                    turn(s, &mut holder, &parent, i, k);
                }
            }
        }
    }

    /// Marks in `seen` the rows from `low` on that row `i` reaches along arcs, an arc from row
    /// `x` to row `y` when `y` can take the column of `x` on a tight cell, with each row's parent.
    fn reach(
        &self,
        s: &[u32],
        i: usize,
        low: usize,
        seen: &mut [bool],
        parent: &mut [u32],
        queue: &mut Vec<u32>,
    ) {
        seen.fill(false);
        seen[i] = true;
        queue.clear();
        queue.push(i as u32);
        let mut head = 0;
        while head < queue.len() {
            let x = queue[head] as usize;
            head += 1;
            for y in low..self.n {
                if !seen[y] && self.tight(y, s[x] as usize) {
                    seen[y] = true;
                    parent[y] = x as u32;
                    queue.push(y as u32);
                }
            }
        }
    }

    /// The only one, or a second: the least order of the rows in which every row whose column
    /// another row can take on a tight cell comes before it; where none is whole, the least in
    /// order of the cheapest assignments other than `s`.
    fn only(&self, s: &[u32]) -> Only {
        let n = self.n;
        let mut into = vec![0u32; n];
        for (k, &j) in s.iter().enumerate() {
            for (i, d) in into.iter_mut().enumerate() {
                if i != k && self.tight(i, j as usize) {
                    *d += 1;
                }
            }
        }
        let mut ready: BinaryHeap<Reverse<u32>> = (0..n as u32)
            .filter(|&i| into[i as usize] == 0)
            .map(Reverse)
            .collect();
        let mut order = Vec::with_capacity(n);
        while let Some(Reverse(k)) = ready.pop() {
            order.push(k);
            for (i, d) in into.iter_mut().enumerate() {
                if i != k as usize && *d > 0 && self.tight(i, s[k as usize] as usize) {
                    *d -= 1;
                    if *d == 0 {
                        ready.push(Reverse(i as u32));
                    }
                }
            }
        }
        if order.len() == n {
            return Only::Yes { order };
        }
        drop(order);
        Only::No {
            second: self.second(s),
        }
    }

    /// The least in order of the cheapest assignments other than `s`, which is the least: the
    /// greatest row `p` on a cycle of arcs among the rows from `p` on takes the least column it
    /// can there other than its own, and the rows after it the least they can.
    fn second(&self, s: &[u32]) -> Vec<u32> {
        let n = self.n;
        let mut t = s.to_vec();
        let mut holder = vec![0u32; n];
        for (i, &j) in t.iter().enumerate() {
            holder[j as usize] = i as u32;
        }
        let (mut seen, mut parent, mut queue) =
            (vec![false; n], vec![0u32; n], Vec::with_capacity(n));
        for p in (0..n).rev() {
            let into = |c: usize| holder[c] as usize > p && self.tight(p, c);
            if !(0..n).any(into) {
                continue;
            }
            self.reach(&t, p, p, &mut seen, &mut parent, &mut queue);
            if let Some(c) = (0..n).find(|&c| into(c) && seen[holder[c] as usize]) {
                let k = holder[c] as usize;
                turn(&mut t, &mut holder, &parent, p, k);
                drop((seen, parent, queue, holder));
                self.least(&mut t, p + 1);
                return t;
            }
        }
        t
    }
}

/// Turns the cycle that leaves row `i` along the arcs of `parent` to row `k` and comes back to
/// `i`: each row on the path takes the column of the row before it, and `i` takes `k`'s.
fn turn(s: &mut [u32], holder: &mut [u32], parent: &[u32], i: usize, k: usize) {
    let last = s[k];
    let mut y = k;
    while y != i {
        let x = parent[y] as usize;
        s[y] = s[x];
        holder[s[y] as usize] = y as u32;
        y = x;
    }
    s[i] = last;
    holder[last as usize] = i as u32;
}

/// A cheapest one-to-one assignment of the rows of a square table to its columns, with its
/// prices, and whether it is the only one (ASSIGN-COST). `costs` holds the table row by row, the
/// cell of row `i` and column `j` at `i * side + j`, `None` where row `i` may not take column
/// `j`; a forbidden cell takes part in no sum.
///
/// The answer is [`Cheapest::Found`] with an [`Assignment`]: of the cheapest, the least in order
/// of the rows' columns; prices whose row's and column's sum to at most every allowed cost and
/// to exactly every chosen one, every row's as high as it can be while none is above zero, so
/// the same whichever cheapest assignment they are read from; and [`Only::Yes`] with the least
/// order that shows no other is as cheap, or [`Only::No`] with the least in order of the others.
/// Where the allowed cells cannot seat every row it is [`Cheapest::Short`], a largest pairing
/// of the allowed cells with its cover, as [`matching`] gives it.
///
/// The work is a constant times `side^3` steps of 128-bit addition and comparison; memory
/// beyond the input and the answer is at most `256 side + 512` bytes where no cell is
/// forbidden, and with a forbidden cell `8 a` bytes more for the `a` allowed cells and what
/// [`matching`] holds for them.
///
/// Refused, in this order: with `OutsideDomain`, a side above [`MAX_SIDE`], and a table that is
/// not `side * side` cells; with `Overflow`, an allowed cost above [`MAX_COST`] or below
/// `-MAX_COST`. Within those bounds no sum leaves 128 bits.
///
/// # Example
///
/// ```
/// use fastwsp::ground::assign::{cheapest, verify_cheapest, Cheapest};
///
/// let costs = [Some(4), Some(1), Some(3), Some(2), Some(0), Some(5), Some(3), Some(2), Some(2)];
/// let answer = cheapest(3, &costs)?;
/// let Cheapest::Found(a) = &answer else { unreachable!() };
/// assert_eq!((a.columns(), a.total(), a.only()), (&[1, 0, 2][..], 5, true));
/// assert_eq!((a.row_prices(), a.column_prices()), (&[0, -1, 0][..], &[3, 1, 2][..]));
/// assert!(verify_cheapest(3, &costs, &answer)?.is_empty());
/// assert!(matches!(cheapest(1, &[None])?, Cheapest::Short(_)));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn cheapest(side: usize, costs: &[Option<i128>]) -> Result<Cheapest, Error> {
    if side > MAX_SIDE {
        return Err(refuse(
            OP_COST,
            format!("the side is {side}, where a table has at most MAX_SIDE, {MAX_SIDE}, rows"),
        ));
    }
    if costs.len() != side * side {
        return Err(refuse(
            OP_COST,
            format!(
                "the table has {}, where a side of {side} has {}",
                amount(costs.len(), "cell"),
                side * side
            ),
        ));
    }
    if costs
        .iter()
        .flatten()
        .any(|c| c.unsigned_abs() > MAX_COST as u128)
    {
        return Err(Error::Overflow { operation: OP_COST });
    }
    let allowed = costs.iter().filter(|c| c.is_some()).count();
    if allowed < costs.len() {
        let mut cells = Vec::with_capacity(allowed);
        for (k, c) in costs.iter().enumerate() {
            if c.is_some() {
                cells.push(((k / side) as u32, (k % side) as u32));
            }
        }
        let m = matching(side, side, &cells)?;
        if m.size() < side {
            return Ok(Cheapest::Short(m));
        }
    }
    let lo = costs.iter().flatten().copied().min().unwrap_or(0);
    let table = Table { n: side, costs, lo };
    let (mut columns, potential) = table.search()?;
    let row_prices = table.greatest(&columns, &potential)?;
    drop(potential);
    let mut column_prices = vec![0i128; side];
    let mut total = 0i128;
    for (i, &j) in columns.iter().enumerate() {
        let c = costs[i * side + j as usize].unwrap_or(0);
        column_prices[j as usize] = sub(c, row_prices[i])?;
        total = add(total, c)?;
    }
    let tight = Tight {
        n: side,
        costs,
        rows: &row_prices,
        columns: &column_prices,
    };
    tight.least(&mut columns, 0);
    let only = tight.only(&columns);
    Ok(Cheapest::Found(Assignment {
        columns,
        total,
        row_prices,
        column_prices,
        only,
    }))
}

/// The reasons `answer` is not a cheapest assignment of the table proved by its prices, or not a
/// largest pairing of its allowed cells that cannot seat every row, checked against the table
/// alone; empty when it holds. It tests membership before any sum: the side, every chosen cell
/// allowed and no column twice, every row once in an order; then, in one pass over the cells,
/// that the prices sum to at most every allowed cost and to exactly every chosen one, that every
/// tight cell off the assignment has its column's row first in the order, and the total. A
/// second assignment must use each column once, differ, and lie on allowed tight cells. A
/// shortfall must have the side twice, pairs on allowed cells with no column twice, a cover of
/// every allowed cell as large as the pairing and smaller than the side. It calls nothing of
/// [`cheapest`], holding at most `8 side` bytes: two lists of 4 bytes a row for an assignment,
/// the second marked in the list of the order it does not have, or one byte a row for a
/// shortfall; no sum overflows.
///
/// Refused as [`cheapest`] refuses a table.
///
/// # Example
///
/// ```
/// use fastwsp::ground::assign::{cheapest, verify_cheapest, Assignment, Cheapest, Only};
///
/// let costs = [Some(1), Some(2), Some(2), Some(3)];
/// assert!(verify_cheapest(2, &costs, &cheapest(2, &costs)?)?.is_empty());
/// let wrong = Assignment::new(vec![0, 1], 4, vec![0, 0], vec![1, 3], Only::Yes { order: vec![0, 1] })?;
/// assert!(!verify_cheapest(2, &costs, &Cheapest::Found(wrong))?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_cheapest(
    side: usize,
    costs: &[Option<i128>],
    answer: &Cheapest,
) -> Result<Vec<String>, Error> {
    let op = "a cheapest assignment";
    let outside = |reason: String| Error::OutsideDomain {
        operation: op,
        reason,
    };
    if side > 1 << 10 {
        return Err(outside(format!("a side of {side} passes 2^10")));
    }
    if costs.len() != side * side {
        let (n, want) = (costs.len(), side * side);
        let cells = format!("the number of cells is {n}, where a side of {side} takes {want}");
        return Err(outside(cells));
    }
    if costs.iter().flatten().any(|c| c.unsigned_abs() > 1 << 100) {
        return Err(Error::Overflow { operation: op });
    }
    let cost = |i: usize, j: u32| costs[i * side + j as usize];
    let mut reasons = Vec::new();
    let a = match answer {
        Cheapest::Found(a) => a,
        Cheapest::Short(m) => {
            let (l, r) = (m.left, m.right);
            if (l, r) != (side, side) {
                return Ok(vec![format!("the shortfall's sides are {l} and {r}")]);
            }
            let mut marks = vec![0u8; side];
            for &(i, j) in &m.pairs {
                if cost(i as usize, j).is_none() {
                    reasons.push(format!("the shortfall's cell ({i}, {j}) is forbidden"));
                }
                if marks[j as usize] & 1 == 1 {
                    reasons.push(format!("column {j} is in two pairs"));
                }
                marks[j as usize] |= 1;
            }
            for (list, bit) in [(&m.cover_left, 2), (&m.cover_right, 4)] {
                list.iter().for_each(|&v| marks[v as usize] |= bit);
            }
            let open = |&k: &usize| marks[k / side] & 2 == 0 && marks[k % side] & 4 == 0;
            if let Some(k) = (0..side * side).filter(|&k| costs[k].is_some()).find(open) {
                let cell = (k / side, k % side);
                reasons.push(format!("the cover misses the cell {cell:?}"));
            }
            let (k, cover) = (m.pairs.len(), m.cover_left.len() + m.cover_right.len());
            if k != cover {
                reasons.push(format!("the pairing's size is {k} and the cover's {cover}"));
            }
            if cover >= side {
                reasons.push(format!("a cover of {cover} is not below the side"));
            }
            return Ok(reasons);
        }
    };
    if a.columns.len() != side {
        let rows = format!("the number of rows of the answer is {}", a.columns.len());
        return Ok(vec![format!("{rows}, not {side}")]);
    }
    let none = u32::MAX;
    let (mut holder, mut place) = (vec![none; side], vec![none; side]);
    for (i, &j) in a.columns.iter().enumerate() {
        if cost(i, j).is_none() {
            reasons.push(format!("row {i}'s column {j} is forbidden"));
        }
        if std::mem::replace(&mut holder[j as usize], i as u32) != none {
            reasons.push(format!("column {j} is chosen twice"));
        }
    }
    if let Only::Yes { order } = &a.only {
        for (t, &i) in order.iter().enumerate() {
            if std::mem::replace(&mut place[i as usize], t as u32) != none {
                reasons.push(format!("row {i} is twice in the order"));
            }
        }
    }
    if !reasons.is_empty() {
        return Ok(reasons);
    }
    let (mut over, mut slack, mut late, mut total) = (None, None, None, 0i128);
    for i in 0..side {
        for j in 0..side as u32 {
            let Some(c) = cost(i, j) else { continue };
            let sum = a.row_prices[i] + a.column_prices[j as usize];
            let chosen = a.columns[i] == j;
            if sum > c {
                over = over.or(Some((i, j)));
            } else if chosen && sum < c {
                slack = slack.or(Some((i, j)));
            }
            if chosen {
                total += c;
            } else if sum == c && place[holder[j as usize] as usize] > place[i] {
                late = late.or(Some((i, j)));
            }
        }
    }
    for (cell, what) in [
        (over, "the prices sum past the cost"),
        (slack, "chosen, the prices sum below the cost"),
        (late, "tight, its column's row is later in the order"),
    ] {
        if let Some(cell) = cell {
            reasons.push(format!("the cell {cell:?}: {what}"));
        }
    }
    if total != a.total {
        reasons.push(format!("the chosen costs sum to {total}, not {}", a.total));
    }
    if let Only::No { second } = &a.only {
        for (i, &j) in second.iter().enumerate() {
            if std::mem::replace(&mut place[j as usize], i as u32) != none {
                reasons.push(format!("the second takes column {j} twice"));
            }
            let tight = |c: i128| a.row_prices[i] + a.column_prices[j as usize] == c;
            if !cost(i, j).is_some_and(tight) {
                reasons.push(format!("the second's ({i}, {j}) is not tight"));
            }
        }
        if *second == a.columns {
            reasons.push("the second is the first".into());
        }
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: i128 = 1 << 100;

    fn rel(text: &str) -> Vec<(u32, u32)> {
        text.split_whitespace()
            .map(|p| {
                let (a, b) = p
                    .trim_matches(|c| c == '(' || c == ')')
                    .split_once(',')
                    .unwrap();
                (a.parse().unwrap(), b.parse().unwrap())
            })
            .collect()
    }

    fn table(text: &str) -> (usize, Vec<Option<i128>>) {
        let rows: Vec<Vec<Option<i128>>> = text
            .split('/')
            .map(|row| {
                row.split_whitespace()
                    .map(|c| match c {
                        "x" => None,
                        "X" => Some(X),
                        "-X" => Some(-X),
                        n => Some(n.parse().unwrap()),
                    })
                    .collect()
            })
            .collect();
        (rows.len(), rows.concat())
    }

    fn found(answer: &Cheapest) -> &Assignment {
        match answer {
            Cheapest::Found(a) => a,
            Cheapest::Short(m) => panic!("short: {m:?}"),
        }
    }

    fn short(answer: &Cheapest) -> &Matching {
        match answer {
            Cheapest::Short(m) => m,
            Cheapest::Found(a) => panic!("found: {a:?}"),
        }
    }

    fn name(e: Error) -> &'static str {
        e.name()
    }

    #[test]
    fn the_pairing_examples_hold_to_the_byte() {
        // (left, right, pairs, size, cover_left, cover_right, bytes and digest where given)
        type Case<'a> = (
            usize,
            usize,
            &'a str,
            usize,
            &'a [u32],
            &'a [u32],
            Option<(usize, &'a str)>,
        );
        let cases: &[Case] = &[
            (3, 3, "(0,0) (0,1) (1,0) (2,0)", 2, &[0], &[0], None),
            (
                0,
                0,
                "",
                0,
                &[],
                &[],
                Some((
                    58,
                    "0e7c8693d6127af5975a7aeaea21b573686fcab8bc797c6808aa5524ecf47210",
                )),
            ),
            (
                2,
                2,
                "",
                0,
                &[],
                &[],
                Some((
                    58,
                    "85c7c736d36bb434beaaa31b0b297b94e08d70f05cb11627aa357cfc6659bf69",
                )),
            ),
            (
                1,
                1,
                "(0,0)",
                1,
                &[0],
                &[],
                Some((
                    82,
                    "9a28d9077b592ca83b0df749b5f9bb0830ad52f75c076e67695bbe4f986fc4a4",
                )),
            ),
            (
                3,
                3,
                "(0,0) (0,1) (0,2) (1,0) (1,1) (1,2) (2,0) (2,1) (2,2)",
                3,
                &[0, 1, 2],
                &[],
                None,
            ),
            (3, 2, "(0,0) (1,0) (1,1) (2,1)", 2, &[], &[0, 1], None),
            (
                1,
                1,
                "(0,0) (0,0)",
                1,
                &[0],
                &[],
                Some((
                    82,
                    "9a28d9077b592ca83b0df749b5f9bb0830ad52f75c076e67695bbe4f986fc4a4",
                )),
            ),
            (2, 3, "(0,2) (1,2)", 1, &[], &[2], None),
            (
                4,
                4,
                "(0,0) (1,0) (1,1) (2,1) (2,2) (3,2) (3,3)",
                4,
                &[0, 1, 2, 3],
                &[],
                Some((
                    154,
                    "484f2b56e2ccfa1d2bae81edffea2c592f577d38c3b9d872fccba308744cd762",
                )),
            ),
            (
                3,
                3,
                "(0,0) (1,1) (2,2)",
                3,
                &[0, 1, 2],
                &[],
                Some((
                    130,
                    "7f1d62c6b8dcdab80d922d69bbc9a1e99fdfa34e003630c6d47dc0c8f51f2d78",
                )),
            ),
            (
                4,
                4,
                "(0,1) (1,0) (1,1) (2,1) (2,3) (3,2) (3,3)",
                4,
                &[0, 1, 2, 3],
                &[],
                Some((
                    154,
                    "a49a044a6cd7153ee97fd51c0b02a4b2f0f5cb4f69f947c5b79523e4d93e6dd4",
                )),
            ),
            (2, 1, "(0,0) (1,0)", 1, &[], &[0], None),
            (1, 2, "(0,0) (0,1)", 1, &[0], &[], None),
            (
                4,
                4,
                "(0,0) (0,1) (1,1) (1,2) (2,2) (2,3) (3,0)",
                4,
                &[0, 1, 2, 3],
                &[],
                Some((
                    154,
                    "bc3f9f97bcdea1ea96453474bb50057ff3b89509c7c1e23640eb786ec7c151e4",
                )),
            ),
        ];
        for &(l, r, text, size, cl, cr, bytes) in cases {
            let pairs = rel(text);
            let m = matching(l, r, &pairs).unwrap();
            assert_eq!(
                (m.size(), m.cover_left(), m.cover_right()),
                (size, cl, cr),
                "{text}"
            );
            assert_eq!(
                verify_matching(l, r, &pairs, &m).unwrap(),
                Vec::<String>::new()
            );
            assert_eq!(Matching::read(&m.bytes()).unwrap(), m);
            if let Some((len, digest)) = bytes {
                assert_eq!(
                    (m.bytes().len(), m.digest().as_str()),
                    (len, digest),
                    "{text}"
                );
            }
        }
        // M9, M11 and the chain: the only largest pairing.
        assert_eq!(
            matching(4, 4, &rel("(0,0) (1,0) (1,1) (2,1) (2,2) (3,2) (3,3)"))
                .unwrap()
                .pairs(),
            &rel("(0,0) (1,1) (2,2) (3,3)")[..]
        );
        assert_eq!(
            matching(4, 4, &rel("(0,1) (1,0) (1,1) (2,1) (2,3) (3,2) (3,3)"))
                .unwrap()
                .pairs(),
            &rel("(0,1) (1,0) (2,3) (3,2)")[..]
        );
        assert_eq!(
            matching(4, 4, &rel("(0,0) (0,1) (1,1) (1,2) (2,2) (2,3) (3,0)"))
                .unwrap()
                .pairs(),
            &rel("(0,1) (1,2) (2,3) (3,0)")[..]
        );
    }

    #[test]
    fn the_matching_vector_is_whole_in_hex() {
        let m = Matching::new(1, 1, vec![(0, 0)], vec![0], vec![]).unwrap();
        let hex_bytes: String = m.bytes().iter().map(|b| format!("{b:02x}")).collect();
        let (one, zero) = ("0100000000000000", "0000000000000000");
        let want = [
            "61737369676e2d6d61746368696e6720310a",
            one,
            one,
            one,
            zero,
            zero,
            one,
            zero,
            zero,
        ];
        assert_eq!(hex_bytes, want.concat());
    }

    #[test]
    fn the_refusals_of_a_pairing_come_in_order() {
        let e = matching(MAX_NODES + 1, 0, &[]).unwrap_err();
        assert_eq!(name(e), "OutsideDomain");
        assert!(matching(0, MAX_NODES + 1, &[]).is_err());
        assert!(matching(usize::MAX, 0, &[(0, 0)]).is_err());
        let many = vec![(0u32, 0u32); MAX_PAIRS + 1];
        let e = matching(1, 1, &many).unwrap_err();
        assert!(e.to_string().contains("MAX_PAIRS"), "{e}");
        // refusal 1 before refusal 2 before refusal 3
        assert!(matching(MAX_NODES + 1, 1, &many)
            .unwrap_err()
            .to_string()
            .contains("MAX_NODES"));
        let mut bad = vec![(0u32, 5u32); MAX_PAIRS + 1];
        bad[0] = (9, 9);
        assert!(matching(1, 1, &bad)
            .unwrap_err()
            .to_string()
            .contains("MAX_PAIRS"));
        for pairs in [vec![(0, 1)], vec![(u32::MAX, 0)], vec![(0, u32::MAX)]] {
            assert_eq!(name(matching(1, 1, &pairs).unwrap_err()), "OutsideDomain");
        }
        assert!(matching(0, 3, &[(0, 0)]).is_err());
        for e in [
            verify_matching(MAX_NODES + 1, 0, &[], &matching(0, 0, &[]).unwrap()).unwrap_err(),
            verify_matching(1, 1, &many, &matching(1, 1, &[]).unwrap()).unwrap_err(),
            verify_matching(1, 1, &[(0, 1)], &matching(1, 1, &[]).unwrap()).unwrap_err(),
        ] {
            assert_eq!(name(e), "OutsideDomain");
        }
    }

    #[test]
    fn the_ends_of_a_pairing() {
        for (l, r) in [(MAX_NODES, 0), (0, MAX_NODES)] {
            let m = matching(l, r, &[]).unwrap();
            assert_eq!(
                (m.size(), m.cover_left().len(), m.cover_right().len()),
                (0, 0, 0)
            );
        }
        let all = vec![(0u32, 0u32); MAX_PAIRS];
        let m = matching(1, 1, &all).unwrap();
        assert_eq!((m.pairs(), m.cover_left()), (&[(0, 0)][..], &[0][..]));
        assert!(verify_matching(1, 1, &all, &m).unwrap().is_empty());
        // The largest relation: every node of both sides, one pair each.
        if cfg!(debug_assertions) {
            return;
        }
        let diagonal: Vec<(u32, u32)> = (0..MAX_NODES as u32).map(|i| (i, i)).collect();
        let m = matching(MAX_NODES, MAX_NODES, &diagonal).unwrap();
        assert_eq!((m.size(), m.cover_left().len()), (MAX_NODES, MAX_NODES));
        assert!(verify_matching(MAX_NODES, MAX_NODES, &diagonal, &m)
            .unwrap()
            .is_empty());
    }

    #[test]
    fn one_path_through_every_node_keeps_its_own_stack() {
        // The pairs (i, i), (i, i + 1) and (n - 1, 0): pairing each left node with its least free
        // right node leaves one augmenting path through all 2n nodes.
        let n: u32 = if cfg!(debug_assertions) {
            1 << 12
        } else {
            1 << 19
        };
        let mut pairs = Vec::new();
        for i in 0..n - 1 {
            pairs.push((i, i));
            pairs.push((i, i + 1));
        }
        pairs.push((n - 1, 0));
        let m = matching(n as usize, n as usize, &pairs).unwrap();
        assert_eq!(m.size(), n as usize);
        assert_eq!(m.cover_left().len(), n as usize);
        assert!(m.cover_right().is_empty());
        let want: Vec<(u32, u32)> = (0..n - 1).map(|i| (i, i + 1)).chain([(n - 1, 0)]).collect();
        assert_eq!(m.pairs(), &want[..]);
        assert!(verify_matching(n as usize, n as usize, &pairs, &m)
            .unwrap()
            .is_empty());
    }

    /// Every pairing of a small relation tried: the size of the largest.
    fn largest(left: usize, pairs: &[(u32, u32)]) -> usize {
        fn go(a: usize, left: usize, pairs: &[(u32, u32)], used: u32) -> usize {
            if a == left {
                return 0;
            }
            let mut best = go(a + 1, left, pairs, used);
            for &(x, y) in pairs {
                if x as usize == a && used >> y & 1 == 0 {
                    best = best.max(1 + go(a + 1, left, pairs, used | 1 << y));
                }
            }
            best
        }
        go(0, left, pairs, 0)
    }

    #[test]
    fn every_small_relation_has_a_largest_pairing_and_the_fixed_cover() {
        for l in 0..=3usize {
            for r in 0..=3usize {
                let cells: Vec<(u32, u32)> = (0..l as u32)
                    .flat_map(|a| (0..r as u32).map(move |b| (a, b)))
                    .collect();
                for mask in 0u32..1 << cells.len() {
                    let pairs: Vec<(u32, u32)> = (0..cells.len())
                        .filter(|k| mask >> k & 1 == 1)
                        .map(|k| cells[k])
                        .collect();
                    let m = matching(l, r, &pairs).unwrap();
                    assert_eq!(m.size(), largest(l, &pairs), "{pairs:?}");
                    assert!(verify_matching(l, r, &pairs, &m).unwrap().is_empty());
                    // M4: the cover's left nodes are those some smallest cover holds; its right
                    // nodes those every smallest cover holds.
                    let mut some_left = 0u32;
                    let mut every_right = (1u32 << r) - 1;
                    for set in 0u32..1 << l {
                        let mut right = 0u32;
                        for &(a, b) in &pairs {
                            if set >> a & 1 == 0 {
                                right |= 1 << b;
                            }
                        }
                        if (set.count_ones() + right.count_ones()) as usize == m.size() {
                            some_left |= set;
                            every_right &= right;
                        }
                    }
                    let cl: Vec<u32> = (0..l as u32).filter(|a| some_left >> a & 1 == 1).collect();
                    let cr: Vec<u32> = (0..r as u32)
                        .filter(|b| every_right >> b & 1 == 1)
                        .collect();
                    assert_eq!(
                        (m.cover_left(), m.cover_right()),
                        (&cl[..], &cr[..]),
                        "{pairs:?}"
                    );
                    // M5: order and repeats change nothing; M7: the sides exchanged keep the size.
                    let mut again: Vec<(u32, u32)> = pairs.iter().rev().copied().collect();
                    again.extend_from_slice(&pairs);
                    assert_eq!(matching(l, r, &again).unwrap(), m);
                    let swapped: Vec<(u32, u32)> = pairs.iter().map(|&(a, b)| (b, a)).collect();
                    assert_eq!(matching(r, l, &swapped).unwrap().size(), m.size());
                }
            }
        }
    }

    #[test]
    fn a_pair_added_raises_the_size_by_at_most_one() {
        let base = rel("(0,0) (1,0) (2,1)");
        let before = matching(3, 3, &base).unwrap().size();
        for a in 0..3u32 {
            for b in 0..3u32 {
                let mut more = base.clone();
                more.push((a, b));
                let after = matching(3, 3, &more).unwrap().size();
                assert!(after == before || after == before + 1);
            }
        }
    }

    #[test]
    fn the_checker_of_a_pairing_refuses_each_forgery() {
        let pairs = rel("(0,0) (0,1) (1,0) (2,0)");
        let good = matching(3, 3, &pairs).unwrap();
        let reject = |m: Matching| {
            assert!(
                !verify_matching(3, 3, &pairs, &m).unwrap().is_empty(),
                "{m:?}"
            )
        };
        reject(Matching::new(3, 3, vec![(0, 2), (1, 0)], vec![0], vec![0]).unwrap()); // not of the input
        reject(Matching::new(3, 3, vec![(1, 0), (2, 0)], vec![0], vec![0]).unwrap()); // one right node twice
        reject(Matching::new(3, 3, vec![(0, 1), (1, 0)], vec![], vec![0]).unwrap()); // a node taken out
        reject(Matching::new(3, 3, vec![(0, 1), (1, 0)], vec![0, 1], vec![0]).unwrap()); // a node added
        reject(Matching::new(3, 3, vec![(0, 1)], vec![0], vec![0]).unwrap()); // a pair taken out
        assert_eq!(
            verify_matching(
                3,
                3,
                &pairs,
                &Matching::new(3, 4, vec![], vec![], vec![]).unwrap()
            )
            .unwrap()
            .len(),
            1
        );
        assert_eq!(verify_matching(4, 3, &pairs, &good).unwrap().len(), 1);
        // the answer of one input given for another
        assert!(!verify_matching(3, 3, &rel("(0,0) (1,1) (2,2)"), &good)
            .unwrap()
            .is_empty());
        // controls: another largest pairing with the same cover passes
        let other = Matching::new(3, 3, vec![(0, 1), (2, 0)], vec![0], vec![0]).unwrap();
        assert!(verify_matching(3, 3, &pairs, &other).unwrap().is_empty());
        // another smallest cover with the same pairing: {0 left, 0 right} is the only one here,
        // so take M5's: every left node, or every right node.
        let full = rel("(0,0) (0,1) (1,0) (1,1)");
        let m = matching(2, 2, &full).unwrap();
        let by_right = Matching::new(2, 2, m.pairs().to_vec(), vec![], vec![0, 1]).unwrap();
        assert!(verify_matching(2, 2, &full, &by_right).unwrap().is_empty());
    }

    #[test]
    fn a_pairing_is_built_and_read_by_its_structure() {
        for (l, r, pairs, cl, cr) in [
            (MAX_NODES + 1, 0, vec![], vec![], vec![]),
            (2, 2, vec![(1, 0), (0, 1)], vec![], vec![]),
            (2, 2, vec![(0, 0), (0, 1)], vec![], vec![]),
            (2, 2, vec![(0, 2)], vec![], vec![]),
            (2, 2, vec![], vec![0, 0], vec![]),
            (2, 2, vec![], vec![], vec![1, 0]),
            (2, 2, vec![], vec![2], vec![]),
            (2, 2, vec![], vec![], vec![2]),
        ] {
            assert_eq!(
                name(Matching::new(l, r, pairs, cl, cr).unwrap_err()),
                "OutsideDomain"
            );
        }
        assert!(Matching::new(MAX_NODES, MAX_NODES, vec![], vec![], vec![]).is_ok());
        let m = matching(3, 2, &rel("(0,0) (1,0) (1,1) (2,1)")).unwrap();
        assert_eq!((m.left(), m.right(), m.size()), (3, 2, 2));
        let b = m.bytes();
        assert_eq!(b.len(), 58 + 16 * 2 + 8 * 2);
        let refuse_read = |bytes: &[u8]| {
            let e = Matching::read(bytes).unwrap_err();
            assert_eq!(name(e.clone()), "OutsideDomain", "{e}");
            assert!(e.to_string().starts_with("reading a pairing"), "{e}");
        };
        refuse_read(b"");
        refuse_read(MATCHING_HEADER.as_bytes());
        refuse_read(&b[..b.len() - 1]);
        let mut longer = b.clone();
        longer.push(0);
        refuse_read(&longer);
        let mut huge = b.clone();
        huge[34..42].copy_from_slice(&u64::MAX.to_le_bytes());
        refuse_read(&huge);
        let mut side = b.clone();
        side[18..26].copy_from_slice(&((MAX_NODES as u64) + 1).to_le_bytes());
        refuse_read(&side);
        let mut node = b.clone();
        node[42..50].copy_from_slice(&(1u64 << 32).to_le_bytes());
        refuse_read(&node);
        let mut order = b.clone();
        order[42..50].copy_from_slice(&2u64.to_le_bytes());
        refuse_read(&order);
        // every byte changed in turn: refused, or read to a value that writes those bytes
        for k in 0..b.len() {
            let mut c = b.clone();
            c[k] ^= 0x01;
            if let Ok(v) = Matching::read(&c) {
                assert_eq!(v.bytes(), c);
            }
        }
    }

    #[test]
    fn the_cost_examples_hold_to_the_byte() {
        // table, columns, total, row prices, column prices, order or second, bytes, digest
        type Case<'a> = (
            &'a str,
            &'a [u32],
            i128,
            &'a [i128],
            &'a [i128],
            Result<&'a [u32], &'a [u32]>,
            usize,
            &'a str,
        );
        let cases: &[Case] = &[
            (
                "4 1 3 / 2 0 5 / 3 2 2",
                &[1, 0, 2],
                5,
                &[0, -1, 0],
                &[3, 1, 2],
                Ok(&[0, 1, 2]),
                187,
                "508a4b61e93ce68a597638aea26eb69abef946be10c407d4c6c44ff2e153a3ce",
            ),
            (
                "1 2 / 2 3",
                &[0, 1],
                4,
                &[-1, 0],
                &[2, 3],
                Err(&[1, 0]),
                139,
                "65acf6eb83e3d4e751bd736d36c51e6ffcde23ea267b6b1e6a36791af4ef5db8",
            ),
            (
                "7",
                &[0],
                7,
                &[0],
                &[7],
                Ok(&[0]),
                91,
                "e2f35541fa04650a92c11ab3f5269d402745dee04efe75558a65ba61823eafc0",
            ),
            (
                "x 1 / 2 x",
                &[1, 0],
                3,
                &[0, 0],
                &[2, 1],
                Ok(&[0, 1]),
                139,
                "2d98ea6853bad42bdf02fa148c96dfbd902242edb8c9bf73eda56bb907b4dde0",
            ),
            (
                "X -X / -X X",
                &[1, 0],
                -2 * X,
                &[0, 0],
                &[-X, -X],
                Ok(&[0, 1]),
                139,
                "9ffad1125b8f0df3643a59e1b2040313616057d00266ac0d832e651948ea061b",
            ),
            (
                "9 2 7 8 / 6 4 3 7 / 5 8 1 8 / 7 6 9 4",
                &[1, 0, 2, 3],
                13,
                &[0, 0, -1, 0],
                &[6, 2, 2, 4],
                Ok(&[0, 1, 2, 3]),
                235,
                "144fb3e5b1c024a15a280d154091e366165e641e88f02dab44f5f99b638dc4be",
            ),
            (
                "0 0 0 / 0 0 0 / 0 0 0",
                &[0, 1, 2],
                0,
                &[0, 0, 0],
                &[0, 0, 0],
                Err(&[0, 2, 1]),
                187,
                "7879f5d2bee8398e109d4b720284f05f104e372cf856474611433303b2466373",
            ),
            (
                "-5 -3 / -4 -1",
                &[1, 0],
                -7,
                &[-1, 0],
                &[-4, -2],
                Ok(&[1, 0]),
                139,
                "18ed2fe565dd56cb7083bbe12b8f766562d589fabf13e0c546ca5460d3b6d0bc",
            ),
            (
                "1 x x / x 1 5 / x 2 x",
                &[0, 2, 1],
                8,
                &[0, -1, 0],
                &[1, 2, 6],
                Ok(&[0, 2, 1]),
                187,
                "1345e69d4b384a17576fb213ca14e917efa8ad56edce1f0ba000352b9e672e97",
            ),
            (
                "X X X / X X -X / X -X -X",
                &[0, 2, 1],
                -X,
                &[0, 0, 0],
                &[X, -X, -X],
                Ok(&[0, 1, 2]),
                187,
                "ee8501ea9b8a1154526289fe33fb173c6e22bc1056917b635b017fcba0040651",
            ),
            (
                "0 0 x / x 0 0 / 0 x 0",
                &[0, 1, 2],
                0,
                &[0, 0, 0],
                &[0, 0, 0],
                Err(&[1, 2, 0]),
                187,
                "819bfff82f223fa8d81ec6a048c36eae2da1f7a04d55177746be6c5719558c67",
            ),
            (
                "-X",
                &[0],
                -X,
                &[0],
                &[-X],
                Ok(&[0]),
                91,
                "cede273d6753afc6481bf427d677eb694c2e2a91590dd87c11ee4a5a6f13844b",
            ),
            (
                "10 19 8 / 10 18 7 / 13 16 9",
                &[0, 2, 1],
                33,
                &[0, 0, 0],
                &[10, 16, 7],
                Ok(&[0, 1, 2]),
                187,
                "1b6213b8d27d27ae1ac479275586e794211aad169d2df9aaa5e73f2c4be5ab08",
            ),
            (
                "0 0 / 1 1",
                &[0, 1],
                1,
                &[-1, 0],
                &[1, 1],
                Err(&[1, 0]),
                139,
                "9c3f241473f8f17db285e548504afca64964b2b00e3e4811ef062e73a410ad95",
            ),
        ];
        for &(text, columns, total, rows, cols, list, len, digest) in cases {
            let (n, costs) = table(text);
            let answer = cheapest(n, &costs).unwrap();
            let a = found(&answer);
            assert_eq!(
                (a.columns(), a.total(), a.row_prices(), a.column_prices()),
                (columns, total, rows, cols),
                "{text}"
            );
            assert_eq!((a.order(), a.second()), (list.ok(), list.err()), "{text}");
            assert_eq!(
                (answer.bytes().len(), answer.digest().as_str()),
                (len, digest),
                "{text}"
            );
            assert_eq!(
                verify_cheapest(n, &costs, &answer).unwrap(),
                Vec::<String>::new(),
                "{text}"
            );
            assert_eq!(Cheapest::read(&answer.bytes()).unwrap(), answer);
        }
        let empty = cheapest(0, &[]).unwrap();
        let a = found(&empty);
        assert_eq!((a.side(), a.total(), a.order()), (0, 0, Some(&[][..])));
        assert_eq!(
            (empty.bytes().len(), empty.digest().as_str()),
            (
                43,
                "43f4ffca10de06b6ab2aac77d6e7f43b8bc463ce8c11a3f70970becc0c909a20"
            )
        );
        // C5, C7, C16: short
        let c5 = cheapest(1, &[None]).unwrap();
        assert_eq!(
            short(&c5),
            &Matching::new(1, 1, vec![], vec![], vec![]).unwrap()
        );
        assert_eq!(
            (c5.bytes().len(), c5.digest().as_str()),
            (
                73,
                "d1ee18e78bf44f98e4d97637bf02767d6e943ddac3784adced958167cb0eeaa3"
            )
        );
        let (n, costs) = table("1 x / 2 x");
        let c7 = cheapest(n, &costs).unwrap();
        assert_eq!(
            (
                short(&c7).size(),
                short(&c7).cover_left(),
                short(&c7).cover_right()
            ),
            (1, &[][..], &[0][..])
        );
        assert!(verify_cheapest(n, &costs, &c7).unwrap().is_empty());
        let (n, costs) = table("5 x x / x x 6 / x x 7");
        let c16 = cheapest(n, &costs).unwrap();
        assert_eq!(
            (
                short(&c16).size(),
                short(&c16).cover_left(),
                short(&c16).cover_right()
            ),
            (2, &[0][..], &[2][..])
        );
        assert!(verify_cheapest(n, &costs, &c16).unwrap().is_empty());
    }

    #[test]
    fn the_cost_vectors_are_whole_in_hex() {
        let hexed = |b: Vec<u8>| -> String { b.iter().map(|b| format!("{b:02x}")).collect() };
        let c4 = cheapest(1, &[Some(7)]).unwrap();
        let mut want =
            String::from("61737369676e2d636865617065737420310a01000000000000000000000000000000");
        want += &format!("07{}", "00".repeat(15));
        want += &"00".repeat(16);
        want += &format!("07{}", "00".repeat(15));
        want += "010000000000000000";
        assert_eq!(hexed(c4.bytes()), want);
        let c5 = cheapest(1, &[None]).unwrap();
        let want = format!(
            "61737369676e2d73686f727420310a61737369676e2d6d61746368696e6720310a01000000000000000100000000000000{}",
            "00".repeat(24)
        );
        assert_eq!(hexed(c5.bytes()), want);
    }

    #[test]
    fn the_refusals_of_a_table_come_in_order() {
        let e = cheapest(MAX_SIDE + 1, &[]).unwrap_err();
        assert_eq!(name(e), "OutsideDomain");
        assert_eq!(
            name(cheapest(usize::MAX, &[]).unwrap_err()),
            "OutsideDomain"
        );
        assert_eq!(
            name(cheapest(2, &[Some(0); 3]).unwrap_err()),
            "OutsideDomain"
        );
        assert_eq!(name(cheapest(0, &[Some(0)]).unwrap_err()), "OutsideDomain");
        for c in [X + 1, -X - 1, i128::MAX, i128::MIN] {
            assert_eq!(name(cheapest(1, &[Some(c)]).unwrap_err()), "Overflow");
            assert_eq!(
                name(
                    verify_cheapest(1, &[Some(c)], &cheapest(1, &[Some(0)]).unwrap()).unwrap_err()
                ),
                "Overflow"
            );
        }
        // refusal 6 before refusal 7
        assert_eq!(
            name(cheapest(2, &[Some(i128::MAX); 3]).unwrap_err()),
            "OutsideDomain"
        );
        let any = cheapest(0, &[]).unwrap();
        assert_eq!(
            name(verify_cheapest(MAX_SIDE + 1, &[], &any).unwrap_err()),
            "OutsideDomain"
        );
        assert_eq!(
            name(verify_cheapest(2, &[Some(0); 3], &any).unwrap_err()),
            "OutsideDomain"
        );
        for c in [X, -X, -1] {
            assert!(cheapest(1, &[Some(c)]).is_ok());
        }
    }

    #[test]
    fn an_assignment_is_built_and_read_by_its_structure() {
        let yes = |n: u32| Only::Yes {
            order: (0..n).collect(),
        };
        for (cols, rows, colp, only) in [
            (vec![2u32], vec![0i128], vec![0i128], yes(1)),
            (vec![0], vec![0, 0], vec![0], yes(1)),
            (vec![0], vec![0], vec![], yes(1)),
            (vec![0], vec![0], vec![0], yes(2)),
            (vec![0], vec![0], vec![0], Only::No { second: vec![1] }),
            (vec![0], vec![MAX_PRICE + 1], vec![0], yes(1)),
            (vec![0], vec![0], vec![-MAX_PRICE - 1], yes(1)),
            (vec![0], vec![i128::MAX], vec![0], yes(1)),
            (vec![0], vec![0], vec![i128::MIN], yes(1)),
            (
                vec![0; MAX_SIDE + 1],
                vec![0; MAX_SIDE + 1],
                vec![0; MAX_SIDE + 1],
                yes(MAX_SIDE as u32 + 1),
            ),
        ] {
            assert_eq!(
                name(Assignment::new(cols, 0, rows, colp, only).unwrap_err()),
                "OutsideDomain"
            );
        }
        for total in [i128::MAX, i128::MIN] {
            assert!(
                Assignment::new(vec![0], total, vec![MAX_PRICE], vec![-MAX_PRICE], yes(1)).is_ok()
            );
        }
        let (n, costs) = table("1 2 / 2 3");
        let answer = cheapest(n, &costs).unwrap();
        let b = answer.bytes();
        let refuse_read = |bytes: &[u8]| {
            let e = Cheapest::read(bytes).unwrap_err();
            assert_eq!(name(e.clone()), "OutsideDomain", "{e}");
            let e = Assignment::read(bytes).unwrap_err();
            assert_eq!(name(e.clone()), "OutsideDomain", "{e}");
        };
        refuse_read(b"");
        refuse_read(CHEAPEST_HEADER.as_bytes());
        refuse_read(&b[..b.len() - 1]);
        let mut longer = b.clone();
        longer.push(0);
        refuse_read(&longer);
        let mut huge = b.clone();
        huge[18..26].copy_from_slice(&u64::MAX.to_le_bytes());
        refuse_read(&huge);
        let mut flag = b.clone();
        flag[b.len() - 17] = 2;
        refuse_read(&flag);
        let mut column = b.clone();
        column[26..34].copy_from_slice(&(1u64 << 32).to_le_bytes());
        refuse_read(&column);
        assert!(Matching::read(&b).is_err());
        assert!(Cheapest::read(SHORT_HEADER.as_bytes()).is_err());
        for k in 0..b.len() {
            let mut c = b.clone();
            c[k] ^= 0x01;
            if let Ok(v) = Cheapest::read(&c) {
                assert_eq!(v.bytes(), c);
            }
        }
        assert_eq!(cheapest_read(&cheapest_bytes(&answer)).unwrap(), answer);
        assert_eq!(cheapest_digest(&answer), answer.digest());
    }

    /// Every assignment of a small table tried: the cheapest in order of rows' columns.
    fn permutations(n: usize) -> Vec<Vec<u32>> {
        let mut out: Vec<Vec<u32>> = vec![vec![]];
        for _ in 0..n {
            let mut longer = Vec::new();
            for p in &out {
                for j in (0..n as u32).filter(|j| !p.contains(j)) {
                    let mut q = p.clone();
                    q.push(j);
                    longer.push(q);
                }
            }
            out = longer;
        }
        out
    }

    fn by_trial(n: usize, costs: &[Option<i128>]) -> Option<(i128, Vec<Vec<u32>>)> {
        let mut best: Option<(i128, Vec<Vec<u32>>)> = None;
        for p in permutations(n) {
            let cells: Option<Vec<i128>> = p
                .iter()
                .enumerate()
                .map(|(i, &j)| costs[i * n + j as usize])
                .collect();
            let Some(cells) = cells else { continue };
            let t: i128 = cells.iter().sum();
            match &mut best {
                Some((b, list)) if *b == t => list.push(p),
                Some((b, _)) if *b < t => {}
                _ => best = Some((t, vec![p])),
            }
        }
        best
    }

    /// The greatest prices of the rows, each at most 0, that the cheapest assignment `s` allows,
    /// by relaxing the differences of the design's D7 until none moves: a second computation.
    fn greatest_by_relaxation(n: usize, costs: &[Option<i128>], s: &[u32]) -> Vec<i128> {
        let mut price = vec![0i128; n];
        for _ in 0..n {
            for k in 0..n {
                let j = s[k] as usize;
                let own = costs[k * n + j].unwrap();
                for i in (0..n).filter(|&i| i != k) {
                    if let Some(c) = costs[i * n + j] {
                        price[i] = price[i].min(price[k] + c - own);
                    }
                }
            }
        }
        price
    }

    #[test]
    fn seeded_tables_of_side_4_and_5_agree_with_every_permutation() {
        // Costs from -3 to 3, a cell forbidden with chance 15/100, drawn by a fixed congruence.
        let mut state: u64 = 20_261_225;
        let mut draw = |m: u64| {
            state = state
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (state >> 33) % m
        };
        let (mut seconds, mut shorts) = (0, 0);
        for t in 0..4_000 {
            let n = 4 + t % 2;
            let costs: Vec<Option<i128>> = (0..n * n)
                .map(|_| {
                    let forbidden = draw(100) < 15;
                    let c = draw(7) as i128 - 3;
                    (!forbidden).then_some(c)
                })
                .collect();
            let answer = cheapest(n, &costs).unwrap();
            assert!(
                verify_cheapest(n, &costs, &answer).unwrap().is_empty(),
                "{costs:?}"
            );
            match by_trial(n, &costs) {
                None => {
                    shorts += 1;
                    assert!(short(&answer).size() < n, "{costs:?}");
                }
                Some((total, list)) => {
                    let a = found(&answer);
                    assert_eq!(
                        (a.total(), a.columns(), a.only()),
                        (total, &list[0][..], list.len() == 1),
                        "{costs:?}"
                    );
                    if list.len() > 1 {
                        seconds += 1;
                        assert_eq!(a.second(), Some(&list[1][..]), "{costs:?}");
                    }
                    for s in [&list[0], &list[list.len() - 1]] {
                        assert_eq!(
                            greatest_by_relaxation(n, &costs, s),
                            a.row_prices(),
                            "{costs:?}"
                        );
                    }
                }
            }
        }
        assert!(seconds > 0 && shorts > 0, "{seconds} {shorts}");
    }

    #[test]
    fn every_table_of_side_4_over_zero_and_forbidden_is_the_pairing_again() {
        let n = 4;
        for code in 0u32..1 << 16 {
            let allowed: Vec<(u32, u32)> = (0..16u32)
                .filter(|k| (code >> k) & 1 == 1)
                .map(|k| (k / 4, k % 4))
                .collect();
            let costs: Vec<Option<i128>> = (0..16)
                .map(|k| ((code >> k) & 1 == 1).then_some(0))
                .collect();
            let m = matching(n, n, &allowed).unwrap();
            let answer = cheapest(n, &costs).unwrap();
            assert!(
                verify_cheapest(n, &costs, &answer).unwrap().is_empty(),
                "{code}"
            );
            if m.size() < n {
                assert_eq!(answer, Cheapest::Short(m), "{code}");
            } else {
                let a = found(&answer);
                assert_eq!(a.total(), 0);
                assert_eq!(
                    a.only(),
                    by_trial(n, &costs).unwrap().1.len() == 1,
                    "{code}"
                );
            }
        }
    }

    #[test]
    fn every_small_table_has_its_cheapest_least_and_proved() {
        // Every table of side 0 to 3 over {0, 1, 2, forbidden} in the release build; over {0, 1,
        // forbidden} in the debug build, which is slower.
        let values: &[Option<i128>] = if cfg!(debug_assertions) {
            &[Some(0), Some(1), None]
        } else {
            &[Some(0), Some(1), Some(2), None]
        };
        let v = values.len();
        for n in 0..=3usize {
            let cells = n * n;
            for code in 0..v.pow(cells as u32) {
                let costs: Vec<Option<i128>> = (0..cells)
                    .map(|k| values[code / v.pow(k as u32) % v])
                    .collect();
                let answer = cheapest(n, &costs).unwrap();
                assert!(
                    verify_cheapest(n, &costs, &answer).unwrap().is_empty(),
                    "{costs:?}"
                );
                match by_trial(n, &costs) {
                    None => assert!(short(&answer).size() < n),
                    Some((t, list)) => {
                        let a = found(&answer);
                        assert_eq!((a.total(), a.columns()), (t, &list[0][..]), "{costs:?}");
                        assert_eq!(a.only(), list.len() == 1, "{costs:?}");
                        if let Some(second) = a.second() {
                            assert_eq!(second, &list[1][..], "{costs:?}");
                        }
                        assert!(a.row_prices().iter().all(|&p| p <= 0));
                        // C9: a forbidden cell given a cost too high to matter changes nothing.
                        let allowed: Vec<i128> = costs.iter().flatten().copied().collect();
                        let (lo, hi) = (
                            *allowed.iter().min().unwrap_or(&0),
                            *allowed.iter().max().unwrap_or(&0),
                        );
                        let high = n as i128 * (hi - lo) + hi + 1;
                        let filled: Vec<Option<i128>> =
                            costs.iter().map(|c| c.or(Some(high))).collect();
                        assert_eq!(cheapest(n, &filled).unwrap(), answer, "{costs:?}");
                        // C7: a column raised by one moves the total and that column's price.
                        if n > 0 {
                            let raised: Vec<Option<i128>> = costs
                                .iter()
                                .enumerate()
                                .map(|(k, c)| if k % n == 0 { c.map(|c| c + 1) } else { *c })
                                .collect();
                            let b = cheapest(n, &raised).unwrap();
                            let b = found(&b);
                            assert_eq!(
                                (
                                    b.total(),
                                    b.columns(),
                                    b.row_prices(),
                                    b.order(),
                                    b.second()
                                ),
                                (
                                    a.total() + 1,
                                    a.columns(),
                                    a.row_prices(),
                                    a.order(),
                                    a.second()
                                )
                            );
                            assert_eq!(b.column_prices()[0], a.column_prices()[0] + 1);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_checker_of_a_cheapest_assignment_refuses_each_forgery() {
        let (n, costs) = table("1 2 / 2 3");
        let answer = cheapest(n, &costs).unwrap();
        let check = |a: Assignment| verify_cheapest(n, &costs, &Cheapest::Found(a)).unwrap();
        let with = |cols: Vec<u32>, total: i128, r: Vec<i128>, c: Vec<i128>, only: Only| {
            check(Assignment::new(cols, total, r, c, only).unwrap())
        };
        let yes = Only::Yes { order: vec![0, 1] };
        let no = || Only::No { second: vec![1, 0] };
        assert!(with(vec![0, 1], 4, vec![-1, 0], vec![2, 3], no()).is_empty());
        assert!(!with(vec![0, 0], 4, vec![-1, 0], vec![2, 3], no()).is_empty()); // a column twice
        assert!(!with(vec![0, 1], 4, vec![0, 0], vec![2, 3], no()).is_empty()); // a price raised
        assert!(!with(vec![0, 1], 4, vec![-2, 0], vec![2, 3], no()).is_empty()); // a price lowered
        assert!(!with(vec![0, 1], 5, vec![-1, 0], vec![2, 3], no()).is_empty()); // the total moved
        assert!(!with(vec![0, 1], i128::MAX, vec![-1, 0], vec![2, 3], no()).is_empty());
        assert!(!with(vec![0, 1], i128::MIN, vec![-1, 0], vec![2, 3], no()).is_empty());
        assert!(!with(vec![0, 1], 4, vec![-1, 0], vec![2, 3], yes.clone()).is_empty()); // only, where a second exists
        assert!(!with(
            vec![0, 1],
            4,
            vec![-1, 0],
            vec![2, 3],
            Only::Yes { order: vec![1, 0] }
        )
        .is_empty());
        assert!(!with(
            vec![0, 1],
            4,
            vec![-1, 0],
            vec![2, 3],
            Only::Yes { order: vec![0, 0] }
        )
        .is_empty());
        assert!(!with(
            vec![0, 1],
            4,
            vec![-1, 0],
            vec![2, 3],
            Only::No { second: vec![0, 1] }
        )
        .is_empty());
        assert!(!with(
            vec![0, 1],
            4,
            vec![-1, 0],
            vec![2, 3],
            Only::No { second: vec![0, 0] }
        )
        .is_empty());
        // controls: the prices shifted, every row's up by one and every column's down by one
        assert!(with(vec![0, 1], 4, vec![0, 1], vec![1, 2], no()).is_empty());
        // another cheapest in place of the least, with a true second
        assert!(with(
            vec![1, 0],
            4,
            vec![-1, 0],
            vec![2, 3],
            Only::No { second: vec![0, 1] }
        )
        .is_empty());
        // forbidden cells: a chosen forbidden cell, a second through one, a second that costs more
        let (n3, c3) = table("1 x x / x 1 5 / x 2 x");
        let fa = found(&cheapest(n3, &c3).unwrap()).clone();
        let v = |a: Assignment| verify_cheapest(n3, &c3, &Cheapest::Found(a)).unwrap();
        assert!(!v(Assignment::new(
            vec![0, 1, 2],
            8,
            fa.row_prices().to_vec(),
            fa.column_prices().to_vec(),
            Only::Yes {
                order: vec![0, 2, 1]
            }
        )
        .unwrap())
        .is_empty());
        assert!(!v(Assignment::new(
            fa.columns().to_vec(),
            8,
            fa.row_prices().to_vec(),
            fa.column_prices().to_vec(),
            Only::No {
                second: vec![1, 2, 0]
            }
        )
        .unwrap())
        .is_empty());
        let (n4, c4) = table("4 1 3 / 2 0 5 / 3 2 2");
        let f4 = found(&cheapest(n4, &c4).unwrap()).clone();
        let v4 = |only: Only| {
            verify_cheapest(
                n4,
                &c4,
                &Cheapest::Found(
                    Assignment::new(
                        f4.columns().to_vec(),
                        5,
                        f4.row_prices().to_vec(),
                        f4.column_prices().to_vec(),
                        only,
                    )
                    .unwrap(),
                ),
            )
            .unwrap()
        };
        assert!(!v4(Only::No {
            second: vec![0, 1, 2]
        })
        .is_empty()); // costs more
        assert!(v4(Only::Yes {
            order: vec![0, 1, 2]
        })
        .is_empty());
        // shortfalls
        let (n, costs) = table("1 x / 2 x");
        let s = |m: Matching| verify_cheapest(n, &costs, &Cheapest::Short(m)).unwrap();
        assert!(s(Matching::new(2, 2, vec![(1, 0)], vec![], vec![0]).unwrap()).is_empty());
        assert!(!s(Matching::new(2, 2, vec![(0, 0), (1, 0)], vec![], vec![0]).unwrap()).is_empty()); // a column twice
        assert!(!s(Matching::new(2, 2, vec![(0, 1)], vec![], vec![0]).unwrap()).is_empty()); // a forbidden cell
        assert!(!s(Matching::new(2, 2, vec![(0, 0)], vec![], vec![]).unwrap()).is_empty()); // the cover misses
        assert!(!s(Matching::new(2, 3, vec![(0, 0)], vec![], vec![0]).unwrap()).is_empty()); // a side changed
        assert!(!s(Matching::new(2, 2, vec![], vec![], vec![0]).unwrap()).is_empty()); // a pair taken out
        assert!(!s(Matching::new(2, 2, vec![(0, 0)], vec![0, 1], vec![]).unwrap()).is_empty()); // not smaller than the side
                                                                                                // a shortfall given where an assignment exists
        let (n, costs) = table("1 2 / 2 3");
        assert!(!verify_cheapest(
            n,
            &costs,
            &Cheapest::Short(Matching::new(2, 2, vec![(0, 0)], vec![0], vec![]).unwrap())
        )
        .unwrap()
        .is_empty());
        // the answer of one input given for another, and of another side
        let (n5, c5) = table("1 2 / 2 4");
        assert!(!verify_cheapest(n5, &c5, &answer).unwrap().is_empty());
        assert_eq!(verify_cheapest(1, &[Some(1)], &answer).unwrap().len(), 1);
    }

    #[test]
    fn the_ends_of_a_table() {
        // side MAX_SIDE, cost 0 on the diagonal and every other cell forbidden
        let n = MAX_SIDE;
        let costs: Vec<Option<i128>> = (0..n * n).map(|k| (k / n == k % n).then_some(0)).collect();
        let answer = cheapest(n, &costs).unwrap();
        let a = found(&answer);
        let rows: Vec<u32> = (0..n as u32).collect();
        assert_eq!(
            (a.columns(), a.total(), a.order()),
            (&rows[..], 0, Some(&rows[..]))
        );
        assert!(a
            .row_prices()
            .iter()
            .chain(a.column_prices())
            .all(|&p| p == 0));
        assert!(verify_cheapest(n, &costs, &answer).unwrap().is_empty());
        assert_eq!(name(cheapest(n + 1, &[]).unwrap_err()), "OutsideDomain");
        if cfg!(debug_assertions) {
            return;
        }
        // side MAX_SIDE, the pattern of 2^100 and -2^100: ties everywhere.
        let costs: Vec<Option<i128>> = (0..n * n)
            .map(|k| {
                Some(if (k / n + k % n).is_multiple_of(2) {
                    X
                } else {
                    -X
                })
            })
            .collect();
        let answer = cheapest(n, &costs).unwrap();
        let a = found(&answer);
        assert_eq!(a.total(), -(n as i128) * X);
        assert!(!a.only());
        assert!(verify_cheapest(n, &costs, &answer).unwrap().is_empty());
        // and every cell of one kind but the diagonal: the prices reach far
        let costs: Vec<Option<i128>> = (0..n * n)
            .map(|k| Some(if k / n == k % n { -X } else { X }))
            .collect();
        let answer = cheapest(n, &costs).unwrap();
        assert_eq!(found(&answer).total(), -(n as i128) * X);
        assert!(verify_cheapest(n, &costs, &answer).unwrap().is_empty());
    }

    #[test]
    fn the_prices_meet_their_bound() {
        // C4's bound, met with equality: 0 0 / 1 1 puts row 0's price at -(2 - 1)(1 - 0).
        let (n, costs) = table("0 0 / 1 1");
        assert_eq!(found(&cheapest(n, &costs).unwrap()).row_prices(), &[-1, 0]);
        // A chain whose prices reach -(side - 1)(hi - lo).
        let n = 5;
        let costs: Vec<Option<i128>> = (0..n * n)
            .map(|k| {
                let (i, j) = (k / n, k % n);
                Some(if j == i || j == i + 1 { 0 } else { 1 })
            })
            .collect();
        let a = found(&cheapest(n, &costs).unwrap()).clone();
        let lowest = *a.row_prices().iter().min().unwrap();
        assert!(lowest >= -((n as i128) - 1));
        assert!(verify_cheapest(n, &costs, &Cheapest::Found(a))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn transposed_tables_keep_the_kind_the_total_and_whether_it_is_the_only_one() {
        for text in [
            "4 1 3 / 2 0 5 / 3 2 2",
            "1 2 / 2 3",
            "1 x x / x 1 5 / x 2 x",
            "5 x x / x x 6 / x x 7",
            "0 0 x / x 0 0 / 0 x 0",
        ] {
            let (n, costs) = table(text);
            let t: Vec<Option<i128>> = (0..n * n).map(|k| costs[(k % n) * n + k / n]).collect();
            match (cheapest(n, &costs).unwrap(), cheapest(n, &t).unwrap()) {
                (Cheapest::Found(a), Cheapest::Found(b)) => {
                    assert_eq!((a.total(), a.only()), (b.total(), b.only()))
                }
                (Cheapest::Short(a), Cheapest::Short(b)) => assert_eq!(a.size(), b.size()),
                _ => panic!("{text}"),
            }
        }
    }

    fn reason(e: Error) -> String {
        match e {
            Error::OutsideDomain { reason, .. } => reason,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_refusal_counts_one_in_the_singular() {
        assert_eq!(
            reason(cheapest(0, &[Some(0)]).unwrap_err()),
            "the table has 1 cell, where a side of 0 has 0"
        );
        assert_eq!(
            reason(cheapest(2, &[Some(0); 3]).unwrap_err()),
            "the table has 3 cells, where a side of 2 has 4"
        );
        let mut b = Matching::new(1, 1, vec![], vec![], vec![]).unwrap().bytes();
        b.push(0);
        assert_eq!(
            reason(Matching::read(&b).unwrap_err()),
            "the last field is followed by 1 byte"
        );
        let mut b = cheapest_bytes(&cheapest(1, &[Some(7)]).unwrap());
        b.extend([0, 0]);
        assert!(reason(Assignment::read(&b).unwrap_err()).contains("91"));
        let yes = |order: Vec<u32>| Only::Yes { order };
        assert_eq!(
            reason(Assignment::new(vec![0], 0, vec![0, 0], vec![0], yes(vec![0])).unwrap_err()),
            "the length of the prices of the rows is 2, not the number of rows, 1"
        );
        assert_eq!(
            reason(Assignment::new(vec![0], 0, vec![0], vec![0], yes(vec![])).unwrap_err()),
            "the length of the order is 0, not the number of rows, 1"
        );
    }

    #[test]
    fn a_checker_says_which_refusal_it_makes_and_counts_one_in_the_singular() {
        let m = matching(1, 1, &[(0, 0)]).unwrap();
        let many = vec![(0u32, 5u32); MAX_PAIRS + 1];
        let side = reason(verify_matching(MAX_NODES + 1, 1, &[], &m).unwrap_err());
        assert_eq!(side, "a side passes 2^20: the sides are 1048577 and 1");
        assert_eq!(
            reason(verify_matching(MAX_NODES + 1, 1, &many, &m).unwrap_err()),
            side
        );
        assert_eq!(
            reason(verify_matching(1, 1, &many, &m).unwrap_err()),
            "the number of pairs, 1048577, passes 2^20"
        );
        let found = cheapest(1, &[Some(0)]).unwrap();
        assert_eq!(
            reason(verify_cheapest(MAX_SIDE + 1, &[], &found).unwrap_err()),
            "a side of 1025 passes 2^10"
        );
        assert_eq!(
            reason(verify_cheapest(0, &[Some(0)], &found).unwrap_err()),
            "the number of cells is 1, where a side of 0 takes 0"
        );
        let one = Matching::new(1, 1, vec![(0, 0)], vec![], vec![]).unwrap();
        let size = "the pairing's size is 1 and the cover's 0".to_string();
        assert!(verify_matching(1, 1, &[(0, 0)], &one)
            .unwrap()
            .contains(&size));
        assert!(verify_cheapest(1, &[Some(0)], &Cheapest::Short(one))
            .unwrap()
            .contains(&size));
        let two = Assignment::new(vec![0], 0, vec![0], vec![0], Only::Yes { order: vec![0] });
        assert_eq!(
            verify_cheapest(2, &[Some(0); 4], &Cheapest::Found(two.unwrap())).unwrap(),
            ["the number of rows of the answer is 1, not 2"]
        );
    }

    /// The source of a checker, from its signature to the brace that closes it, in either form
    /// of line end.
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

    /// The module's own items outside the checkers: the methods, the functions they call, their constants.
    const METHOD_ITEMS: [&str; 22] = [
        "matching(",
        "cheapest(",
        "refuse(",
        "put(",
        "put_wide(",
        "add(",
        "sub(",
        "turn(",
        "amount(",
        "Search",
        "Table",
        "Tight",
        "Fields",
        "NONE",
        "FAR",
        "OP_PAIRING",
        "OP_COST",
        "OP_READ_PAIRING",
        "OP_READ_COST",
        "MATCHING_HEADER",
        "CHEAPEST_HEADER",
        "SHORT_HEADER",
    ];

    /// Whether `text` names `item` as a word of its own, or calls it where it ends in `(`: not
    /// inside a longer name, and not as a method or a field after a dot.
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
    fn the_source_rule_finds_a_method_item_in_a_checker() {
        let source = include_str!("assign.rs");
        let checker = body(source, "verify_cheapest");
        assert!(METHOD_ITEMS.iter().all(|item| !names(checker, item)));
        for (planted, item) in [
            ("let t = sub(1, 2)?;", "sub("),
            ("let t = add(1, 2)?;", "add("),
            ("let t = NONE;", "NONE"),
            ("Err(refuse(op, \"x\"))", "refuse("),
            ("let f = Fields::open(b, h, op)?;", "Fields"),
            ("let o = OP_COST;", "OP_COST"),
            ("let w = amount(1, \"cell\");", "amount("),
            ("let m = matching(1, 1, &[])?;", "matching("),
        ] {
            let forged = checker.replacen(
                "let mut reasons",
                &format!("{planted}\n    let mut reasons"),
                1,
            );
            assert!(names(&forged, item), "{planted}");
        }
        assert!(!names("x.checked_add(1)", "add(") && !names("verify_matching(", "matching("));
        assert!(!names("NONEMPTY", "NONE") && names("(NONE)", "NONE"));
    }

    #[test]
    fn the_checkers_are_short_and_written_apart_from_the_methods() {
        let source = include_str!("assign.rs");
        for text in [source.to_string(), source.replace('\n', "\r\n")] {
            for (name, budget) in [("verify_matching", 70), ("verify_cheapest", 130)] {
                let checker = body(&text, name);
                assert!(
                    checker.lines().count() <= budget,
                    "{name}: {} lines",
                    checker.lines().count()
                );
                for item in METHOD_ITEMS {
                    assert!(!names(checker, item), "{name} reaches {item}");
                }
                for call in [
                    " matching(",
                    "(matching(",
                    " cheapest(",
                    "(cheapest(",
                    "Search",
                    "Table",
                    "Tight",
                    "Matching::new(",
                    "Assignment::new(",
                    "Self::",
                    "build(",
                    "read",
                    ".bytes()",
                    ".digest()",
                    "refuse(",
                    "least(",
                    "greatest(",
                    "turn(",
                    "MAX_",
                ] {
                    assert!(!checker.contains(call), "{name} reaches {call}");
                }
            }
        }
    }
}
