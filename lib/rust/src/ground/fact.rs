//! `fact`: a set of typed statements over numbers, and two such sets joined.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - FACT-STORE a set of typed statements over numbers, each with its source and sureness: one order, one digest: [`Store`], [`Fact`], [`Value`], [`MAX_FACTS`], implemented
//! - FACT-MERGE two sets of statements joined, nothing overwritten: agreements and clashes with both witnesses: [`merge`], [`Store::count`], [`Store::findings`], [`Finding`], [`Found`], [`MAX_PAGE`], [`findings_bytes`], [`findings_digest`], [`verify`], [`verify_merge`], implemented
//!
//! **A statement is six parts**, each a number: a subject, a relation, a value, whether it is
//! denied, a source and a sureness. The subject, the relation and the source are numbers of names
//! in a [`Names`] table handed in; the value is such a number or a whole number; the sureness is
//! an exact fraction from 0 to 1. Two statements that differ in any part, the sureness included,
//! are two statements. Nothing here knows a word or a language: the store holds numbers.
//!
//! **A [`Store`] is a set.** It keeps its statements in one order, the canonical order, so the
//! same statements give the same bytes and the same digest in whatever order they arrived. A
//! store only grows: nothing is removed and nothing is replaced.
//!
//! **[`merge`] is the union**, of the statements and of the relations allowed one value a
//! subject. It is commutative, associative and idempotent, and it overwrites nothing: where two
//! holders disagree, both statements stand, and the disagreement is a [`Finding`] that names both
//! witnesses. There are three kinds ([`Found`]): two sources that say the same, a statement
//! beside its denial, and two values where the relation allows one. [`verify_merge`] and
//! [`verify`] check a merged store and a list of findings from the stores alone: neither calls
//! what made them.

use crate::ground::num::Rational;
use crate::ground::scan::Names;
use crate::ground::text::{hex, sha256};
use crate::Error;
use std::cmp::Ordering;

/// The most statements a store may hold, 4,194,304 (2^22). A limit above it is refused.
pub const MAX_FACTS: u32 = 1 << 22;

/// The most findings one call of [`Store::findings`] gives, 65,536 (2^16). A page above it is
/// refused.
pub const MAX_PAGE: u32 = 1 << 16;

/// The bytes one statement is written on.
const WIDTH: usize = 88;

const OP_FACT: &str = "a statement";
const OP_STORE: &str = "a store of statements";
const OP_READ: &str = "a store of statements read from bytes";
const OP_MERGE: &str = "a merge of statements";

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

/// A head line: the text, then the fewest spaces that make the line and its line feed fill a
/// multiple of 8 bytes, then the line feed.
fn head(mut line: String) -> String {
    while !(line.len() + 1).is_multiple_of(8) {
        line.push(' ');
    }
    line.push('\n');
    line
}

/// A decimal number with no leading zero, as a head line writes it.
fn number(word: &str) -> Option<usize> {
    if word.is_empty()
        || !word.bytes().all(|b| b.is_ascii_digit())
        || (word.len() > 1 && word.starts_with('0'))
    {
        return None;
    }
    word.parse().ok()
}

/// The `u64` written little-endian at `at`, or 0 where the bytes end before it.
fn le(bytes: &[u8], at: usize) -> u64 {
    bytes
        .get(at..)
        .and_then(|rest| rest.first_chunk::<8>())
        .map_or(0, |chunk| u64::from_le_bytes(*chunk))
}

/// The `i128` written little-endian, two's complement, at `at`, or 0 where the bytes end before it.
fn wide(bytes: &[u8], at: usize) -> i128 {
    bytes
        .get(at..)
        .and_then(|rest| rest.first_chunk::<16>())
        .map_or(0, |chunk| i128::from_le_bytes(*chunk))
}

/// What a statement says of its subject: the number of a name, or a whole number.
///
/// A name and a whole number are never the same value, whatever their numbers. In the canonical
/// order a name comes before a whole number.
///
/// # Example
///
/// ```
/// use fastwsp::ground::fact::Value;
/// assert_ne!(Value::Name(3), Value::Whole(3));
/// assert_eq!(Value::Whole(i128::MIN), Value::Whole(i128::MIN));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Value {
    /// The number of a name in the table.
    Name(u32),
    /// A whole number.
    Whole(i128),
}

impl Value {
    /// The kind as the bytes write it (0 a name, 1 a whole number), and the number.
    fn written(self) -> (u8, i128) {
        match self {
            Self::Name(n) => (0, i128::from(n)),
            Self::Whole(w) => (1, w),
        }
    }
}

/// One statement: a subject, a relation, a value, whether it is denied, a source and a sureness.
///
/// A statement is ordered by its parts in that order, each as a number: a name before a whole
/// number, not denied before denied, and the sureness last, by its numerator and then its
/// denominator in lowest terms. That last is an order of one form, not of size: 1/2 comes
/// before 1/3.
///
/// # Example
///
/// ```
/// use fastwsp::ground::fact::{Fact, Value};
/// use fastwsp::ground::num::Rational;
/// let half = Fact::new(0, 1, Value::Name(2), false, 3, Rational::new(1, 2)?)?;
/// let third = Fact::new(0, 1, Value::Name(2), false, 3, Rational::new(1, 3)?)?;
/// assert!(half < third);
/// assert!(Fact::new(0, 1, Value::Name(2), false, 3, Rational::new(3, 2)?).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Fact {
    subject: u32,
    relation: u32,
    value: Value,
    denied: bool,
    source: u32,
    sureness: Rational,
}

impl Fact {
    /// The statement of these parts. Refused with `OutsideDomain`: a sureness below 0 or above 1.
    /// Whether the numbers are those of names is asked by the store it is put into.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Value};
    /// use fastwsp::ground::num::Rational;
    /// let fact = Fact::new(0, 1, Value::Whole(-7), true, 3, Rational::new(3, 4)?)?;
    /// assert_eq!((fact.subject(), fact.relation(), fact.source()), (0, 1, 3));
    /// assert!(Fact::new(0, 1, Value::Whole(-7), true, 3, Rational::new(-1, 2)?).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(
        subject: u32,
        relation: u32,
        value: Value,
        denied: bool,
        source: u32,
        sureness: Rational,
    ) -> Result<Fact, Error> {
        if sureness.numerator() < 0 || sureness.numerator() > sureness.denominator() {
            return Err(refuse(
                OP_FACT,
                format!("a sureness is from 0 to 1, and this one is {sureness}"),
            ));
        }
        Ok(Fact {
            subject,
            relation,
            value,
            denied,
            source,
            sureness,
        })
    }

    /// The number of the name the statement is about.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Value};
    /// use fastwsp::ground::num::Rational;
    /// assert_eq!(Fact::new(5, 1, Value::Whole(0), false, 3, Rational::ONE)?.subject(), 5);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn subject(&self) -> u32 {
        self.subject
    }

    /// The number of the name of the relation.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Value};
    /// use fastwsp::ground::num::Rational;
    /// assert_eq!(Fact::new(5, 1, Value::Whole(0), false, 3, Rational::ONE)?.relation(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn relation(&self) -> u32 {
        self.relation
    }

    /// What is said of the subject.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Value};
    /// use fastwsp::ground::num::Rational;
    /// let fact = Fact::new(5, 1, Value::Whole(i128::MAX), false, 3, Rational::ONE)?;
    /// assert_eq!(fact.value(), Value::Whole(i128::MAX));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn value(&self) -> Value {
        self.value
    }

    /// Whether the statement is a denial: "not (subject relation value)".
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Value};
    /// use fastwsp::ground::num::Rational;
    /// assert!(Fact::new(5, 1, Value::Whole(0), true, 3, Rational::ONE)?.denied());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn denied(&self) -> bool {
        self.denied
    }

    /// The number of the name of who says it.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Value};
    /// use fastwsp::ground::num::Rational;
    /// assert_eq!(Fact::new(5, 1, Value::Whole(0), false, 3, Rational::ONE)?.source(), 3);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn source(&self) -> u32 {
        self.source
    }

    /// How sure the source is, from 0 to 1. It is carried, and never compared by size here.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Value};
    /// use fastwsp::ground::num::Rational;
    /// let fact = Fact::new(5, 1, Value::Whole(0), false, 3, Rational::new(6, 8)?)?;
    /// assert_eq!(fact.sureness(), Rational::new(3, 4)?);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn sureness(&self) -> Rational {
        self.sureness
    }

    /// The 88 bytes of the statement, added to `out`.
    fn write(&self, out: &mut Vec<u8>) {
        let (kind, value) = self.value.written();
        out.extend_from_slice(&u64::from(self.subject).to_le_bytes());
        out.extend_from_slice(&u64::from(self.relation).to_le_bytes());
        out.extend_from_slice(&u64::from(kind).to_le_bytes());
        out.extend_from_slice(&value.to_le_bytes());
        out.extend_from_slice(&u64::from(self.denied).to_le_bytes());
        out.extend_from_slice(&u64::from(self.source).to_le_bytes());
        out.extend_from_slice(&self.sureness.numerator().to_le_bytes());
        out.extend_from_slice(&self.sureness.denominator().to_le_bytes());
    }

    /// The statement 88 bytes write over a table of `count` names, or why they write none.
    fn read(chunk: &[u8], count: u32) -> Result<Fact, String> {
        let name = |at: usize, what: &str| {
            u32::try_from(le(chunk, at))
                .ok()
                .filter(|&n| n < count)
                .ok_or_else(|| format!("a {what} is not the number of a name"))
        };
        let (subject, relation, source) = (
            name(0, "subject")?,
            name(8, "relation")?,
            name(48, "source")?,
        );
        let value = match (le(chunk, 16), wide(chunk, 24)) {
            (0, n) => u32::try_from(n)
                .ok()
                .filter(|&n| n < count)
                .map(Value::Name)
                .ok_or("a value is not the number of a name")?,
            (1, w) => Value::Whole(w),
            _ => return Err("a kind of value is neither 0 nor 1".into()),
        };
        let denied = match le(chunk, 40) {
            0 => false,
            1 => true,
            _ => return Err("a denial is neither 0 nor 1".into()),
        };
        let (num, den) = (wide(chunk, 56), wide(chunk, 72));
        if den <= 0 || num < 0 || num > den {
            return Err("a sureness is not from 0 to 1".into());
        }
        let sureness = Rational::new(num, den).map_err(|e| e.to_string())?;
        if (sureness.numerator(), sureness.denominator()) != (num, den) {
            return Err("a sureness is not in lowest terms".into());
        }
        Fact::new(subject, relation, value, denied, source, sureness).map_err(|e| e.to_string())
    }
}

