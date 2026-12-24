//! `pattern`: regular patterns over numbered symbols, with intersection and complement, matched by
//! derivatives.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - PATTERN-DERIVATIVE regular patterns with intersection and complement, matched by derivatives under a budget of states: [`Pattern`], [`Automaton::compile`], [`Automaton`], [`simulate`], [`check_spans`], implemented
//!
//! **A symbol is a number**, a `u32`, and a text is a slice of symbols: bytes, UTF-16 units,
//! characters or the numbers of tokens, as the caller hands them in. Nothing here knows a
//! character or a language: a class is a set of ranges of numbers, and every offset counts symbols.
//!
//! **A pattern** is built from `none`, which matches no sequence, `empty`, which matches the empty
//! one, a class, which matches one symbol that lies in one of its ranges, and five operators: `seq`
//! (each part in turn), `alt` (at least one part), `both` (every part), `not` (every sequence of
//! symbols the operand does not match) and `star` (zero or more times). A [`Pattern`] is always in
//! one normal form, so that equal patterns have equal bytes: a class's ranges sorted and merged; a
//! `seq` within a `seq` taken apart, `empty` parts dropped and a `none` part making the whole
//! `none`; the members of `alt` and `both` taken apart likewise, sorted by their bodies (their
//! lines, below) and kept once, `none` and `not none` (every sequence) absorbing or dropped as each
//! operator has it; `not` of a `not` its operand; and `star` of a `star`, of `empty` or of `none`
//! simplified. Nothing else is rewritten: a class is never merged with a class inside `alt` or
//! `both`. Each value has at most [`MAX_NODES`] nodes, and every constructor refuses past it.
//!
//! **The derivative** of a pattern by a symbol `a` matches `w` exactly when the pattern matches `a`
//! followed by `w`. The rules are Brzozowski's (1964): his Theorem 3.1 (p. 483) gives the derivative
//! by one symbol of a symbol, of λ and of φ, of a star, of a product and of any Boolean function of
//! two expressions, and his Definition 3.2 with (3.1) to (3.3) (pp. 482–483) whether an expression
//! contains the empty sequence. Here a product, a union and an intersection take any number of
//! parts, each rule written for a list, and a class takes the place of his symbol. By his Theorem
//! 4.2 (p. 483), a sequence is matched exactly when its derivative matches the empty sequence.
//!
//! **The automaton.** [`Automaton::compile`] takes the derivatives of the pattern breadth first, one state for
//! each normal form found, numbered in the order found, state by state and letters increasing:
//! his state diagram of one state for each characteristic derivative, the sequences taken in order
//! of increasing length (§4, p. 484; §5, p. 486). Where his symbols are the `k` values of one input
//! (p. 481), a symbol here is any `u32`, so the table has a column for each **letter**, a stretch of
//! symbols that no class of the pattern tells apart: every class holds the whole of a letter or none
//! of it, so the derivative by any symbol of a letter is the same pattern. The build is held to a
//! budget of states, at most [`MAX_STATES`], and is refused past it: it ends by that budget, not by
//! his Theorem 5.2 (p. 488), that the dissimilar derivatives are finitely many. The normal form holds
//! his similarity, `R + R = R`, `P + Q = Q + P` and `(P + Q) + R = P + (Q + R)` (Definition 5.2,
//! pp. 487–488), with his (5.1) to (5.3) (p. 488) and more, but it is not minimal: two states may
//! match the same sequences, as `q_λ` and `q_01` do in his example of p. 489.
//!
//! **Spans.** [`Automaton::spans`] gives the leftmost-longest non-empty matches of a text, in
//! order and not overlapping, under a budget of the symbols its walks read: at most `n (n + 1) / 2`
//! for a text of `n` symbols, so the caller states what it will spend.
//!
//! **The second matcher.** [`simulate`] and [`check_spans`] take no derivative and build no
//! automaton: for each node they fill a table of which pieces of the text it matches, from the
//! operators' meaning alone, reading the pattern through [`Pattern::kind`], [`Pattern::parts`] and
//! [`Pattern::ranges`]. The answers of [`Automaton::matches`] must agree with [`simulate`], and a
//! list of spans is checked whole by [`check_spans`].

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher, Hash, Hasher};
use std::sync::Arc;

use crate::ground::text::{hex, Sha256};
use crate::Error;

/// The most nodes a pattern may have, 256: a value built, read or derived, and the pattern of each
/// state of an automaton. A value of more is refused.
///
/// # Example
///
/// ```
/// use fastwsp::ground::pattern::{Pattern, MAX_NODES};
/// let a = Pattern::symbols(&[(97, 97)])?;
/// assert!(Pattern::seq(&vec![a.clone(); MAX_NODES - 1]).is_ok());
/// assert!(Pattern::seq(&vec![a; MAX_NODES]).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub const MAX_NODES: usize = 256;

/// The most ranges one class may be handed, 512.
///
/// # Example
///
/// ```
/// use fastwsp::ground::pattern::{Pattern, MAX_RANGES};
/// let ranges: Vec<(u32, u32)> = (0..MAX_RANGES as u32 + 1).map(|i| (2 * i, 2 * i)).collect();
/// assert!(Pattern::symbols(&ranges[..MAX_RANGES]).is_ok());
/// assert!(Pattern::symbols(&ranges).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub const MAX_RANGES: usize = 512;

/// The most letters one automaton may have, 1,024.
///
/// # Example
///
/// ```
/// use fastwsp::ground::pattern::{Automaton, Pattern, MAX_LETTERS};
/// let ranges: Vec<(u32, u32)> = (0..512).map(|i| (2 * i, 2 * i)).collect();
/// let class = Pattern::symbols(&ranges)?;
/// assert_eq!(Automaton::compile(&class, 3)?.cuts().len(), MAX_LETTERS);
/// let more = Pattern::alt(&[class, Pattern::symbols(&[(1023, 1023)])?])?;
/// assert!(Automaton::compile(&more, 3).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub const MAX_LETTERS: usize = 1024;

/// The largest budget of states, 4,096. A budget above it is refused.
///
/// # Example
///
/// ```
/// use fastwsp::ground::pattern::{Automaton, Pattern, MAX_STATES};
/// assert_eq!(Automaton::compile(&Pattern::empty(), MAX_STATES)?.states(), 2);
/// assert!(Automaton::compile(&Pattern::empty(), MAX_STATES + 1).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub const MAX_STATES: u32 = 4096;

/// The most cells the second matcher may fill, 4,194,304 (2^22): `nodes · (n + 1)²` for a pattern
/// of `nodes` nodes and a text of `n` symbols, one bit a cell.
///
/// # Example
///
/// ```
/// use fastwsp::ground::pattern::{simulate, Pattern, MAX_CELLS};
/// assert_eq!(MAX_CELLS, 4_194_304);
/// let a = Pattern::symbols(&[(97, 97)])?;
/// assert!(simulate(&a, &[97u8; 2047]).is_ok());
/// assert!(simulate(&a, &[97u8; 2048]).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub const MAX_CELLS: u64 = 1 << 22;

const OP_PATTERN: &str = "a pattern";
const OP_AUTOMATON: &str = "an automaton";
const OP_SCAN: &str = "a scan";
const OP_SECOND: &str = "a second matcher";
/// No state.
const NONE: u32 = u32::MAX;

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// The kind of a pattern's top node.
///
/// # Example
///
/// ```
/// use fastwsp::ground::pattern::{Kind, Pattern};
/// assert_eq!(Pattern::nothing().kind(), Kind::Nothing);
/// assert_eq!(Kind::ALL.map(Kind::as_str), ["none", "empty", "class", "seq", "alt", "both", "not", "star"]);
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// No sequence: `none`.
    Nothing,
    /// The empty sequence only: `empty`.
    Empty,
    /// One symbol that lies in one of the class's ranges: `class`.
    Class,
    /// Each part in turn: `seq`.
    Seq,
    /// At least one part: `alt`.
    Alt,
    /// Every part: `both`.
    Both,
    /// Every sequence the operand does not match: `not`.
    Not,
    /// Zero or more times: `star`.
    Star,
}

impl Kind {
    /// Every kind, in the order of its words below.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Kind;
    /// assert_eq!(Kind::ALL.len(), 8);
    /// assert_eq!(Kind::ALL[2], Kind::Class);
    /// ```
    pub const ALL: [Kind; 8] = [
        Kind::Nothing,
        Kind::Empty,
        Kind::Class,
        Kind::Seq,
        Kind::Alt,
        Kind::Both,
        Kind::Not,
        Kind::Star,
    ];

    /// The word of the kind, as the line of its node begins: `none`, `empty`, `class`, `seq`,
    /// `alt`, `both`, `not` or `star`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Kind;
    /// assert_eq!(Kind::Nothing.as_str(), "none");
    /// assert_eq!(Kind::Both.as_str(), "both");
    /// ```
    pub const fn as_str(self) -> &'static str {
        match self {
            Kind::Nothing => "none",
            Kind::Empty => "empty",
            Kind::Class => "class",
            Kind::Seq => "seq",
            Kind::Alt => "alt",
            Kind::Both => "both",
            Kind::Not => "not",
            Kind::Star => "star",
        }
    }
}

/// A regular pattern over symbols, with intersection and complement, always in its one normal
/// form.
///
/// A pattern holds at most [`MAX_NODES`] nodes, at most 64 bytes a node, and a class's ranges
/// once: a clone of a pattern, a part of a derivative and a state of an automaton share the ranges
/// of the class they came from and never copy them.
///
/// Its **text** is the line `pattern`, then one line a node, the parts before the node that joins
/// them, so the last line is the whole pattern: `none`, `empty`, `class <lo>-<hi> ...` (its ranges
/// increasing, each `lo` at least 2 above the `hi` before it), `seq <n>`, `alt <n>` and `both <n>`
/// (each taking the last `n` nodes still open, `n` at least 2), `not` and `star` (each taking the
/// last node still open). Every line ends with a line feed, a number is decimal with no sign and
/// no leading zero, and there is no other white space but the single spaces shown. The **body**
/// of a node is its own lines without the line `pattern`: the members of `alt` and `both` stand in
/// the order of their bodies as strings of bytes. Its bytes are its text, and its digest the
/// SHA-256 of them.
///
/// # Example
///
/// ```
/// use fastwsp::ground::pattern::{Automaton, Pattern};
/// let (a, b) = (Pattern::symbols(&[(97, 97)])?, Pattern::symbols(&[(98, 98)])?);
/// let p = Pattern::seq(&[a, b])?.star()?;
/// assert_eq!(p.text(), "pattern\nclass 97-97\nclass 98-98\nseq 2\nstar\n");
/// assert_eq!(p.digest(), "f6aa237de023bb6f013250fe2ff5123db1ca6ac3e57a6570ac721549225f3bd3");
/// let machine = Automaton::compile(&p, 3)?;
/// assert!(machine.matches(b"abab") && !machine.matches(b"aba"));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Pattern {
    node: Node,
    /// The nodes of the whole pattern, this one included.
    nodes: u32,
    /// Whether it matches the empty sequence.
    nullable: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
enum Node {
    Nothing,
    Empty,
    Class(Arc<[(u32, u32)]>),
    Seq(Box<[Pattern]>),
    Alt(Box<[Pattern]>),
    Both(Box<[Pattern]>),
    Not(Box<Pattern>),
    Star(Box<Pattern>),
}

/// The nodes of a pattern, the parts before the node that joins them: the order of its lines.
/// The stack holds one entry a level, so it is never deeper than the pattern.
struct Lines<'a> {
    stack: Vec<(&'a Pattern, usize)>,
}

impl<'a> Iterator for Lines<'a> {
    type Item = &'a Pattern;

    fn next(&mut self) -> Option<&'a Pattern> {
        loop {
            let (node, done) = self.stack.last_mut()?;
            let node: &'a Pattern = node;
            if let Some(part) = node.parts().get(*done) {
                *done += 1;
                self.stack.push((part, 0));
            } else {
                self.stack.pop();
                return Some(node);
            }
        }
    }
}

fn lines(p: &Pattern) -> Lines<'_> {
    Lines {
        stack: vec![(p, 0)],
    }
}

/// The decimal digits of `n`: a buffer and where they begin in it.
fn decimal(mut n: u32) -> ([u8; 10], usize) {
    let mut digits = [0u8; 10];
    let mut at = digits.len();
    loop {
        at -= 1;
        digits[at] = b'0' + (n % 10) as u8;
        n /= 10;
        if n == 0 {
            return (digits, at);
        }
    }
}

fn push_number(out: &mut String, n: u32) {
    let (digits, at) = decimal(n);
    out.extend(digits[at..].iter().map(|&d| char::from(d)));
}

/// The line of one node, without its line feed.
fn put_line(p: &Pattern, out: &mut String) {
    out.push_str(p.kind().as_str());
    match &p.node {
        Node::Class(ranges) => {
            for &(lo, hi) in ranges.iter() {
                out.push(' ');
                push_number(out, lo);
                out.push('-');
                push_number(out, hi);
            }
        }
        Node::Seq(parts) | Node::Alt(parts) | Node::Both(parts) => {
            out.push(' ');
            push_number(out, parts.len() as u32);
        }
        _ => {}
    }
}

/// The bytes of a class's line after its word, one at a time.
fn class_bytes(ranges: &[(u32, u32)]) -> impl Iterator<Item = u8> + '_ {
    ranges.iter().flat_map(|&(lo, hi)| {
        let ((low, from), (high, to)) = (decimal(lo), decimal(hi));
        std::iter::once(b' ')
            .chain(low.into_iter().skip(from))
            .chain(std::iter::once(b'-'))
            .chain(high.into_iter().skip(to))
    })
}

