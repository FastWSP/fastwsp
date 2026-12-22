//! `bits`: sets of members below `n`, held as bitsets and counted exactly.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - BITS-SET sets as bitsets, counted exactly: [`Bits`], [`Members`], [`MAX_MEMBERS`], implemented
//!
//! **A set as words.** A set of members below `n` is held as `⌈n/64⌉` words of 64 bits, member
//! `m` as bit `m mod 64` of word `⌊m/64⌋`: 8 bytes for every 64 members it may hold, whatever it
//! holds. The bits past `n` in the last word are always 0, so a set's size is the sum of its
//! words' population counts, exactly. Two sets of one `n` meet, join and differ word by word,
//! and the size of their meeting is counted without building it ([`Bits::intersection_count`]): a
//! candidate set and a set of those with one value of an attribute give the count an attribute's
//! value holds among the candidates in one pass over the words. Members are whatever the caller
//! numbers them; nothing is read into them.

use crate::Error;

const OP: &str = "bit sets";

fn refuse(reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation: OP,
        reason: reason.into(),
    }
}

/// The most members a set may hold, `2^32 − 1`: `n` is at most this, so every member fits `u32`
/// (512 MiB of words), on every platform, WebAssembly's 32 bits too.
pub const MAX_MEMBERS: usize = u32::MAX as usize;

/// A set of members below `n` (BITS-SET), held as `⌈n/64⌉` words.
///
/// # Example
///
/// ```
/// use fastwsp::ground::bits::Bits;
///
/// // Ten candidates; those with one value of an attribute, and those still in play.
/// let red = Bits::from_members(10, &[0, 2, 3, 7])?;
/// let left = Bits::from_members(10, &[2, 3, 4, 5, 7, 9])?;
/// assert_eq!(left.intersection_count(&red)?, 3); // 2, 3 and 7, counted without building the set
/// assert_eq!(left.intersection(&red)?.members().collect::<Vec<_>>(), vec![2, 3, 7]);
/// assert_eq!(left.difference(&red)?.count(), 3); // 4, 5 and 9
/// assert_eq!(left.union(&red)?.count(), 7);
/// // A step that narrows the candidates in place, allocating nothing.
/// let mut alive = left.clone();
/// alive.intersect_with(&red)?;
/// assert_eq!(alive, left.intersection(&red)?);
/// assert!(Bits::from_members(10, &[10]).is_err()); // 10 is not below 10
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Bits {
    n: usize,
    words: Vec<u64>,
}

impl Bits {
    /// The empty set of members below `n`. Refused: `n` past [`MAX_MEMBERS`]; Overflow where the
    /// words cannot be held.
    pub fn new(n: usize) -> Result<Self, Error> {
        if n > MAX_MEMBERS {
            return Err(refuse(format!("{n} members, past 2^32 − 1")));
        }
        let mut words = Vec::new();
        words
            .try_reserve_exact(n.div_ceil(64))
            .map_err(|_| Error::Overflow { operation: OP })?;
        words.resize(n.div_ceil(64), 0);
        Ok(Self { n, words })
    }

    /// Every member below `n`. Refused as [`Bits::new`].
    pub fn full(n: usize) -> Result<Self, Error> {
        let mut s = Self::new(n)?;
        s.words.fill(u64::MAX);
        s.clear_tail();
        Ok(s)
    }

    /// The set of `members`, each below `n`, a repeated member once. Refused as [`Bits::new`], and
    /// a member not below `n`.
    pub fn from_members(n: usize, members: &[usize]) -> Result<Self, Error> {
        let mut s = Self::new(n)?;
        for &m in members {
            s.insert(m)?;
        }
        Ok(s)
    }

    /// The set read from `words`, member `m` the bit `m mod 64` of word `⌊m/64⌋`, as
    /// [`Bits::words`] gives them. Refused as [`Bits::new`], a number of words other than
    /// `⌈n/64⌉`, and a bit set past `n`.
    pub fn from_words(n: usize, words: &[u64]) -> Result<Self, Error> {
        let mut s = Self::new(n)?;
        if words.len() != s.words.len() {
            return Err(refuse(format!(
                "{} words for {n} members, which take {}",
                words.len(),
                s.words.len()
            )));
        }
        s.words.copy_from_slice(words);
        let read = s.clone();
        s.clear_tail();
        if s != read {
            return Err(refuse(format!("a bit is set past the {n} members")));
        }
        Ok(s)
    }

    /// The bits past `n` in the last word, set to 0.
    fn clear_tail(&mut self) {
        if !self.n.is_multiple_of(64) {
            if let Some(last) = self.words.last_mut() {
                *last &= (1u64 << (self.n % 64)) - 1;
            }
        }
    }

    /// `n`: every member is below it.
    pub fn capacity(&self) -> usize {
        self.n
    }

