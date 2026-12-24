//! `tally`: counts over tokens, as folds that can be cut anywhere and merged.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - TALLY-PAIRS ordered pairs of tokens within a reach, as a fold that merges: [`PairFold`], [`check_pairs`], [`MAX_REACH`], [`MAX_TOKEN`], implemented
//! - TALLY-HEAVY the frequent tokens under a fixed number of counters, each count with its bound: [`HeavyFold`], [`check_heavy`], [`MAX_COUNTERS`], [`MAX_TOKEN`], implemented
//!
//! **Tokens are values handed in.** A token is any text of at most [`MAX_TOKEN`] bytes, the
//! empty text included. Two tokens are the same when their bytes are: nothing is split, folded
//! or normalised here, and order is the order of bytes.
//!
//! **The pair count.** For a list of marks, each a token or a cut, and a reach `r`:
//! `pair(x, y)` is the number of places `i < j` with `j − i ≤ r`, `x` at `i`, `y` at `j` and no
//! cut from `i` to `j`. A [`PairFold`] holds every such count, the count of every token, and the
//! first and last `r` tokens of its first and last stretch, which is all a merge needs to count
//! the pairs that cross a join. So a text may be cut anywhere, its parts folded apart and merged
//! in order, and the fold is the one the whole text gives, to the byte. The count is that of
//! Church and Hanks (1990), one word followed by another within a window of `w` words: their
//! window is a word and the `w − 1` after it, a reach of `w − 1`.
//!
//! **The frequent tokens.** A [`HeavyFold`] keeps at most `k` counters, by the summary of Misra
//! and Gries (1982): a token holding a counter adds one to it; a token holding none takes a free
//! one; and where none is free every counter loses one. Each count it gives is never above the
//! true one and below it by at most `(seen − kept) div (k + 1)`, the bound of Agarwal and others
//! (2012), whose merge it also is: add the counters, take the `(k + 1)`-th largest from every
//! one, drop the ones not left positive. A merged fold keeps the bound; it need not be the fold
//! the whole text gives, and its merge is not associative.
//!
//! **A fold is a claim until checked.** [`check_pairs`] and [`check_heavy`] count again from the
//! input with code of their own and compare.

use std::collections::{BTreeMap, BTreeSet};

use crate::ground::text::{field, hex, sha256, Fields};
use crate::Error;

const OP_PAIRS: &str = "the pair tally";
const OP_HEAVY: &str = "the heavy tally";
/// The greatest length of a token, in bytes, that either fold holds.
const TOKEN_BYTES: usize = 65_535;

/// The greatest reach of a [`PairFold`]: a pair is counted across at most this many places.
///
/// # Example
///
/// ```
/// use fastwsp::ground::tally::{PairFold, MAX_REACH};
/// assert!(PairFold::new(MAX_REACH, 0).is_ok());
/// assert!(PairFold::new(MAX_REACH + 1, 0).is_err());
/// ```
pub const MAX_REACH: u32 = 1_024;

/// The greatest length of one token, in bytes of UTF-8, that a [`PairFold`] or a [`HeavyFold`]
/// takes.
///
/// # Example
///
/// ```
/// use fastwsp::ground::tally::{HeavyFold, MAX_TOKEN};
/// let mut fold = HeavyFold::new(1)?;
/// fold.push(&["x".repeat(MAX_TOKEN)])?;
/// assert!(fold.push(&["x".repeat(MAX_TOKEN + 1)]).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub const MAX_TOKEN: usize = TOKEN_BYTES;

/// The greatest number of counters of a [`HeavyFold`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::tally::{HeavyFold, MAX_COUNTERS};
/// assert!(HeavyFold::new(MAX_COUNTERS).is_ok());
/// assert!(HeavyFold::new(MAX_COUNTERS + 1).is_err());
/// ```
pub const MAX_COUNTERS: u32 = 1_048_576;

fn outside(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// Refused when a token of the list is longer than a fold holds.
fn admitted<S: AsRef<str>>(operation: &'static str, tokens: &[S]) -> Result<(), Error> {
    match tokens.iter().position(|t| t.as_ref().len() > TOKEN_BYTES) {
        Some(i) => Err(outside(
            operation,
            format!(
                "token {i} is {} bytes long, and a token is at most {TOKEN_BYTES}",
                tokens[i].as_ref().len()
            ),
        )),
        None => Ok(()),
    }
}

/// The next field as a token, refused when it is longer than a fold holds.
fn token(fields: &mut Fields, name: &str) -> Result<String, Error> {
    let value = fields.take(name)?;
    if value.len() > TOKEN_BYTES {
        return Err(fields.unread(format!(
            "a `{name}` is {} bytes long, and a token is at most {TOKEN_BYTES}",
            value.len()
        )));
    }
    Ok(value)
}

/// A length as a count.
fn length(n: usize) -> u64 {
    u64::try_from(n).unwrap_or(u64::MAX)
}

/// The ordered pairs of tokens within a reach (TALLY-PAIRS), as a fold: push tokens, cut where
/// no pair may cross, merge with the fold of what follows.
///
/// The fold holds the number of tokens and of cuts, the count of every token, the count of
/// every ordered pair, and the first and last `reach` tokens of its first and last stretch. It
/// holds no copy of its input. Its budget is the greatest number of entries it may hold, an
/// entry being a distinct token or a distinct pair: a call that would pass it is refused whole
/// and the fold is as it was. That refusal is [`Error::BudgetSpent`], whose message speaks of
/// evaluations: the number it names here is the budget of entries. The budget belongs to the
/// holder, not to the value: it is not in
/// the bytes, [`read`](Self::read) takes it, [`merge`](Self::merge) keeps the receiver's, and
/// `==` compares it where the digest does not.
///
/// # Example
///
/// ```
/// use fastwsp::ground::tally::{check_pairs, PairFold};
///
/// let mut whole = PairFold::new(2, 100)?;
/// whole.push(&["a", "b", "a", "b"])?;
/// assert_eq!((whole.pair("a", "b"), whole.pair("b", "a"), whole.pair("a", "a")), (2, 1, 1));
/// assert_eq!((whole.count("a"), whole.tokens(), whole.entries()), (2, 4, 6));
///
/// // Cut anywhere: the parts folded apart and merged are the whole, to the byte.
/// let mut left = PairFold::new(2, 100)?;
/// left.push(&["a", "b"])?;
/// let mut right = PairFold::new(2, 100)?;
/// right.push(&["a", "b"])?;
/// left.merge(&right)?;
/// assert_eq!(left.digest(), whole.digest());
///
/// // A cut is a place no pair crosses.
/// let mut cut = PairFold::new(2, 100)?;
/// cut.push(&["a", "b"])?;
/// cut.cut()?;
/// cut.push(&["a", "b"])?;
/// assert_eq!((cut.pair("a", "b"), cut.pair("b", "a")), (2, 0));
/// assert!(check_pairs(&[Some("a"), Some("b"), None, Some("a"), Some("b")], 2, &cut));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PairFold {
    reach: u32,
    budget: u32,
    tokens: u64,
    cuts: u64,
    head: Vec<String>,
    tail: Vec<String>,
    ones: BTreeMap<String, u64>,
    /// The count of each pair, by its first token and then its second. No row is empty.
    pairs: BTreeMap<String, BTreeMap<String, u64>>,
    /// The number of distinct pairs held.
    distinct: u64,
}

impl PairFold {
    /// The empty fold of a reach from 1 to [`MAX_REACH`], with a budget of entries.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] where the reach is 0 or past [`MAX_REACH`].
    pub fn new(reach: u32, budget: u32) -> Result<Self, Error> {
        if reach == 0 || reach > MAX_REACH {
            return Err(outside(
                OP_PAIRS,
                format!("a reach is from 1 to {MAX_REACH}, and this one is {reach}"),
            ));
        }
        Ok(Self {
            reach,
            budget,
            tokens: 0,
            cuts: 0,
            head: Vec::new(),
            tail: Vec::new(),
            ones: BTreeMap::new(),
            pairs: BTreeMap::new(),
            distinct: 0,
        })
    }

    /// The number of entries held, as a count that cannot pass a budget unseen.
    fn held(&self) -> u64 {
        length(self.ones.len()).saturating_add(self.distinct)
    }

    /// Adds to a token's count. The caller has shown that the sum fits.
    fn add_one(&mut self, token: &str, by: u64) {
        match self.ones.get_mut(token) {
            Some(count) => *count = count.saturating_add(by),
            None => {
                self.ones.insert(token.to_string(), by);
            }
        }
    }

    /// Adds to a pair's count. The caller has shown that the sum fits.
    fn add_pair(&mut self, first: &str, second: &str, by: u64) {
        if !self.pairs.contains_key(first) {
            self.pairs.insert(first.to_string(), BTreeMap::new());
        }
        let Some(row) = self.pairs.get_mut(first) else {
            return;
        };
        match row.get_mut(second) {
            Some(count) => *count = count.saturating_add(by),
            None => {
                row.insert(second.to_string(), by);
                self.distinct = self.distinct.saturating_add(1);
            }
        }
    }

    /// The fold of one stretch of tokens with no cut in it, built beside the receiver. Refused
    /// as soon as it holds more than the budget, which the merged fold would then pass too.
    fn stretch<S: AsRef<str>>(reach: u32, budget: u32, tokens: &[S]) -> Result<Self, Error> {
        let mut fold = Self::new(reach, budget)?;
        let r = reach as usize;
        for (j, second) in tokens.iter().enumerate() {
            let second = second.as_ref();
            // One at a time: a count cannot pass u64::MAX before the list ends.
            fold.add_one(second, 1);
            for first in &tokens[j.saturating_sub(r)..j] {
                fold.add_pair(first.as_ref(), second, 1);
            }
            if fold.held() > u64::from(budget) {
                return Err(Error::BudgetSpent { budget });
            }
        }
        let kept = tokens.len().min(r);
        fold.tokens = length(tokens.len());
        fold.head = tokens[..kept]
            .iter()
            .map(|t| t.as_ref().to_string())
            .collect();
        fold.tail = tokens[tokens.len() - kept..]
            .iter()
            .map(|t| t.as_ref().to_string())
            .collect();
        Ok(fold)
    }