/// Two lines compared as strings of bytes. No word of a kind begins another, so two words that
/// differ decide; a line that begins another sorts first, its line feed being below every byte a
/// line holds.
fn line_order(x: &Pattern, y: &Pattern) -> Ordering {
    let words = x.kind().as_str().cmp(y.kind().as_str());
    if words != Ordering::Equal {
        return words;
    }
    match (&x.node, &y.node) {
        (Node::Class(p), Node::Class(q)) if Arc::ptr_eq(p, q) => Ordering::Equal,
        (Node::Class(p), Node::Class(q)) => class_bytes(p).cmp(class_bytes(q)),
        (Node::Seq(p), Node::Seq(q))
        | (Node::Alt(p), Node::Alt(q))
        | (Node::Both(p), Node::Both(q)) => {
            let ((d, i), (e, j)) = (decimal(p.len() as u32), decimal(q.len() as u32));
            d[i..].cmp(&e[j..])
        }
        _ => Ordering::Equal,
    }
}

/// Two bodies compared as strings of bytes, line by line as they are written: a body that begins
/// another sorts first.
fn body_order(x: &Pattern, y: &Pattern) -> Ordering {
    let (mut p, mut q) = (lines(x), lines(y));
    loop {
        match (p.next(), q.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(a), Some(b)) => match line_order(a, b) {
                Ordering::Equal => {}
                other => return other,
            },
        }
    }
}

impl Pattern {
    fn of(node: Node) -> Self {
        let sum = |parts: &[Pattern]| {
            parts
                .iter()
                .fold(1u32, |total, p| total.saturating_add(p.nodes))
        };
        let (nodes, nullable) = match &node {
            Node::Nothing | Node::Class(_) => (1, false),
            Node::Empty => (1, true),
            Node::Seq(parts) | Node::Both(parts) => (sum(parts), parts.iter().all(|p| p.nullable)),
            Node::Alt(parts) => (sum(parts), parts.iter().any(|p| p.nullable)),
            Node::Not(p) => (p.nodes.saturating_add(1), !p.nullable),
            Node::Star(p) => (p.nodes.saturating_add(1), true),
        };
        Self {
            node,
            nodes,
            nullable,
        }
    }

    fn any() -> Self {
        Self::of(Node::Not(Box::new(Self::nothing())))
    }

    fn into_parts(self) -> Vec<Pattern> {
        match self.node {
            Node::Seq(parts) | Node::Alt(parts) | Node::Both(parts) => parts.into_vec(),
            Node::Not(p) | Node::Star(p) => vec![*p],
            _ => Vec::new(),
        }
    }

    /// `seq` under N2, with no cap.
    fn seq_of(parts: Vec<Pattern>) -> Self {
        let mut flat = Vec::with_capacity(parts.len());
        for p in parts {
            match p.node {
                Node::Nothing => return Self::nothing(),
                Node::Empty => {}
                Node::Seq(_) => flat.extend(p.into_parts()),
                _ => flat.push(p),
            }
        }
        match flat.len() {
            0 => Self::empty(),
            1 => flat.remove(0),
            _ => Self::of(Node::Seq(flat.into_boxed_slice())),
        }
    }

    /// `alt` (`both` true: `both`) under N3, with no cap.
    fn join_of(parts: Vec<Pattern>, both: bool) -> Self {
        let (absorbing, neutral) = if both {
            (Self::nothing(), Self::any())
        } else {
            (Self::any(), Self::nothing())
        };
        let mut flat = Vec::with_capacity(parts.len());
        for p in parts {
            if p == absorbing {
                return absorbing;
            }
            match p.node {
                Node::Both(_) if both => flat.extend(p.into_parts()),
                Node::Alt(_) if !both => flat.extend(p.into_parts()),
                _ if p == neutral => {}
                _ => flat.push(p),
            }
        }
        flat.sort_by(body_order);
        flat.dedup();
        match flat.len() {
            0 => neutral,
            1 => flat.remove(0),
            _ if both => Self::of(Node::Both(flat.into_boxed_slice())),
            _ => Self::of(Node::Alt(flat.into_boxed_slice())),
        }
    }

    /// `not` under N4, with no cap.
    fn not_of(p: Self) -> Self {
        match p.node {
            Node::Not(inner) => *inner,
            _ => Self::of(Node::Not(Box::new(p))),
        }
    }

    /// `star` under N4, with no cap.
    fn star_of(p: Self) -> Self {
        match p.node {
            Node::Star(_) => p,
            Node::Empty | Node::Nothing => Self::empty(),
            _ => Self::of(Node::Star(Box::new(p))),
        }
    }

    fn capped(self, what: &str) -> Result<Self, Error> {
        if self.nodes as usize > MAX_NODES {
            return Err(refuse(
                OP_PATTERN,
                format!(
                    "{what} has {} nodes, more than the {MAX_NODES} a pattern may have",
                    self.nodes
                ),
            ));
        }
        Ok(self)
    }

    /// The pattern that matches no sequence: `none`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// assert_eq!(Pattern::nothing().text(), "pattern\nnone\n");
    /// assert!(!Pattern::nothing().nullable());
    /// ```
    pub fn nothing() -> Self {
        Self::of(Node::Nothing)
    }

    /// The pattern that matches the empty sequence and no other: `empty`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// assert_eq!(Pattern::empty().text(), "pattern\nempty\n");
    /// assert!(Pattern::empty().nullable());
    /// ```
    pub fn empty() -> Self {
        Self::of(Node::Empty)
    }

    /// The class of the symbols that lie in one of the inclusive `ranges`, which may come in any
    /// order and overlap: they are sorted, and merged where they overlap or touch. No range gives
    /// `none`. Refused with `OutsideDomain`: more than [`MAX_RANGES`] ranges, then a range whose
    /// first symbol is above its last.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let class = Pattern::symbols(&[(5, 9), (0, 4), (10, 10), (12, 13)])?;
    /// assert_eq!(class.ranges(), &[(0, 10), (12, 13)]);
    /// assert_eq!(Pattern::symbols(&[])?, Pattern::nothing());
    /// assert!(Pattern::symbols(&[(5, 4)]).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn symbols(ranges: &[(u32, u32)]) -> Result<Self, Error> {
        if ranges.len() > MAX_RANGES {
            return Err(refuse(
                OP_PATTERN,
                format!(
                    "{} ranges, more than the {MAX_RANGES} a class may be given",
                    ranges.len()
                ),
            ));
        }
        if let Some((lo, hi)) = ranges.iter().find(|(lo, hi)| lo > hi) {
            return Err(refuse(
                OP_PATTERN,
                format!("the range {lo}-{hi} begins above its end"),
            ));
        }
        let mut sorted = ranges.to_vec();
        sorted.sort_unstable();
        let mut merged: Vec<(u32, u32)> = Vec::with_capacity(sorted.len());
        for (lo, hi) in sorted {
            match merged.last_mut() {
                Some(last) if u64::from(lo) <= u64::from(last.1) + 1 => last.1 = last.1.max(hi),
                _ => merged.push((lo, hi)),
            }
        }
        if merged.is_empty() {
            return Ok(Self::nothing());
        }
        Ok(Self::of(Node::Class(Arc::from(merged))))
    }

    /// The sequences that split into one piece for each part, in turn, each matched by its part.
    /// No part gives `empty`. Refused with `OutsideDomain` where the value has more than
    /// [`MAX_NODES`] nodes.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let (a, b) = (Pattern::symbols(&[(97, 97)])?, Pattern::symbols(&[(98, 98)])?);
    /// assert_eq!(Pattern::seq(&[a.clone(), b])?.text(), "pattern\nclass 97-97\nclass 98-98\nseq 2\n");
    /// assert_eq!(Pattern::seq(&[a.clone(), Pattern::empty()])?, a);
    /// assert_eq!(Pattern::seq(&[])?, Pattern::empty());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn seq(parts: &[Pattern]) -> Result<Self, Error> {
        Self::seq_of(parts.to_vec()).capped("the seq")
    }

    /// The sequences that at least one part matches ("or"). No part gives `none`. Refused with
    /// `OutsideDomain` where the value has more than [`MAX_NODES`] nodes.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let (a, b) = (Pattern::symbols(&[(97, 97)])?, Pattern::symbols(&[(98, 98)])?);
    /// assert_eq!(Pattern::alt(&[b.clone(), a.clone(), b.clone()])?, Pattern::alt(&[a, b])?);
    /// assert_eq!(Pattern::alt(&[])?, Pattern::nothing());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn alt(parts: &[Pattern]) -> Result<Self, Error> {
        Self::join_of(parts.to_vec(), false).capped("the alt")
    }

    /// The sequences that every part matches ("and"). No part gives every sequence, `not` of
    /// `none`. Refused with `OutsideDomain` where the value has more than [`MAX_NODES`] nodes.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let ab = Pattern::symbols(&[(97, 98)])?;
    /// let a = Pattern::symbols(&[(97, 97)])?;
    /// assert_eq!(Pattern::both(&[a.clone(), Pattern::nothing().complement()?])?, a);
    /// assert_eq!(Pattern::both(&[a, ab])?.nodes(), 3);
    /// assert_eq!(Pattern::both(&[])?.text(), "pattern\nnone\nnot\n");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn both(parts: &[Pattern]) -> Result<Self, Error> {
        Self::join_of(parts.to_vec(), true).capped("the both")
    }

    /// Every sequence of symbols it does not match ("not"); a complement's complement is the
    /// pattern itself. Refused with `OutsideDomain` where the value has more than [`MAX_NODES`]
    /// nodes.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let a = Pattern::symbols(&[(97, 97)])?;
    /// assert_eq!(a.complement()?.text(), "pattern\nclass 97-97\nnot\n");
    /// assert_eq!(a.complement()?.complement()?, a);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn complement(&self) -> Result<Self, Error> {
        Self::not_of(self.clone()).capped("the complement")
    }

    /// Zero or more times: the empty sequence, and every sequence that splits into non-empty
    /// pieces each matched by the pattern. Refused with `OutsideDomain` where the value has more
    /// than [`MAX_NODES`] nodes.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let a = Pattern::symbols(&[(97, 97)])?;
    /// assert_eq!(a.star()?.star()?, a.star()?);
    /// assert_eq!(Pattern::nothing().star()?, Pattern::empty());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn star(&self) -> Result<Self, Error> {
        Self::star_of(self.clone()).capped("the star")
    }

    /// The kind of its top node.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Kind, Pattern};
    /// assert_eq!(Pattern::symbols(&[(0, 9)])?.kind(), Kind::Class);
    /// assert_eq!(Pattern::symbols(&[(0, 9)])?.star()?.kind(), Kind::Star);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn kind(&self) -> Kind {
        match self.node {
            Node::Nothing => Kind::Nothing,
            Node::Empty => Kind::Empty,
            Node::Class(_) => Kind::Class,
            Node::Seq(_) => Kind::Seq,
            Node::Alt(_) => Kind::Alt,
            Node::Both(_) => Kind::Both,
            Node::Not(_) => Kind::Not,
            Node::Star(_) => Kind::Star,
        }
    }

    /// The members of a `seq`, an `alt` or a `both`, in order; the one operand of a `not` or a
    /// `star`; nothing for the others.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let a = Pattern::symbols(&[(97, 97)])?;
    /// let p = Pattern::seq(&[a.clone(), a.clone()])?;
    /// assert_eq!(p.parts(), &[a.clone(), a.clone()]);
    /// assert_eq!(a.star()?.parts(), &[a.clone()]);
    /// assert!(a.parts().is_empty());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn parts(&self) -> &[Pattern] {
        match &self.node {
            Node::Seq(parts) | Node::Alt(parts) | Node::Both(parts) => parts,
            Node::Not(p) | Node::Star(p) => std::slice::from_ref(&**p),
            _ => &[],
        }
    }

    /// The ranges of a class, increasing and merged; nothing for any other kind.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// assert_eq!(Pattern::symbols(&[(3, 4), (0, 1)])?.ranges(), &[(0, 1), (3, 4)]);
    /// assert!(Pattern::empty().ranges().is_empty());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn ranges(&self) -> &[(u32, u32)] {
        match &self.node {
            Node::Class(ranges) => ranges,
            _ => &[],
        }
    }

    /// How many nodes it has, its lines after the first.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let a = Pattern::symbols(&[(97, 97)])?;
    /// assert_eq!(Pattern::seq(&[a.clone(), a])?.star()?.nodes(), 4);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn nodes(&self) -> usize {
        self.nodes as usize
    }

    /// Whether it matches the empty sequence.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let a = Pattern::symbols(&[(97, 97)])?;
    /// assert!(a.star()?.nullable() && !a.nullable() && a.complement()?.nullable());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn nullable(&self) -> bool {
        self.nullable
    }

    /// The derivative by `symbol`: the pattern that matches `w` exactly when this one matches
    /// `symbol` followed by `w`, in normal form. Refused with `OutsideDomain` where it has more than
    /// [`MAX_NODES`] nodes; a part on the way to it is not held to that cap.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let (a, b) = (Pattern::symbols(&[(97, 97)])?, Pattern::symbols(&[(98, 98)])?);
    /// let p = Pattern::seq(&[a.clone(), b.clone()])?.star()?;
    /// assert_eq!(p.derivative(97)?, Pattern::seq(&[b, p.clone()])?);
    /// assert_eq!(p.derivative(98)?, Pattern::nothing());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn derivative(&self, symbol: u32) -> Result<Self, Error> {
        self.derived(symbol).capped("the derivative")
    }

    /// The derivative by `symbol`, every result put through the normal form, with no cap.
    fn derived(&self, symbol: u32) -> Self {
        match &self.node {
            Node::Nothing | Node::Empty => Self::nothing(),
            Node::Class(ranges) => {
                let inside = ranges
                    .binary_search_by(|&(lo, hi)| {
                        if hi < symbol {
                            Ordering::Less
                        } else if lo > symbol {
                            Ordering::Greater
                        } else {
                            Ordering::Equal
                        }
                    })
                    .is_ok();
                if inside {
                    Self::empty()
                } else {
                    Self::nothing()
                }
            }
            Node::Seq(parts) => {
                let mut terms = Vec::new();
                for (i, part) in parts.iter().enumerate() {
                    let first = part.derived(symbol);
                    if first.node != Node::Nothing {
                        let mut term = Vec::with_capacity(parts.len() - i);
                        term.push(first);
                        term.extend(parts[i + 1..].iter().cloned());
                        terms.push(Self::seq_of(term));
                    }
                    if !part.nullable {
                        break;
                    }
                }
                Self::join_of(terms, false)
            }
            Node::Alt(parts) => {
                Self::join_of(parts.iter().map(|p| p.derived(symbol)).collect(), false)
            }
            Node::Both(parts) => {
                Self::join_of(parts.iter().map(|p| p.derived(symbol)).collect(), true)
            }
            Node::Not(p) => Self::not_of(p.derived(symbol)),
            Node::Star(p) => Self::seq_of(vec![p.derived(symbol), self.clone()]),
        }
    }

    /// Its text: the line `pattern`, then one line a node, the parts before the node that joins
    /// them.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let a = Pattern::symbols(&[(97, 98)])?;
    /// assert_eq!(a.star()?.complement()?.text(), "pattern\nclass 97-98\nstar\nnot\n");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn text(&self) -> String {
        let mut out = String::from("pattern\n");
        for node in lines(self) {
            put_line(node, &mut out);
            out.push('\n');
        }
        out
    }

    /// Its bytes: its text, UTF-8.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// assert_eq!(Pattern::empty().bytes(), b"pattern\nempty\n");
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex, taken line by line as they are written.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// assert_eq!(
    ///     Pattern::nothing().digest(),
    ///     "fd0ca50b1fdaa2a73795404558258165f8961f3cbef2a99f9129a103f263c331"
    /// );
    /// ```
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(b"pattern\n");
        let mut line = String::new();
        for node in lines(self) {
            line.clear();
            put_line(node, &mut line);
            line.push('\n');
            hasher.update(line.as_bytes());
        }
        hex(&hasher.finish())
    }

    /// Read a pattern from its text. Only a pattern's canonical text is accepted. Refused with
    /// `OutsideDomain`: more than [`MAX_NODES`] node lines, then a class line of more than
    /// [`MAX_RANGES`] ranges. Then with `GrammarError`: every line that does not read (a first
    /// line that is not `pattern`, a word or a number outside the grammar, a last line with no
    /// line feed); else the first node line with too few nodes open; else the last line, where more
    /// than one node or none is open at the end; else the first line where the text and the
    /// canonical text of the value it gives part.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::Pattern;
    /// let p = Pattern::symbols(&[(48, 57)])?.star()?;
    /// assert_eq!(Pattern::read(&p.text())?, p);
    /// assert!(Pattern::read("pattern\nclass 98-98\nclass 97-97\nalt 2\n").is_err());
    /// assert!(Pattern::read("pattern\nseq 2\n").is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(text: &str) -> Result<Self, Error> {
        let pieces = text.split('\n').skip(1).take(MAX_NODES + 2).count();
        let node_lines = pieces - usize::from(text.ends_with('\n') && pieces > 0);
        if node_lines > MAX_NODES {
            return Err(refuse(
                OP_PATTERN,
                format!("more than {MAX_NODES} node lines"),
            ));
        }
        for (at, line) in text.split('\n').enumerate().skip(1).take(node_lines) {
            let mut words = line.split(' ');
            if words.next() == Some("class") && words.take(MAX_RANGES + 1).count() > MAX_RANGES {
                return Err(refuse(
                    OP_PATTERN,
                    format!("line {}: a class of more than {MAX_RANGES} ranges", at + 1),
                ));
            }
        }
        let grammar = |line: usize, reason: &str| Error::GrammarError {
            errors: vec![(line, reason.into())],
        };
        let mut given: Vec<&str> = text.split('\n').collect();
        let ended = given.len() > 1 && given.last() == Some(&"");
        if ended {
            given.pop();
        }
        let mut errors: Vec<(usize, String)> = Vec::new();
        if given[0] != "pattern" {
            errors.push((1, "the first line is `pattern`".into()));
        }
        let mut tokens = Vec::with_capacity(given.len());
        for (at, line) in given.iter().enumerate().skip(1) {
            match token(line) {
                Some(t) => tokens.push((at + 1, t)),
                None => errors.push((
                    at + 1,
                    "a node line is `none`, `empty`, `not`, `star`, `class` and its ranges, or \
                     `seq`, `alt` or `both` and a count of at least 2"
                        .into(),
                )),
            }
        }
        if !ended {
            errors.push((given.len(), "every line ends with a line feed".into()));
        }
        if !errors.is_empty() {
            errors.sort();
            return Err(Error::GrammarError { errors });
        }
        let mut open = 0usize;
        for (at, t) in &tokens {
            let takes = match t {
                Token::Leaf(_) => 0,
                Token::Not | Token::Star => 1,
                Token::Join(_, n) => *n,
            };
            if open < takes {
                return Err(grammar(*at, "the line takes more nodes than are open"));
            }
            open = open - takes + 1;
        }
        if open != 1 {
            return Err(grammar(
                given.len(),
                "a pattern ends with exactly one node open",
            ));
        }
        let mut stack: Vec<Pattern> = Vec::new();
        for (_, t) in tokens {
            let made = match t {
                Token::Leaf(p) => p,
                Token::Not => Self::not_of(stack.pop().unwrap_or_else(Self::nothing)),
                Token::Star => Self::star_of(stack.pop().unwrap_or_else(Self::nothing)),
                Token::Join(kind, n) => {
                    let parts = stack.split_off(stack.len() - n);
                    match kind {
                        Kind::Seq => Self::seq_of(parts),
                        Kind::Both => Self::join_of(parts, true),
                        _ => Self::join_of(parts, false),
                    }
                }
            };
            stack.push(made);
        }
        let value = stack.pop().unwrap_or_else(Self::nothing);
        let mut written = String::new();
        let mut at = 2;
        let mut rest = given.iter().skip(1);
        for node in lines(&value) {
            written.clear();
            put_line(node, &mut written);
            if rest.next() != Some(&written.as_str()) {
                return Err(grammar(at, "the text is not a pattern's canonical text"));
            }
            at += 1;
        }
        if rest.next().is_some() {
            return Err(grammar(at, "the text is not a pattern's canonical text"));
        }
        Ok(value)
    }
}