impl Ord for Fact {
    fn cmp(&self, other: &Self) -> Ordering {
        self.subject
            .cmp(&other.subject)
            .then_with(|| self.relation.cmp(&other.relation))
            .then_with(|| self.value.written().cmp(&other.value.written()))
            .then_with(|| self.denied.cmp(&other.denied))
            .then_with(|| self.source.cmp(&other.source))
            .then_with(|| self.sureness.numerator().cmp(&other.sureness.numerator()))
            .then_with(|| {
                self.sureness
                    .denominator()
                    .cmp(&other.sureness.denominator())
            })
    }
}

impl PartialOrd for Fact {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// What two statements of one store are found to be to each other.
///
/// # Example
///
/// ```
/// use fastwsp::ground::fact::Found;
/// assert_ne!(Found::Denied, Found::TwoValues);
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Found {
    /// The same subject, relation, value and denial, from two sources.
    Agrees,
    /// The same subject, relation and value, one denied and one not.
    Denied,
    /// A relation allowed one value a subject, the same subject, neither denied, two values.
    TwoValues,
}

impl Found {
    fn written(self) -> u64 {
        match self {
            Self::Agrees => 0,
            Self::Denied => 1,
            Self::TwoValues => 2,
        }
    }
}

/// Two statements of one store and what they are to each other: both witnesses, whole.
///
/// # Example
///
/// ```
/// use fastwsp::ground::fact::{Fact, Finding, Found, Value};
/// use fastwsp::ground::num::Rational;
/// let said = Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?;
/// let denied = Fact::new(0, 1, Value::Name(2), true, 2, Rational::new(3, 4)?)?;
/// let finding = Finding::new(Found::Denied, said, denied);
/// assert_eq!((finding.first(), finding.second()), (said, denied));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Finding {
    found: Found,
    first: Fact,
    second: Fact,
}

impl Finding {
    /// A finding of these parts. Nothing is asked of them here: [`verify`] is what says whether
    /// a list of findings is true of a store.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Finding, Found, Value};
    /// use fastwsp::ground::num::Rational;
    /// let a = Fact::new(0, 1, Value::Name(2), false, 2, Rational::ONE)?;
    /// let b = Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?;
    /// assert_eq!(Finding::new(Found::Agrees, a, b).found(), Found::Agrees);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(found: Found, first: Fact, second: Fact) -> Finding {
        Finding {
            found,
            first,
            second,
        }
    }

    /// The kind of the finding.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Finding, Found, Value};
    /// use fastwsp::ground::num::Rational;
    /// let a = Fact::new(0, 1, Value::Whole(1), false, 2, Rational::ONE)?;
    /// let b = Fact::new(0, 1, Value::Whole(2), false, 2, Rational::ONE)?;
    /// assert_eq!(Finding::new(Found::TwoValues, a, b).found(), Found::TwoValues);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn found(&self) -> Found {
        self.found
    }

    /// The witness that comes first in the canonical order.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Finding, Found, Value};
    /// use fastwsp::ground::num::Rational;
    /// let a = Fact::new(0, 1, Value::Whole(1), false, 2, Rational::ONE)?;
    /// let b = Fact::new(0, 1, Value::Whole(2), false, 2, Rational::ONE)?;
    /// assert_eq!(Finding::new(Found::TwoValues, a, b).first(), a);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn first(&self) -> Fact {
        self.first
    }

    /// The witness that comes second.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Finding, Found, Value};
    /// use fastwsp::ground::num::Rational;
    /// let a = Fact::new(0, 1, Value::Whole(1), false, 2, Rational::ONE)?;
    /// let b = Fact::new(0, 1, Value::Whole(2), false, 2, Rational::ONE)?;
    /// assert_eq!(Finding::new(Found::TwoValues, a, b).second(), b);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn second(&self) -> Fact {
        self.second
    }
}

/// A set of statements over one table of names, in one order.
///
/// The store holds the digest of the table and how many names it has, never the names. Its value
/// is the table, the relations allowed one value a subject, and the statements: two stores of
/// the same value are equal and have the same bytes, whatever their limits and in whatever order
/// their statements arrived. It holds 80 bytes a statement, in a list that grows by doubling: at
/// most `160·len + 4·singles + 96` bytes.
///
/// # Example
///
/// ```
/// use fastwsp::ground::fact::{Fact, Store, Value};
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::scan::Names;
/// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
/// let said = Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?;
/// let other = Fact::new(0, 1, Value::Name(3), false, 3, Rational::new(1, 2)?)?;
/// let (mut one, mut two) = (Store::new(&names, &[1], 10)?, Store::new(&names, &[1], 99)?);
/// one.insert(said)?;
/// one.insert(other)?;
/// two.insert(other)?;
/// two.insert(said)?;
/// assert_eq!(one, two);
/// assert_eq!(one.digest(), two.digest());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct Store {
    /// The SHA-256 of the table's bytes.
    names: [u8; 32],
    /// How many names the table holds.
    count: u32,
    /// The relations allowed one value a subject, strictly increasing.
    single: Vec<u32>,
    /// The statements, strictly increasing.
    facts: Vec<Fact>,
    limit: u32,
}

impl PartialEq for Store {
    fn eq(&self, other: &Self) -> bool {
        self.names == other.names
            && self.count == other.count
            && self.single == other.single
            && self.facts == other.facts
    }
}

impl Eq for Store {}