    /// Takes a list of tokens, in order, after what the fold has already taken: the merge with
    /// the fold of that list. A list is taken whole or not at all, and pushing it in one call or
    /// in any number of calls gives the same fold. The limits: a token of at most [`MAX_TOKEN`]
    /// bytes, and the budget of entries.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] where a token is longer than [`MAX_TOKEN`] bytes;
    /// [`Error::BudgetSpent`] where the fold would hold more entries than its budget;
    /// [`Error::Overflow`] where a count would pass `u64::MAX`. The fold is then as it was.
    pub fn push<S: AsRef<str>>(&mut self, tokens: &[S]) -> Result<(), Error> {
        admitted(OP_PAIRS, tokens)?;
        let chunk = Self::stretch(self.reach, self.budget, tokens)?;
        self.merge(&chunk)
    }

    /// Marks a cut: a place no pair crosses. Two cuts in a row are two.
    ///
    /// # Errors
    ///
    /// [`Error::Overflow`] where the number of cuts would pass `u64::MAX`.
    pub fn cut(&mut self) -> Result<(), Error> {
        self.cuts = self.cuts.checked_add(1).ok_or(Error::Overflow {
            operation: OP_PAIRS,
        })?;
        self.tail.clear();
        Ok(())
    }

    /// Merges the fold of what follows into this one. Every count adds, and the pairs that cross
    /// the join are counted from this fold's last tokens and the other's first: the token at
    /// distance `a` from this end (1 is the last) with the token at index `b` of the other's
    /// start (0 is the first), wherever `a + b` is at most the reach. Merging is associative,
    /// the empty fold of the same reach is its identity, and the receiver keeps its own budget.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] where the two reaches differ; [`Error::BudgetSpent`] where the
    /// merged fold would hold more entries than the receiver's budget; [`Error::Overflow`] where
    /// a count would pass `u64::MAX`. The fold is then as it was.
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        if self.reach != other.reach {
            return Err(outside(
                OP_PAIRS,
                format!(
                    "folds of reach {} and {} do not merge",
                    self.reach, other.reach
                ),
            ));
        }
        let r = self.reach as usize;
        let over = || Error::Overflow {
            operation: OP_PAIRS,
        };
        // The pairs that cross the join.
        let tail = self.tail.clone();
        let mut cross: BTreeMap<(&str, &str), u64> = BTreeMap::new();
        for (a, first) in tail.iter().rev().enumerate() {
            for second in other.head.iter().take(r.saturating_sub(a)) {
                let count = cross.entry((first.as_str(), second.as_str())).or_insert(0);
                *count = count.saturating_add(1);
            }
        }
        // The budget first: the entries the merged fold would hold.
        let mut entries = self.held();
        entries += length(
            other
                .ones
                .keys()
                .filter(|t| !self.ones.contains_key(*t))
                .count(),
        );
        for (first, row) in &other.pairs {
            let mine = self.pairs.get(first);
            entries += length(
                row.keys()
                    .filter(|second| !mine.is_some_and(|m| m.contains_key(*second)))
                    .count(),
            );
        }
        entries += length(
            cross
                .keys()
                .filter(|(x, y)| self.pair(x, y) == 0 && other.pair(x, y) == 0)
                .count(),
        );
        if entries > u64::from(self.budget) {
            return Err(Error::BudgetSpent {
                budget: self.budget,
            });
        }
        // Then every sum, before anything is changed.
        let tokens = self.tokens.checked_add(other.tokens).ok_or_else(over)?;
        let cuts = self.cuts.checked_add(other.cuts).ok_or_else(over)?;
        for (token, count) in &other.ones {
            self.count(token).checked_add(*count).ok_or_else(over)?;
        }
        for (first, row) in &other.pairs {
            for (second, count) in row {
                let crossed = cross
                    .get(&(first.as_str(), second.as_str()))
                    .copied()
                    .unwrap_or(0);
                self.pair(first, second)
                    .checked_add(*count)
                    .and_then(|sum| sum.checked_add(crossed))
                    .ok_or_else(over)?;
            }
        }
        for ((first, second), count) in &cross {
            self.pair(first, second)
                .checked_add(*count)
                .ok_or_else(over)?;
        }
        // Nothing below refuses.
        for (token, count) in &other.ones {
            self.add_one(token, *count);
        }
        for (first, row) in &other.pairs {
            for (second, count) in row {
                self.add_pair(first, second, *count);
            }
        }
        for ((first, second), count) in &cross {
            self.add_pair(first, second, *count);
        }
        if self.cuts == 0 {
            let room = r.saturating_sub(self.head.len());
            self.head.extend(other.head.iter().take(room).cloned());
        }
        if other.cuts == 0 {
            self.tail.extend(other.tail.iter().cloned());
            let extra = self.tail.len().saturating_sub(r);
            self.tail.drain(..extra);
        } else {
            self.tail.clone_from(&other.tail);
        }
        self.tokens = tokens;
        self.cuts = cuts;
        Ok(())
    }

    /// The reach: a pair is counted across at most this many places.
    pub const fn reach(&self) -> u32 {
        self.reach
    }

    /// The budget: the greatest number of entries this fold may hold.
    pub const fn budget(&self) -> u32 {
        self.budget
    }

    /// The number of tokens taken, over every fold merged in.
    pub const fn tokens(&self) -> u64 {
        self.tokens
    }

    /// The number of cuts, over every fold merged in.
    pub const fn cuts(&self) -> u64 {
        self.cuts
    }

    /// The number of entries held: distinct tokens and distinct pairs. Never past the budget.
    pub fn entries(&self) -> u32 {
        u32::try_from(self.held()).unwrap_or(u32::MAX)
    }

    /// How many times a token was taken; 0 when it never was.
    pub fn count(&self, token: &str) -> u64 {
        self.ones.get(token).copied().unwrap_or(0)
    }

    /// How many times `second` followed `first` within the reach with no cut between; 0 when it
    /// never did.
    pub fn pair(&self, first: &str, second: &str) -> u64 {
        self.pairs
            .get(first)
            .and_then(|row| row.get(second))
            .copied()
            .unwrap_or(0)
    }

    /// The first tokens of the first stretch, at most `reach` of them, in order.
    pub fn head(&self) -> Vec<String> {
        self.head.clone()
    }

    /// The last tokens of the last stretch, at most `reach` of them, in order.
    pub fn tail(&self) -> Vec<String> {
        self.tail.clone()
    }

    /// Every token with its count, ascending by the token's bytes.
    pub fn ones(&self) -> Vec<(String, u64)> {
        self.ones.iter().map(|(t, c)| (t.clone(), *c)).collect()
    }

    /// Every pair with its count, ascending by the bytes of the first token and then the second.
    pub fn pairs(&self) -> Vec<(String, String, u64)> {
        self.pairs
            .iter()
            .flat_map(|(first, row)| {
                row.iter()
                    .map(move |(second, count)| (first.clone(), second.clone(), *count))
            })
            .collect()
    }

    /// The fold's one byte form, as ledger fields: `record tally-pairs`, `reach`, `tokens`,
    /// `cuts`, `head` and its tokens, `tail` and its tokens, `ones` and a `token` and `count`
    /// for each, `pairs` and a `first`, `second` and `count` for each. Every number is decimal.
    /// The budget is not written.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "tally-pairs");
        out.extend(field("reach", &self.reach.to_string()));
        out.extend(field("tokens", &self.tokens.to_string()));
        out.extend(field("cuts", &self.cuts.to_string()));
        for (name, list) in [("head", &self.head), ("tail", &self.tail)] {
            out.extend(field(name, &list.len().to_string()));
            for token in list {
                out.extend(field("token", token));
            }
        }
        out.extend(field("ones", &self.ones.len().to_string()));
        for (token, count) in &self.ones {
            out.extend(field("token", token));
            out.extend(field("count", &count.to_string()));
        }
        out.extend(field("pairs", &self.distinct.to_string()));
        for (first, row) in &self.pairs {
            for (second, count) in row {
                out.extend(field("first", first));
                out.extend(field("second", second));
                out.extend(field("count", &count.to_string()));
            }
        }
        out
    }

    /// The SHA-256 of [`bytes`](Self::bytes), in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The fold these bytes write, held under a budget. `read` checks form, not truth: a fold
    /// read from bytes is a claim, and [`check_pairs`] is what tests it against the marks.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] where the bytes are not ledger fields; the first field is not
    /// `record tally-pairs`; a field is missing, out of place or left over; a number does not
    /// read; the reach is outside 1 to [`MAX_REACH`]; a token is longer than [`MAX_TOKEN`]
    /// bytes; the head or the tail holds more tokens than the reach, or than the fold; a token
    /// of the head, the tail or a pair has no count; a count is 0; the counts of the tokens do
    /// not sum to `tokens`; with no cut, the head or the tail does not hold `min(reach, tokens)`
    /// tokens, or the two differ where the tokens are no more than the reach; or the bytes are
    /// not the ones the fold writes back. Which tokens the head and the tail hold is otherwise
    /// not `read`'s to tell.
    /// [`Error::BudgetSpent`] where the fold holds more entries than `budget`.
    pub fn read(bytes: &[u8], budget: u32) -> Result<Self, Error> {
        let mut fields = Fields::of(bytes, OP_PAIRS)?;
        fields.header("tally-pairs")?;
        let reach: u32 = fields.number("reach")?;
        let mut fold = Self::new(reach, budget)?;
        fold.tokens = fields.number("tokens")?;
        fold.cuts = fields.number("cuts")?;
        for name in ["head", "tail"] {
            let n: u32 = fields.number(name)?;
            if n > reach {
                return Err(fields.unread(format!(
                    "`{name}` holds {n} tokens, more than the reach {reach}"
                )));
            }
            let mut list = Vec::new();
            for _ in 0..n {
                list.push(token(&mut fields, "token")?);
            }
            if name == "head" {
                fold.head = list;
            } else {
                fold.tail = list;
            }
        }
        let ones: u32 = fields.number("ones")?;
        let mut sum = Some(0u64);
        for _ in 0..ones {
            let name = token(&mut fields, "token")?;
            let count: u64 = fields.number("count")?;
            if count == 0 {
                return Err(fields.unread(format!("the count of token {name:?} is 0")));
            }
            sum = sum.and_then(|s| s.checked_add(count));
            fold.ones.insert(name, count);
        }
        let pairs: u32 = fields.number("pairs")?;
        for _ in 0..pairs {
            let first = token(&mut fields, "first")?;
            let second = token(&mut fields, "second")?;
            let count: u64 = fields.number("count")?;
            if count == 0 {
                return Err(
                    fields.unread(format!("the count of the pair {first:?}, {second:?} is 0"))
                );
            }
            if let Some(missing) = [&first, &second]
                .into_iter()
                .find(|t| !fold.ones.contains_key(*t))
            {
                return Err(fields.unread(format!(
                    "a pair names the token {missing:?}, which has no count"
                )));
            }
            if fold
                .pairs
                .entry(first)
                .or_default()
                .insert(second, count)
                .is_none()
            {
                fold.distinct = fold.distinct.saturating_add(1);
            }
        }
        fields.end()?;
        if let Some(missing) = fold
            .head
            .iter()
            .chain(&fold.tail)
            .find(|t| !fold.ones.contains_key(*t))
        {
            return Err(fields.unread(format!(
                "the head or the tail names the token {missing:?}, which has no count"
            )));
        }
        if sum != Some(fold.tokens) {
            return Err(fields.unread("the counts of its tokens do not sum to `tokens`"));
        }
        let most = fold.tokens.min(u64::from(reach));
        let (head, tail) = (length(fold.head.len()), length(fold.tail.len()));
        if fold.cuts == 0 {
            if head != most || tail != most {
                return Err(fields.unread(format!(
                    "with no cut its head and its tail each hold {most} tokens"
                )));
            }
            if fold.tokens <= u64::from(reach) && fold.head != fold.tail {
                return Err(fields
                    .unread("with no cut and no more tokens than the reach its head is its tail"));
            }
        } else if head > most || tail > most {
            return Err(fields.unread(format!(
                "its head or its tail holds more than {most} tokens"
            )));
        }
        fields.written_back(&fold.bytes(), bytes)?;
        if fold.held() > u64::from(budget) {
            return Err(Error::BudgetSpent { budget });
        }
        Ok(fold)
    }
}