/// One node line, read.
enum Token {
    Leaf(Pattern),
    Join(Kind, usize),
    Not,
    Star,
}

/// A number as the grammar writes it: decimal, no sign, no leading zero, at most 4,294,967,295.
/// One of more than ten digits is refused without being read.
fn number(word: &str) -> Option<u32> {
    if word.is_empty()
        || word.len() > 10
        || !word.bytes().all(|b| b.is_ascii_digit())
        || (word.len() > 1 && word.starts_with('0'))
    {
        return None;
    }
    word.parse::<u64>().ok().and_then(|n| u32::try_from(n).ok())
}

fn token(line: &str) -> Option<Token> {
    match line {
        "none" => return Some(Token::Leaf(Pattern::nothing())),
        "empty" => return Some(Token::Leaf(Pattern::empty())),
        "not" => return Some(Token::Not),
        "star" => return Some(Token::Star),
        _ => {}
    }
    let (word, rest) = line.split_once(' ')?;
    let kind = match word {
        "class" => {
            let mut ranges = Vec::new();
            let mut floor = 0u64;
            for range in rest.split(' ') {
                let (lo, hi) = range.split_once('-')?;
                let (lo, hi) = (number(lo)?, number(hi)?);
                if lo > hi || u64::from(lo) < floor {
                    return None;
                }
                floor = u64::from(hi) + 2;
                ranges.push((lo, hi));
            }
            return Some(Token::Leaf(Pattern::of(Node::Class(Arc::from(ranges)))));
        }
        "seq" => Kind::Seq,
        "alt" => Kind::Alt,
        "both" => Kind::Both,
        _ => return None,
    };
    let n = number(rest)?;
    (n >= 2).then_some(Token::Join(kind, n as usize))
}

/// The derivatives of one pattern, as a table: a state for each, a column for each letter.
///
/// State 0 is the pattern. The letters are the stretches of symbols that no class of the pattern
/// tells apart, each named by its least symbol, its cut. It holds `4·S·L + 2·S + 4·L` bytes beside
/// the pattern, for `S` states and `L` letters; the states' patterns are let go once the table is
/// made.
///
/// Its **text** is the lines `pattern-automaton`, `pattern <the pattern's digest>`, `states <S>`,
/// `cuts <c0> <c1> ...`, then for each state `q` from 0 the line `state <q> <accept or reject>
/// <alive or dead> <the next state by letter 0> <by letter 1> ...`. Its bytes are its text, and its
/// digest the SHA-256 of them. There is no reader of an automaton's bytes.
///
/// # Example
///
/// ```
/// use fastwsp::ground::pattern::{Automaton, Pattern};
/// let a = Pattern::symbols(&[(97, 97)])?;
/// let p = Pattern::seq(&[a.star()?, Pattern::symbols(&[(98, 98)])?])?;
/// let machine = Automaton::compile(&p, 3)?;
/// assert_eq!((machine.states(), machine.cuts()), (3, &[0, 97, 98, 99][..]));
/// assert_eq!(machine.spans(b"xaab ab", 100)?, vec![(1, 4), (5, 7)]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Automaton {
    pattern: Pattern,
    /// The least symbol of each letter, increasing, the first 0.
    cuts: Vec<u32>,
    /// The next state of state `q` by letter `l` at `q · L + l`.
    next: Vec<u32>,
    accept: Vec<bool>,
    alive: Vec<bool>,
}

/// The cuts of a pattern: 0, every first symbol of a range and every one past the last, sorted and
/// each once. Refused past [`MAX_LETTERS`].
fn letters(pattern: &Pattern) -> Result<Vec<u32>, Error> {
    let mut cuts = vec![0u32];
    let mut stack = vec![pattern];
    while let Some(node) = stack.pop() {
        stack.extend(node.parts());
        let ranges = node.ranges();
        if ranges.is_empty() {
            continue;
        }
        // Within a class the cuts already increase: each range ends at least 2 below the next.
        let mut theirs = ranges
            .iter()
            .flat_map(|&(lo, hi)| std::iter::once(lo).chain(hi.checked_add(1)))
            .peekable();
        let mut ours = cuts.iter().copied().peekable();
        let mut merged = Vec::with_capacity((cuts.len() + 2 * ranges.len()).min(MAX_LETTERS + 1));
        loop {
            let cut = match (ours.peek().copied(), theirs.peek().copied()) {
                (None, None) => break,
                (Some(x), Some(y)) if x == y => {
                    ours.next();
                    theirs.next()
                }
                (Some(x), Some(y)) if x < y => ours.next(),
                (Some(_), None) => ours.next(),
                _ => theirs.next(),
            };
            if merged.len() == MAX_LETTERS {
                return Err(refuse(
                    OP_AUTOMATON,
                    format!("the pattern's classes make more than {MAX_LETTERS} letters"),
                ));
            }
            merged.extend(cut);
        }
        cuts = merged;
    }
    Ok(cuts)
}

/// A number that equal patterns share, read from their shape alone, so that a state is found
/// without hashing every range.
fn fingerprint(p: &Pattern) -> u64 {
    let mut h = BuildHasherDefault::<DefaultHasher>::default().build_hasher();
    for node in lines(p) {
        (node.kind() as u8).hash(&mut h);
        node.parts().len().hash(&mut h);
        let ranges = node.ranges();
        (ranges.len(), ranges.first(), ranges.last()).hash(&mut h);
    }
    h.finish()
}

/// Whether each state reaches an accepting state, by Tarjan's strongly connected components: a
/// component is taken whole once every component it reaches is done.
fn alive_of(next: &[u32], accept: &[bool], letters: usize) -> Vec<bool> {
    let states = accept.len();
    let mut index = vec![NONE; states];
    let mut low = vec![0u32; states];
    let mut on = vec![false; states];
    let mut reach = accept.to_vec();
    let mut alive = vec![false; states];
    let mut open: Vec<usize> = Vec::new();
    let mut calls: Vec<(usize, usize)> = Vec::new();
    let mut counter = 0u32;
    for root in 0..states {
        if index[root] != NONE {
            continue;
        }
        calls.push((root, 0));
        while let Some(&(v, done)) = calls.last() {
            if index[v] == NONE {
                (index[v], low[v], on[v]) = (counter, counter, true);
                counter += 1;
                open.push(v);
            }
            if done < letters {
                if let Some(top) = calls.last_mut() {
                    top.1 += 1;
                }
                let w = next[v * letters + done] as usize;
                if index[w] == NONE {
                    calls.push((w, 0));
                } else if on[w] {
                    low[v] = low[v].min(index[w]);
                } else {
                    reach[v] |= alive[w];
                }
                continue;
            }
            calls.pop();
            if low[v] == index[v] {
                let from = open.iter().rposition(|&u| u == v).unwrap_or(0);
                let any = open[from..].iter().any(|&u| reach[u]);
                for &u in &open[from..] {
                    alive[u] = any;
                    on[u] = false;
                }
                open.truncate(from);
            }
            if let Some(&(u, _)) = calls.last() {
                low[u] = low[u].min(low[v]);
                reach[u] |= if on[v] { reach[v] } else { alive[v] };
            }
        }
    }
    alive
}