impl Store {
    /// The store of no statements over `names`, holding at most `limit` statements, with the
    /// relations of `single` allowed one value a subject (in any order, repeats accepted).
    /// Refused with `OutsideDomain`: a `limit` above [`MAX_FACTS`], which is 4,194,304, and a
    /// relation of `single` that is not the number of a name.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Store, MAX_FACTS};
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// let store = Store::new(&names, &[3, 1, 3], MAX_FACTS)?;
    /// assert_eq!((store.len(), store.single()), (0, vec![1, 3]));
    /// assert!(Store::new(&names, &[4], 10).is_err());
    /// assert!(Store::new(&names, &[], MAX_FACTS + 1).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(names: &Names, single: &[u32], limit: u32) -> Result<Store, Error> {
        Store::over(names, single, limit, OP_STORE)
    }

    fn over(
        names: &Names,
        single: &[u32],
        limit: u32,
        operation: &'static str,
    ) -> Result<Store, Error> {
        if limit > MAX_FACTS {
            return Err(refuse(
                operation,
                format!("a limit of {limit} statements is above {MAX_FACTS}"),
            ));
        }
        let count = u32::try_from(names.len()).unwrap_or(u32::MAX);
        if let Some(relation) = single.iter().find(|&&r| r >= count) {
            return Err(refuse(
                operation,
                format!("the relation {relation} is not the number of one of the {count} names"),
            ));
        }
        let mut single = single.to_vec();
        single.sort_unstable();
        single.dedup();
        single.shrink_to_fit();
        Ok(Store {
            names: sha256(&names.bytes()),
            count,
            single,
            facts: Vec::new(),
            limit,
        })
    }

    /// Puts a statement into the set: `true` if it is new, `false` if the store already held
    /// it. It costs a binary search and, for a new statement, a shift of at most `len`
    /// statements. Refused with `OutsideDomain`, the store unchanged: a subject, a relation, a
    /// source or a name value that is not the number of a name, and a new statement when the
    /// store is at its limit.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Store, Value};
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// let mut store = Store::new(&names, &[], 1)?;
    /// let fact = Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?;
    /// assert!(store.insert(fact)?);
    /// assert!(!store.insert(fact)?);
    /// assert!(store.insert(Fact::new(0, 1, Value::Whole(4), false, 3, Rational::ONE)?).is_err());
    /// assert!(store.insert(Fact::new(4, 1, Value::Name(2), false, 3, Rational::ONE)?).is_err());
    /// assert_eq!(store.len(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn insert(&mut self, fact: Fact) -> Result<bool, Error> {
        let named = [
            ("subject", Some(fact.subject)),
            ("relation", Some(fact.relation)),
            ("source", Some(fact.source)),
            (
                "value",
                match fact.value {
                    Value::Name(n) => Some(n),
                    Value::Whole(_) => None,
                },
            ),
        ];
        for (what, n) in named {
            if let Some(n) = n.filter(|&n| n >= self.count) {
                return Err(refuse(
                    OP_STORE,
                    format!(
                        "the {what} {n} is not the number of one of the {} names",
                        self.count
                    ),
                ));
            }
        }
        match self.facts.binary_search(&fact) {
            Ok(_) => Ok(false),
            Err(_) if self.facts.len() >= self.limit as usize => Err(refuse(
                OP_STORE,
                format!("the store is at its limit of {} statements", self.limit),
            )),
            Err(at) => {
                // The first statement takes room for one; after it the list grows by doubling.
                if self.facts.capacity() == 0 {
                    self.facts.reserve_exact(1);
                }
                self.facts.insert(at, fact);
                Ok(true)
            }
        }
    }

    /// How many statements the store holds.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::Store;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// assert_eq!(Store::new(&names, &[], 10)?.len(), 0);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn len(&self) -> usize {
        self.facts.len()
    }

    /// Whether the store holds no statement.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::Store;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// assert!(Store::new(&names, &[], 10)?.is_empty());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn is_empty(&self) -> bool {
        self.facts.is_empty()
    }

    /// The statement at `index` of the canonical order, or `None` past the last.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Store, Value};
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// let mut store = Store::new(&names, &[], 10)?;
    /// let late = Fact::new(2, 0, Value::Whole(0), false, 0, Rational::ONE)?;
    /// let early = Fact::new(1, 0, Value::Whole(0), false, 0, Rational::ONE)?;
    /// store.insert(late)?;
    /// store.insert(early)?;
    /// assert_eq!((store.get(0), store.get(1)), (Some(early), Some(late)));
    /// assert_eq!(store.get(usize::MAX), None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn get(&self, index: usize) -> Option<Fact> {
        self.facts.get(index).copied()
    }

    /// Whether the store holds this statement, every part equal.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Store, Value};
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// let mut store = Store::new(&names, &[], 10)?;
    /// let sure = Fact::new(1, 0, Value::Whole(0), false, 0, Rational::ONE)?;
    /// let less = Fact::new(1, 0, Value::Whole(0), false, 0, Rational::new(1, 2)?)?;
    /// store.insert(sure)?;
    /// assert!(store.contains(&sure) && !store.contains(&less));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn contains(&self, fact: &Fact) -> bool {
        self.facts.binary_search(fact).is_ok()
    }

    /// Where the statements of a subject stand in the canonical order, or those of a subject
    /// and a relation: the first index and the one past the last. Where there is none the two
    /// are equal.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Store, Value};
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// let mut store = Store::new(&names, &[], 10)?;
    /// for (subject, relation) in [(0, 0), (0, 1), (0, 1), (2, 0)] {
    ///     let value = Value::Whole(store.len() as i128);
    ///     store.insert(Fact::new(subject, relation, value, false, 0, Rational::ONE)?)?;
    /// }
    /// assert_eq!(store.range(0, None), (0, 3));
    /// assert_eq!(store.range(0, Some(1)), (1, 3));
    /// assert_eq!(store.range(1, None), (3, 3));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn range(&self, subject: u32, relation: Option<u32>) -> (usize, usize) {
        let key = |f: &Fact| (f.subject, relation.map_or(0, |_| f.relation));
        let want = (subject, relation.unwrap_or(0));
        (
            self.facts.partition_point(|f| key(f) < want),
            self.facts.partition_point(|f| key(f) <= want),
        )
    }

    /// The relations allowed one value a subject, increasing, each once.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::Store;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// assert_eq!(Store::new(&names, &[2, 0, 2], 10)?.single(), vec![0, 2]);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn single(&self) -> Vec<u32> {
        self.single.clone()
    }

    /// How many names the store's table holds.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::Store;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// assert_eq!(Store::new(&names, &[], 10)?.names_count(), 4);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn names_count(&self) -> u32 {
        self.count
    }

    /// The digest of the store's table of names, in lower-case hex.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::Store;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// assert_eq!(Store::new(&names, &[], 10)?.names_digest(), names.digest());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn names_digest(&self) -> String {
        hex(&self.names)
    }

    /// The most statements the store may hold. It is no part of the store's value.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::Store;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// assert_eq!(Store::new(&names, &[], 10)?.limit(), 10);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn limit(&self) -> u32 {
        self.limit
    }

    /// The store as bytes: a head line `facts <statements> <singles>`, filled with spaces to a
    /// multiple of 8 bytes; the 32 bytes of the table's SHA-256; the number of names; each
    /// single relation; then 88 bytes a statement, in the canonical order. Every number is
    /// little-endian: 8 bytes, or 16 for a value and for the two parts of a sureness.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::Store;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// let bytes = Store::new(&names, &[], 10)?.bytes();
    /// assert_eq!(bytes.len(), 56);
    /// assert!(bytes.starts_with(b"facts 0 0      \n"));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let line = head(format!("facts {} {}", self.facts.len(), self.single.len()));
        let mut out =
            Vec::with_capacity(line.len() + 40 + 8 * self.single.len() + WIDTH * self.facts.len());
        out.extend_from_slice(line.as_bytes());
        out.extend_from_slice(&self.names);
        out.extend_from_slice(&u64::from(self.count).to_le_bytes());
        for &relation in &self.single {
            out.extend_from_slice(&u64::from(relation).to_le_bytes());
        }
        for fact in &self.facts {
            fact.write(&mut out);
        }
        out
    }

    /// The SHA-256 of the bytes, in lower-case hex.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::Store;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// assert_eq!(
    ///     Store::new(&names, &[], 10)?.digest(),
    ///     "87838414c1823c68219d8c9486fe4f3479288ac5464fa12fe54c653b7a29200b"
    /// );
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// The store whose bytes these are, over `names`, holding at most `limit` statements.
    /// Refused with `OutsideDomain`: a `limit` above [`MAX_FACTS`], more statements than `limit`
    /// (known from the head line, before anything is made), a table that is not `names`, and any
    /// bytes that [`Store::bytes`] would not write: a head line that is not exactly as written, a
    /// length that is not the head's, singles or statements out of order or given twice, a
    /// number that is not the number of a name, a kind or a denial that is neither 0 nor 1, and a
    /// sureness that is not from 0 to 1 in lowest terms.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Store, Value};
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// let mut store = Store::new(&names, &[1], 10)?;
    /// store.insert(Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?)?;
    /// assert_eq!(Store::read(&store.bytes(), &names, 1)?, store);
    /// assert!(Store::read(&store.bytes(), &names, 0).is_err());
    /// assert!(Store::read(b"facts 0 0\n", &names, 10).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(bytes: &[u8], names: &Names, limit: u32) -> Result<Store, Error> {
        let no = |reason: &str| refuse(OP_READ, reason);
        let mut store = Store::over(names, &[], limit, OP_READ)?;
        let end = bytes
            .iter()
            .position(|&b| b == b'\n')
            .ok_or_else(|| no("there is no head line"))?;
        let line =
            std::str::from_utf8(&bytes[..end]).map_err(|_| no("the head line is not text"))?;
        let mut words = line.trim_end_matches(' ').split(' ');
        let (n, j) = match (words.next(), words.next(), words.next(), words.next()) {
            (Some("facts"), Some(n), Some(j), None) => number(n)
                .zip(number(j))
                .ok_or_else(|| no("the head line's counts are not numbers as written"))?,
            _ => return Err(no("the head line is not `facts <statements> <singles>`")),
        };
        let written = head(format!("facts {n} {j}"));
        if bytes.get(..written.len()) != Some(written.as_bytes()) {
            return Err(no("the head line is not filled as written"));
        }
        if n > limit as usize {
            return Err(refuse(
                OP_READ,
                format!("{n} statements are above the limit of {limit}"),
            ));
        }
        let singles = written.len() + 40;
        let facts = j.checked_mul(8).and_then(|w| w.checked_add(singles));
        let whole = facts.and_then(|f| f.checked_add(WIDTH * n));
        let (Some(facts), true) = (facts, whole == Some(bytes.len())) else {
            return Err(no("the length is not the one the head line gives"));
        };
        if bytes[written.len()..written.len() + 32] != store.names
            || le(bytes, written.len() + 32) != u64::from(store.count)
        {
            return Err(no("the bytes are over another table of names"));
        }
        store.single.reserve_exact(j);
        for at in 0..j {
            let relation = u32::try_from(le(bytes, singles + 8 * at))
                .ok()
                .filter(|&r| r < store.count)
                .ok_or_else(|| no("a single relation is not the number of a name"))?;
            if store.single.last().is_some_and(|&last| last >= relation) {
                return Err(no("the single relations are not strictly increasing"));
            }
            store.single.push(relation);
        }
        store.facts.reserve_exact(n);
        for chunk in bytes[facts..].as_chunks::<WIDTH>().0 {
            let fact = Fact::read(chunk, store.count).map_err(|reason| refuse(OP_READ, reason))?;
            if store.facts.last().is_some_and(|last| *last >= fact) {
                return Err(no("the statements are not strictly increasing"));
            }
            store.facts.push(fact);
        }
        Ok(store)
    }

    /// How many findings of a kind the set holds: every pair of its statements that is such a
    /// pair, each once. It is one walk of the store.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Found, Store, Value};
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// let mut store = Store::new(&names, &[1], 10)?;
    /// store.insert(Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?)?;
    /// store.insert(Fact::new(0, 1, Value::Name(3), false, 3, Rational::new(1, 2)?)?)?;
    /// store.insert(Fact::new(0, 1, Value::Name(2), true, 2, Rational::new(3, 4)?)?)?;
    /// store.insert(Fact::new(0, 1, Value::Name(2), false, 2, Rational::ONE)?)?;
    /// assert_eq!(store.count(Found::Agrees), 1);
    /// assert_eq!(store.count(Found::Denied), 2);
    /// assert_eq!(store.count(Found::TwoValues), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn count(&self, found: Found) -> u64 {
        let mut total = 0;
        firsts(self, found, |_, _, _, seconds| {
            total += seconds;
            true
        });
        total
    }

    /// The findings of a kind numbered `skip` to `skip + most − 1`, in increasing order of the
    /// first witness and then the second: fewer at the end of the list, none past it. Refused
    /// with `OutsideDomain`: a `most` above [`MAX_PAGE`], which is 65,536. The list holds at most
    /// 176 bytes a finding given. It costs one walk of the store to count, and then, for each
    /// first witness on the page, at most a walk of the rest of its subject and relation.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::fact::{Fact, Finding, Found, Store, Value, MAX_PAGE};
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::ground::scan::Names;
    /// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
    /// let mut store = Store::new(&names, &[], 10)?;
    /// let said = Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?;
    /// let denied = Fact::new(0, 1, Value::Name(2), true, 2, Rational::new(3, 4)?)?;
    /// store.insert(denied)?;
    /// store.insert(said)?;
    /// let page = store.findings(Found::Denied, 0, 10)?;
    /// assert_eq!(page, vec![Finding::new(Found::Denied, said, denied)]);
    /// assert!(store.findings(Found::Denied, 1, 10)?.is_empty());
    /// assert!(store.findings(Found::Denied, 0, MAX_PAGE + 1).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn findings(&self, found: Found, skip: u64, most: u32) -> Result<Vec<Finding>, Error> {
        if most > MAX_PAGE {
            return Err(refuse(
                OP_STORE,
                format!("a page of {most} findings is above {MAX_PAGE}"),
            ));
        }
        let total = self.count(found);
        if most == 0 || skip >= total {
            return Ok(Vec::new());
        }
        let want = usize::try_from(u64::from(most).min(total - skip)).unwrap_or(usize::MAX);
        let mut page = Vec::with_capacity(want);
        let mut skip = skip;
        firsts(self, found, |first, from, to, seconds| {
            if skip >= seconds {
                skip -= seconds;
                return true;
            }
            for second in from..to {
                if found == Found::TwoValues && self.facts[second].denied {
                    continue;
                }
                if skip > 0 {
                    skip -= 1;
                    continue;
                }
                page.push(Finding::new(found, self.facts[first], self.facts[second]));
                if page.len() == want {
                    return false;
                }
            }
            true
        });
        Ok(page)
    }
}

/// Every statement that is the first witness of a finding of this kind, in the canonical
/// order, with where its second witnesses stand (`from..to`) and how many they are. For two
/// values the seconds are the statements of that stretch that are not denied. `each` says
/// whether to go on.
fn firsts(store: &Store, found: Found, mut each: impl FnMut(usize, usize, usize, u64) -> bool) {
    let f = &store.facts;
    let mut start = 0;
    while start < f.len() {
        // The stretch of one subject and one relation: every finding lies inside one.
        let same = |x: &Fact| (x.subject, x.relation) == (f[start].subject, f[start].relation);
        let end = start + f[start..].partition_point(same);
        let single = store.single.binary_search(&f[start].relation).is_ok();
        let mut open = f[start..end].iter().filter(|x| !x.denied).count() as u64;
        let mut from = start;
        while from < end {
            // One value: those that say it, then those that deny it.
            let to = from + f[from..end].partition_point(|x| x.value == f[from].value);
            let mid = from + f[from..to].partition_point(|x| !x.denied);
            open -= (mid - from) as u64;
            match found {
                Found::Denied if mid < to => {
                    for first in from..mid {
                        if !each(first, mid, to, (to - mid) as u64) {
                            return;
                        }
                    }
                }
                Found::TwoValues if single && open > 0 => {
                    for first in from..mid {
                        if !each(first, to, end, open) {
                            return;
                        }
                    }
                }
                Found::Agrees => {
                    for (low, high) in [(from, mid), (mid, to)] {
                        let mut run = low;
                        while run < high {
                            let next =
                                run + f[run..high].partition_point(|x| x.source == f[run].source);
                            for first in run..next {
                                if next < high && !each(first, next, high, (high - next) as u64) {
                                    return;
                                }
                            }
                            run = next;
                        }
                    }
                }
                _ => {}
            }
            from = to;
        }
        start = end;
    }
}