/// Whether a [`PairFold`] is the fold of these marks at this reach, a mark being a token or
/// `None` for a cut: counted again from the marks by two plain loops, with nothing of the fold's
/// own code, and compared with its reach, tokens, cuts, head, tail, token counts and pair counts.
/// Membership comes first: a fold naming a token the marks do not hold is refused before any
/// count is made. The budget is not looked at. It is total: it answers on any input.
///
/// # Example
///
/// ```
/// use fastwsp::ground::tally::{check_pairs, PairFold};
///
/// let marks = [Some("a"), Some("b"), None, Some("a")];
/// let mut fold = PairFold::new(1, 10)?;
/// fold.push(&["a", "b"])?;
/// fold.cut()?;
/// fold.push(&["a"])?;
/// assert!(check_pairs(&marks, 1, &fold));
/// assert!(!check_pairs(&marks, 2, &fold)); // another reach
/// assert!(!check_pairs(&[Some("a"), Some("b"), Some("a")], 1, &fold)); // no cut: (b, a) is a pair
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_pairs<S: AsRef<str>>(marks: &[Option<S>], reach: u32, fold: &PairFold) -> bool {
    let given: BTreeSet<&str> = marks.iter().flatten().map(AsRef::as_ref).collect();
    let (head, tail, ones, pairs) = (fold.head(), fold.tail(), fold.ones(), fold.pairs());
    let known = |t: &String| given.contains(t.as_str());
    if !(head.iter().all(known)
        && tail.iter().all(known)
        && ones.iter().all(|(t, _)| known(t))
        && pairs.iter().all(|(x, y, _)| known(x) && known(y)))
    {
        return false;
    }
    if reach == 0 || reach != fold.reach() {
        return false;
    }
    let r = reach as usize;
    let (mut tokens, mut cuts) = (0u64, 0u64);
    let mut one: BTreeMap<&str, u64> = BTreeMap::new();
    let mut two: BTreeMap<(&str, &str), u64> = BTreeMap::new();
    for (i, mark) in marks.iter().enumerate() {
        let Some(first) = mark else {
            cuts = cuts.saturating_add(1);
            continue;
        };
        tokens = tokens.saturating_add(1);
        let count = one.entry(first.as_ref()).or_insert(0);
        *count = count.saturating_add(1);
        for after in marks.iter().skip(i + 1).take(r) {
            let Some(second) = after else {
                break;
            };
            let count = two.entry((first.as_ref(), second.as_ref())).or_insert(0);
            *count = count.saturating_add(1);
        }
    }
    let token = |mark: &Option<S>| mark.as_ref().map(|t| t.as_ref().to_string());
    let first: Vec<String> = marks.iter().map_while(token).take(r).collect();
    let mut last: Vec<String> = marks.iter().rev().map_while(token).take(r).collect();
    last.reverse();
    tokens == fold.tokens()
        && cuts == fold.cuts()
        && first == head
        && last == tail
        && ones.len() == one.len()
        && ones.iter().all(|(t, c)| one.get(t.as_str()) == Some(c))
        && pairs.len() == two.len()
        && pairs
            .iter()
            .all(|(x, y, c)| two.get(&(x.as_str(), y.as_str())) == Some(c))
}

/// The frequent tokens under a fixed number of counters (TALLY-HEAVY), each count with its bound:
/// the summary of Misra and Gries, merged as Agarwal and others merge it.
///
/// With `k` counters: a token holding a counter adds one to it; a token holding none takes one
/// at 1 while fewer than `k` tokens hold one; and where `k` do, every counter loses one, the ones
/// reaching 0 are freed and the token is not kept. For every token of the input, with `f` its
/// true count: [`floor`](Self::floor) `≤ f ≤` [`ceiling`](Self::ceiling), the two apart by
/// [`slack`](Self::slack) `= (seen − kept) div (k + 1)`, which is at most `seen div (k + 1)`. So
/// every token taken more than `seen / (k + 1)` times holds a counter. The fold holds at most
/// `k` tokens and no copy of its input.
///
/// # Example
///
/// ```
/// use fastwsp::ground::tally::{check_heavy, HeavyFold};
///
/// let tokens = ["a", "b", "a", "c", "a", "b", "d"];
/// let mut fold = HeavyFold::new(2)?;
/// fold.push(&tokens)?;
/// assert_eq!(fold.items(), vec![("a".to_string(), 1)]);
/// assert_eq!((fold.seen(), fold.kept(), fold.slack()), (7, 1, 2));
/// assert_eq!((fold.floor("a"), fold.ceiling("a")), (1, 3)); // a was taken 3 times
/// assert_eq!((fold.floor("b"), fold.ceiling("b")), (0, 2)); // b twice
/// assert!(check_heavy(&tokens, &fold));
///
/// // Two parts merged keep the bound, though not always the bytes of the whole.
/// let mut left = HeavyFold::new(2)?;
/// left.push(&tokens[..3])?;
/// let mut right = HeavyFold::new(2)?;
/// right.push(&tokens[3..])?;
/// left.merge(&right)?;
/// assert!(check_heavy(&tokens, &left));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeavyFold {
    counters: u32,
    seen: u64,
    /// The tokens holding a counter, each at 1 or more, their sum never past `seen`.
    held: BTreeMap<String, u64>,
}