/// The automaton of `pattern` under a budget of `budget` states: [`Automaton::compile`].
fn build(pattern: &Pattern, budget: u32) -> Result<Automaton, Error> {
    if budget > MAX_STATES {
        return Err(refuse(
            OP_AUTOMATON,
            format!("a budget of {budget} states, above the {MAX_STATES} allowed"),
        ));
    }
    let mut cuts = letters(pattern)?;
    if budget == 0 {
        return Err(Error::BudgetSpent { budget });
    }
    let mut states = vec![pattern.clone()];
    // The first state of each fingerprint, and the next state of the same one.
    let mut first: BTreeMap<u64, u32> = BTreeMap::new();
    first.insert(fingerprint(pattern), 0);
    let mut same = vec![NONE];
    let mut next: Vec<u32> = Vec::new();
    let mut q = 0;
    while q < states.len() {
        for &cut in &cuts {
            let d = states[q].derived(cut);
            let print = fingerprint(&d);
            let mut found = first.get(&print).copied().unwrap_or(NONE);
            while found != NONE && states[found as usize] != d {
                found = same[found as usize];
            }
            if found == NONE {
                if d.nodes() > MAX_NODES {
                    return Err(refuse(
                        OP_AUTOMATON,
                        format!(
                            "state {}'s pattern has {} nodes, more than the {MAX_NODES} allowed",
                            states.len(),
                            d.nodes()
                        ),
                    ));
                }
                if states.len() == budget as usize {
                    return Err(Error::BudgetSpent { budget });
                }
                found = states.len() as u32;
                same.push(first.insert(print, found).unwrap_or(NONE));
                states.push(d);
            }
            next.push(found);
        }
        q += 1;
    }
    let accept: Vec<bool> = states.iter().map(Pattern::nullable).collect();
    drop((states, first, same));
    // What the automaton keeps is its size, never the room its lists grew into.
    next.shrink_to_fit();
    cuts.shrink_to_fit();
    let alive = alive_of(&next, &accept, cuts.len());
    Ok(Automaton {
        pattern: pattern.clone(),
        cuts,
        next,
        accept,
        alive,
    })
}

impl Automaton {
    /// The automaton of `pattern`: its derivatives taken breadth first, one state for each normal
    /// form found, under a budget of `budget` states.
    ///
    /// It takes at most `64 (T + D) + 4·S·L + 2·S + 4·L + 4096` bytes for `S` states, `L` letters,
    /// `T` the nodes of the states' patterns together and `D` the nodes of the one derivative in
    /// flight (at most `N²` for a state of `N` nodes); the ranges are shared, not copied. Refused, in
    /// this order: with `OutsideDomain`, a `budget` above [`MAX_STATES`], then more than
    /// [`MAX_LETTERS`] letters; then with `BudgetSpent` a `budget` of 0; then, for each new state as
    /// it is found, with `OutsideDomain` where its pattern has more than [`MAX_NODES`] nodes, or with
    /// `BudgetSpent` where `budget` states exist already.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// use fastwsp::Error;
    /// let (a, b) = (Pattern::symbols(&[(97, 97)])?, Pattern::symbols(&[(98, 98)])?);
    /// let p = Pattern::seq(&[a, b])?.star()?;
    /// assert_eq!(Automaton::compile(&p, 3)?.states(), 3);
    /// assert_eq!(Automaton::compile(&p, 2), Err(Error::BudgetSpent { budget: 2 }));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn compile(pattern: &Pattern, budget: u32) -> Result<Self, Error> {
        build(pattern, budget)
    }

    /// The pattern it was made from, its state 0.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// assert_eq!(Automaton::compile(&Pattern::empty(), 2)?.pattern(), &Pattern::empty());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn pattern(&self) -> &Pattern {
        &self.pattern
    }

    /// How many states it has.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// assert_eq!(Automaton::compile(&Pattern::symbols(&[(7, 7)])?, 3)?.states(), 3);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn states(&self) -> u32 {
        self.accept.len() as u32
    }

    /// The least symbol of each letter, increasing, the first 0: 0, every first symbol of a range
    /// of a class of the pattern, and every symbol one past the last of such a range.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// let class = Pattern::symbols(&[(48, 57), (97, 102)])?;
    /// assert_eq!(Automaton::compile(&class, 3)?.cuts(), &[0, 48, 58, 97, 103]);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn cuts(&self) -> &[u32] {
        &self.cuts
    }

    /// The letter of `symbol`: the index of the largest cut at or below it.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// let machine = Automaton::compile(&Pattern::symbols(&[(48, 57)])?, 3)?;
    /// assert_eq!([0, 47, 48, 57, 58, u32::MAX].map(|s| machine.letter(s)), [0, 0, 1, 1, 2, 2]);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn letter(&self, symbol: u32) -> u32 {
        (self.cuts.partition_point(|&cut| cut <= symbol) - 1) as u32
    }

    fn check_state(&self, state: u32) -> Result<usize, Error> {
        if state >= self.states() {
            return Err(refuse(
                OP_AUTOMATON,
                format!("state {state} of an automaton of {} states", self.states()),
            ));
        }
        Ok(state as usize)
    }

    /// The state that `state` goes to by `letter`. Refused with `OutsideDomain`: a state that is not
    /// one of its states, then a letter that is not one of its letters.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// let machine = Automaton::compile(&Pattern::symbols(&[(7, 7)])?, 3)?;
    /// assert_eq!(machine.next(0, machine.letter(7))?, 2);
    /// assert!(machine.next(3, 0).is_err() && machine.next(0, 3).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn next(&self, state: u32, letter: u32) -> Result<u32, Error> {
        let q = self.check_state(state)?;
        if letter as usize >= self.cuts.len() {
            return Err(refuse(
                OP_AUTOMATON,
                format!(
                    "letter {letter} of an automaton of {} letters",
                    self.cuts.len()
                ),
            ));
        }
        Ok(self.next[q * self.cuts.len() + letter as usize])
    }

    /// Whether `state`'s pattern matches the empty sequence. Refused with `OutsideDomain` for a
    /// state that is not one of its states.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// let machine = Automaton::compile(&Pattern::symbols(&[(7, 7)])?, 3)?;
    /// assert_eq!((machine.accepts(0)?, machine.accepts(2)?), (false, true));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn accepts(&self, state: u32) -> Result<bool, Error> {
        Ok(self.accept[self.check_state(state)?])
    }

    /// Whether an accepting state is reached from `state` in zero or more steps. Refused with
    /// `OutsideDomain` for a state that is not one of its states.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// let machine = Automaton::compile(&Pattern::symbols(&[(7, 7)])?, 3)?;
    /// assert_eq!((machine.alive(0)?, machine.alive(1)?), (true, false));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn alive(&self, state: u32) -> Result<bool, Error> {
        Ok(self.alive[self.check_state(state)?])
    }

    fn step(&self, state: usize, symbol: u32) -> usize {
        self.next[state * self.cuts.len() + self.letter(symbol) as usize] as usize
    }

    /// Whether the pattern matches the whole `text`. It allocates nothing.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// let digits = Automaton::compile(&Pattern::symbols(&[(48, 57)])?.star()?, 9)?;
    /// assert!(digits.matches(b"2026") && digits.matches(b"") && !digits.matches(b"20x6"));
    /// assert!(digits.matches(&['1', '2']) && digits.matches(&[50u32, 48]));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn matches<T: Copy + Into<u32>>(&self, text: &[T]) -> bool {
        let mut q = 0;
        for &symbol in text {
            if !self.alive[q] {
                return false;
            }
            q = self.step(q, symbol.into());
        }
        self.accept[q]
    }

    /// The fewest symbols of `text` after which no sequence that begins with them is matched, or
    /// `None` where every beginning of the text, the whole text included, can still be completed.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// let ab = Pattern::seq(&[Pattern::symbols(&[(97, 97)])?, Pattern::symbols(&[(98, 98)])?])?;
    /// let machine = Automaton::compile(&ab, 9)?;
    /// assert_eq!((machine.dead_at(b"a"), machine.dead_at(b"ax"), machine.dead_at(b"abb")), (None, Some(2), Some(3)));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn dead_at<T: Copy + Into<u32>>(&self, text: &[T]) -> Option<usize> {
        if !self.alive[0] {
            return Some(0);
        }
        let mut q = 0;
        for (k, &symbol) in text.iter().enumerate() {
            q = self.step(q, symbol.into());
            if !self.alive[q] {
                return Some(k + 1);
            }
        }
        None
    }

    /// The end of the longest match that begins at `start`: the largest `e >= start` such that the
    /// pattern matches `text[start..e]`, the empty piece counted, or `None` where none does.
    /// Refused with `OutsideDomain` where `start` is past the end of the text.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// let digits = Automaton::compile(&Pattern::symbols(&[(48, 57)])?.star()?, 9)?;
    /// assert_eq!(digits.longest(b"x42y", 1)?, Some(3));
    /// assert_eq!(digits.longest(b"x42y", 0)?, Some(0));
    /// assert!(digits.longest(b"x42y", 5).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn longest<T: Copy + Into<u32>>(
        &self,
        text: &[T],
        start: usize,
    ) -> Result<Option<usize>, Error> {
        if start > text.len() {
            return Err(refuse(
                OP_SCAN,
                format!("a start of {start} in a text of {} symbols", text.len()),
            ));
        }
        let mut q = 0;
        let mut best = self.accept[0].then_some(start);
        for (k, &symbol) in text[start..].iter().enumerate() {
            if !self.alive[q] {
                break;
            }
            q = self.step(q, symbol.into());
            if self.accept[q] {
                best = Some(start + k + 1);
            }
        }
        Ok(best)
    }

    /// The leftmost-longest non-empty matches of `text`, as `(start, end)`: from position 0, the
    /// longest non-empty match there if there is one, then on from its end, else on from the next
    /// position. The spans are in order and do not overlap. A walk from a position reads the
    /// symbols there one at a time and stops before reading where no match can be completed or the
    /// text has ended; the walks read at most `n (n + 1) / 2` symbols for a text of `n`. Refused
    /// with `BudgetSpent` where they would read more than `budget`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// use fastwsp::Error;
    /// let a = Pattern::symbols(&[(97, 97)])?;
    /// let machine = Automaton::compile(&Pattern::seq(&[a.star()?, Pattern::symbols(&[(98, 98)])?])?, 3)?;
    /// assert_eq!(machine.spans(b"aaab", 4)?, vec![(0, 4)]);
    /// assert_eq!(machine.spans(b"aaaa", 10)?, vec![]);
    /// assert_eq!(machine.spans(b"aaaa", 9), Err(Error::BudgetSpent { budget: 9 }));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn spans<T: Copy + Into<u32>>(
        &self,
        text: &[T],
        budget: u32,
    ) -> Result<Vec<(usize, usize)>, Error> {
        let n = text.len();
        let mut out = Vec::new();
        let (mut p, mut steps) = (0usize, 0u64);
        while p < n {
            let (mut q, mut at, mut best) = (0usize, p, p);
            while self.alive[q] && at < n {
                if steps == u64::from(budget) {
                    return Err(Error::BudgetSpent { budget });
                }
                steps += 1;
                q = self.step(q, text[at].into());
                at += 1;
                if self.accept[q] {
                    best = at;
                }
            }
            if best > p {
                out.push((p, best));
                p = best;
            } else {
                p += 1;
            }
        }
        Ok(out)
    }

    /// Hand each line of the text, line feed included, to `sink`, in order.
    fn each_line(&self, mut sink: impl FnMut(&str)) {
        sink("pattern-automaton\n");
        let mut line = format!("pattern {}\nstates ", self.pattern.digest());
        push_number(&mut line, self.states());
        line.push_str("\ncuts");
        for &cut in &self.cuts {
            line.push(' ');
            push_number(&mut line, cut);
        }
        line.push('\n');
        sink(&line);
        let width = self.cuts.len();
        for q in 0..self.accept.len() {
            line.clear();
            line.push_str("state ");
            push_number(&mut line, q as u32);
            line.push_str(if self.accept[q] { " accept" } else { " reject" });
            line.push_str(if self.alive[q] { " alive" } else { " dead" });
            for &to in &self.next[q * width..(q + 1) * width] {
                line.push(' ');
                push_number(&mut line, to);
            }
            line.push('\n');
            sink(&line);
        }
    }

    /// Its text: the lines `pattern-automaton`, `pattern <digest>`, `states <S>`, `cuts ...`, then a
    /// line `state <q> <accept or reject> <alive or dead> <next by each letter>` for each state. At
    /// most `108 + 11·L + S·(24 + 5·L)` bytes.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// let text = Automaton::compile(&Pattern::nothing(), 1)?.text();
    /// assert!(text.starts_with("pattern-automaton\npattern fd0ca50b"));
    /// assert!(text.ends_with("\nstates 1\ncuts 0\nstate 0 reject dead 0\n"));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn text(&self) -> String {
        let mut out = String::new();
        self.each_line(|line| out.push_str(line));
        out
    }

    /// Its bytes: its text, UTF-8.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// assert_eq!(Automaton::compile(&Pattern::empty(), 2)?.bytes().len(), 152);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex, taken line by line with no copy of the
    /// text.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::pattern::{Automaton, Pattern};
    /// let (a, b) = (Pattern::symbols(&[(97, 97)])?, Pattern::symbols(&[(98, 98)])?);
    /// let machine = Automaton::compile(&Pattern::seq(&[a, b])?.star()?, 3)?;
    /// assert_eq!(machine.digest(), "a17c5cd73ac4c062b49d0ad4dfc8e417c9aeb6b7d8c25b1db0795d7ee393a4ed");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        self.each_line(|line| hasher.update(line.as_bytes()));
        hex(&hasher.finish())
    }
}