    /// Adds member `m`: true when it was not in the set. Refused: `m` not below `n`.
    pub fn insert(&mut self, m: usize) -> Result<bool, Error> {
        if m >= self.n {
            return Err(refuse(format!(
                "member {m} is not below the {} members",
                self.n
            )));
        }
        let (w, bit) = (m / 64, 1u64 << (m % 64));
        let new = self.words[w] & bit == 0;
        self.words[w] |= bit;
        Ok(new)
    }

    /// Takes member `m` out: true when it was in the set; false for `m` not below `n`.
    pub fn remove(&mut self, m: usize) -> bool {
        if m >= self.n {
            return false;
        }
        let (w, bit) = (m / 64, 1u64 << (m % 64));
        let was = self.words[w] & bit != 0;
        self.words[w] &= !bit;
        was
    }

    /// True when `m` is in the set; false for `m` not below `n`.
    pub fn contains(&self, m: usize) -> bool {
        m < self.n && self.words[m / 64] & (1u64 << (m % 64)) != 0
    }

    /// The number of members, exactly: the words' population counts summed.
    pub fn count(&self) -> usize {
        self.words.iter().map(|w| w.count_ones() as usize).sum()
    }

    /// True when the set has no member.
    pub fn is_empty(&self) -> bool {
        self.words.iter().all(|&w| w == 0)
    }

    fn same(&self, other: &Self) -> Result<(), Error> {
        if self.n == other.n {
            Ok(())
        } else {
            Err(refuse(format!(
                "a set of {} members and one of {}",
                self.n, other.n
            )))
        }
    }

    fn zip(&self, other: &Self, f: impl Fn(u64, u64) -> u64) -> Result<Self, Error> {
        self.same(other)?;
        let mut out = Self::new(self.n)?;
        for ((o, &a), &b) in out.words.iter_mut().zip(&self.words).zip(&other.words) {
            *o = f(a, b);
        }
        Ok(out)
    }

    /// The members in both. Refused: sets of different `n`.
    pub fn intersection(&self, other: &Self) -> Result<Self, Error> {
        self.zip(other, |a, b| a & b)
    }

    /// The members in either. Refused: sets of different `n`.
    pub fn union(&self, other: &Self) -> Result<Self, Error> {
        self.zip(other, |a, b| a | b)
    }

    /// The members in this set and not in `other`. Refused: sets of different `n`.
    pub fn difference(&self, other: &Self) -> Result<Self, Error> {
        self.zip(other, |a, b| a & !b)
    }

    fn zip_with(&mut self, other: &Self, f: impl Fn(u64, u64) -> u64) -> Result<(), Error> {
        self.same(other)?;
        for (a, &b) in self.words.iter_mut().zip(&other.words) {
            *a = f(*a, b);
        }
        Ok(())
    }

    /// Keeps only the members also in `other`, in place: nothing is allocated. Refused, the set
    /// unchanged: sets of different `n`.
    pub fn intersect_with(&mut self, other: &Self) -> Result<(), Error> {
        self.zip_with(other, |a, b| a & b)
    }

    /// Adds the members of `other`, in place: nothing is allocated. Refused, the set unchanged:
    /// sets of different `n`.
    pub fn union_with(&mut self, other: &Self) -> Result<(), Error> {
        self.zip_with(other, |a, b| a | b)
    }

    /// Takes out the members of `other`, in place: nothing is allocated. Refused, the set
    /// unchanged: sets of different `n`.
    pub fn difference_with(&mut self, other: &Self) -> Result<(), Error> {
        self.zip_with(other, |a, b| a & !b)
    }

    /// The number of members in both, counted word by word without building the set. Refused: sets
    /// of different `n`.
    pub fn intersection_count(&self, other: &Self) -> Result<usize, Error> {
        self.same(other)?;
        Ok(self
            .words
            .iter()
            .zip(&other.words)
            .map(|(a, b)| (a & b).count_ones() as usize)
            .sum())
    }

    /// The members, in increasing order.
    pub fn members(&self) -> Members<'_> {
        Members {
            words: &self.words,
            at: 0,
            word: self.words.first().copied().unwrap_or(0),
        }
    }

    /// The words, member `m` the bit `m mod 64` of word `⌊m/64⌋`; the bits past `n` are 0.
    pub fn words(&self) -> &[u64] {
        &self.words
    }

    /// The bytes the set holds: 8 a word, and the struct itself.
    pub fn bytes(&self) -> usize {
        std::mem::size_of::<Self>() + self.words.len() * 8
    }
}

/// The members of a [`Bits`], in increasing order: each word's lowest set bit taken in turn.
#[derive(Clone, Debug)]
pub struct Members<'a> {
    words: &'a [u64],
    at: usize,
    word: u64,
}