impl HeavyFold {
    /// The empty fold of a number of counters from 1 to [`MAX_COUNTERS`].
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] where the number is 0 or past [`MAX_COUNTERS`].
    pub fn new(counters: u32) -> Result<Self, Error> {
        if counters == 0 || counters > MAX_COUNTERS {
            return Err(outside(
                OP_HEAVY,
                format!("the counters are from 1 to {MAX_COUNTERS}, and these are {counters}"),
            ));
        }
        Ok(Self {
            counters,
            seen: 0,
            held: BTreeMap::new(),
        })
    }

    /// Takes a list of tokens, one after another. A list is taken whole or not at all, and
    /// pushing it in one call or in many gives the same fold. A token is at most [`MAX_TOKEN`]
    /// bytes.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] where a token is longer than [`MAX_TOKEN`] bytes;
    /// [`Error::Overflow`] where `seen` would pass `u64::MAX`. The fold is then as it was.
    pub fn push<S: AsRef<str>>(&mut self, tokens: &[S]) -> Result<(), Error> {
        admitted(OP_HEAVY, tokens)?;
        let seen = self
            .seen
            .checked_add(length(tokens.len()))
            .ok_or(Error::Overflow {
                operation: OP_HEAVY,
            })?;
        let k = self.counters as usize;
        for token in tokens {
            let token = token.as_ref();
            // A counter is never above `seen`, which has been shown to fit.
            if let Some(count) = self.held.get_mut(token) {
                *count = count.saturating_add(1);
            } else if self.held.len() < k {
                self.held.insert(token.to_string(), 1);
            } else {
                self.held.retain(|_, count| {
                    *count = count.saturating_sub(1);
                    *count > 0
                });
            }
        }
        self.seen = seen;
        Ok(())
    }

    /// Merges another fold of the same number of counters into this one: `seen` adds, the
    /// counters of the same token add, and where more than `k` tokens then hold one, the
    /// `(k + 1)`-th largest counter is taken from every one and the ones not left positive are
    /// freed. Merging is commutative and the empty fold is its identity. It is not associative:
    /// three folds merged in two groupings may hold different tokens, each within the bound.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] where the numbers of counters differ; [`Error::Overflow`] where
    /// `seen` would pass `u64::MAX`. The fold is then as it was.
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        if self.counters != other.counters {
            return Err(outside(
                OP_HEAVY,
                format!(
                    "folds of {} and {} counters do not merge",
                    self.counters, other.counters
                ),
            ));
        }
        let seen = self.seen.checked_add(other.seen).ok_or(Error::Overflow {
            operation: OP_HEAVY,
        })?;
        // Each fold's counters sum to at most its `seen`, so no sum below passes the new `seen`.
        for (token, count) in &other.held {
            match self.held.get_mut(token) {
                Some(mine) => *mine = mine.saturating_add(*count),
                None => {
                    self.held.insert(token.clone(), *count);
                }
            }
        }
        let k = self.counters as usize;
        if self.held.len() > k {
            let mut counts: Vec<u64> = self.held.values().copied().collect();
            counts.sort_unstable_by(|a, b| b.cmp(a));
            let least = counts.get(k).copied().unwrap_or(0);
            self.held.retain(|_, count| {
                *count = count.saturating_sub(least);
                *count > 0
            });
        }
        self.seen = seen;
        Ok(())
    }

    /// The number of counters, `k`.
    pub const fn counters(&self) -> u32 {
        self.counters
    }

    /// The number of tokens taken, over every fold merged in.
    pub const fn seen(&self) -> u64 {
        self.seen
    }

    /// The sum of the counters. Never past [`seen`](Self::seen).
    pub fn kept(&self) -> u64 {
        self.held
            .values()
            .fold(0u64, |sum, count| sum.saturating_add(*count))
    }

    /// How far below its true count a count may be: `(seen − kept) div (counters + 1)`.
    pub fn slack(&self) -> u64 {
        self.seen.saturating_sub(self.kept()) / (u64::from(self.counters) + 1)
    }

    /// A token's counter, 0 when it holds none: never above its true count.
    pub fn floor(&self, token: &str) -> u64 {
        self.held.get(token).copied().unwrap_or(0)
    }

    /// [`floor`](Self::floor) and [`slack`](Self::slack) together: never below a token's true
    /// count.
    pub fn ceiling(&self, token: &str) -> u64 {
        self.floor(token).saturating_add(self.slack())
    }

    /// The tokens holding a counter, each with it: the greatest count first, and tokens of one
    /// count ascending by their bytes.
    pub fn items(&self) -> Vec<(String, u64)> {
        let mut items: Vec<(String, u64)> =
            self.held.iter().map(|(t, c)| (t.clone(), *c)).collect();
        items.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        items
    }

    /// The fold's one byte form, as ledger fields: `record tally-heavy`, `counters`, `seen`,
    /// `held` and, for each token holding a counter, ascending by its bytes, a `token` and a
    /// `count`. Every number is decimal.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "tally-heavy");
        out.extend(field("counters", &self.counters.to_string()));
        out.extend(field("seen", &self.seen.to_string()));
        out.extend(field("held", &self.held.len().to_string()));
        for (token, count) in &self.held {
            out.extend(field("token", token));
            out.extend(field("count", &count.to_string()));
        }
        out
    }

    /// The SHA-256 of [`bytes`](Self::bytes), in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The fold these bytes write. `read` checks form, not truth: a fold read from bytes is a
    /// claim, and [`check_heavy`] is what tests it against the tokens.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] where the bytes are not ledger fields; the first field is not
    /// `record tally-heavy`; a field is missing, out of place or left over; a number does not
    /// read; the counters are outside 1 to [`MAX_COUNTERS`]; more tokens hold a counter than
    /// there are counters; a token is longer than [`MAX_TOKEN`] bytes; a count is 0; the
    /// counters sum past `seen`; or the bytes are not the ones the fold writes back.
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut fields = Fields::of(bytes, OP_HEAVY)?;
        fields.header("tally-heavy")?;
        let counters: u32 = fields.number("counters")?;
        let mut fold = Self::new(counters)?;
        fold.seen = fields.number("seen")?;
        let held: u32 = fields.number("held")?;
        if held > counters {
            return Err(fields.unread(format!(
                "{held} tokens hold a counter, and there are {counters} counters"
            )));
        }
        let mut kept = Some(0u64);
        for _ in 0..held {
            let name = token(&mut fields, "token")?;
            let count: u64 = fields.number("count")?;
            if count == 0 {
                return Err(fields.unread(format!("the count of token {name:?} is 0")));
            }
            kept = kept.and_then(|sum| sum.checked_add(count));
            fold.held.insert(name, count);
        }
        fields.end()?;
        if !kept.is_some_and(|sum| sum <= fold.seen) {
            return Err(fields.unread("its counters sum past `seen`"));
        }
        fields.written_back(&fold.bytes(), bytes)?;
        Ok(fold)
    }
}