// The second matcher. It takes no derivative, builds no automaton, and shares nothing with the
// code above: it reads a pattern through `kind`, `parts` and `ranges` alone.

/// Refused past `MAX_CELLS`, by checked arithmetic: a product that does not fit is past it.
fn second_cells(pattern: &Pattern, n: usize) -> Result<usize, Error> {
    let width = u64::try_from(n).ok().and_then(|n| n.checked_add(1));
    let cells = width
        .and_then(|w| w.checked_mul(w))
        .and_then(|c| c.checked_mul(pattern.nodes() as u64));
    match cells {
        Some(c) if c <= MAX_CELLS => Ok(n + 1),
        _ => Err(Error::OutsideDomain {
            operation: OP_SECOND,
            reason: format!(
                "{} nodes against a text of {n} symbols pass the {MAX_CELLS} cells allowed",
                pattern.nodes()
            ),
        }),
    }
}

fn bit(table: &[u64], cell: usize) -> bool {
    table[cell / 64] >> (cell % 64) & 1 == 1
}

fn set_bit(table: &mut [u64], cell: usize, value: bool) {
    if value {
        table[cell / 64] |= 1 << (cell % 64);
    } else {
        table[cell / 64] &= !(1 << (cell % 64));
    }
}

/// The table of `x`: cell `i (n + 1) + j`, for `i <= j`, says whether `x` matches `text[i..j]`,
/// filled from the meaning of each kind and from nothing else.
fn second_table<T: Copy + Into<u32>>(x: &Pattern, text: &[T], w: usize) -> Vec<u64> {
    let mut out = vec![0u64; (w * w).div_ceil(64)];
    let parts = x.parts();
    match x.kind() {
        Kind::Nothing => {}
        Kind::Empty => (0..w).for_each(|i| set_bit(&mut out, i * w + i, true)),
        Kind::Class => {
            for (i, &symbol) in text.iter().enumerate() {
                let s: u32 = symbol.into();
                let inside = x.ranges().iter().any(|&(lo, hi)| lo <= s && s <= hi);
                set_bit(&mut out, i * w + i + 1, inside);
            }
        }
        Kind::Seq => {
            out = second_table(&parts[0], text, w);
            for part in &parts[1..] {
                let next = second_table(part, text, w);
                for i in 0..w {
                    // Each cell from those before it in its row: j falls, so they are unchanged.
                    for j in (i..w).rev() {
                        let joined = (i..=j).any(|m| bit(&out, i * w + m) && bit(&next, m * w + j));
                        set_bit(&mut out, i * w + j, joined);
                    }
                }
            }
        }
        Kind::Alt | Kind::Both => {
            out = second_table(&parts[0], text, w);
            for part in &parts[1..] {
                let next = second_table(part, text, w);
                for (cell, other) in out.iter_mut().zip(&next) {
                    if x.kind() == Kind::Alt {
                        *cell |= other;
                    } else {
                        *cell &= other;
                    }
                }
            }
        }
        Kind::Not => {
            let inner = second_table(&parts[0], text, w);
            for i in 0..w {
                for j in i..w {
                    set_bit(&mut out, i * w + j, !bit(&inner, i * w + j));
                }
            }
        }
        Kind::Star => {
            let inner = second_table(&parts[0], text, w);
            for i in (0..w).rev() {
                set_bit(&mut out, i * w + i, true);
                for j in i + 1..w {
                    let joined =
                        (i + 1..=j).any(|m| bit(&inner, i * w + m) && bit(&out, m * w + j));
                    set_bit(&mut out, i * w + j, joined);
                }
            }
        }
    }
    out
}

/// Whether `pattern` matches the whole `text`, by the second matcher: a table for each node of
/// which pieces of the text it matches, filled from the operators' meaning, with no derivative and
/// no automaton. It takes at most `nodes · (n + 1)² / 8 + 4096` bytes and `nodes · (n + 1)³` steps
/// of a bit. Refused with `OutsideDomain` where `nodes · (n + 1)²` passes [`MAX_CELLS`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::pattern::{simulate, Pattern};
/// let (a, b) = (Pattern::symbols(&[(97, 97)])?, Pattern::symbols(&[(98, 98)])?);
/// let p = Pattern::seq(&[a, b])?.star()?;
/// assert_eq!((simulate(&p, b"abab")?, simulate(&p, b"aba")?), (true, false));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn simulate<T: Copy + Into<u32>>(pattern: &Pattern, text: &[T]) -> Result<bool, Error> {
    let w = second_cells(pattern, text.len())?;
    Ok(bit(&second_table(pattern, text, w), w - 1))
}