/// The two lists as one, each element once, in order.
fn union<T: Ord + Copy>(a: &[T], b: &[T], room: usize) -> Vec<T> {
    let mut out = Vec::with_capacity(room);
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        let order = a[i].cmp(&b[j]);
        out.push(if order == Ordering::Greater {
            b[j]
        } else {
            a[i]
        });
        i += usize::from(order != Ordering::Greater);
        j += usize::from(order != Ordering::Less);
    }
    out.extend_from_slice(&a[i..]);
    out.extend_from_slice(&b[j..]);
    out
}

/// The union of two stores over the same table of names: every statement of either, each once
/// and every part unchanged; the single relations of either; the larger of the two limits.
///
/// Merging is commutative, associative and idempotent, and nothing is overwritten: where the
/// two disagree both statements stand, and [`Store::findings`] names each disagreement with both
/// witnesses. Every finding of either store is a finding of the merge. It walks both twice: once
/// to count the union, once to make it, at 80 bytes a statement.
/// Refused with `OutsideDomain`: two stores over different tables, and a union that holds more
/// statements than the larger limit (counted before anything is made).
///
/// # Example
///
/// ```
/// use fastwsp::ground::fact::{merge, Fact, Found, Store, Value};
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::scan::Names;
/// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
/// let (mut a, mut b) = (Store::new(&names, &[1], 10)?, Store::new(&names, &[], 10)?);
/// a.insert(Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?)?;
/// b.insert(Fact::new(0, 1, Value::Name(2), true, 2, Rational::new(3, 4)?)?)?;
/// let both = merge(&a, &b)?;
/// assert_eq!(both.digest(), merge(&b, &a)?.digest());
/// assert_eq!((both.len(), both.single()), (2, vec![1]));
/// assert_eq!((a.count(Found::Denied), both.count(Found::Denied)), (0, 1));
/// assert_eq!(merge(&a, &a)?, a);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn merge(a: &Store, b: &Store) -> Result<Store, Error> {
    if a.names != b.names || a.count != b.count {
        return Err(refuse(
            OP_MERGE,
            "the two stores are over different tables of names",
        ));
    }
    let limit = a.limit.max(b.limit);
    let (mut i, mut j, mut size) = (0, 0, 0usize);
    while i < a.facts.len() && j < b.facts.len() {
        let order = a.facts[i].cmp(&b.facts[j]);
        i += usize::from(order != Ordering::Greater);
        j += usize::from(order != Ordering::Less);
        size += 1;
    }
    size += (a.facts.len() - i) + (b.facts.len() - j);
    if size > limit as usize {
        return Err(refuse(
            OP_MERGE,
            format!("the union holds {size} statements, above the larger limit of {limit}"),
        ));
    }
    let mut single = union(&a.single, &b.single, a.single.len() + b.single.len());
    single.shrink_to_fit();
    Ok(Store {
        names: a.names,
        count: a.count,
        single,
        facts: union(&a.facts, &b.facts, size),
        limit,
    })
}

/// A list of findings as bytes: a head line `findings <count>`, filled with spaces to a multiple
/// of 8 bytes, then 184 bytes a finding: its kind on 8 bytes (0 agrees, 1 denied, 2 two values)
/// and its two witnesses, 88 bytes each, as [`Store::bytes`] writes a statement.
///
/// # Example
///
/// ```
/// use fastwsp::ground::fact::{findings_bytes, Fact, Finding, Found, Value};
/// use fastwsp::ground::num::Rational;
/// let said = Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?;
/// let denied = Fact::new(0, 1, Value::Name(2), true, 2, Rational::new(3, 4)?)?;
/// let bytes = findings_bytes(&[Finding::new(Found::Denied, said, denied)]);
/// assert_eq!(bytes.len(), 16 + 184);
/// assert!(bytes.starts_with(b"findings 1     \n"));
/// assert_eq!(findings_bytes(&[]), b"findings 0     \n");
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn findings_bytes(findings: &[Finding]) -> Vec<u8> {
    let line = head(format!("findings {}", findings.len()));
    let mut out = Vec::with_capacity(line.len() + (8 + 2 * WIDTH) * findings.len());
    out.extend_from_slice(line.as_bytes());
    for finding in findings {
        out.extend_from_slice(&finding.found.written().to_le_bytes());
        finding.first.write(&mut out);
        finding.second.write(&mut out);
    }
    out
}

/// The SHA-256 of [`findings_bytes`], in lower-case hex.
///
/// # Example
///
/// ```
/// use fastwsp::ground::fact::{findings_digest, Fact, Finding, Found, Value};
/// use fastwsp::ground::num::Rational;
/// let a = Fact::new(0, 1, Value::Name(2), false, 2, Rational::ONE)?;
/// let b = Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?;
/// let (one, other) = (Finding::new(Found::Agrees, a, b), Finding::new(Found::Agrees, b, a));
/// assert_eq!(findings_digest(&[one]).len(), 64);
/// assert_ne!(findings_digest(&[one]), findings_digest(&[other]));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn findings_digest(findings: &[Finding]) -> String {
    hex(&sha256(&findings_bytes(findings)))
}

/// A statement's parts as the checkers read them, through its getters alone: the subject, the
/// relation, the kind (0 a name, 1 a whole number), the value, the denial, the source, and the
/// numerator and denominator of the sureness.
type Parts = (u32, u32, u8, i128, bool, u32, i128, i128);

fn parts(fact: &Fact) -> Parts {
    let (kind, value) = match fact.value() {
        Value::Name(n) => (0, i128::from(n)),
        Value::Whole(w) => (1, w),
    };
    let sure = fact.sureness();
    (
        fact.subject(),
        fact.relation(),
        kind,
        value,
        fact.denied(),
        fact.source(),
        sure.numerator(),
        sure.denominator(),
    )
}

/// Whether `x` before `y` is a finding of this kind, read from the definitions.
fn is_pair(found: Found, x: &Parts, y: &Parts, single: bool) -> bool {
    let same_value = (x.0, x.1, x.2, x.3) == (y.0, y.1, y.2, y.3);
    match found {
        Found::Agrees => same_value && x.4 == y.4 && x.5 != y.5,
        Found::Denied => same_value && x.4 != y.4,
        Found::TwoValues => {
            single && (x.0, x.1) == (y.0, y.1) && !x.4 && !y.4 && (x.2, x.3) != (y.2, y.3)
        }
    }
}

/// Two increasing lists against a third, in step: everything of the third is in one of the two,
/// and everything of the two is in the third. Each miss is a reason, up to 8.
fn in_step<T: Ord>(
    what: &str,
    sides: [&dyn Fn(usize) -> Option<T>; 2],
    merged: &dyn Fn(usize) -> Option<T>,
    reasons: &mut Vec<String>,
) {
    let mut places = [0usize; 2];
    let mut at = 0;
    while let Some(m) = merged(at).filter(|_| reasons.len() < 8) {
        let mut held = false;
        for (which, side) in sides.iter().enumerate() {
            while reasons.len() < 8 {
                let order = side(places[which]).map(|x| x.cmp(&m));
                match order {
                    Some(Ordering::Less) => reasons.push(format!(
                        "{what} {} of store {} is not in the merged store",
                        places[which],
                        which + 1
                    )),
                    Some(Ordering::Equal) => held = true,
                    _ => break,
                }
                places[which] += 1;
                if order == Some(Ordering::Equal) {
                    break;
                }
            }
        }
        if !held && reasons.len() < 8 {
            reasons.push(format!(
                "{what} {at} of the merged store is in neither store"
            ));
        }
        at += 1;
    }
    for (which, side) in sides.iter().enumerate() {
        if reasons.len() < 8 && side(places[which]).is_some() {
            reasons.push(format!(
                "{what} {} of store {} is not in the merged store",
                places[which],
                which + 1
            ));
        }
    }
}

/// Checks that `merged` is the union of `a` and `b`, from the three stores alone: the same table
/// of names in all three; every statement of `merged` in `a` or in `b`, and every statement of
/// either in `merged`, every part equal; then the single relations the same way. It gives the
/// reasons it refuses, at most the first 8; none means accepted. It reads each store by index
/// and compares with its own comparison: it never calls [`merge`] nor any lookup of a store. It
/// is one walk of the three.
///
/// # Example
///
/// ```
/// use fastwsp::ground::fact::{merge, verify_merge, Fact, Store, Value};
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::scan::Names;
/// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
/// let (mut a, mut b) = (Store::new(&names, &[1], 10)?, Store::new(&names, &[], 10)?);
/// a.insert(Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?)?;
/// b.insert(Fact::new(0, 1, Value::Name(2), true, 2, Rational::new(3, 4)?)?)?;
/// assert!(verify_merge(&a, &b, &merge(&a, &b)?).is_empty());
/// assert_eq!(
///     verify_merge(&a, &b, &a),
///     ["statement 0 of store 2 is not in the merged store"]
/// );
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_merge(a: &Store, b: &Store, merged: &Store) -> Vec<String> {
    let mut reasons = Vec::new();
    for (which, store) in [a, b].into_iter().enumerate() {
        if (store.names_digest(), store.names_count())
            != (merged.names_digest(), merged.names_count())
        {
            reasons.push(format!(
                "store {} and the merged store are over different tables of names",
                which + 1
            ));
        }
    }
    if !reasons.is_empty() {
        return reasons;
    }
    in_step(
        "statement",
        [&|i| a.get(i).map(|f| parts(&f)), &|i| {
            b.get(i).map(|f| parts(&f))
        }],
        &|i| merged.get(i).map(|f| parts(&f)),
        &mut reasons,
    );
    let (one, two, all) = (a.single(), b.single(), merged.single());
    in_step(
        "single relation",
        [&|i| one.get(i).copied(), &|i| two.get(i).copied()],
        &|i| all.get(i).copied(),
        &mut reasons,
    );
    reasons
}