impl Iterator for Members<'_> {
    type Item = usize;

    fn next(&mut self) -> Option<usize> {
        while self.word == 0 {
            self.at += 1;
            self.word = *self.words.get(self.at)?;
        }
        let bit = self.word.trailing_zeros() as usize;
        self.word &= self.word - 1;
        Some(self.at * 64 + bit)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::seed::Seed;
    use std::collections::BTreeSet;

    #[test]
    fn sets_meet_join_and_differ_as_sets_do() {
        // Held to BTreeSet over sets of every size around the word boundaries.
        let mut rng = Seed(64).stream("bits");
        for n in [0usize, 1, 2, 63, 64, 65, 127, 128, 129, 200, 1000] {
            for _ in 0..40 {
                let draw = |rng: &mut crate::ground::seed::Stream| -> Vec<usize> {
                    if n == 0 {
                        return vec![];
                    }
                    let k = rng.below(n as u64 + 1).unwrap() as usize;
                    (0..k)
                        .map(|_| rng.below(n as u64).unwrap() as usize)
                        .collect()
                };
                let (xa, xb) = (draw(&mut rng), draw(&mut rng));
                let (a, b) = (
                    Bits::from_members(n, &xa).unwrap(),
                    Bits::from_members(n, &xb).unwrap(),
                );
                let (sa, sb): (BTreeSet<usize>, BTreeSet<usize>) =
                    (xa.iter().copied().collect(), xb.iter().copied().collect());
                let list = |s: &Bits| s.members().collect::<Vec<_>>();
                assert_eq!(list(&a), sa.iter().copied().collect::<Vec<_>>());
                assert_eq!(a.count(), sa.len());
                assert_eq!(a.is_empty(), sa.is_empty());
                assert_eq!(
                    list(&a.intersection(&b).unwrap()),
                    sa.intersection(&sb).copied().collect::<Vec<_>>()
                );
                assert_eq!(
                    list(&a.union(&b).unwrap()),
                    sa.union(&sb).copied().collect::<Vec<_>>()
                );
                assert_eq!(
                    list(&a.difference(&b).unwrap()),
                    sa.difference(&sb).copied().collect::<Vec<_>>()
                );
                assert_eq!(
                    a.intersection_count(&b).unwrap(),
                    sa.intersection(&sb).count()
                );
                let (mut i, mut u, mut d) = (a.clone(), a.clone(), a.clone());
                i.intersect_with(&b).unwrap();
                u.union_with(&b).unwrap();
                d.difference_with(&b).unwrap();
                assert_eq!(i, a.intersection(&b).unwrap());
                assert_eq!(u, a.union(&b).unwrap());
                assert_eq!(d, a.difference(&b).unwrap());
                assert_eq!(Bits::from_words(n, a.words()).unwrap(), a);
                for m in 0..n + 2 {
                    assert_eq!(a.contains(m), sa.contains(&m));
                }
            }
            let full = Bits::full(n).unwrap();
            assert_eq!(full.count(), n);
            assert_eq!(
                full.members().collect::<Vec<_>>(),
                (0..n).collect::<Vec<_>>()
            );
            assert_eq!(full.words().len(), n.div_ceil(64));
            assert_eq!(
                full.bytes(),
                std::mem::size_of::<Bits>() + 8 * n.div_ceil(64)
            );
        }
    }

    #[test]
    fn insert_remove_and_refusals() {
        let mut s = Bits::new(70).unwrap();
        assert_eq!(s.capacity(), 70);
        assert!(s.insert(69).unwrap());
        assert!(!s.insert(69).unwrap());
        assert!(s.insert(0).unwrap());
        assert_eq!(s.members().collect::<Vec<_>>(), vec![0, 69]);
        assert!(s.remove(69));
        assert!(!s.remove(69));
        assert_eq!(s.members().collect::<Vec<_>>(), vec![0]);
        assert!(!s.remove(70));
        assert!(!s.contains(1000));
        assert!(matches!(s.insert(70), Err(Error::OutsideDomain { .. })));
        let other = Bits::new(71).unwrap();
        assert!(matches!(
            s.intersection(&other),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(s.union(&other), Err(Error::OutsideDomain { .. })));
        assert!(matches!(
            s.difference(&other),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            s.intersection_count(&other),
            Err(Error::OutsideDomain { .. })
        ));
        let before = s.clone();
        assert!(s.intersect_with(&other).is_err());
        assert!(s.union_with(&other).is_err());
        assert!(s.difference_with(&other).is_err());
        assert_eq!(s, before);
        assert!(matches!(
            Bits::new(MAX_MEMBERS + 1),
            Err(Error::OutsideDomain { .. })
        ));
        // A bit past n, or the wrong number of words, is not a set of n members.
        assert!(matches!(
            Bits::from_words(70, &[0, 1 << 6]),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            Bits::from_words(70, &[0]),
            Err(Error::OutsideDomain { .. })
        ));
        assert_eq!(Bits::from_words(70, &[1, 1 << 5]).unwrap().count(), 2);
        // The empty set of no members.
        let none = Bits::full(0).unwrap();
        assert_eq!((none.count(), none.members().next()), (0, None));
    }
}