/// Whether a [`HeavyFold`] holds its bound on these tokens: counted again from the tokens with
/// nothing of the fold's own code. Membership comes first: every token holding a counter is a
/// token of the input. Then `seen` is the number of tokens; at most `counters` tokens hold a
/// counter, each at 1 or more, their sum at most `seen`; and for every token of the input, with
/// `f` its true count and `c` its counter or 0, `c ≤ f ≤ c + (seen − sum) div (counters + 1)`.
/// A fold made by pushes and one made by merging parts are accepted alike. It is total.
///
/// # Example
///
/// ```
/// use fastwsp::ground::tally::{check_heavy, HeavyFold};
///
/// let mut fold = HeavyFold::new(1)?;
/// fold.push(&["1", "1", "2", "3", "3"])?;
/// assert_eq!(fold.items(), vec![("3".to_string(), 1)]);
/// assert!(check_heavy(&["1", "1", "2", "3", "3"], &fold));
/// assert!(!check_heavy(&["1", "1", "2", "3"], &fold)); // another input
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_heavy<S: AsRef<str>>(tokens: &[S], fold: &HeavyFold) -> bool {
    let mut truth: BTreeMap<&str, u64> = BTreeMap::new();
    for token in tokens {
        let count = truth.entry(token.as_ref()).or_insert(0);
        *count = count.saturating_add(1);
    }
    let items = fold.items();
    if !items.iter().all(|(t, _)| truth.contains_key(t.as_str())) {
        return false;
    }
    let (seen, k) = (fold.seen(), u64::from(fold.counters()));
    if u64::try_from(tokens.len()) != Ok(seen) || k == 0 {
        return false;
    }
    let counter: BTreeMap<&str, u64> = items.iter().map(|(t, c)| (t.as_str(), *c)).collect();
    if counter.len() != items.len() || u64::try_from(items.len()).map_or(true, |n| n > k) {
        return false;
    }
    let mut sum = 0u64;
    for count in counter.values() {
        match sum.checked_add(*count) {
            Some(next) if *count >= 1 => sum = next,
            _ => return false,
        }
    }
    if sum > seen {
        return false;
    }
    let slack = (seen - sum) / (k + 1);
    truth.iter().all(|(token, f)| {
        let c = counter.get(token).copied().unwrap_or(0);
        c <= *f && *f <= c.saturating_add(slack)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    type Marks = Vec<Option<&'static str>>;
    type Plain = (
        u64,
        u64,
        Vec<String>,
        Vec<String>,
        Vec<(String, u64)>,
        Vec<(String, String, u64)>,
    );

    fn pairs_of(reach: u32, marks: &[Option<&str>]) -> PairFold {
        let mut fold = PairFold::new(reach, u32::MAX).expect("a fold");
        for mark in marks {
            match mark {
                Some(token) => fold.push(&[*token]).expect("a push"),
                None => fold.cut().expect("a cut"),
            }
        }
        fold
    }

    fn fields_of(fold: &PairFold) -> Plain {
        (
            fold.tokens(),
            fold.cuts(),
            fold.head(),
            fold.tail(),
            fold.ones(),
            fold.pairs(),
        )
    }

    /// The definition, by two plain loops over the marks.
    fn plain(reach: u32, marks: &[Option<&str>]) -> Plain {
        let r = reach as usize;
        let mut ones: BTreeMap<String, u64> = BTreeMap::new();
        let mut pairs: BTreeMap<(String, String), u64> = BTreeMap::new();
        let (mut tokens, mut cuts) = (0, 0);
        for i in 0..marks.len() {
            let Some(x) = marks[i] else {
                cuts += 1;
                continue;
            };
            tokens += 1;
            *ones.entry(x.to_string()).or_insert(0) += 1;
            for j in i + 1..marks.len() {
                if j - i > r || marks[i..=j].iter().any(Option::is_none) {
                    break;
                }
                let y = marks[j].expect("a token");
                *pairs.entry((x.to_string(), y.to_string())).or_insert(0) += 1;
            }
        }
        let first: Vec<&str> = marks.split(Option::is_none).next().map_or(Vec::new(), |s| {
            s.iter().map(|m| m.expect("a token")).collect()
        });
        let last: Vec<&str> = marks
            .split(Option::is_none)
            .next_back()
            .map_or(Vec::new(), |s| {
                s.iter().map(|m| m.expect("a token")).collect()
            });
        let text = |list: &[&str]| list.iter().map(|t| (*t).to_string()).collect::<Vec<_>>();
        (
            tokens,
            cuts,
            text(&first[..first.len().min(r)]),
            text(&last[last.len() - last.len().min(r)..]),
            ones.into_iter().collect(),
            pairs.into_iter().map(|((x, y), c)| (x, y, c)).collect(),
        )
    }

    /// Every list over the alphabet up to a length, the empty one first.
    fn every(alphabet: &[Option<&'static str>], longest: usize) -> Vec<Marks> {
        let mut out = vec![Vec::new()];
        let mut last: Vec<Marks> = vec![Vec::new()];
        for _ in 0..longest {
            let mut next = Vec::new();
            for list in &last {
                for mark in alphabet {
                    let mut longer = list.clone();
                    longer.push(*mark);
                    next.push(longer);
                }
            }
            out.extend(next.iter().cloned());
            last = next;
        }
        out
    }

    fn tokens_of(marks: &[Option<&'static str>]) -> Vec<&'static str> {
        marks.iter().map(|m| m.expect("a token")).collect()
    }

    fn heavy_of(counters: u32, tokens: &[&str]) -> HeavyFold {
        let mut fold = HeavyFold::new(counters).expect("a fold");
        fold.push(tokens).expect("a push");
        fold
    }

    /// The summary, token by token, on a plain list of counters.
    fn plain_heavy(k: usize, tokens: &[&str]) -> Vec<(String, u64)> {
        let mut held: Vec<(String, u64)> = Vec::new();
        for token in tokens {
            if let Some(at) = held.iter().position(|(t, _)| t == token) {
                held[at].1 += 1;
            } else if held.len() < k {
                held.push(((*token).to_string(), 1));
            } else {
                for entry in &mut held {
                    entry.1 -= 1;
                }
                held.retain(|(_, c)| *c > 0);
            }
            assert!(held.len() <= k && held.iter().all(|(_, c)| *c >= 1));
        }
        held.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        held
    }

    fn text(pairs: &[(&str, u64)]) -> Vec<(String, u64)> {
        pairs.iter().map(|(t, c)| ((*t).to_string(), *c)).collect()
    }

    const X1: &[u8] = b"record 11\ntally-pairs\nreach 1\n1\ntokens 1\n4\ncuts 1\n0\nhead 1\n1\ntoken 1\na\ntail 1\n1\ntoken 1\nb\nones 1\n2\ntoken 1\na\ncount 1\n2\ntoken 1\nb\ncount 1\n2\npairs 1\n2\nfirst 1\na\nsecond 1\nb\ncount 1\n2\nfirst 1\nb\nsecond 1\na\ncount 1\n1\n";
    const X5: &[u8] = b"record 11\ntally-pairs\nreach 1\n5\ntokens 1\n0\ncuts 1\n0\nhead 1\n0\ntail 1\n0\nones 1\n0\npairs 1\n0\n";
    const Y1: &[u8] =
        b"record 11\ntally-heavy\ncounters 1\n2\nseen 1\n7\nheld 1\n1\ntoken 1\na\ncount 1\n1\n";

    fn swap(bytes: &[u8], from: &str, to: &str) -> Vec<u8> {
        let text = std::str::from_utf8(bytes).expect("text");
        assert_eq!(text.matches(from).count(), 1, "{from:?} once");
        text.replace(from, to).into_bytes()
    }

    #[test]
    fn the_worked_pair_folds_are_the_ones_written() {
        // X1: reach 1, a b a b.
        let mut x1 = PairFold::new(1, 9).expect("a fold");
        x1.push(&["a", "b", "a", "b"]).expect("a push");
        assert_eq!((x1.tokens(), x1.cuts(), x1.entries()), (4, 0, 4));
        assert_eq!(
            (x1.head(), x1.tail()),
            (vec!["a".to_string()], vec!["b".to_string()])
        );
        assert_eq!(x1.ones(), text(&[("a", 2), ("b", 2)]));
        assert_eq!(
            (x1.pair("a", "b"), x1.pair("b", "a"), x1.pair("a", "a")),
            (2, 1, 0)
        );
        assert_eq!(x1.bytes(), X1);
        assert_eq!(x1.bytes().len(), 211);
        assert_eq!(
            x1.digest(),
            "481f0d12a747ba301857244f1fb4f25b3efdd4507f3ae0013e3dfc6809d14091"
        );
        // X2: reach 2, the same tokens.
        let mut x2 = PairFold::new(2, 9).expect("a fold");
        x2.push(&["a", "b", "a", "b"]).expect("a push");
        let held: Vec<(String, String, u64)> =
            [("a", "a", 1), ("a", "b", 2), ("b", "a", 1), ("b", "b", 1)]
                .iter()
                .map(|(x, y, c)| ((*x).to_string(), (*y).to_string(), *c))
                .collect();
        assert_eq!(x2.pairs(), held);
        assert_eq!(
            (x2.head(), x2.tail()),
            (x2.tail(), vec!["a".to_string(), "b".to_string()])
        );
        assert_eq!((x2.entries(), x2.bytes().len()), (6, 293));
        assert_eq!(
            x2.digest(),
            "fa0a02116de756d44c4c43fba56804ea93ba28142a721359a933b379f347a198"
        );
        // X3: a cut between the halves leaves (a, b) alone.
        let mut x3 = PairFold::new(2, 9).expect("a fold");
        x3.push(&["a", "b"]).expect("a push");
        x3.cut().expect("a cut");
        x3.push(&["a", "b"]).expect("a push");
        assert_eq!(x3.pairs(), vec![("a".to_string(), "b".to_string(), 2)]);
        assert_eq!((x3.cuts(), x3.bytes().len()), (1, 200));
        assert_eq!((x3.head(), x3.tail()), (x2.head(), x2.tail()));
        assert_eq!(
            x3.digest(),
            "fe5c64ffa61ae9c51b4cacf8850909492a1fa3323998dc4269d9b36a5e878f94"
        );
        // X4: the halves merged are X2.
        let mut left = PairFold::new(2, 9).expect("a fold");
        left.push(&["a", "b"]).expect("a push");
        let right = left.clone();
        left.merge(&right).expect("a merge");
        assert_eq!(left, x2);
        // X5: the empty fold.
        let x5 = PairFold::new(5, 0).expect("a fold");
        assert_eq!(x5.bytes(), X5);
        assert_eq!((x5.bytes().len(), x5.reach(), x5.budget()), (89, 5, 0));
        assert_eq!(
            x5.digest(),
            "81eb1ab2b64dc088d09b3a1c5b51fef5cdcbe7198d406e77a8341e4f75469422"
        );
        // X6: five of one token at reach 3.
        let mut x6 = PairFold::new(3, 9).expect("a fold");
        x6.push(&["x"; 5]).expect("a push");
        assert_eq!((x6.pair("x", "x"), x6.count("x"), x6.count("y")), (9, 5, 0));
        assert_eq!(
            (x6.head(), x6.tail()),
            (vec!["x".to_string(); 3], vec!["x".to_string(); 3])
        );
        // X7: two cuts in a row are two.
        let x7 = pairs_of(4, &[Some("a"), None, None, Some("b")]);
        assert_eq!((x7.cuts(), x7.pairs().len()), (2, 0));
        assert_eq!(
            (x7.head(), x7.tail()),
            (vec!["a".to_string()], vec!["b".to_string()])
        );
        assert_eq!(
            x7.digest(),
            "0094376b8be67490affdb3e03edc0e59d4e38890c5f524b67a76176d3a958a4d"
        );
    }

    #[test]
    fn the_sentence_church_and_hanks_work_is_counted_as_they_print_it() {
        // Church & Hanks (1990), p. 24, at their window of five words, a reach of 4:
        // f(prohibited) = 1 and f(prohibited, from) = 2.
        let sentence = [
            "Library",
            "workers",
            "were",
            "prohibited",
            "from",
            "saving",
            "books",
            "from",
            "this",
            "heap",
            "of",
            "ruins",
        ];
        let marks: Vec<Option<&str>> = sentence.iter().map(|token| Some(*token)).collect();
        let mut fold = PairFold::new(4, 47).expect("a fold");
        fold.push(&sentence).expect("a push");
        assert_eq!((fold.count("prohibited"), fold.count("from")), (1, 2));
        assert_eq!(fold.pair("prohibited", "from"), 2);
        // The pair is ordered.
        assert_eq!(fold.pair("from", "prohibited"), 0);
        assert_eq!((fold.tokens(), fold.cuts(), fold.entries()), (12, 0, 47));
        assert_eq!(fold.bytes().len(), 1895);
        assert_eq!(
            fold.digest(),
            "87f01141ca048be68256c9140b35fbb40691202aa0c4ad1120a8a3c14c041f66"
        );
        assert!(check_pairs(&marks, 4, &fold));
        assert!(!check_pairs(&marks, 3, &fold));
        // One entry short and the sentence is refused whole.
        let mut short = PairFold::new(4, 46).expect("a fold");
        assert_eq!(
            short.push(&sentence),
            Err(Error::BudgetSpent { budget: 46 })
        );
        assert_eq!(short.tokens(), 0);
        // The second "from" stands four places after "prohibited": a reach of 3 counts the pair once.
        assert_eq!(pairs_of(3, &marks).pair("prohibited", "from"), 1);
        // They divide by w − 1 for the pair counts to sum to the size of the text, each word opening
        // w − 1 pairs. Counted exactly, n tokens with no cut hold r·n − r(r + 1)/2 pairs at reach r.
        for reach in 1..=7u32 {
            let r = u64::from(reach);
            let all: u64 = pairs_of(reach, &marks)
                .pairs()
                .iter()
                .map(|(_, _, count)| *count)
                .sum();
            assert_eq!(all, r * 12 - r * (r + 1) / 2);
        }
        // Cut anywhere and merged, it is the fold of the whole.
        for at in 0..=sentence.len() {
            let mut left = PairFold::new(4, 47).expect("a fold");
            left.push(&sentence[..at]).expect("a push");
            let mut right = PairFold::new(4, 47).expect("a fold");
            right.push(&sentence[at..]).expect("a push");
            left.merge(&right).expect("a merge");
            assert_eq!(left.digest(), fold.digest());
        }
    }

    #[test]
    fn a_fold_is_the_definition_and_may_be_cut_anywhere() {
        // P1, P2, P3, P5, P6, P8 over every list of marks from a, b and a cut up to length 6.
        let lists = every(&[Some("a"), Some("b"), None], 6);
        assert_eq!(lists.len(), 1093);
        for reach in 1..=3u32 {
            for marks in &lists {
                let whole = pairs_of(reach, marks);
                assert_eq!(
                    fields_of(&whole),
                    plain(reach, marks),
                    "{marks:?} at {reach}"
                );
                assert!(check_pairs(marks, reach, &whole));
                assert!(!check_pairs(marks, reach + 1, &whole));
                assert_eq!(
                    whole.ones().iter().map(|(_, c)| c).sum::<u64>(),
                    whole.tokens()
                );
                let read = PairFold::read(&whole.bytes(), u32::MAX).expect("it reads");
                assert_eq!((&read, read.bytes()), (&whole, whole.bytes()));
                for at in 0..=marks.len() {
                    let mut left = pairs_of(reach, &marks[..at]);
                    left.merge(&pairs_of(reach, &marks[at..])).expect("a merge");
                    assert_eq!(left, whole, "{marks:?} cut at {at}, reach {reach}");
                    assert_eq!(left.digest(), whole.digest());
                }
                if marks.iter().all(Option::is_some) {
                    // One call, and the sum of the pairs with no cut.
                    let mut once = PairFold::new(reach, u32::MAX).expect("a fold");
                    once.push(&tokens_of(marks)).expect("a push");
                    assert_eq!(once, whole);
                    let sum: u64 = (0..marks.len() as u64)
                        .map(|j| j.min(u64::from(reach)))
                        .sum();
                    assert_eq!(whole.pairs().iter().map(|(_, _, c)| c).sum::<u64>(), sum);
                }
            }
        }
    }

    #[test]
    fn bytes_read_and_pushed_further_give_the_digest_pushes_alone_give() {
        // The steps and the digest the Python and JavaScript tests hold too.
        let mut fold = PairFold::read(X1, 9).expect("it reads");
        fold.push(&["a"]).expect("a push");
        fold.cut().expect("a cut");
        fold.push(&["c", "a"]).expect("a push");
        let marks = [
            Some("a"),
            Some("b"),
            Some("a"),
            Some("b"),
            Some("a"),
            None,
            Some("c"),
            Some("a"),
        ];
        assert_eq!(fold.digest(), pairs_of(1, &marks).digest());
        assert_eq!(
            fold.digest(),
            "9c023077b07bda12e0a59c6a8238ecc9612235b938b0a39931fa669d9e81a00a"
        );
    }

    #[test]
    fn merging_pair_folds_is_associative_with_an_identity() {
        // P4, over every list up to length 4 and every two cuts of it.
        for reach in 1..=3u32 {
            let empty = PairFold::new(reach, u32::MAX).expect("a fold");
            for marks in every(&[Some("a"), Some("b"), None], 4) {
                let whole = pairs_of(reach, &marks);
                let mut left = empty.clone();
                left.merge(&whole).expect("a merge");
                let mut right = whole.clone();
                right.merge(&empty).expect("a merge");
                assert_eq!((&left, &right), (&whole, &whole));
                for i in 0..=marks.len() {
                    for j in i..=marks.len() {
                        let (a, b, c) = (
                            pairs_of(reach, &marks[..i]),
                            pairs_of(reach, &marks[i..j]),
                            pairs_of(reach, &marks[j..]),
                        );
                        let mut first = a.clone();
                        first.merge(&b).expect("a merge");
                        first.merge(&c).expect("a merge");
                        let mut rest = b.clone();
                        rest.merge(&c).expect("a merge");
                        let mut second = a.clone();
                        second.merge(&rest).expect("a merge");
                        assert_eq!(first.digest(), second.digest());
                        assert_eq!(first, whole);
                    }
                }
            }
        }
    }

    #[test]
    fn a_pair_fold_refuses_whole_and_stays_as_it_was() {
        let outside = |r: Result<PairFold, Error>| matches!(r, Err(Error::OutsideDomain { operation, .. }) if operation == OP_PAIRS);
        // X9: the reach.
        assert!(outside(PairFold::new(0, 1)));
        assert!(outside(PairFold::new(1025, 1)));
        assert!(outside(PairFold::new(u32::MAX, u32::MAX)));
        assert!(PairFold::new(1024, u32::MAX).is_ok());
        assert!(PairFold::new(1, 0).is_ok());
        // A token of 65,535 bytes is taken, one of 65,536 is not, and nothing of its list is.
        let mut fold = PairFold::new(1, 9).expect("a fold");
        fold.push(&["x".repeat(MAX_TOKEN)])
            .expect("the longest token");
        let before = (fold.clone(), fold.digest());
        let long = "x".repeat(MAX_TOKEN + 1);
        assert!(matches!(
            fold.push(&["a", long.as_str()]),
            Err(Error::OutsideDomain { operation, .. }) if operation == OP_PAIRS
        ));
        assert_eq!((&fold, fold.digest()), (&before.0, before.1.clone()));
        // X8: the budget.
        let mut x8 = PairFold::new(1, 3).expect("a fold");
        x8.push(&["a", "b"]).expect("a push");
        assert_eq!(x8.entries(), 3);
        let before = (x8.clone(), x8.digest());
        assert_eq!(x8.push(&["c"]), Err(Error::BudgetSpent { budget: 3 }));
        assert_eq!((&x8, x8.digest()), (&before.0, before.1.clone()));
        x8.push(&[] as &[&str]).expect("nothing is always taken");
        x8.push(&["a"]).expect_err("a third pair");
        assert_eq!(x8, before.0);
        let mut none = PairFold::new(1, 0).expect("a fold");
        assert_eq!(none.push(&["a"]), Err(Error::BudgetSpent { budget: 0 }));
        assert_eq!(none.entries(), 0);
        assert_eq!(PairFold::read(X1, 3), Err(Error::BudgetSpent { budget: 3 }));
        assert_eq!(PairFold::read(X1, 4).expect("it reads").entries(), 4);
        // A merge past the receiver's budget, and one of two reaches.
        let mut small = PairFold::new(1, 2).expect("a fold");
        small.push(&["a"]).expect("a push");
        let mut other = PairFold::new(1, 9).expect("a fold");
        other.push(&["b"]).expect("a push");
        let kept = small.clone();
        assert_eq!(small.merge(&other), Err(Error::BudgetSpent { budget: 2 }));
        assert_eq!(small, kept);
        other.merge(&small).expect("its own budget holds three");
        assert_eq!((other.budget(), other.pair("b", "a")), (9, 1));
        let two = PairFold::new(2, 9).expect("a fold");
        assert!(matches!(
            other.merge(&two),
            Err(Error::OutsideDomain { operation, .. }) if operation == OP_PAIRS
        ));
        // The order of refusals: a token too long is named before the budget.
        let mut none = PairFold::new(1, 0).expect("a fold");
        assert!(matches!(
            none.push(&[long.as_str()]),
            Err(Error::OutsideDomain { .. })
        ));
    }

    #[test]
    fn a_pair_count_past_the_largest_is_refused() {
        let over = Err(Error::Overflow {
            operation: OP_PAIRS,
        });
        // X9: the cuts at u64::MAX read, and one more is refused.
        let most = swap(X5, "cuts 1\n0\n", "cuts 20\n18446744073709551615\n");
        let mut fold = PairFold::read(&most, 0).expect("it reads");
        assert_eq!(fold.cuts(), u64::MAX);
        let before = fold.digest();
        assert_eq!(fold.cut(), over);
        assert_eq!(fold.merge(&fold.clone()), over);
        assert_eq!(fold.digest(), before);
        // The tokens, a count and a pair at u64::MAX.
        let full = b"record 11\ntally-pairs\nreach 1\n1\ntokens 20\n18446744073709551615\ncuts 1\n0\nhead 1\n1\ntoken 1\nx\ntail 1\n1\ntoken 1\nx\nones 1\n1\ntoken 1\nx\ncount 20\n18446744073709551615\npairs 1\n1\nfirst 1\nx\nsecond 1\nx\ncount 20\n18446744073709551615\n";
        let mut fold = PairFold::read(full, 9).expect("it reads");
        assert_eq!(
            (fold.tokens(), fold.count("x"), fold.pair("x", "x")),
            (u64::MAX, u64::MAX, u64::MAX)
        );
        let before = (fold.clone(), fold.digest());
        assert_eq!(fold.push(&["x"]), over);
        assert_eq!(fold.push(&["y"]), over);
        assert_eq!((&fold, fold.digest()), (&before.0, before.1.clone()));
        fold.cut().expect("a cut");
        // After a cut the tokens still overflow, and the budget is named before the overflow.
        assert_eq!(fold.push(&["x"]), over);
        let mut tight = PairFold::read(full, 2).expect("it reads");
        assert_eq!(tight.push(&["y"]), Err(Error::BudgetSpent { budget: 2 }));
        // Only the pair at its largest: the crossing pair is one too many.
        let pair = swap(
            &swap(full, "tokens 20\n18446744073709551615\n", "tokens 1\n2\n"),
            "ones 1\n1\ntoken 1\nx\ncount 20\n18446744073709551615\n",
            "ones 1\n1\ntoken 1\nx\ncount 1\n2\n",
        );
        let mut fold = PairFold::read(&pair, 9).expect("it reads");
        assert_eq!(fold.push(&["x"]), over);
        fold.push(&["y"]).expect("another pair");
        assert_eq!((fold.pair("x", "x"), fold.pair("x", "y")), (u64::MAX, 1));
    }

    #[test]
    fn reading_a_pair_fold_refuses_what_is_not_its_form() {
        let refused = |bytes: &[u8]| {
            matches!(
                PairFold::read(bytes, u32::MAX),
                Err(Error::OutsideDomain { operation, .. }) if operation == OP_PAIRS
            )
        };
        assert!(PairFold::read(X1, 9).is_ok());
        assert!(refused(b"not fields"));
        assert!(refused(b""));
        assert!(refused(Y1));
        assert!(refused(&X1[..X1.len() - 1]));
        assert!(refused(&[X1, &b"extra 1\nx\n"[..]].concat()));
        for (from, to) in [
            ("reach 1\n1\n", "reach 1\n0\n"),
            ("reach 1\n1\n", "reach 4\n1025\n"),
            ("reach 1\n1\n", "reach 2\n01\n"),
            ("reach 1\n1\n", "reach 2\n+1\n"),
            ("reach 1\n1\n", "reach 1\nx\n"),
            ("reach 1\n1\n", "reach 1\n2\n"),
            ("tokens 1\n4\n", "tokens 1\n5\n"),
            ("tokens 1\n4\n", "tokens 20\n18446744073709551616\n"),
            (
                "head 1\n1\ntoken 1\na\n",
                "head 1\n2\ntoken 1\na\ntoken 1\nb\n",
            ),
            ("head 1\n1\ntoken 1\na\n", "head 1\n0\n"),
            ("head 1\n1\ntoken 1\na\n", "head 1\n1\ntoken 1\nc\n"),
            ("tail 1\n1\ntoken 1\nb\n", "tail 1\n1\ntoken 1\nc\n"),
            ("tail 1\n1\ntoken 1\nb\n", "tail 1\n0\n"),
            (
                "ones 1\n2\ntoken 1\na\ncount 1\n2\n",
                "ones 1\n2\ntoken 1\na\ncount 1\n0\n",
            ),
            (
                "ones 1\n2\ntoken 1\na\ncount 1\n2\n",
                "ones 1\n2\ntoken 1\na\ncount 1\n3\n",
            ),
            (
                "ones 1\n2\ntoken 1\na\ncount 1\n2\n",
                "ones 1\n2\ntoken 1\nc\ncount 1\n2\n",
            ),
            ("second 1\nb\ncount 1\n2\n", "second 1\nb\ncount 1\n0\n"),
            ("second 1\nb\ncount 1\n2\n", "second 1\nc\ncount 1\n2\n"),
            ("pairs 1\n2\n", "pairs 1\n3\n"),
            ("pairs 1\n2\n", "pairs 1\n1\n"),
            ("cuts 1\n0\n", "tokens 1\n0\n"),
        ] {
            assert!(refused(&swap(X1, from, to)), "{from:?} as {to:?}");
        }
        // Out of order: the pairs unsorted, and the tokens.
        let pairs = b"first 1\na\nsecond 1\nb\ncount 1\n2\nfirst 1\nb\nsecond 1\na\ncount 1\n1\n";
        let turned = b"first 1\nb\nsecond 1\na\ncount 1\n1\nfirst 1\na\nsecond 1\nb\ncount 1\n2\n";
        let unsorted = [&X1[..X1.len() - pairs.len()], &turned[..]].concat();
        assert!(X1.ends_with(pairs) && refused(&unsorted));
        // With no cut and no more tokens than the reach, the head is the tail.
        let short = b"record 11\ntally-pairs\nreach 1\n2\ntokens 1\n2\ncuts 1\n0\nhead 1\n2\ntoken 1\na\ntoken 1\nb\ntail 1\n2\ntoken 1\nb\ntoken 1\na\nones 1\n2\ntoken 1\na\ncount 1\n1\ntoken 1\nb\ncount 1\n1\npairs 1\n0\n";
        assert!(refused(short));
        // With a cut, a head longer than the tokens.
        let cut = swap(
            &swap(X5, "cuts 1\n0\n", "cuts 1\n1\n"),
            "tail 1\n0\nones 1\n0\n",
            "tail 1\n1\ntoken 1\na\nones 1\n1\ntoken 1\na\ncount 1\n1\n",
        );
        assert!(refused(&cut));
        assert!(PairFold::read(&swap(&cut, "tokens 1\n0\n", "tokens 1\n1\n"), 1).is_ok());
        // A token one byte too long, in a fold otherwise whole.
        let long = "x".repeat(MAX_TOKEN + 1);
        let mut bytes = b"record 11\ntally-pairs\nreach 1\n1\ntokens 1\n1\ncuts 1\n0\n".to_vec();
        for name in ["head", "tail", "ones"] {
            bytes.extend(field(name, "1"));
            bytes.extend(field("token", &long));
        }
        bytes.extend(field("count", "1"));
        bytes.extend(field("pairs", "0"));
        assert!(refused(&bytes));
        let fits = String::from_utf8(bytes)
            .expect("text")
            .replace(&long, &long[1..])
            .replace("65536", "65535");
        assert_eq!(
            PairFold::read(fits.as_bytes(), 1)
                .expect("it reads")
                .count(&long[1..]),
            1
        );
    }

    #[test]
    fn check_pairs_accepts_the_fold_of_the_marks_and_no_other() {
        let marks = [Some("a"), Some("b"), Some("a"), Some("b")];
        let fold = PairFold::read(X1, 9).expect("it reads");
        assert!(check_pairs(&marks, 1, &fold));
        // The budget is not looked at, nor how the fold was cut.
        assert!(check_pairs(
            &marks,
            1,
            &PairFold::read(X1, 4).expect("it reads")
        ));
        let mut cut = pairs_of(1, &marks[..3]);
        cut.merge(&pairs_of(1, &marks[3..])).expect("a merge");
        assert!(check_pairs(&marks, 1, &cut));
        assert!(!check_pairs(&marks, 0, &fold));
        assert!(!check_pairs(&marks, 2, &fold));
        assert!(!check_pairs(&marks[..3], 1, &fold));
        assert!(!check_pairs(
            &[Some("a"), Some("b"), None, Some("a"), Some("b")],
            1,
            &fold
        ));
        assert!(!check_pairs(&[] as &[Option<&str>], 1, &fold));
        assert!(check_pairs(
            &[] as &[Option<&str>],
            5,
            &PairFold::read(X5, 0).expect("it reads")
        ));
        // Each field forged in turn, through the bytes: refused on reading, or by the check.
        for (from, to) in [
            ("cuts 1\n0\n", "cuts 1\n1\n"),
            ("head 1\n1\ntoken 1\na\n", "head 1\n1\ntoken 1\nb\n"),
            ("tail 1\n1\ntoken 1\nb\n", "tail 1\n1\ntoken 1\na\n"),
            ("second 1\nb\ncount 1\n2\n", "second 1\nb\ncount 1\n3\n"),
            ("second 1\na\ncount 1\n1\n", "second 1\na\ncount 1\n2\n"),
            ("second 1\nb\ncount 1\n2\n", "second 1\na\ncount 1\n2\n"),
            (
                "pairs 1\n2\nfirst 1\na\nsecond 1\nb\ncount 1\n2\n",
                "pairs 1\n1\n",
            ),
            (
                "pairs 1\n2\n",
                "pairs 1\n3\nfirst 1\na\nsecond 1\na\ncount 1\n1\n",
            ),
        ] {
            let forged = PairFold::read(&swap(X1, from, to), 9);
            assert!(
                !forged.is_ok_and(|f| check_pairs(&marks, 1, &f)),
                "{from:?} as {to:?}"
            );
        }
        // A token the marks do not hold, in a fold that reads.
        let other = pairs_of(1, &[Some("a"), Some("c"), Some("a"), Some("c")]);
        assert!(!check_pairs(&marks, 1, &other));
    }

    #[test]
    fn the_worked_heavy_folds_are_the_ones_written() {
        // Y1.
        let y1 = heavy_of(2, &["a", "b", "a", "c", "a", "b", "d"]);
        assert_eq!(y1.items(), text(&[("a", 1)]));
        assert_eq!(
            (y1.counters(), y1.seen(), y1.kept(), y1.slack()),
            (2, 7, 1, 2)
        );
        assert_eq!(
            (
                y1.floor("a"),
                y1.ceiling("a"),
                y1.floor("b"),
                y1.ceiling("b")
            ),
            (1, 3, 0, 2)
        );
        assert_eq!(y1.bytes(), Y1);
        assert_eq!(
            y1.digest(),
            "58a90625ac683c1e79a4740f75ec6d17b42b5e97be9f40c48cc21b65a296ce4f"
        );
        // Y2: Misra and Gries's bag {1,1,2,3,3} (their page 146), whose 2-reduced bags are
        // {3}, {2} and {1}: their k = 2 is one counter here.
        let bag = ["1", "1", "2", "3", "3"];
        let y2 = heavy_of(1, &bag);
        assert_eq!(
            (y2.items(), y2.seen(), y2.slack()),
            (text(&[("3", 1)]), 5, 2)
        );
        let mut reduced = BTreeSet::new();
        let mut orders = BTreeSet::new();
        let mut order = [0usize, 1, 2, 3, 4];
        // Every order of the five, by Heap's exchanges.
        let mut c = [0usize; 5];
        let mut i = 0;
        loop {
            let tokens: Vec<&str> = order.iter().map(|&p| bag[p]).collect();
            let fold = heavy_of(1, &tokens);
            assert!(check_heavy(&tokens, &fold));
            reduced.insert(fold.items());
            orders.insert(tokens);
            if i >= 5 {
                break;
            }
            if c[i] < i {
                order.swap(if i % 2 == 0 { 0 } else { c[i] }, i);
                c[i] += 1;
                i = 0;
            } else {
                c[i] = 0;
                i += 1;
            }
        }
        assert_eq!(orders.len(), 30);
        let bags: BTreeSet<_> = ["1", "2", "3"].iter().map(|t| text(&[(*t, 1)])).collect();
        assert_eq!(reduced, bags);
        // Y3: a merge that is not the stream.
        let (mut left, right) = (
            heavy_of(2, &["a", "a", "b"]),
            heavy_of(2, &["c", "c", "c", "d"]),
        );
        assert_eq!(
            (left.items(), right.items()),
            (text(&[("a", 2), ("b", 1)]), text(&[("c", 3), ("d", 1)]))
        );
        left.merge(&right).expect("a merge");
        assert_eq!(left.items(), text(&[("c", 2), ("a", 1)]));
        assert_eq!((left.seen(), left.kept(), left.slack()), (7, 3, 1));
        assert_eq!(
            left.digest(),
            "0cac948dad6c755654301ff1fc5d2b936bed0d1fb5d35caec752c34afaed1f8a"
        );
        let all = ["a", "a", "b", "c", "c", "c", "d"];
        let stream = heavy_of(2, &all);
        assert_eq!((stream.items(), stream.slack()), (text(&[("c", 1)]), 2));
        assert!(check_heavy(&all, &left) && check_heavy(&all, &stream));
        // H4: what a stream loses is a multiple of k + 1; this merge lost 4, and k + 1 is 3.
        assert_eq!(
            (
                (stream.seen() - stream.kept()) % 3,
                (left.seen() - left.kept()) % 3
            ),
            (0, 1)
        );
        // Y4, Y5, Y6.
        let y4 = heavy_of(1, &["x"; 9]);
        assert_eq!((y4.items(), y4.slack()), (text(&[("x", 9)]), 0));
        let y5 = heavy_of(1, &["a", "b", "c", "d", "e", "f"]);
        assert_eq!((y5.items(), y5.seen(), y5.slack()), (Vec::new(), 6, 3));
        let y6 = heavy_of(2, &["a", "b", "c", "a", "b", "c", "a", "b", "c", "a"]);
        assert_eq!(
            (y6.items(), y6.seen(), y6.slack(), y6.ceiling("a")),
            (text(&[("a", 1)]), 10, 3, 4)
        );
        // Y7: three folds merged in two groupings hold different tokens.
        let (a, b, c) = (
            heavy_of(1, &["a"]),
            heavy_of(1, &["b"]),
            heavy_of(1, &["c"]),
        );
        let mut first = a.clone();
        first.merge(&b).expect("a merge");
        first.merge(&c).expect("a merge");
        let mut rest = b.clone();
        rest.merge(&c).expect("a merge");
        let mut second = a.clone();
        second.merge(&rest).expect("a merge");
        assert_eq!(
            (first.items(), second.items()),
            (text(&[("c", 1)]), text(&[("a", 1)]))
        );
        for fold in [&first, &second] {
            assert_eq!((fold.seen(), fold.slack()), (3, 1));
            assert!(check_heavy(&["a", "b", "c"], fold));
        }
    }

    #[test]
    fn a_heavy_fold_keeps_its_bound_however_it_is_cut() {
        // H1 to H9 over every list of a, b, c up to length 6, with 1, 2 and 3 counters.
        let lists = every(&[Some("a"), Some("b"), Some("c")], 6);
        for k in 1..=3u32 {
            let empty = HeavyFold::new(k).expect("a fold");
            for marks in &lists {
                let tokens = tokens_of(marks);
                let whole = heavy_of(k, &tokens);
                assert_eq!(
                    whole.items(),
                    plain_heavy(k as usize, &tokens),
                    "{tokens:?} with {k}"
                );
                assert!(check_heavy(&tokens, &whole));
                assert_eq!(whole.seen(), tokens.len() as u64);
                assert_eq!((whole.seen() - whole.kept()) % (u64::from(k) + 1), 0);
                assert!(whole.slack() <= whole.seen() / (u64::from(k) + 1));
                for name in ["a", "b", "c"] {
                    let f = tokens.iter().filter(|t| **t == name).count() as u64;
                    assert!(whole.floor(name) <= f && f <= whole.ceiling(name));
                    assert_eq!(whole.ceiling(name), whole.floor(name) + whole.slack());
                    // H3: more than seen / (k + 1) times, so it holds a counter.
                    assert!(f * (u64::from(k) + 1) <= whole.seen() || whole.floor(name) >= 1);
                }
                let read = HeavyFold::read(&whole.bytes()).expect("it reads");
                assert_eq!((&read, read.bytes()), (&whole, whole.bytes()));
                let mut one = HeavyFold::new(k).expect("a fold");
                let mut merged = HeavyFold::new(k).expect("a fold");
                for token in &tokens {
                    one.push(&[*token]).expect("a push");
                    merged.merge(&heavy_of(k, &[*token])).expect("a merge");
                }
                assert_eq!((&one, &merged), (&whole, &whole));
                for at in 0..=tokens.len() {
                    let (left, right) = (heavy_of(k, &tokens[..at]), heavy_of(k, &tokens[at..]));
                    let mut ab = left.clone();
                    ab.merge(&right).expect("a merge");
                    let mut ba = right.clone();
                    ba.merge(&left).expect("a merge");
                    assert_eq!(ab.digest(), ba.digest());
                    assert!(check_heavy(&tokens, &ab), "{tokens:?} cut at {at} with {k}");
                    assert!(ab.items().len() <= k as usize);
                }
                let mut left = empty.clone();
                left.merge(&whole).expect("a merge");
                let mut right = whole.clone();
                right.merge(&empty).expect("a merge");
                assert_eq!((&left, &right), (&whole, &whole));
            }
        }
    }

    #[test]
    fn a_heavy_fold_refuses_whole_and_stays_as_it_was() {
        let outside = |r: Result<HeavyFold, Error>| matches!(r, Err(Error::OutsideDomain { operation, .. }) if operation == OP_HEAVY);
        // Y8.
        assert!(outside(HeavyFold::new(0)));
        assert!(outside(HeavyFold::new(1_048_577)));
        assert!(outside(HeavyFold::new(u32::MAX)));
        assert_eq!(
            HeavyFold::new(MAX_COUNTERS).expect("a fold").counters(),
            1_048_576
        );
        let empty = HeavyFold::new(3).expect("a fold");
        assert_eq!(
            empty.bytes(),
            b"record 11\ntally-heavy\ncounters 1\n3\nseen 1\n0\nheld 1\n0\n"
        );
        assert_eq!(
            empty.digest(),
            "36a50ab697f5453360c1fd5ce9b425ad2bf31908a2df6bbe85a0f363b95e6ec6"
        );
        let most =
            b"record 11\ntally-heavy\ncounters 1\n3\nseen 20\n18446744073709551615\nheld 1\n0\n";
        let mut fold = HeavyFold::read(most).expect("it reads");
        let before = fold.digest();
        let over = Err(Error::Overflow {
            operation: OP_HEAVY,
        });
        assert_eq!(fold.push(&["a"]), over);
        assert_eq!(fold.merge(&heavy_of(3, &["a"])), over);
        assert_eq!(
            (fold.digest(), fold.seen(), fold.slack()),
            (before, u64::MAX, u64::MAX / 4)
        );
        fold.push(&[] as &[&str]).expect("nothing is always taken");
        // A token too long: nothing of its list is added.
        let long = "x".repeat(MAX_TOKEN + 1);
        let mut fold = heavy_of(2, &["a"]);
        fold.push(&["y".repeat(MAX_TOKEN)])
            .expect("the longest token");
        let before = fold.clone();
        assert!(matches!(
            fold.push(&["b", long.as_str()]),
            Err(Error::OutsideDomain { operation, .. }) if operation == OP_HEAVY
        ));
        assert_eq!(fold, before);
        assert!(matches!(
            fold.merge(&heavy_of(3, &["a"])),
            Err(Error::OutsideDomain { operation, .. }) if operation == OP_HEAVY
        ));
        assert_eq!(fold, before);
        // Reading.
        let refused = |bytes: &[u8]| outside(HeavyFold::read(bytes));
        assert!(
            refused(b"not fields") && refused(b"") && refused(X1) && refused(&Y1[..Y1.len() - 1])
        );
        assert!(refused(&[Y1, &b"extra 1\nx\n"[..]].concat()));
        for (from, to) in [
            ("counters 1\n2\n", "counters 1\n0\n"),
            ("counters 1\n2\n", "counters 7\n1048577\n"),
            ("counters 1\n2\n", "counters 2\n02\n"),
            ("seen 1\n7\n", "seen 1\n0\n"),
            ("seen 1\n7\n", "seen 20\n18446744073709551616\n"),
            ("held 1\n1\n", "held 1\n2\n"),
            (
                "held 1\n1\n",
                "held 1\n3\ntoken 1\n0\ncount 1\n1\ntoken 1\n1\ncount 1\n1\n",
            ),
            ("count 1\n1\n", "count 1\n0\n"),
            ("count 1\n1\n", "count 1\n8\n"),
            ("count 1\n1\n", "count 1\n1\ntoken 1\na\ncount 1\n1\n"),
        ] {
            assert!(refused(&swap(Y1, from, to)), "{from:?} as {to:?}");
        }
        let unsorted = swap(
            Y1,
            "held 1\n1\ntoken 1\na\ncount 1\n1\n",
            "held 1\n2\ntoken 1\nb\ncount 1\n1\ntoken 1\na\ncount 1\n1\n",
        );
        assert!(refused(&unsorted));
        let mut bytes = b"record 11\ntally-heavy\ncounters 1\n1\nseen 1\n1\nheld 1\n1\n".to_vec();
        bytes.extend(field("token", &long));
        bytes.extend(field("count", "1"));
        assert!(refused(&bytes));
    }

    #[test]
    fn check_heavy_accepts_a_fold_within_its_bound_and_no_other() {
        let tokens = ["a", "b", "a", "c", "a", "b", "d"];
        assert!(check_heavy(
            &tokens,
            &HeavyFold::read(Y1).expect("it reads")
        ));
        assert!(check_heavy(
            &[] as &[&str],
            &HeavyFold::new(1).expect("a fold")
        ));
        // Y9 and the other forgeries, each through the bytes: they read, and the check is false.
        for (from, to) in [
            ("count 1\n1\n", "count 1\n4\n"),
            ("seen 1\n7\n", "seen 1\n8\n"),
            ("seen 1\n7\n", "seen 1\n6\n"),
            ("token 1\na\n", "token 1\ne\n"),
            ("counters 1\n2\n", "counters 1\n6\n"),
            ("held 1\n1\ntoken 1\na\ncount 1\n1\n", "held 1\n0\n"),
        ] {
            let forged = HeavyFold::read(&swap(Y1, from, to)).expect("it reads");
            assert!(!check_heavy(&tokens, &forged), "{from:?} as {to:?}");
        }
        // More counters claim less slack: 6 lost over 3 is 2, and b's true 2 is within it.
        let wider = HeavyFold::read(&swap(Y1, "counters 1\n2\n", "counters 1\n1\n"));
        assert!(wider.is_ok_and(|f| check_heavy(&tokens, &f)));
        // A count below the bound: c at 1 leaves a slack of 2 and a's true count is 3.
        let low = HeavyFold::read(&swap(Y1, "token 1\na\n", "token 1\nc\n")).expect("it reads");
        assert!(!check_heavy(&tokens, &low));
        assert!(!check_heavy(
            &tokens[..6],
            &HeavyFold::read(Y1).expect("it reads")
        ));
    }
}