/// Checks that `findings` is every finding of one kind in a store, from the store and the list
/// alone. Each finding in turn: it is of the kind asked for; both witnesses are statements of
/// the store, found by a walk; the first comes before the second; the pair is what the kind
/// says; and it comes after the finding before it. Then the count: every pair of statements of
/// one subject and relation is tried against the definition, and as many must be findings as
/// the list holds. A list that is true, in order and as long as the count is exactly all of
/// them. It gives the reasons it refuses, at most the first 8; none means accepted.
///
/// The recount costs the pairs inside each stretch of one subject and relation, at most
/// `len·(len − 1)/2`. Refused with `BudgetSpent`, before the recount starts, when the list holds
/// no fault and those pairs are more than `budget`. The walks that find the witnesses come before
/// it and are under no budget: one walk of the store for the first witnesses together, for each
/// first witness at most the rest of its subject and relation, and for each fault at most one
/// more walk of the store. It never calls [`Store::count`] nor [`Store::findings`] nor any lookup
/// of the store.
///
/// # Example
///
/// ```
/// use fastwsp::ground::fact::{verify, Fact, Found, Store, Value};
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::scan::Names;
/// let names = Names::new(&["he", "hers", "his", "she"], 100)?;
/// let mut store = Store::new(&names, &[], 10)?;
/// store.insert(Fact::new(0, 1, Value::Name(2), false, 3, Rational::ONE)?)?;
/// store.insert(Fact::new(0, 1, Value::Name(2), true, 2, Rational::new(3, 4)?)?)?;
/// let all = store.findings(Found::Denied, 0, 10)?;
/// assert!(verify(&store, Found::Denied, &all, 1)?.is_empty());
/// assert!(verify(&store, Found::Denied, &all, 0).is_err());
/// assert_eq!(
///     verify(&store, Found::Denied, &[], 1)?,
///     ["the store holds 1 findings of this kind, and 0 were given"]
/// );
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify(
    store: &Store,
    found: Found,
    findings: &[Finding],
    budget: u32,
) -> Result<Vec<String>, Error> {
    let single = store.single();
    let mut reasons = Vec::new();
    // One walk: the order, by this checker's own comparison, and the pairs a recount needs.
    let (mut need, mut run, mut last) = (0u64, 0u64, None::<Parts>);
    for at in 0..store.len() {
        let Some(key) = store.get(at).map(|f| parts(&f)) else {
            break;
        };
        if last.is_some_and(|l| l >= key) {
            return Ok(vec![format!(
                "statement {at} of the store does not come after the one before it"
            )]);
        }
        if last.is_some_and(|l| (l.0, l.1) == (key.0, key.1)) {
            run += 1;
        } else {
            need += run * run.saturating_sub(1) / 2;
            run = 1;
        }
        last = Some(key);
    }
    need += run * run.saturating_sub(1) / 2;
    let at_most = |p: usize, key: &Parts| store.get(p).is_some_and(|f| parts(&f) <= *key);
    let (mut p, mut q, mut before) = (0usize, 0usize, None::<(Parts, Parts)>);
    for (t, finding) in findings.iter().enumerate() {
        if reasons.len() == 8 {
            return Ok(reasons);
        }
        let (x, y) = (parts(&finding.first()), parts(&finding.second()));
        if finding.found() != found {
            reasons.push(format!("finding {t} is not of the kind asked for"));
            continue;
        }
        // Membership, by a walk in step: back to the start whenever the place held is past it.
        if !at_most(p, &x) {
            p = 0;
        }
        while at_most(p + 1, &x) {
            p += 1;
        }
        if q <= p || !at_most(q, &y) {
            q = if y > x { p + 1 } else { 0 };
        }
        while at_most(q + 1, &y) {
            q += 1;
        }
        let held = |place: usize, key: &Parts| store.get(place).is_some_and(|f| parts(&f) == *key);
        reasons.push(if !held(p, &x) {
            format!("the first witness of finding {t} is not a statement of the store")
        } else if !held(q, &y) {
            format!("the second witness of finding {t} is not a statement of the store")
        } else if x >= y {
            format!("the first witness of finding {t} does not come before the second")
        } else if !is_pair(found, &x, &y, single.contains(&x.1)) {
            format!("the witnesses of finding {t} are not what its kind says")
        } else if before.is_some_and(|b| b >= (x, y)) {
            format!("finding {t} does not come after the one before it")
        } else {
            before = Some((x, y));
            continue;
        });
    }
    if !reasons.is_empty() {
        return Ok(reasons);
    }
    if need > u64::from(budget) {
        return Err(Error::BudgetSpent { budget });
    }
    let (mut count, mut i) = (0usize, 0usize);
    while let Some(x) = store.get(i).map(|f| parts(&f)) {
        let one = found == Found::TwoValues && single.contains(&x.1);
        let mut j = i + 1;
        while let Some(y) = store
            .get(j)
            .map(|f| parts(&f))
            .filter(|y| (y.0, y.1) == (x.0, x.1))
        {
            count += usize::from(is_pair(found, &x, &y, one));
            j += 1;
        }
        i += 1;
    }
    if count != findings.len() {
        reasons.push(format!(
            "the store holds {count} findings of this kind, and {} were given",
            findings.len()
        ));
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [Found; 3] = [Found::Agrees, Found::Denied, Found::TwoValues];
    const E2_DIGEST: &str = "4083dd832dbb7a0891421b37d47e4fd8c335643451ce1b82eec8e58bc130fbb5";

    /// The table of the examples: he, hers, his, she are the numbers 0 to 3.
    fn table() -> Names {
        Names::new(&["he", "hers", "his", "she"], 100).unwrap()
    }

    fn fact(s: u32, r: u32, v: Value, denied: bool, source: u32, sure: (i128, i128)) -> Fact {
        Fact::new(
            s,
            r,
            v,
            denied,
            source,
            Rational::new(sure.0, sure.1).unwrap(),
        )
        .unwrap()
    }

    fn store(names: &Names, single: &[u32], facts: &[Fact]) -> Store {
        let mut s = Store::new(names, single, MAX_FACTS).unwrap();
        for &f in facts {
            s.insert(f).unwrap();
        }
        s
    }

    fn outside(e: Result<impl std::fmt::Debug, Error>, operation: &str) {
        match e {
            Err(Error::OutsideDomain { operation: op, .. }) => assert_eq!(op, operation),
            other => panic!("expected OutsideDomain from {operation}, got {other:?}"),
        }
    }

    /// The four statements f1 to f4 of the worked example.
    fn e2() -> [Fact; 4] {
        [
            fact(0, 1, Value::Name(2), false, 3, (1, 1)),
            fact(0, 1, Value::Name(3), false, 3, (1, 2)),
            fact(0, 1, Value::Name(2), true, 2, (3, 4)),
            fact(0, 1, Value::Name(2), false, 2, (1, 1)),
        ]
    }

    /// Every finding of a kind by the definition, over every pair of statements: a plain search.
    fn plain(s: &Store, found: Found) -> Vec<Finding> {
        let single = s.single();
        let mut all = Vec::new();
        for i in 0..s.len() {
            for j in i + 1..s.len() {
                let (f, g) = (s.get(i).unwrap(), s.get(j).unwrap());
                let same = f.subject() == g.subject() && f.relation() == g.relation();
                let hit = match found {
                    Found::Agrees => {
                        same && f.value() == g.value()
                            && f.denied() == g.denied()
                            && f.source() != g.source()
                    }
                    Found::Denied => same && f.value() == g.value() && f.denied() != g.denied(),
                    Found::TwoValues => {
                        same && single.contains(&f.relation())
                            && !f.denied()
                            && !g.denied()
                            && f.value() != g.value()
                    }
                };
                if hit {
                    all.push(Finding::new(found, f, g));
                }
            }
        }
        all
    }

    fn all(s: &Store, found: Found) -> Vec<Finding> {
        s.findings(found, 0, MAX_PAGE).unwrap()
    }

    fn counts(s: &Store) -> [u64; 3] {
        KINDS.map(|k| s.count(k))
    }

    /// The sixteen statements over two names: relation, value, denial and source each one of two.
    fn universe() -> Vec<Fact> {
        (0..16u32)
            .map(|c| {
                let value = Value::Name((c >> 1) & 1);
                fact(0, c & 1, value, (c >> 2) & 1 == 1, (c >> 3) & 1, (1, 1))
            })
            .collect()
    }

    fn two() -> Names {
        Names::new(&["a", "b"], 100).unwrap()
    }

    #[test]
    fn the_sizes_are_the_ones_the_documentation_states() {
        assert_eq!(std::mem::size_of::<Fact>(), 80);
        assert_eq!(std::mem::size_of::<Finding>(), 176);
        let mut out = Vec::new();
        e2()[0].write(&mut out);
        assert_eq!(out.len(), WIDTH);
        assert_eq!((MAX_FACTS, MAX_PAGE), (4_194_304, 65_536));
        // What a store holds: never more than twice its statements, and its singles exactly.
        let t = table();
        let mut s = Store::new(&t, &[3, 1, 3, 1, 0], 100).unwrap();
        assert_eq!(
            (s.single.len(), s.single.capacity(), s.facts.capacity()),
            (3, 3, 0)
        );
        assert!(std::mem::size_of::<Store>() <= 96);
        for n in 1..=70 {
            s.insert(fact(0, 0, Value::Whole(-n), false, 0, (1, 1)))
                .unwrap();
            assert!(s.facts.capacity() <= 2 * s.len(), "{n}");
        }
        let both = merge(&s, &Store::new(&t, &[1, 2], 1).unwrap()).unwrap();
        assert_eq!((both.single.capacity(), both.facts.capacity()), (4, 70));
        let read = Store::read(&both.bytes(), &t, 70).unwrap();
        assert_eq!((read.single.capacity(), read.facts.capacity()), (4, 70));
    }

    #[test]
    fn a_sureness_is_from_nothing_to_one() {
        for (n, d) in [(-1, 2), (3, 2), (i128::MIN + 1, 1), (i128::MAX, 1), (2, 1)] {
            let sure = Rational::new(n, d).unwrap();
            outside(Fact::new(0, 0, Value::Whole(0), false, 0, sure), OP_FACT);
        }
        for (n, d) in [(0, 1), (1, 1), (1, i128::MAX), (i128::MAX - 1, i128::MAX)] {
            let f = fact(
                u32::MAX,
                u32::MAX,
                Value::Whole(i128::MIN),
                true,
                u32::MAX,
                (n, d),
            );
            assert_eq!(f.sureness(), Rational::new(n, d).unwrap());
            assert_eq!(
                (f.subject(), f.relation(), f.source()),
                (u32::MAX, u32::MAX, u32::MAX)
            );
            assert_eq!((f.value(), f.denied()), (Value::Whole(i128::MIN), true));
        }
    }

    #[test]
    fn the_order_of_statements_is_the_one_the_checkers_read() {
        let mut pool = universe();
        pool.extend(e4());
        pool.extend(e2());
        pool.push(fact(1, 0, Value::Name(0), false, 0, (1, 2)));
        pool.push(fact(1, 0, Value::Name(0), false, 0, (1, 3)));
        pool.push(fact(1, 0, Value::Name(0), false, 0, (2, 3)));
        for a in &pool {
            for b in &pool {
                assert_eq!(a.cmp(b), parts(a).cmp(&parts(b)));
                assert_eq!(a == b, parts(a) == parts(b));
                assert_eq!(a.partial_cmp(b), Some(a.cmp(b)));
            }
        }
    }

    #[test]
    fn the_store_of_nothing() {
        let t = table();
        assert_eq!(
            t.digest(),
            "0bfa3ff5fcc957afc742d40d11105cbe3fa5101592e116e90524272af5f44080"
        );
        let s = Store::new(&t, &[], 0).unwrap();
        assert_eq!(s.bytes().len(), 56);
        assert_eq!(
            s.digest(),
            "87838414c1823c68219d8c9486fe4f3479288ac5464fa12fe54c653b7a29200b"
        );
        assert_eq!(counts(&s), [0, 0, 0]);
        assert!(s.is_empty() && s.get(0).is_none());
        assert_eq!(s.len(), 0);
        assert_eq!(
            (s.names_count(), s.names_digest(), s.limit()),
            (4, t.digest(), 0)
        );
        assert_eq!(s.range(0, None), (0, 0));
        assert_eq!(Store::read(&s.bytes(), &t, 0).unwrap(), s);
        for k in KINDS {
            assert!(all(&s, k).is_empty());
            assert_eq!(verify(&s, k, &[], 0), Ok(vec![]));
        }
    }

    #[test]
    fn every_order_of_arrival_is_one_store() {
        let (t, f) = (table(), e2());
        let [f1, f2, f3, f4] = f;
        for a in 0..4 {
            for b in 0..4 {
                for c in 0..4 {
                    for d in 0..4 {
                        if [a, b, c, d].iter().map(|i| 1 << i).sum::<u32>() != 15 {
                            continue;
                        }
                        // Repeats included: the first two arrive twice.
                        let s = store(&t, &[1, 1], &[f[a], f[b], f[c], f[d], f[a], f[b]]);
                        assert_eq!(s.bytes().len(), 416);
                        assert_eq!(s.digest(), E2_DIGEST);
                    }
                }
            }
        }
        let s = store(&t, &[1], &f);
        assert_eq!(
            (0..4).map(|i| s.get(i).unwrap()).collect::<Vec<_>>(),
            [f4, f1, f3, f2]
        );
        assert_eq!(
            all(&s, Found::Agrees),
            [Finding::new(Found::Agrees, f4, f1)]
        );
        assert_eq!(
            all(&s, Found::Denied),
            [
                Finding::new(Found::Denied, f4, f3),
                Finding::new(Found::Denied, f1, f3)
            ]
        );
        assert_eq!(
            all(&s, Found::TwoValues),
            [
                Finding::new(Found::TwoValues, f4, f2),
                Finding::new(Found::TwoValues, f1, f2)
            ]
        );
        assert_eq!(counts(&s), [1, 2, 2]);
        assert_eq!(counts(&store(&t, &[], &f)), [1, 2, 0]);
        assert_eq!((s.range(0, Some(1)), s.range(1, None)), ((0, 4), (4, 4)));
        assert_eq!(
            (s.range(0, None), s.range(0, Some(0)), s.range(0, Some(2))),
            ((0, 4), (0, 0), (4, 4))
        );
        assert!(f.iter().all(|x| s.contains(x)));
        assert!(!s.contains(&fact(0, 1, Value::Name(2), false, 3, (1, 2))));
        // Paging: the pages joined are the list, and no page is longer than asked.
        let denied = all(&s, Found::Denied);
        assert_eq!(s.findings(Found::Denied, 0, 1).unwrap(), denied[..1]);
        assert_eq!(s.findings(Found::Denied, 1, 1).unwrap(), denied[1..]);
        assert_eq!(s.findings(Found::Denied, 2, 9).unwrap(), []);
        assert_eq!(s.findings(Found::Denied, u64::MAX, MAX_PAGE).unwrap(), []);
        assert_eq!(s.findings(Found::TwoValues, 0, 0).unwrap(), []);
        outside(s.findings(Found::Denied, 0, MAX_PAGE + 1), OP_STORE);
        outside(s.findings(Found::Denied, u64::MAX, u32::MAX), OP_STORE);
        // The checker and its budget: one stretch of four statements needs six comparisons.
        assert_eq!(
            verify(&s, Found::Denied, &denied, 5),
            Err(Error::BudgetSpent { budget: 5 })
        );
        assert_eq!(verify(&s, Found::Denied, &denied, 6), Ok(vec![]));
        assert_eq!(verify(&s, Found::Denied, &denied, u32::MAX), Ok(vec![]));
        let exchanged = [denied[1], denied[0]];
        assert_eq!(
            verify(&s, Found::Denied, &exchanged, 0).unwrap(),
            ["finding 1 does not come after the one before it"]
        );
    }

    #[test]
    fn a_merge_shows_what_neither_holder_had_alone() {
        let (t, [f1, f2, f3, f4]) = (table(), e2());
        let (a, b) = (store(&t, &[1], &[f1, f2]), store(&t, &[], &[f3, f4]));
        assert_eq!(a.bytes().len(), 240);
        assert_eq!(
            a.digest(),
            "cb59ee8940595aff40b5c53d0042de060d92d8ce5bb1fe1960f3368c56f37afc"
        );
        assert_eq!(b.bytes().len(), 232);
        assert_eq!(
            b.digest(),
            "5f65dc3c8ebe4d562e7ea8f00d3d1e866e957d7d52ca59f909d3acfeffe7536f"
        );
        assert_eq!((counts(&a), counts(&b)), ([0, 0, 1], [0, 1, 0]));
        let both = merge(&a, &b).unwrap();
        assert_eq!(both.digest(), E2_DIGEST);
        assert_eq!(merge(&b, &a).unwrap().digest(), E2_DIGEST);
        assert_eq!(merge(&a, &a).unwrap().digest(), a.digest());
        assert_eq!(counts(&both), [1, 2, 2]);
        assert!(both.contains(&f1) && both.contains(&f3));
        assert_eq!(both.get(1).unwrap().sureness(), Rational::ONE);
        assert_eq!(
            both.get(2).unwrap().sureness(),
            Rational::new(3, 4).unwrap()
        );
        assert!(verify_merge(&a, &b, &both).is_empty());
        assert!(verify_merge(&b, &a, &both).is_empty());
    }

    /// The five statements x1 to x5 of the example of extremes.
    fn e4() -> [Fact; 5] {
        [
            fact(3, 3, Value::Whole(i128::MIN), true, 0, (0, 1)),
            fact(3, 3, Value::Whole(i128::MAX), false, 0, (1, 1)),
            fact(3, 3, Value::Whole(0), false, 0, (1, i128::MAX)),
            fact(3, 3, Value::Name(3), false, 0, (i128::MAX - 1, i128::MAX)),
            fact(3, 3, Value::Whole(-1), false, 0, (1, 1)),
        ]
    }

    #[test]
    fn the_extremes_keep_their_order_and_their_bytes() {
        let (t, x) = (table(), e4());
        let [x1, x2, x3, x4, x5] = x;
        let s = store(&t, &[3], &x);
        assert_eq!(
            (0..5).map(|i| s.get(i).unwrap()).collect::<Vec<_>>(),
            [x4, x1, x5, x3, x2]
        );
        assert_eq!(s.bytes().len(), 504);
        assert_eq!(
            s.digest(),
            "5e1167f39aa84b0d3621811f52d04531a925c503a36ddc32613b14d57f1ce1af"
        );
        let pairs = [(x4, x5), (x4, x3), (x4, x2), (x5, x3), (x5, x2), (x3, x2)];
        assert_eq!(
            all(&s, Found::TwoValues),
            pairs.map(|(a, b)| Finding::new(Found::TwoValues, a, b))
        );
        assert_eq!(counts(&s), [0, 0, 6]);
        assert_eq!(Store::read(&s.bytes(), &t, 5).unwrap(), s);
        assert_eq!(
            verify(&s, Found::TwoValues, &all(&s, Found::TwoValues), 10),
            Ok(vec![])
        );
    }

    #[test]
    fn a_sureness_is_ordered_as_a_pair_and_is_part_of_the_statement() {
        let t = table();
        let s = [(1, 2), (1, 3), (2, 3)].map(|sure| fact(1, 0, Value::Name(0), false, 0, sure));
        for single in [&[][..], &[0]] {
            let st = store(&t, single, &[s[2], s[0], s[1]]);
            assert_eq!((0..3).map(|i| st.get(i).unwrap()).collect::<Vec<_>>(), s);
            assert_eq!(counts(&st), [0, 0, 0]);
        }
        let st = store(&t, &[], &s);
        assert_eq!(st.bytes().len(), 320);
        assert_eq!(
            st.digest(),
            "b5e08c6414ad5ab55a568520faa4647adf8dc44ba6e9917d20c11a7b2f3bccb5"
        );
    }

    #[test]
    fn what_a_store_refuses_leaves_it_unchanged() {
        let (t, [f1, f2, ..]) = (table(), e2());
        outside(Store::new(&t, &[1], MAX_FACTS + 1), OP_STORE);
        outside(Store::new(&t, &[1], u32::MAX), OP_STORE);
        outside(Store::new(&t, &[4], 10), OP_STORE);
        outside(Store::new(&t, &[0, u32::MAX], 10), OP_STORE);
        assert_eq!(
            Store::new(&t, &[3, 0, 3, 0], MAX_FACTS).unwrap().single(),
            [0, 3]
        );
        let mut s = Store::new(&t, &[], MAX_FACTS).unwrap();
        outside(
            s.insert(fact(4, 0, Value::Name(0), false, 0, (1, 1))),
            OP_STORE,
        );
        outside(
            s.insert(fact(0, 4, Value::Name(0), false, 0, (1, 1))),
            OP_STORE,
        );
        outside(
            s.insert(fact(0, 0, Value::Name(4), false, 0, (1, 1))),
            OP_STORE,
        );
        outside(
            s.insert(fact(0, 0, Value::Name(0), false, 4, (1, 1))),
            OP_STORE,
        );
        outside(
            s.insert(fact(u32::MAX, 0, Value::Name(0), false, 0, (1, 1))),
            OP_STORE,
        );
        assert_eq!(s.len(), 0);
        assert_eq!(
            s.insert(fact(0, 0, Value::Whole(4), false, 0, (1, 1))),
            Ok(true)
        );
        assert_eq!(s.get(usize::MAX), None);
        // A table of no names takes no statement.
        let none = Names::new(&[] as &[&str], 100).unwrap();
        let mut empty = Store::new(&none, &[], 10).unwrap();
        outside(
            empty.insert(fact(0, 0, Value::Whole(0), false, 0, (1, 1))),
            OP_STORE,
        );
        outside(Store::new(&none, &[0], 10), OP_STORE);
        // The limit: a statement already held is not refused, a new one is.
        let mut one = Store::new(&t, &[], 1).unwrap();
        assert_eq!(one.insert(f1), Ok(true));
        assert_eq!(one.insert(f1), Ok(false));
        outside(one.insert(f2), OP_STORE);
        assert_eq!((one.len(), one.get(0)), (1, Some(f1)));
        let mut zero = Store::new(&t, &[], 0).unwrap();
        outside(zero.insert(f1), OP_STORE);
        assert!(zero.is_empty());
    }

    #[test]
    fn a_merge_refuses_another_table_and_a_union_above_the_larger_limit() {
        let (t, [f1, f2, ..]) = (table(), e2());
        let other = Names::new(&["a"], 100).unwrap();
        outside(
            merge(&store(&other, &[], &[]), &store(&t, &[], &[])),
            OP_MERGE,
        );
        let small = |f: Fact| {
            let mut s = Store::new(&t, &[], 1).unwrap();
            s.insert(f).unwrap();
            s
        };
        outside(merge(&small(f1), &small(f2)), OP_MERGE);
        assert_eq!(merge(&small(f1), &small(f1)).unwrap().len(), 1);
        // With unequal limits one grouping is refused where the other is given: never another value.
        let wide = Store::new(&t, &[], 9).unwrap();
        let left = merge(&merge(&wide, &small(f1)).unwrap(), &small(f2)).unwrap();
        assert_eq!((left.len(), left.limit()), (2, 9));
        outside(
            merge(&small(f1), &small(f2)).and_then(|bc| merge(&wide, &bc)),
            OP_MERGE,
        );
    }

    #[test]
    fn bytes_read_back_and_every_other_form_is_refused() {
        let (t, f) = (table(), e2());
        let s = store(&t, &[1, 3], &f);
        let good = s.bytes();
        let back = Store::read(&good, &t, 4).unwrap();
        assert_eq!(
            (back.clone(), back.bytes(), back.limit()),
            (s.clone(), good.clone(), 4)
        );
        outside(Store::read(&good, &t, 3), OP_READ);
        outside(Store::read(&good, &t, MAX_FACTS + 1), OP_READ);
        outside(Store::read(&good, &two(), 4), OP_READ);
        let at = 16 + 40 + 16;
        let with = |place: usize, bytes: &[u8]| {
            let mut b = good.clone();
            b[place..place + bytes.len()].copy_from_slice(bytes);
            b
        };
        let wide = |n: i128| n.to_le_bytes();
        let mut forged = vec![
            good[..good.len() - 1].to_vec(),
            [&good[..], &[0]].concat(),
            with(0, b"fact "),
            with(0, b"facts 04 2     \n"),
            with(0, b"facts 4  2     \n"),
            with(0, b"facts 4 2\n      "),
            with(0, b"facts 4 2      \r"),
            with(0, b"facts 5 2      \n"),
            with(0, b"facts 4 1      \n"),
            with(16, &[0]),
            with(48, &[5]),
            with(56, &[3]),
            with(64, &[1]),
            with(64, &[4]),
            with(at, &[4]),
            with(at + 8, &[4]),
            with(at + 16, &[2]),
            with(at + 24, &wide(4)),
            with(at + 24, &wide(-1)),
            with(at + 24, &wide(1 << 64)),
            with(at + 40, &[2]),
            with(at + 48, &[4]),
            with(at + 56, &wide(2)),
            with(at + 56, &wide(-1)),
            with(at + 72, &wide(0)),
            with(at + 72, &wide(-1)),
            with(at + 56, &[wide(2), wide(2)].concat()),
            with(at + 56, &[wide(0), wide(2)].concat()),
            with(at + 56, &[wide(i128::MIN), wide(i128::MIN)].concat()),
            with(at + WIDTH, &good[at..at + WIDTH]),
        ];
        // The first two statements exchanged.
        let mut swapped = good.clone();
        swapped[at..at + WIDTH].copy_from_slice(&good[at + WIDTH..at + 2 * WIDTH]);
        swapped[at + WIDTH..at + 2 * WIDTH].copy_from_slice(&good[at..at + WIDTH]);
        forged.push(swapped);
        forged.push(b"facts 18446744073709551615 0\n".to_vec());
        forged.push(b"facts 0 2305843009213693952    \n".to_vec());
        forged.push(vec![]);
        forged.push(vec![0xff; 64]);
        for (i, bytes) in forged.iter().enumerate() {
            match Store::read(bytes, &t, MAX_FACTS) {
                Err(Error::OutsideDomain { operation, .. }) => assert_eq!(operation, OP_READ),
                other => panic!("forgery {i} was not refused: {other:?}"),
            }
        }
        // Whatever reads writes the same bytes again: every prefix, and every byte changed.
        for end in 0..good.len() {
            assert!(Store::read(&good[..end], &t, MAX_FACTS).is_err());
        }
        for place in 0..good.len() {
            for flip in [1u8, 0x80, 0xff] {
                let mut b = good.clone();
                b[place] ^= flip;
                if let Ok(read) = Store::read(&b, &t, MAX_FACTS) {
                    assert_eq!(read.bytes(), b);
                }
            }
        }
    }

    #[test]
    fn every_small_store_has_the_findings_a_plain_search_gives() {
        let (t, pool) = (two(), universe());
        for mask in 0..1u32 << 16 {
            // The single relations go through their four sets as the stores go by.
            let single: Vec<u32> = (0..2).filter(|r| (mask >> 5) >> r & 1 == 1).collect();
            let mut s = Store::new(&t, &single, 16).unwrap();
            // Arrival from the far end, so that no store is made in its own order.
            for i in (0..16).rev().filter(|i| mask >> i & 1 == 1) {
                assert_eq!(s.insert(pool[i]), Ok(true));
            }
            let n = s.len();
            assert_eq!(n, mask.count_ones() as usize);
            assert!((1..n).all(|i| s.get(i - 1) < s.get(i)));
            assert!(s.get(n).is_none());
            for k in KINDS {
                let want = plain(&s, k);
                assert_eq!(s.count(k), want.len() as u64);
                if mask % 7 != 0 {
                    continue;
                }
                assert_eq!(all(&s, k), want);
                assert_eq!(verify(&s, k, &want, (n * n / 2) as u32), Ok(vec![]));
                let mut joined = Vec::new();
                while let page @ [_, ..] = &s.findings(k, joined.len() as u64, 3).unwrap()[..] {
                    assert!(page.len() == 3 || joined.len() + page.len() == want.len());
                    joined.extend_from_slice(page);
                }
                assert_eq!(joined, want);
            }
            if mask % 97 == 0 {
                let subject = (0..2).map(|r| s.range(0, Some(r)));
                let by_hand = (0..2u32).map(|r| {
                    let held = (0..n).filter(|&i| s.get(i).unwrap().relation() == r);
                    let (lo, len) = (held.clone().next().unwrap_or(0), held.count());
                    (lo, len)
                });
                for ((from, to), (lo, len)) in subject.zip(by_hand) {
                    assert_eq!(to - from, len);
                    assert!(len == 0 || from == lo);
                }
                assert_eq!(s.range(0, None), (0, n));
                assert_eq!(s.range(1, None), (n, n));
                assert_eq!(Store::read(&s.bytes(), &t, 16).unwrap(), s);
            }
        }
    }

    #[test]
    fn findings_over_many_subjects_and_relations_are_the_plain_search() {
        let t = table();
        // A fixed scatter of statements over three subjects and four relations, by a congruence.
        let mut x = 12_345u64;
        let mut next = |m: u64| {
            x = x
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            (x >> 33) % m
        };
        for single in [&[][..], &[0, 2], &[0, 1, 2, 3]] {
            let mut s = Store::new(&t, single, 400).unwrap();
            for _ in 0..300 {
                let value = if next(3) == 0 {
                    Value::Whole(next(3) as i128 - 1)
                } else {
                    Value::Name(next(3) as u32)
                };
                let sure = (next(2) as i128 + 1, 2);
                let (subject, relation) = (next(3) as u32, next(4) as u32);
                let f = fact(subject, relation, value, next(3) == 0, next(3) as u32, sure);
                s.insert(f).unwrap();
            }
            assert!(s.len() > 200 && s.range(2, Some(3)).0 < s.len());
            for k in KINDS {
                let want = plain(&s, k);
                assert_eq!(want.is_empty(), k == Found::TwoValues && single.is_empty());
                assert_eq!(s.count(k), want.len() as u64);
                assert_eq!(all(&s, k), want);
                assert_eq!(verify(&s, k, &want, u32::MAX), Ok(vec![]));
                for from in [
                    0,
                    1,
                    want.len() / 2,
                    want.len().saturating_sub(3),
                    want.len(),
                ] {
                    let from = from.min(want.len());
                    let page = s.findings(k, from as u64, 7).unwrap();
                    assert_eq!(page, want[from..(from + 7).min(want.len())]);
                }
                // One finding dropped from the middle is seen by the recount alone.
                if want.len() > 2 {
                    let mut less = want.clone();
                    less.remove(want.len() / 2);
                    let reasons = verify(&s, k, &less, u32::MAX).unwrap();
                    assert_eq!(reasons.len(), 1, "{reasons:?}");
                    assert!(reasons[0].starts_with("the store holds"), "{reasons:?}");
                }
            }
            // Every subject and relation has its own stretch, and the stretches fill the store.
            let mut at = 0;
            for subject in 0..4 {
                assert_eq!(s.range(subject, None).0, at);
                for relation in 0..4 {
                    let (from, to) = s.range(subject, Some(relation));
                    assert_eq!(from, at);
                    assert!((from..to).all(|i| {
                        let f = s.get(i).unwrap();
                        (f.subject(), f.relation()) == (subject, relation)
                    }));
                    at = to;
                }
                assert_eq!(s.range(subject, None).1, at);
            }
            assert_eq!(at, s.len());
            assert_eq!(Store::read(&s.bytes(), &t, 400).unwrap(), s);
        }
    }

    #[test]
    fn merging_is_a_union_on_every_triple_of_small_stores() {
        let (t, pool) = (two(), universe());
        let five = [pool[0], pool[2], pool[4], pool[9], pool[11]];
        let stores: Vec<Store> = (0..32u32)
            .map(|mask| {
                let single: Vec<u32> = (0..2).filter(|r| (mask >> 3) >> r & 1 == 1).collect();
                let mut s = Store::new(&t, &single, 5 + mask).unwrap();
                for i in (0..5).filter(|i| mask >> i & 1 == 1) {
                    s.insert(five[i]).unwrap();
                }
                s
            })
            .collect();
        let nothing = Store::new(&t, &[], 0).unwrap();
        for (i, a) in stores.iter().enumerate() {
            assert_eq!(merge(a, a).unwrap().bytes(), a.bytes());
            assert_eq!(merge(a, &nothing).unwrap().bytes(), a.bytes());
            assert_eq!(merge(&nothing, a).unwrap().bytes(), a.bytes());
            for (j, b) in stores.iter().enumerate() {
                let ab = merge(a, b).unwrap();
                assert_eq!(ab.bytes(), merge(b, a).unwrap().bytes());
                assert_eq!(ab.limit(), a.limit().max(b.limit()));
                // Nothing overwritten, nothing added: the statements and the singles of both.
                assert_eq!(ab.len(), (i | j).count_ones() as usize);
                for s in [a, b] {
                    assert!((0..s.len()).all(|x| ab.contains(&s.get(x).unwrap())));
                    assert!(s.single().iter().all(|r| ab.single().contains(r)));
                    // Merging never removes a clash.
                    for k in KINDS {
                        let after = all(&ab, k);
                        assert!(all(s, k).iter().all(|f| after.contains(f)));
                    }
                }
                assert!(ab
                    .single()
                    .iter()
                    .all(|r| a.single().contains(r) || b.single().contains(r)));
                assert!(verify_merge(a, b, &ab).is_empty());
                // One store filled statement by statement is the merge of any cutting of them.
                let mut whole = Store::new(&t, &ab.single(), 5).unwrap();
                for x in (0..5).filter(|x| (i | j) >> x & 1 == 1) {
                    whole.insert(five[x]).unwrap();
                }
                assert_eq!(whole.bytes(), ab.bytes());
                for c in &stores {
                    let left = merge(&ab, c).unwrap();
                    let right = merge(a, &merge(b, c).unwrap()).unwrap();
                    assert_eq!(left.bytes(), right.bytes());
                    assert_eq!(left.digest().len(), 64);
                }
                // A merged store that is not the union is refused, whichever way it is wrong.
                for (k, wrong) in stores.iter().enumerate() {
                    let true_one = wrong.bytes() == ab.bytes();
                    assert_eq!(
                        verify_merge(a, b, wrong).is_empty(),
                        true_one,
                        "{i} {j} {k}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_merged_store_with_one_part_changed_is_refused() {
        let (t, [f1, f2, f3, f4]) = (table(), e2());
        let (a, b) = (store(&t, &[1], &[f1, f2]), store(&t, &[], &[f3, f4]));
        let less_sure = fact(0, 1, Value::Name(2), false, 3, (1, 2));
        let extra = fact(0, 1, Value::Whole(i128::MAX), false, 3, (1, 1));
        let cases = [
            (
                store(&t, &[1], &[f1, f2, f3]),
                "statement 0 of store 2 is not in the merged store",
            ),
            (
                store(&t, &[1], &[f1, f2, f3, f4, extra]),
                "statement 4 of the merged store is in neither store",
            ),
            (
                store(&t, &[1], &[less_sure, f2, f3, f4]),
                "statement 0 of store 1 is not in the merged store",
            ),
            (
                store(&t, &[], &[f1, f2, f3, f4]),
                "single relation 0 of store 1 is not in the merged store",
            ),
            (
                store(&t, &[1, 2], &[f1, f2, f3, f4]),
                "single relation 1 of the merged store is in neither store",
            ),
        ];
        for (wrong, reason) in cases {
            let reasons = verify_merge(&a, &b, &wrong);
            assert!(reasons.iter().any(|r| r == reason), "{reasons:?}");
            assert!(reasons.len() <= 8);
        }
        let other = store(&two(), &[], &[]);
        assert_eq!(
            verify_merge(&a, &b, &other),
            [
                "store 1 and the merged store are over different tables of names",
                "store 2 and the merged store are over different tables of names"
            ]
        );
        // Every reason given is true: a statement both stores hold is never called missing because
        // the one before it in the second store is.
        let (low, mid) = (
            fact(0, 0, Value::Whole(0), false, 0, (1, 1)),
            fact(0, 0, Value::Whole(1), false, 0, (1, 1)),
        );
        let (one, both) = (store(&t, &[], &[mid]), store(&t, &[], &[low, mid]));
        assert_eq!(
            verify_merge(&one, &both, &one),
            ["statement 0 of store 2 is not in the merged store"]
        );
        assert_eq!(
            verify_merge(&both, &one, &one),
            ["statement 0 of store 1 is not in the merged store"]
        );
        assert!(verify_merge(&one, &both, &both).is_empty());
        // At most eight reasons, however much is wrong.
        let pool = universe();
        let (full, none) = (store(&two(), &[], &pool), store(&two(), &[], &[]));
        assert_eq!(verify_merge(&full, &none, &none).len(), 1);
        assert_eq!(verify_merge(&none, &none, &full).len(), 8);
        assert_eq!(
            verify_merge(&full, &full, &store(&two(), &[], &pool[15..])).len(),
            8
        );
    }

    #[test]
    fn a_list_of_findings_with_one_part_changed_is_refused() {
        let (t, f) = (table(), e2());
        let [f1, f2, f3, f4] = f;
        let s = store(&t, &[1], &f);
        let budget = 6;
        for k in KINDS {
            let good = all(&s, k);
            assert_eq!(verify(&s, k, &good, budget), Ok(vec![]));
            // The same store built in another order of arrival accepts the same list.
            assert_eq!(
                verify(&store(&t, &[1], &[f3, f1, f4, f2]), k, &good, budget),
                Ok(vec![])
            );
            // One dropped; one given twice; each kind changed; each pair exchanged.
            for drop in 0..good.len() {
                let mut less = good.clone();
                less.remove(drop);
                assert!(!verify(&s, k, &less, budget).unwrap().is_empty());
                let mut twice = good.clone();
                twice.insert(drop, good[drop]);
                assert!(!verify(&s, k, &twice, budget).unwrap().is_empty());
                for other in KINDS.into_iter().filter(|&o| o != k) {
                    let mut kind = good.clone();
                    kind[drop] = Finding::new(other, good[drop].first(), good[drop].second());
                    assert!(!verify(&s, k, &kind, budget).unwrap().is_empty());
                }
                let mut turned = good.clone();
                turned[drop] = Finding::new(k, good[drop].second(), good[drop].first());
                assert_eq!(
                    verify(&s, k, &turned, budget).unwrap()[0],
                    format!("the first witness of finding {drop} does not come before the second")
                );
                // Every part of each witness changed in turn.
                let g = good[drop];
                for (which, w) in [g.first(), g.second()].into_iter().enumerate() {
                    let changed = [
                        fact(1, w.relation(), w.value(), w.denied(), w.source(), (1, 1)),
                        fact(w.subject(), 0, w.value(), w.denied(), w.source(), (1, 1)),
                        fact(
                            w.subject(),
                            w.relation(),
                            Value::Whole(2),
                            w.denied(),
                            w.source(),
                            (1, 1),
                        ),
                        fact(w.subject(), w.relation(), w.value(), !w.denied(), 0, (1, 1)),
                        fact(w.subject(), w.relation(), w.value(), w.denied(), 1, (1, 1)),
                        fact(
                            w.subject(),
                            w.relation(),
                            w.value(),
                            w.denied(),
                            w.source(),
                            (1, 7),
                        ),
                    ];
                    for c in changed {
                        let mut forged = good.clone();
                        forged[drop] = if which == 0 {
                            Finding::new(k, c, g.second())
                        } else {
                            Finding::new(k, g.first(), c)
                        };
                        let reasons = verify(&s, k, &forged, budget).unwrap();
                        assert!(
                            reasons[0].contains("is not a statement of the store"),
                            "{reasons:?}"
                        );
                    }
                }
            }
            // The list in another order.
            if good.len() == 2 {
                assert!(!verify(&s, k, &[good[1], good[0]], budget)
                    .unwrap()
                    .is_empty());
            }
        }
        // A pair of true statements that is no finding of the kind, and a kind with no single.
        let no = Finding::new(Found::Agrees, f4, f3);
        assert_eq!(
            verify(&s, Found::Agrees, &[no], budget).unwrap(),
            ["the witnesses of finding 0 are not what its kind says"]
        );
        let unruled = store(&t, &[], &f);
        let two_values = Finding::new(Found::TwoValues, f4, f2);
        assert!(!verify(&unruled, Found::TwoValues, &[two_values], budget)
            .unwrap()
            .is_empty());
        assert_eq!(verify(&unruled, Found::TwoValues, &[], budget), Ok(vec![]));
        let _ = f1;
        // The faults of a list come before the budget; at most eight are given.
        let wrong = [no; 20];
        assert_eq!(verify(&s, Found::Agrees, &wrong, 0).unwrap().len(), 8);
        assert_eq!(
            verify(&s, Found::Agrees, &[], 5),
            Err(Error::BudgetSpent { budget: 5 })
        );
    }

    #[test]
    fn the_recount_is_by_stretches_of_one_subject_and_relation() {
        // Sixteen statements in two stretches of eight: 2 x 28 comparisons, not 120.
        let s = store(&two(), &[0, 1], &universe());
        for k in KINDS {
            let good = all(&s, k);
            assert_eq!(good, plain(&s, k));
            assert_eq!(
                verify(&s, k, &good, 55),
                Err(Error::BudgetSpent { budget: 55 })
            );
            assert_eq!(verify(&s, k, &good, 56), Ok(vec![]));
        }
        assert_eq!(counts(&s), [8, 16, 8]);
    }

    #[test]
    fn findings_as_bytes() {
        let (t, f) = (table(), e2());
        let s = store(&t, &[1], &f);
        assert_eq!(findings_bytes(&[]), b"findings 0     \n");
        assert_eq!(
            findings_digest(&[]),
            "ae181a0fbcc660bc92c0851bdd3249fc875d1c56bada58031fd93a3646761917"
        );
        let list = all(&s, Found::Denied);
        let bytes = findings_bytes(&list);
        assert_eq!(bytes.len(), 16 + 2 * 184);
        assert!(bytes.starts_with(b"findings 2     \n"));
        assert_eq!(bytes[16..24], 1u64.to_le_bytes());
        let mut first = Vec::new();
        list[0].first().write(&mut first);
        assert_eq!(bytes[24..24 + WIDTH], first[..]);
        assert_eq!(findings_digest(&list), hex(&sha256(&bytes)));
        let kinds = KINDS.map(|k| findings_bytes(&[Finding::new(k, f[0], f[1])])[16]);
        assert_eq!(kinds, [0, 1, 2]);
        for k in KINDS {
            assert!(all(&s, k).iter().all(|g| g.found() == k));
            assert_eq!(Finding::new(k, f[0], f[1]).found(), k);
        }
        assert_eq!(s.digest(), hex(&sha256(&s.bytes())));
    }
}