/// The reasons `spans` is not the list of leftmost-longest non-empty matches of `pattern` in
/// `text`, empty when it is. It trusts no automaton: membership first, each span inside the text,
/// non-empty and at or after the one before, a list that fails here answered with that reason
/// alone; then, from the second matcher's table, each span a match with no longer match at its
/// start, and no non-empty match starting at a position that lies in no span. Refused with
/// `OutsideDomain` as [`simulate`] is.
///
/// # Example
///
/// ```
/// use fastwsp::ground::pattern::{check_spans, Pattern};
/// let digits = Pattern::seq(&[Pattern::symbols(&[(48, 57)])?, Pattern::symbols(&[(48, 57)])?.star()?])?;
/// assert!(check_spans(&digits, b"a12b3", &[(1, 3), (4, 5)])?.is_empty());
/// assert_eq!(check_spans(&digits, b"a12b3", &[(1, 2), (4, 5)])?.len(), 2);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_spans<T: Copy + Into<u32>>(
    pattern: &Pattern,
    text: &[T],
    spans: &[(usize, usize)],
) -> Result<Vec<String>, Error> {
    let w = second_cells(pattern, text.len())?;
    let n = text.len();
    let mut before = 0;
    for (k, &(s, e)) in spans.iter().enumerate() {
        if !(s < e && e <= n) || s < before {
            return Ok(vec![format!(
                "span {k} ({s}, {e}) is not a non-empty piece of the text of {n} symbols at or \
                 after the end {before} of the span before it"
            )]);
        }
        before = e;
    }
    let table = second_table(pattern, text, w);
    let longer = |s: usize, from: usize| (from + 1..=n).find(|&j| bit(&table, s * w + j));
    let mut reasons = Vec::new();
    let mut covered = 0;
    for (k, &(s, e)) in spans.iter().enumerate() {
        for g in covered..s {
            if let Some(j) = longer(g, g) {
                reasons.push(format!(
                    "position {g} lies in no span, but ({g}, {j}) is a match"
                ));
            }
        }
        if !bit(&table, s * w + e) {
            reasons.push(format!("span {k} ({s}, {e}) is not a match"));
        }
        if let Some(j) = longer(s, e) {
            reasons.push(format!(
                "span {k} ({s}, {e}) is not the longest: ({s}, {j}) is a match"
            ));
        }
        covered = e;
    }
    for g in covered..n {
        if let Some(j) = longer(g, g) {
            reasons.push(format!(
                "position {g} lies in no span, but ({g}, {j}) is a match"
            ));
        }
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    const A: u32 = 97;
    const B: u32 = 98;
    const C: u32 = 99;

    fn sym(s: u32) -> Pattern {
        Pattern::symbols(&[(s, s)]).unwrap()
    }
    fn any() -> Pattern {
        Pattern::nothing().complement().unwrap()
    }
    fn seq(parts: &[Pattern]) -> Pattern {
        Pattern::seq(parts).unwrap()
    }
    fn alt(parts: &[Pattern]) -> Pattern {
        Pattern::alt(parts).unwrap()
    }
    fn both(parts: &[Pattern]) -> Pattern {
        Pattern::both(parts).unwrap()
    }
    fn not(p: &Pattern) -> Pattern {
        p.complement().unwrap()
    }
    fn star(p: &Pattern) -> Pattern {
        p.star().unwrap()
    }
    fn word(text: &str) -> Pattern {
        seq(&text.bytes().map(|b| sym(u32::from(b))).collect::<Vec<_>>())
    }
    /// The steps `spans` takes: the least budget it returns under.
    fn steps(machine: &Automaton, text: &[u8]) -> u32 {
        let mut budget = 0;
        while machine.spans(text, budget).is_err() {
            budget += 1;
        }
        budget
    }
    fn rows(machine: &Automaton) -> Vec<String> {
        machine
            .text()
            .lines()
            .filter(|line| line.starts_with("state "))
            .map(str::to_owned)
            .collect()
    }
    fn texts(alphabet: &[u32], longest: usize) -> Vec<Vec<u32>> {
        let mut all = vec![vec![]];
        let mut last = vec![vec![]];
        for _ in 0..longest {
            last = last
                .iter()
                .flat_map(|t: &Vec<u32>| {
                    alphabet.iter().map(move |&s| {
                        let mut u = t.clone();
                        u.push(s);
                        u
                    })
                })
                .collect();
            all.extend(last.iter().cloned());
        }
        all
    }
    fn outside<T: std::fmt::Debug>(r: Result<T, Error>) {
        assert!(matches!(r, Err(Error::OutsideDomain { .. })), "{r:?}");
    }

    #[test]
    fn kind_words_are_the_lines_words() {
        let words: Vec<&str> = Kind::ALL.iter().map(|k| k.as_str()).collect();
        assert_eq!(
            words,
            ["none", "empty", "class", "seq", "alt", "both", "not", "star"]
        );
        let shown = [
            Pattern::nothing(),
            Pattern::empty(),
            sym(A),
            word("ab"),
            alt(&[sym(A), sym(B)]),
            both(&[sym(A), sym(B)]),
            any(),
            star(&sym(A)),
        ];
        assert_eq!(shown.map(|p| p.kind()), Kind::ALL);
        assert_eq!(both(&[sym(A), any()]).kind(), Kind::Class);
    }

    #[test]
    fn example_1_a_star_of_a_seq() {
        let p = star(&word("ab"));
        assert_eq!(p.text(), "pattern\nclass 97-97\nclass 98-98\nseq 2\nstar\n");
        assert_eq!((p.bytes().len(), p.nodes(), p.nullable()), (43, 4, true));
        assert_eq!(
            p.digest(),
            "f6aa237de023bb6f013250fe2ff5123db1ca6ac3e57a6570ac721549225f3bd3"
        );
        let d = p.derivative(A).unwrap();
        assert_eq!(
            d.text(),
            "pattern\nclass 98-98\nclass 97-97\nclass 98-98\nseq 2\nstar\nseq 2\n"
        );
        assert_eq!(
            d.digest(),
            "d2d20647a62403122777e820dcb4ca2f43cb661b0751d679faf58a5a7cfb10c4"
        );
        assert!(!d.nullable());
        assert_eq!(p.derivative(B).unwrap().text(), "pattern\nnone\n");
        let machine = Automaton::compile(&p, 3).unwrap();
        for (t, m) in [
            (&b""[..], true),
            (b"ab", true),
            (b"abab", true),
            (b"aba", false),
            (b"ba", false),
        ] {
            assert_eq!(machine.matches(t), m);
            assert_eq!(simulate(&p, t).unwrap(), m);
        }
        let text = format!("pattern-automaton\npattern {}\nstates 3\ncuts 0 97 98 99\nstate 0 accept alive 1 2 1 1\nstate 1 reject dead 1 1 1 1\nstate 2 reject alive 1 1 0 1\n", p.digest());
        assert_eq!(machine.text(), text);
        assert_eq!(machine.bytes().len(), 202);
        assert_eq!(
            machine.digest(),
            "a17c5cd73ac4c062b49d0ad4dfc8e417c9aeb6b7d8c25b1db0795d7ee393a4ed"
        );
        assert_eq!(
            Automaton::compile(&p, 2),
            Err(Error::BudgetSpent { budget: 2 })
        );
        assert_eq!(machine.longest(b"ab", 0), Ok(Some(2)));
        assert_eq!(machine.longest(b"aba", 0), Ok(Some(2)));
        assert_eq!(machine.longest(b"ba", 0), Ok(Some(0)));
        assert_eq!(machine.longest(b"ab", 2), Ok(Some(2)));
        outside(machine.longest(b"ab", 3));
        outside(machine.longest(b"ab", usize::MAX));
    }

    #[test]
    fn example_2_and_and_not() {
        let ab = Pattern::symbols(&[(A, B)]).unwrap();
        let p = both(&[star(&ab), not(&seq(&[any(), sym(B), sym(B), any()]))]);
        assert_eq!(p.text(), "pattern\nclass 97-98\nstar\nnone\nnot\nclass 98-98\nclass 98-98\nnone\nnot\nseq 4\nnot\nboth 2\n");
        assert_eq!((p.bytes().len(), p.nodes()), (84, 11));
        assert_eq!(
            p.digest(),
            "16092b7d125d152446233035896a21da01ef21afcad0dade4d64596c23944b7d"
        );
        let machine = Automaton::compile(&p, 3).unwrap();
        assert_eq!(
            rows(&machine),
            [
                "state 0 accept alive 1 0 2 1",
                "state 1 reject dead 1 1 1 1",
                "state 2 accept alive 1 0 1 1"
            ]
        );
        assert_eq!(machine.cuts(), &[0, 97, 98, 99]);
        assert_eq!(machine.bytes().len(), 202);
        assert_eq!(
            machine.digest(),
            "9f7057032a314dba4be3d53dca748ae14069a22b5d977f8edbf69100e593bb57"
        );
        for (t, m) in [
            (&b""[..], true),
            (b"abab", true),
            (b"bab", true),
            (b"abba", false),
            (b"bb", false),
            (b"abc", false),
        ] {
            assert_eq!((machine.matches(t), simulate(&p, t).unwrap()), (m, m));
        }
        assert_eq!(
            [&b"abab"[..], b"abba", b"abc", b"bb"].map(|t| machine.dead_at(t)),
            [None, Some(3), Some(3), Some(2)]
        );
        let counts: Vec<usize> = (0..=10)
            .map(|n| {
                texts(&[A, B], n)
                    .iter()
                    .filter(|t| t.len() == n && machine.matches(t))
                    .count()
            })
            .collect();
        assert_eq!(counts, [1, 2, 3, 5, 8, 13, 21, 34, 55, 89, 144]);
    }

    #[test]
    fn example_3_leftmost_longest() {
        let p = alt(&[sym(A), word("ab"), word("abc")]);
        assert_eq!(p.text(), "pattern\nclass 97-97\nclass 97-97\nclass 98-98\nclass 99-99\nseq 3\nclass 97-97\nclass 98-98\nseq 2\nalt 3\n");
        assert_eq!((p.bytes().len(), p.nodes()), (98, 9));
        assert_eq!(
            p.digest(),
            "b4587167fa478730798a7f13832ce64fd73a256a9ea167e06d111aac569f83d3"
        );
        let machine = Automaton::compile(&p, 5).unwrap();
        assert_eq!(
            (
                machine.states(),
                machine.cuts().len(),
                machine.bytes().len()
            ),
            (5, 5, 274)
        );
        assert_eq!(
            machine.digest(),
            "877e09accbe2b852129e18d99d02fb661a8eaa00029e20c05f05257db771d35d"
        );
        type Case = (&'static [u8], Vec<(usize, usize)>, u32);
        let cases: [Case; 6] = [
            (b"xabcabx", vec![(1, 4), (4, 6)], 9),
            (b"abcabc", vec![(0, 3), (3, 6)], 7),
            (b"aaa", vec![(0, 1), (1, 2), (2, 3)], 5),
            (b"", vec![], 0),
            (b"x", vec![], 1),
            (b"ab", vec![(0, 2)], 2),
        ];
        for (t, want, taken) in cases {
            assert_eq!(machine.spans(t, u32::MAX).unwrap(), want);
            assert_eq!(steps(&machine, t), taken);
            assert!(check_spans(&p, t, &want).unwrap().is_empty());
        }
    }

    #[test]
    fn example_4_the_budget_of_steps() {
        let machine = Automaton::compile(&seq(&[star(&sym(A)), sym(B)]), 3).unwrap();
        assert_eq!(machine.spans(b"aaab", 4), Ok(vec![(0, 4)]));
        assert_eq!(steps(&machine, b"aaab"), 4);
        assert_eq!(machine.spans(b"aaaa", 10), Ok(vec![]));
        assert_eq!(
            machine.spans(b"aaaa", 9),
            Err(Error::BudgetSpent { budget: 9 })
        );
        for (n, taken) in [(0, 0), (1, 1), (2, 3), (3, 6), (8, 36), (100, 5050)] {
            let text = vec![b'a'; n];
            assert!(machine.spans(&text, taken).is_ok());
            if taken > 0 {
                assert_eq!(
                    machine.spans(&text, taken - 1),
                    Err(Error::BudgetSpent { budget: taken - 1 })
                );
            }
        }
    }

    #[test]
    fn example_5_never_1_after_0() {
        let p = not(&seq(&[any(), sym(0), any(), sym(1), any()]));
        assert_eq!(
            p.text(),
            "pattern\nnone\nnot\nclass 0-0\nnone\nnot\nclass 1-1\nnone\nnot\nseq 5\nnot\n"
        );
        assert_eq!((p.bytes().len(), p.nodes()), (65, 10));
        assert_eq!(
            p.digest(),
            "ffab9f2d944a2d357419f7d9f929cd567212bf1e92b30d0065ecbb0d45c93cfe"
        );
        let machine = Automaton::compile(&p, 3).unwrap();
        assert_eq!(machine.cuts(), &[0, 1, 2]);
        assert_eq!(
            rows(&machine),
            [
                "state 0 accept alive 1 0 0",
                "state 1 accept alive 1 2 1",
                "state 2 reject dead 2 2 2"
            ]
        );
        assert_eq!(machine.bytes().len(), 191);
        assert_eq!(
            machine.digest(),
            "d8e371b40796cdba989f1dbfe99e28f00c1c60d5c6f10a7b16c88768c46548f8"
        );
        for (t, m, dead) in [
            (&[2u32, 0, 2, 1, 2][..], false, Some(4)),
            (&[1, 1, 2, 0, 0], true, None),
            (&[0, 1], false, Some(2)),
            (&[1, 0], true, None),
            (&[], true, None),
        ] {
            assert_eq!(
                (
                    machine.matches(t),
                    simulate(&p, t).unwrap(),
                    machine.dead_at(t)
                ),
                (m, m, dead)
            );
        }
    }

    fn growth(k: usize) -> Pattern {
        let ab = Pattern::symbols(&[(A, B)]).unwrap();
        let mut parts = vec![star(&ab), sym(A)];
        parts.extend(std::iter::repeat_n(ab, k));
        seq(&parts)
    }

    #[test]
    fn example_6_growth_meets_the_budget() {
        let states: Vec<u32> = (0..=10)
            .map(|k| Automaton::compile(&growth(k), MAX_STATES).unwrap().states())
            .collect();
        assert_eq!(states, [3, 5, 9, 17, 33, 65, 129, 257, 513, 1025, 2049]);
        assert_eq!(growth(3).nodes(), 7);
        assert_eq!(Automaton::compile(&growth(3), 17).unwrap().states(), 17);
        assert_eq!(
            Automaton::compile(&growth(3), 16),
            Err(Error::BudgetSpent { budget: 16 })
        );
        assert_eq!(growth(11).nodes(), 15);
        assert_eq!(
            Automaton::compile(&growth(11), MAX_STATES),
            Err(Error::BudgetSpent { budget: MAX_STATES })
        );
        // The states' patterns at k = 10, found by derivatives alone.
        let mut found = std::collections::BTreeSet::new();
        let mut queue = vec![growth(10)];
        while let Some(p) = queue.pop() {
            if found.insert(p.text()) {
                queue.extend([0, A, B, C].map(|s| p.derivative(s).unwrap()));
            }
        }
        let sizes: Vec<usize> = found.iter().map(|t| t.lines().count() - 1).collect();
        assert_eq!(
            (found.len(), sizes.iter().max(), sizes.iter().sum::<usize>()),
            (2049, Some(&80), 97_280)
        );
    }

    #[test]
    fn example_7_the_three_smallest() {
        let three = [Pattern::nothing(), Pattern::empty(), any()];
        let texts_ = [
            "pattern\nnone\n",
            "pattern\nempty\n",
            "pattern\nnone\nnot\n",
        ];
        let digests = [
            "fd0ca50b1fdaa2a73795404558258165f8961f3cbef2a99f9129a103f263c331",
            "ea52651d01318dae6a4775cc3f8a9754ee781ea31cef69e41042422ff853cf57",
            "883d5297e7fc4791bbd4624ca17da3e7b52184789905a93848422f48cbab59e0",
        ];
        let machines: Vec<Automaton> = three
            .iter()
            .map(|p| Automaton::compile(p, 2).unwrap())
            .collect();
        for (i, p) in three.iter().enumerate() {
            assert_eq!(
                (p.text(), p.digest()),
                (texts_[i].to_owned(), digests[i].to_owned())
            );
        }
        assert_eq!(
            machines.iter().map(Automaton::states).collect::<Vec<_>>(),
            [1, 2, 1]
        );
        let empty: [u32; 0] = [];
        assert_eq!(
            machines
                .iter()
                .map(|m| m.matches(&empty))
                .collect::<Vec<_>>(),
            [false, true, true]
        );
        assert_eq!(
            machines
                .iter()
                .map(|m| m.matches(&[7u32]))
                .collect::<Vec<_>>(),
            [false, false, true]
        );
        assert_eq!(
            machines
                .iter()
                .map(|m| m.dead_at(&empty))
                .collect::<Vec<_>>(),
            [Some(0), None, None]
        );
        assert_eq!(
            machines
                .iter()
                .map(|m| m.dead_at(&[7u32]))
                .collect::<Vec<_>>(),
            [Some(0), Some(1), None]
        );
        assert_eq!(
            machines
                .iter()
                .map(|m| m.spans(&[7u32, 7], 99).unwrap())
                .collect::<Vec<_>>(),
            [vec![], vec![], vec![(0, 2)]]
        );
        assert_eq!(
            machines
                .iter()
                .map(|m| {
                    let mut b = 0;
                    while m.spans(&[7u32, 7], b).is_err() {
                        b += 1
                    }
                    b
                })
                .collect::<Vec<_>>(),
            [0, 2, 2]
        );
        assert_eq!(
            machines
                .iter()
                .map(|m| m.longest(&[7u32], 0).unwrap())
                .collect::<Vec<_>>(),
            [None, Some(0), Some(1)]
        );
        assert_eq!(
            Automaton::compile(&Pattern::empty(), 1),
            Err(Error::BudgetSpent { budget: 1 })
        );
        assert!(Automaton::compile(&Pattern::nothing(), 1).is_ok());
        for p in &three {
            assert_eq!(
                Automaton::compile(p, 0),
                Err(Error::BudgetSpent { budget: 0 })
            );
            assert!(Automaton::compile(p, MAX_STATES).is_ok());
            outside(Automaton::compile(p, MAX_STATES + 1));
            outside(Automaton::compile(p, u32::MAX));
        }
    }

    #[test]
    fn example_8_the_ends_of_the_alphabet() {
        let all = Pattern::symbols(&[(0, u32::MAX)]).unwrap();
        assert_eq!(all.text(), "pattern\nclass 0-4294967295\n");
        assert_eq!(Automaton::compile(&all, 3).unwrap().cuts(), &[0]);
        let top = Pattern::symbols(&[(u32::MAX, u32::MAX)]).unwrap();
        assert_eq!(Automaton::compile(&top, 3).unwrap().cuts(), &[0, u32::MAX]);
        let p = seq(&[top, all]);
        let machine = Automaton::compile(&p, 4).unwrap();
        assert_eq!(machine.states(), 4);
        assert!(
            machine.matches(&[u32::MAX, 0])
                && machine.matches(&[u32::MAX, u32::MAX])
                && !machine.matches(&[u32::MAX - 1, 0])
        );
        let t = [0, u32::MAX, u32::MAX, u32::MAX];
        assert_eq!(machine.spans(&t, 99), Ok(vec![(1, 3)]));
        assert!(machine.spans(&t, 5).is_ok() && machine.spans(&t, 4).is_err());
        assert_eq!(machine.letter(u32::MAX), 1);
        assert!(simulate(&p, &[u32::MAX, 0]).unwrap());
    }

    #[test]
    fn example_9_the_normal_form() {
        let (a, b, c) = (sym(A), sym(B), sym(C));
        assert_eq!(
            alt(&[b.clone(), a.clone(), b.clone()]),
            alt(&[a.clone(), b.clone()])
        );
        assert_eq!(
            alt(&[a.clone(), b.clone()]).text(),
            "pattern\nclass 97-97\nclass 98-98\nalt 2\n"
        );
        for p in [
            alt(&[a.clone(), Pattern::nothing()]),
            both(&[a.clone(), any()]),
            seq(&[a.clone(), Pattern::empty()]),
            not(&not(&a)),
        ] {
            assert_eq!(p, a);
        }
        assert_eq!(star(&star(&a)), star(&a));
        assert_eq!(seq(&[a.clone(), Pattern::nothing()]), Pattern::nothing());
        assert_eq!(both(&[a.clone(), Pattern::nothing()]), Pattern::nothing());
        assert_eq!(alt(&[a.clone(), any()]), any());
        assert_eq!(star(&Pattern::nothing()), Pattern::empty());
        assert_eq!(star(&Pattern::empty()), Pattern::empty());
        assert_eq!(
            seq(&[seq(&[a.clone(), b.clone()]), c.clone()]),
            seq(&[a.clone(), b.clone(), c.clone()])
        );
        assert_eq!(
            alt(&[alt(&[c.clone(), a.clone()]), b.clone()]),
            alt(&[a.clone(), b.clone(), c.clone()])
        );
        assert_eq!(
            both(&[both(&[c.clone(), a.clone()]), b.clone()]),
            both(&[a.clone(), b.clone(), c])
        );
        assert_eq!(
            Pattern::symbols(&[(5, 9), (0, 4), (10, 10), (12, 13)])
                .unwrap()
                .text(),
            "pattern\nclass 0-10 12-13\n"
        );
        assert_eq!(Pattern::symbols(&[]).unwrap(), Pattern::nothing());
        assert_eq!(Pattern::seq(&[]).unwrap(), Pattern::empty());
        assert_eq!(Pattern::alt(&[]).unwrap(), Pattern::nothing());
        assert_eq!(Pattern::both(&[]).unwrap(), any());
        assert_eq!(
            not(&star(&word("ab"))).digest(),
            "bc143c2d156f6085b9b92a9f1995f42b18b2721923a68c1e2dea7b2f598140fe"
        );
        // A class is never merged with a class inside alt or both.
        assert_eq!(alt(&[a.clone(), b.clone()]).nodes(), 3);
        assert_eq!(a.parts(), &[] as &[Pattern]);
        assert_eq!(star(&a).parts(), std::slice::from_ref(&a));
        assert_eq!(
            Pattern::symbols(&[
                (1, 1),
                (0, 0),
                (u32::MAX, u32::MAX),
                (u32::MAX - 1, u32::MAX)
            ])
            .unwrap()
            .ranges(),
            &[(0, 1), (u32::MAX - 1, u32::MAX)]
        );
    }

    fn class_of_512() -> Pattern {
        let ranges: Vec<(u32, u32)> = (0..512).map(|i| (2 * i, 2 * i)).collect();
        Pattern::symbols(&ranges).unwrap()
    }

    #[test]
    fn example_10_the_caps_on_ranges_and_letters() {
        let class = class_of_512();
        let machine = Automaton::compile(&class, 3).unwrap();
        assert_eq!((machine.cuts().len(), machine.states()), (1024, 3));
        let ranges: Vec<(u32, u32)> = (0..513).map(|i| (2 * i, 2 * i)).collect();
        outside(Pattern::symbols(&ranges));
        let more = alt(&[class, sym(1023)]);
        assert_eq!(more.nodes(), 3);
        outside(Automaton::compile(&more, 3));
        outside(Pattern::symbols(&[(5, 4)]));
        // More than the cap is refused before a range that does not read.
        let mut bad = ranges.clone();
        bad[0] = (5, 4);
        assert!(
            matches!(Pattern::symbols(&bad), Err(Error::OutsideDomain { reason, .. }) if reason.contains("513"))
        );
    }

    #[test]
    fn example_11_the_cap_met_by_a_derivative() {
        let w = |m| seq(&vec![sym(A); m]);
        let p = seq(&[star(&w(40)), star(&w(40))]);
        assert_eq!(p.nodes(), 85);
        assert_eq!(p.derivative(A).unwrap().nodes(), 207);
        assert_eq!(Automaton::compile(&p, 100).unwrap().states(), 42);
        let p = seq(&[star(&w(50)), star(&w(50))]);
        assert_eq!(p.nodes(), 105);
        assert_eq!(p.derived(A).nodes(), 257);
        outside(p.derivative(A));
        outside(Automaton::compile(&p, MAX_STATES));
    }

    #[test]
    fn example_12_the_cap_on_nodes_and_the_deepest_pattern() {
        assert_eq!(seq(&vec![sym(A); 255]).nodes(), 256);
        outside(Pattern::seq(&vec![sym(A); 256]));
        let mut deep = sym(A);
        for i in 0..255 {
            deep = if i % 2 == 0 { star(&deep) } else { not(&deep) };
        }
        assert_eq!((deep.nodes(), deep.kind()), (256, Kind::Star));
        assert_eq!(lines(&deep).count(), 256);
        assert_eq!(star(&deep), deep);
        outside(deep.complement());
        outside(Automaton::compile(&deep, MAX_STATES));
        assert_eq!(Pattern::read(&deep.text()), Ok(deep.clone()));
        // star, not, star, not, ... from a: a*, not a*, not a+, a+, a*, ...: the 255th is not a+.
        assert_eq!(
            (
                simulate(&deep, b""),
                simulate(&deep, b"aaa"),
                simulate(&deep, b"ab")
            ),
            (Ok(true), Ok(false), Ok(true))
        );
        assert!(check_spans(&deep, b"aaa", &[]).unwrap().is_empty());
        assert!(check_spans(&deep, b"ab", &[(0, 2)]).unwrap().is_empty());
        assert!(deep.derived(A).nodes() > MAX_NODES);
        assert_eq!(deep.digest().len(), 64);
    }

    #[test]
    fn example_13_the_second_matchers_cap() {
        let a = sym(A);
        assert!(simulate(&a, &vec![A; 2047]).is_ok());
        outside(simulate(&a, &vec![A; 2048]));
        outside(check_spans(&a, &vec![A; 2048], &[]));
        let four = star(&word("ab"));
        assert_eq!(four.nodes(), 4);
        assert!(simulate(&four, &vec![A; 1023]).is_ok());
        outside(simulate(&four, &vec![A; 1024]));
        outside(second_cells(&a, usize::MAX));
        outside(second_cells(&a, (1 << 32) - 1));
    }

    #[test]
    fn example_14_three_words_derived_by_their_first_letter() {
        let p = alt(&[word("cat"), word("cow"), word("dog")]);
        assert_eq!(p.text(), "pattern\nclass 100-100\nclass 111-111\nclass 103-103\nseq 3\nclass 99-99\nclass 111-111\nclass 119-119\nseq 3\nclass 99-99\nclass 97-97\nclass 116-116\nseq 3\nalt 3\n");
        assert_eq!((p.bytes().len(), p.nodes()), (152, 13));
        assert_eq!(
            p.digest(),
            "42237a60774f972d9766c7596be94498a3745e0726ead17dfd04514257942ebf"
        );
        let d = p.derivative(99).unwrap();
        assert_eq!(d, alt(&[word("at"), word("ow")]));
        assert_eq!(d.text(), "pattern\nclass 111-111\nclass 119-119\nseq 2\nclass 97-97\nclass 116-116\nseq 2\nalt 2\n");
        assert_eq!(
            d.digest(),
            "e824429b8769256d0b9a20f10d4f05847d8a54e807eb6f9434f0cb4ca70b3245"
        );
        assert_eq!(p.derivative(100).unwrap(), word("og"));
        assert_eq!(p.derivative(120).unwrap(), Pattern::nothing());
        let machine = Automaton::compile(&p, 8).unwrap();
        assert_eq!((machine.states(), machine.cuts().len()), (8, 14));
        for (t, m) in [
            ("cat", true),
            ("cow", true),
            ("dog", true),
            ("at", false),
            ("ca", false),
            ("cog", false),
        ] {
            assert_eq!(machine.matches(t.as_bytes()), m);
        }
        let dm = Automaton::compile(&d, 9).unwrap();
        for (t, m) in [("at", true), ("ow", true), ("og", false), ("cat", false)] {
            assert_eq!(dm.matches(t.as_bytes()), m);
        }
        let text = b"a cat, a cow and a dog";
        assert_eq!(
            machine.spans(text, 1000),
            Ok(vec![(2, 5), (9, 12), (19, 22)])
        );
        assert_eq!(steps(&machine, text), 25);
    }

    #[test]
    fn example_15_the_cap_is_on_the_result() {
        let w = seq(&vec![sym(A); 127]);
        let p = seq(&[star(&w), not(&sym(B))]);
        assert_eq!((p.nodes(), p.bytes().len()), (132, 1567));
        assert_eq!(
            p.digest(),
            "f69754dfabb2f1ed91f5e832c8cd8f6717eb700fe0fdbb3d9a32e824edffce00"
        );
        // A part on the way has 258 nodes; the derivative is every sequence.
        let mut flight = vec![sym(A); 126];
        flight.extend([star(&w), not(&sym(B))]);
        assert_eq!(Pattern::seq_of(flight).nodes(), 258);
        assert_eq!(p.derivative(A), Ok(any()));
        assert_eq!(p.derivative(B).unwrap().text(), "pattern\nempty\nnot\n");
        assert_eq!((p.derivative(0), p.derivative(C)), (Ok(any()), Ok(any())));
        let machine = Automaton::compile(&p, 3).unwrap();
        assert_eq!(machine.cuts(), &[0, 97, 98, 99]);
        assert_eq!(
            rows(&machine),
            [
                "state 0 accept alive 1 1 2 1",
                "state 1 accept alive 1 1 1 1",
                "state 2 reject alive 1 1 1 1"
            ]
        );
        assert_eq!(machine.bytes().len(), 203);
        assert_eq!(
            machine.digest(),
            "3af7e8c47e1f85850a26c4fb98f3c03053a7721b17f1fd28eea569f2a1773474"
        );
        assert_eq!(
            Automaton::compile(&p, 2),
            Err(Error::BudgetSpent { budget: 2 })
        );
        assert!(machine.matches(b"") && machine.matches(b"a") && !machine.matches(b"b"));
    }

    #[test]
    fn example_16_the_ranges_are_shared() {
        let class = class_of_512();
        let mut parts = vec![star(&class)];
        parts.extend(std::iter::repeat_n(class.clone(), 15));
        let p = seq(&parts);
        assert_eq!(p.nodes(), 18);
        assert_eq!(
            p.digest(),
            "1914fb651b480f36b76d3de03a6c2482b7b3462afe5f9d296b55abeb0e1f6d00"
        );
        let machine = Automaton::compile(&p, 17).unwrap();
        assert_eq!(
            (
                machine.states(),
                machine.cuts().len(),
                machine.bytes().len()
            ),
            (17, 1024, 43_391)
        );
        assert_eq!(
            machine.digest(),
            "72743a72649d99732e4714735bd877cb1e037b107a1d93d15d0eb2292b67e19f"
        );
        // A derivative's classes are the pattern's own ranges, never copies.
        let d = p.derivative(0).unwrap();
        let mut shared = 0;
        for node in lines(&d) {
            if let Node::Class(r) = &node.node {
                let Node::Class(original) = &class.node else {
                    unreachable!()
                };
                assert!(Arc::ptr_eq(r, original));
                shared += 1;
            }
        }
        assert!(shared > 0);
    }

    // The paper's own worked examples, each cited by its page (Brzozowski 1964). Its alphabet is
    // {0, 1}; here every symbol of a u32 lies in a letter, so a third letter, every symbol from 2,
    // stands beside the paper's two, and its universal set I is `not none`.

    #[test]
    fn brzozowski_p486_the_two_states_of_0_or_1_star_then_1() {
        let r = seq(&[star(&alt(&[sym(0), sym(1)])), sym(1)]);
        let machine = Automaton::compile(&r, 9).unwrap();
        assert_eq!(machine.cuts(), &[0, 1, 2]);
        // D_λ = R: q_λ, output 0; D_1 = R + λ: q_1, output 1; D_0 = D_10 = R, D_11 = R + λ.
        assert_eq!(r.derivative(0).unwrap(), r);
        assert_eq!(
            r.derivative(1).unwrap(),
            alt(&[r.clone(), Pattern::empty()])
        );
        assert_eq!(
            rows(&machine),
            [
                "state 0 reject alive 0 1 2",
                "state 1 accept alive 0 1 2",
                "state 2 reject dead 2 2 2"
            ]
        );
    }

    #[test]
    fn brzozowski_p488_the_derivative_of_0_or_1_star_then_01_by_1_is_itself() {
        let r = seq(&[star(&alt(&[sym(0), sym(1)])), sym(0), sym(1)]);
        assert_eq!(r.derivative(1).unwrap(), r);
    }

    #[test]
    fn brzozowski_pp488_489_two_zeros_but_not_ending_in_01_has_six_states() {
        let i = any();
        let (p, q) = (
            seq(&[i.clone(), sym(0), sym(0), i.clone()]),
            seq(&[i.clone(), sym(0), sym(1)]),
        );
        let r = both(&[p.clone(), not(&q)]);
        let machine = Automaton::compile(&r, 9).unwrap();
        // q_λ, q_0, q_00, q_01, q_001, q_0011 in the order the paper introduces them; output 1 only
        // for q_00 and q_0011.
        assert_eq!(
            rows(&machine),
            [
                "state 0 reject alive 1 0 0",
                "state 1 reject alive 2 3 0",
                "state 2 accept alive 2 4 5",
                "state 3 reject alive 1 0 0",
                "state 4 reject alive 2 5 5",
                "state 5 accept alive 2 5 5",
            ]
        );
        let d = |s: &[u32]| s.iter().fold(r.clone(), |x, &a| x.derivative(a).unwrap());
        let union = |parts: &[Pattern]| alt(parts);
        assert_eq!(
            d(&[0]),
            both(&[
                union(&[p.clone(), seq(&[sym(0), i.clone()])]),
                not(&union(&[q.clone(), sym(1)]))
            ])
        );
        assert_eq!(d(&[0, 0]), not(&union(&[q.clone(), sym(1)])));
        assert_eq!(
            d(&[0, 1]),
            both(&[p.clone(), not(&union(&[q.clone(), Pattern::empty()]))])
        );
        assert_eq!(d(&[0, 0, 1]), not(&union(&[q.clone(), Pattern::empty()])));
        assert_eq!(d(&[0, 0, 1, 1]), not(&q));
        // q_λ and q_01 are indistinguishable, as the paper notes; the normal form keeps them apart.
        assert_eq!(rows(&machine)[0][8..], rows(&machine)[3][8..]);
    }

    #[test]
    fn brzozowski_p482_three_ones_but_not_ending_in_01_nor_ones_only() {
        let i = any();
        let one = sym(1);
        let r = both(&[
            seq(&[i.clone(), one.clone(), one.clone(), one.clone(), i.clone()]),
            not(&alt(&[
                seq(&[i, sym(0), one.clone()]),
                seq(&[one.clone(), star(&one)]),
            ])),
        ]);
        let machine = Automaton::compile(&r, 99).unwrap();
        for t in texts(&[0, 1], 10) {
            let said = t.windows(3).any(|w| w == [1, 1, 1])
                && !t.ends_with(&[0, 1])
                && !t.iter().all(|&s| s == 1);
            assert_eq!(machine.matches(&t), said, "{t:?}");
        }
    }

    #[test]
    fn brzozowski_p493_phi_lambda_and_a_symbol_have_1_2_and_3_derivatives() {
        let counts = [Pattern::nothing(), Pattern::empty(), sym(0)]
            .map(|p| Automaton::compile(&p, 9).unwrap().states());
        assert_eq!(counts, [1, 2, 3]);
    }

    // The laws on every small pattern: every tree of at most 4 nodes over five leaves and five
    // operators, as written, against every text of length 0 to 3 over 97, 98 and 99.

    #[derive(Clone, Debug)]
    enum Tree {
        Leaf(usize),
        Seq(Box<Tree>, Box<Tree>),
        Alt(Box<Tree>, Box<Tree>),
        Both(Box<Tree>, Box<Tree>),
        Not(Box<Tree>),
        Star(Box<Tree>),
    }

    fn trees(size: usize) -> Vec<Tree> {
        if size == 1 {
            return (0..5).map(Tree::Leaf).collect();
        }
        let mut out = Vec::new();
        for t in trees(size - 1) {
            out.push(Tree::Not(Box::new(t.clone())));
            out.push(Tree::Star(Box::new(t)));
        }
        for left in 1..size - 1 {
            for l in trees(left) {
                for r in trees(size - 1 - left) {
                    let (l, r) = (Box::new(l.clone()), Box::new(r));
                    out.extend([
                        Tree::Seq(l.clone(), r.clone()),
                        Tree::Alt(l.clone(), r.clone()),
                        Tree::Both(l, r),
                    ]);
                }
            }
        }
        out
    }

    fn build(t: &Tree) -> Pattern {
        match t {
            Tree::Leaf(0) => Pattern::nothing(),
            Tree::Leaf(1) => Pattern::empty(),
            Tree::Leaf(2) => sym(A),
            Tree::Leaf(3) => sym(B),
            Tree::Leaf(_) => Pattern::symbols(&[(A, B)]).unwrap(),
            Tree::Seq(l, r) => seq(&[build(l), build(r)]),
            Tree::Alt(l, r) => alt(&[build(l), build(r)]),
            Tree::Both(l, r) => both(&[build(l), build(r)]),
            Tree::Not(x) => not(&build(x)),
            Tree::Star(x) => star(&build(x)),
        }
    }

    /// The meaning, on the tree as written.
    fn means(t: &Tree, w: &[u32]) -> bool {
        match t {
            Tree::Leaf(0) => false,
            Tree::Leaf(1) => w.is_empty(),
            Tree::Leaf(2) => w == [A],
            Tree::Leaf(3) => w == [B],
            Tree::Leaf(_) => w.len() == 1 && (A..=B).contains(&w[0]),
            Tree::Seq(l, r) => (0..=w.len()).any(|m| means(l, &w[..m]) && means(r, &w[m..])),
            Tree::Alt(l, r) => means(l, w) || means(r, w),
            Tree::Both(l, r) => means(l, w) && means(r, w),
            Tree::Not(x) => !means(x, w),
            Tree::Star(x) => {
                w.is_empty() || (1..=w.len()).any(|m| means(x, &w[..m]) && means(t, &w[m..]))
            }
        }
    }

    #[test]
    fn the_laws_hold_on_every_small_pattern() {
        let all: Vec<Tree> = (1..=4).flat_map(trees).collect();
        assert_eq!(all.len(), 600);
        let texts_ = texts(&[A, B, C], 3);
        let continuations = texts(&[A, B, C], 4);
        let mut values = std::collections::BTreeSet::new();
        for t in &all {
            let p = build(t);
            values.insert(p.text());
            // M9: the text reads back to the value.
            assert_eq!(Pattern::read(&p.text()).as_ref(), Ok(&p));
            let machine = Automaton::compile(&p, 9).unwrap();
            assert!(machine.states() <= 5);
            for w in &texts_ {
                let meant = means(t, w);
                // N6, M3.
                assert_eq!(simulate(&p, w), Ok(meant), "{t:?} {w:?}");
                assert_eq!(machine.matches(w), meant, "{t:?} {w:?}");
                // D1: the nullable and the derivative taken symbol by symbol.
                let derived = w.iter().fold(p.clone(), |x, &a| x.derivative(a).unwrap());
                assert_eq!(derived.nullable(), meant);
                // M4: the longest match at every start.
                for s in 0..=w.len() {
                    let longest = (s..=w.len()).rev().find(|&e| means(t, &w[s..e]));
                    assert_eq!(machine.longest(w, s), Ok(longest));
                }
                // M5: dead_at against every continuation of 0 to 4 symbols.
                let can_finish = |k: usize| {
                    continuations
                        .iter()
                        .any(|u| means(t, &[&w[..k], &u[..]].concat()))
                };
                let dead = (0..=w.len()).find(|&k| !can_finish(k));
                assert_eq!(machine.dead_at(w), dead, "{t:?} {w:?}");
                // M6, M8: the spans read off the meaning, and the checker.
                let mut want = Vec::new();
                let mut q = 0;
                while q < w.len() {
                    match (q + 1..=w.len()).rev().find(|&e| means(t, &w[q..e])) {
                        Some(e) => {
                            want.push((q, e));
                            q = e;
                        }
                        None => q += 1,
                    }
                }
                let spans = machine.spans(w, u32::MAX).unwrap();
                assert_eq!(spans, want, "{t:?} {w:?}");
                assert!(check_spans(&p, w, &spans).unwrap().is_empty());
                if let Some(&(s, e)) = spans.first() {
                    assert!(!check_spans(&p, w, &[(s, e), (s, e)]).unwrap().is_empty());
                    if e - s > 1 {
                        assert!(!check_spans(&p, w, &[(s, e - 1)]).unwrap().is_empty());
                    }
                    assert!(!check_spans(&p, w, &spans[1..]).unwrap().is_empty());
                }
            }
        }
        assert_eq!(values.len(), 196);
    }

    #[test]
    fn every_list_of_spans_but_one_is_refused_by_the_checker() {
        let p = alt(&[sym(A), word("ab"), word("abc")]);
        for w in texts(&[A, B, C], 4) {
            let n = w.len();
            let pieces: Vec<(usize, usize)> = (0..n)
                .flat_map(|s| (s + 1..=n).map(move |e| (s, e)))
                .collect();
            let mut lists: Vec<Vec<(usize, usize)>> = vec![vec![]];
            for &piece in &pieces {
                let more: Vec<_> = lists
                    .iter()
                    .filter(|l| l.last().is_none_or(|&(_, e)| e <= piece.0))
                    .map(|l| [&l[..], &[piece]].concat())
                    .collect();
                lists.extend(more);
            }
            let accepted: Vec<_> = lists
                .iter()
                .filter(|l| check_spans(&p, &w, l).unwrap().is_empty())
                .collect();
            let truth = Automaton::compile(&p, 9)
                .unwrap()
                .spans(&w, u32::MAX)
                .unwrap();
            assert_eq!(accepted, vec![&truth]);
        }
    }

    #[test]
    fn the_checker_tests_membership_first() {
        let a = sym(A);
        for bad in [
            vec![(0, 0)],
            vec![(1, 0)],
            vec![(0, 3)],
            vec![(0, 1), (0, 1)],
            vec![(usize::MAX, usize::MAX)],
        ] {
            let reasons = check_spans(&a, b"aa", &bad).unwrap();
            assert_eq!(reasons.len(), 1, "{bad:?}");
        }
        assert!(check_spans(&a, b"aa", &[(0, 1), (1, 2)])
            .unwrap()
            .is_empty());
        assert_eq!(check_spans(&a, b"aa", &[(0, 1)]).unwrap().len(), 1);
        assert_eq!(check_spans(&a, b"aa", &[]).unwrap().len(), 2);
    }

    #[test]
    fn the_reader_refuses_in_its_order() {
        let grammar = |text: &str| match Pattern::read(text) {
            Err(Error::GrammarError { errors }) => {
                errors.iter().map(|(line, _)| *line).collect::<Vec<_>>()
            }
            other => panic!("{text:?}: {other:?}"),
        };
        assert_eq!(grammar(""), [1, 1]);
        assert_eq!(grammar("pattern"), [1]);
        assert_eq!(grammar("pattern\n"), [1]);
        assert_eq!(grammar("pattern\nnone"), [2]);
        assert_eq!(grammar("patterns\nnone\n"), [1]);
        assert_eq!(grammar("pattern\nseq 2\n"), [2]);
        assert_eq!(grammar("pattern\nclass 5-4\n"), [2]);
        assert_eq!(grammar("pattern\nclass 0-4294967296\n"), [2]);
        assert_eq!(grammar("pattern\nseq 99999999999999999999\n"), [2]);
        assert_eq!(grammar("pattern\nclass 98-98\nclass 97-97\nalt 2\n"), [2]);
        assert_eq!(grammar("pattern\nclass 97-97\nclass 97-97\nalt 2\n"), [3]);
        assert_eq!(grammar("pattern\nnone\nnone\n"), [3]);
        assert_eq!(grammar("pattern\nnone\nempty\nseq 2\n"), [3]);
        assert_eq!(grammar("pattern\nnone\nnone\nseq 1\n"), [4]);
        assert_eq!(grammar("pattern\nclass 1-2 3-4\n"), [2]);
        assert_eq!(grammar("pattern\nclass 01-2\n"), [2]);
        assert_eq!(grammar("pattern\nclass\n"), [2]);
        assert_eq!(grammar("pattern\nclass \n"), [2]);
        assert_eq!(grammar("pattern\n star\n"), [2]);
        assert_eq!(grammar("pattern\nnope\nnone\nwhat\n"), [2, 4]);
        assert_eq!(grammar("pattern\n\n"), [2]);
        assert_eq!(
            Pattern::read("pattern\nclass 0-4294967295\n"),
            Ok(Pattern::symbols(&[(0, u32::MAX)]).unwrap())
        );
        assert_eq!(
            Pattern::read("pattern\nclass 0-0 2-2\n").unwrap().ranges(),
            &[(0, 0), (2, 2)]
        );
        let mut many = String::from("pattern\n");
        many.push_str(&"none\n".repeat(257));
        outside(Pattern::read(&many));
        let mut long = String::from("pattern\nclass");
        for i in 0..513u32 {
            long.push_str(&format!(" {}-{}", 2 * i, 2 * i));
        }
        long.push('\n');
        outside(Pattern::read(&long));
        let at_cap: String = String::from("pattern\n") + &"class 97-97\n".repeat(255) + "seq 255\n";
        assert_eq!(Pattern::read(&at_cap).unwrap().nodes(), 256);
    }

    #[test]
    fn the_automaton_refuses_what_it_does_not_hold() {
        let machine = Automaton::compile(&star(&word("ab")), 3).unwrap();
        outside(machine.next(3, 0));
        outside(machine.next(0, 4));
        outside(machine.next(u32::MAX, u32::MAX));
        outside(machine.accepts(3));
        outside(machine.alive(u32::MAX));
        assert_eq!(machine.next(2, 3), Ok(1));
        assert_eq!(
            (machine.accepts(0), machine.alive(1)),
            (Ok(true), Ok(false))
        );
        assert_eq!(machine.pattern(), &star(&word("ab")));
        assert_eq!(
            [0, 96, 97, 98, 99, u32::MAX].map(|s| machine.letter(s)),
            [0, 0, 1, 2, 3, 3]
        );
        assert!(machine.spans(&[A, B], u32::MAX).is_ok());
        let chars: Vec<char> = "abab".chars().collect();
        let units: Vec<u16> = "abab".encode_utf16().collect();
        assert!(machine.matches(&chars) && machine.matches(&units));
        assert_eq!(machine.dead_at(&chars[..1]), None);
    }

    #[test]
    fn the_bytes_are_the_text_and_the_digest_is_streamed() {
        let p = example_two();
        assert_eq!(p.bytes(), p.text().into_bytes());
        assert_eq!(p.digest(), hex(&crate::ground::text::sha256(&p.bytes())));
        let machine = Automaton::compile(&p, 3).unwrap();
        assert_eq!(machine.bytes(), machine.text().into_bytes());
        assert_eq!(
            machine.digest(),
            hex(&crate::ground::text::sha256(&machine.bytes()))
        );
    }

    fn example_two() -> Pattern {
        let ab = Pattern::symbols(&[(A, B)]).unwrap();
        both(&[star(&ab), not(&seq(&[any(), sym(B), sym(B), any()]))])
    }

    #[test]
    fn the_order_of_parts_given_does_not_change_the_value() {
        let parts = [
            sym(C),
            word("ab"),
            star(&sym(A)),
            not(&sym(B)),
            Pattern::symbols(&[(A, C)]).unwrap(),
        ];
        let mut reversed = parts.clone();
        reversed.reverse();
        assert_eq!(alt(&parts), alt(&reversed));
        assert_eq!(both(&parts).digest(), both(&reversed).digest());
        let spans = Automaton::compile(&alt(&parts), 99)
            .unwrap()
            .spans(b"abcab", 99)
            .unwrap();
        assert!(check_spans(&alt(&reversed), b"abcab", &spans)
            .unwrap()
            .is_empty());
    }

    /// The second matcher's code, its comments left out, calls nothing of the code above it but
    /// the reading of a pattern through `kind`, `parts`, `ranges` and `nodes`: no derivative, no
    /// automaton, no walk of the lines, and no refusal of theirs.
    #[test]
    fn the_second_matcher_calls_nothing_of_what_it_checks() {
        let source = include_str!("pattern.rs");
        let from = source.find("\n// The second matcher.").unwrap();
        let to = source.find("\n#[cfg(test)]").unwrap();
        let code: Vec<&str> = source[from..to]
            .lines()
            .map(str::trim)
            .filter(|line| !line.starts_with("//"))
            .collect();
        for name in [
            "refuse(",
            "derived(",
            "derivative(",
            "Automaton",
            "letters(",
            "build(",
            "fingerprint(",
            "alive_of(",
            "lines(",
            "line_order(",
            "body_order(",
            "step(",
            "decimal(",
            "push_number(",
            "seq_of(",
            "join_of(",
            "not_of(",
            "star_of(",
            "capped(",
            "Node::",
        ] {
            let found: Vec<&&str> = code.iter().filter(|line| line.contains(name)).collect();
            assert!(found.is_empty(), "{name}: {found:?}");
        }
    }
}
