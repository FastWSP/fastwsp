//! `score`: the table of true against given classes, and precision, recall and F1 from its counts.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - SCORE-CONFUSION the table of true against given classes, and precision, recall and F1 from its counts: [`Confusion`], [`ClassCounts`], [`ClassMean`], [`confusion`], [`check_confusion`], [`MAX_CLASSES`], implemented
//! - SCORE-PAIRS-IN-ORDER the share of (high, low) pairs a score puts in order, a tied pair one half: [`PairsFold`], [`PairsInOrder`], [`pairs_in_order`], [`check_pairs`], [`MAX_SCORES`], implemented
//!
//! Every number here is a count or an exact fraction of counts; nothing is rounded. A share whose
//! denominator is 0 is given as none, never as 0, and a mean over classes is given both ways:
//! over the classes where the share is defined, and over all with none counted as 0.

use crate::ground::num::Rational;
use crate::ground::text::{field, hex, sha256, Fields};
use crate::Error;
use std::cmp::Ordering;
use std::collections::BTreeMap;

const TABLE: &str = "a confusion table";
const TABLE_BYTES: &str = "a confusion table read from bytes";
const MEAN: &str = "a mean over classes";
const COUNTS: &str = "class counts";
const PAIRS: &str = "pairs in order";
const PAIRS_BYTES: &str = "pairs in order read from bytes";

/// The largest number of classes a [`Confusion`] takes. A table holds one count for each pair of
/// classes, 8 bytes each, so the largest is 8,388,608 bytes whatever the number of items.
///
/// # Example
///
/// ```
/// use fastwsp::measure::score::{Confusion, MAX_CLASSES};
/// assert!(Confusion::new(MAX_CLASSES).is_ok());
/// assert!(Confusion::new(MAX_CLASSES + 1).is_err());
/// ```
pub const MAX_CLASSES: usize = 1024;

/// `n / d` as an exact fraction, or none where `d` is 0.
fn share(n: u128, d: u128) -> Option<Rational> {
    if d == 0 {
        return None;
    }
    Rational::new(i128::try_from(n).ok()?, i128::try_from(d).ok()?).ok()
}

/// The three counts of one class, or of any two sets: how many are in both, how many only in the
/// given set and how many only in the true set. Precision, recall and F1 are each one division of
/// them, exact, and none where the denominator is 0.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::score::ClassCounts;
/// let c = ClassCounts::new(3, 2, 0)?;
/// assert_eq!(c.precision(), Some(Rational::new(3, 5)?));
/// assert_eq!(c.recall(), Some(Rational::new(1, 1)?));
/// assert_eq!(c.f1(), Some(Rational::new(3, 4)?));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ClassCounts {
    both: u64,
    given_only: u64,
    true_only: u64,
}

impl ClassCounts {
    /// The counts of a class. Refused with `Overflow` where their sum does not fit 64 bits.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::ClassCounts;
    /// assert_eq!(ClassCounts::new(5, 10, 5)?.both(), 5);
    /// assert!(ClassCounts::new(u64::MAX, 1, 0).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(both: u64, given_only: u64, true_only: u64) -> Result<Self, Error> {
        both.checked_add(given_only)
            .and_then(|s| s.checked_add(true_only))
            .ok_or(Error::Overflow { operation: COUNTS })?;
        Ok(Self {
            both,
            given_only,
            true_only,
        })
    }

    /// How many are in both the true set and the given set.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::ClassCounts;
    /// assert_eq!(ClassCounts::new(5, 10, 7)?.both(), 5);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn both(&self) -> u64 {
        self.both
    }

    /// How many are in the given set and not in the true set.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::ClassCounts;
    /// assert_eq!(ClassCounts::new(5, 10, 7)?.given_only(), 10);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn given_only(&self) -> u64 {
        self.given_only
    }

    /// How many are in the true set and not in the given set.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::ClassCounts;
    /// assert_eq!(ClassCounts::new(5, 10, 7)?.true_only(), 7);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn true_only(&self) -> u64 {
        self.true_only
    }

    /// Precision, `both / (both + given_only)`: the share of the given set that is true. None
    /// where nothing was given.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::ClassCounts;
    /// assert_eq!(ClassCounts::new(5, 10, 5)?.precision(), Some(Rational::new(1, 3)?));
    /// assert_eq!(ClassCounts::new(0, 0, 2)?.precision(), None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn precision(&self) -> Option<Rational> {
        let both = u128::from(self.both);
        share(both, both + u128::from(self.given_only))
    }

    /// Recall, `both / (both + true_only)`: the share of the true set that was given. None where
    /// the true set is empty.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::ClassCounts;
    /// assert_eq!(ClassCounts::new(5, 10, 5)?.recall(), Some(Rational::new(1, 2)?));
    /// assert_eq!(ClassCounts::new(0, 2, 0)?.recall(), None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn recall(&self) -> Option<Rational> {
        let both = u128::from(self.both);
        share(both, both + u128::from(self.true_only))
    }

    /// F1, `2 both / (2 both + given_only + true_only)`: one less the two sets' symmetric
    /// difference over the sum of their sizes. Where precision and recall are both defined and not
    /// both 0 it is their harmonic mean. None only where the three counts are all 0.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::ClassCounts;
    /// assert_eq!(ClassCounts::new(5, 10, 5)?.f1(), Some(Rational::new(2, 5)?));
    /// assert_eq!(ClassCounts::new(0, 0, 2)?.f1(), Some(Rational::new(0, 1)?));
    /// assert_eq!(ClassCounts::new(0, 0, 0)?.f1(), None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn f1(&self) -> Option<Rational> {
        let twice = 2 * u128::from(self.both);
        share(
            twice,
            twice + u128::from(self.given_only) + u128::from(self.true_only),
        )
    }
}

/// One share (precision, recall or F1) over the classes of a table: its sum over the classes where
/// it is defined, how many classes that is, and the mean both ways.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::score::confusion;
/// // Class 2 is never given, so its precision is none.
/// let m = confusion(&[0, 0, 1, 2], &[0, 1, 1, 1], 3)?.mean_precision()?;
/// assert_eq!((m.defined(), m.classes()), (2, 3));
/// assert_eq!(m.sum(), Rational::new(4, 3)?);
/// assert_eq!(m.over_defined(), Some(Rational::new(2, 3)?));
/// assert_eq!(m.over_all(), Rational::new(4, 9)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ClassMean {
    sum: Rational,
    defined: u64,
    classes: u64,
    over_defined: Option<Rational>,
    over_all: Rational,
}

impl ClassMean {
    /// The sum of the share over the classes where it is defined.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::confusion;
    /// let m = confusion(&[0, 1], &[0, 0], 2)?.mean_recall()?;
    /// assert_eq!(m.sum(), Rational::new(1, 1)?);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn sum(&self) -> Rational {
        self.sum
    }

    /// How many classes have the share defined.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::confusion;
    /// assert_eq!(confusion(&[0, 1], &[0, 0], 2)?.mean_precision()?.defined(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn defined(&self) -> u64 {
        self.defined
    }

    /// How many classes the table has.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::confusion;
    /// assert_eq!(confusion(&[0, 1], &[0, 0], 2)?.mean_precision()?.classes(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn classes(&self) -> u64 {
        self.classes
    }

    /// The mean over the classes where the share is defined, `sum / defined`. None where it is
    /// defined for no class.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::{confusion, Confusion};
    /// let m = confusion(&[0, 1], &[0, 0], 2)?.mean_precision()?;
    /// assert_eq!(m.over_defined(), Some(Rational::new(1, 2)?));
    /// assert_eq!(Confusion::new(2)?.mean_precision()?.over_defined(), None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn over_defined(&self) -> Option<Rational> {
        self.over_defined
    }

    /// The mean over all classes, `sum / classes`: a share that is not defined counts as 0.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::confusion;
    /// let m = confusion(&[0, 1], &[0, 0], 2)?.mean_precision()?;
    /// assert_eq!(m.over_all(), Rational::new(1, 4)?);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn over_all(&self) -> Rational {
        self.over_all
    }
}

/// The table of true against given classes: the cell `(truth, given)` counts the items whose true
/// class is `truth` and whose given class is `given`, classes numbered from 0. It is a fold: items
/// are added one at a time or by count, two tables of the same classes merge, and any cut and any
/// order of the items gives the same table, the same bytes and the same digest. It holds
/// `classes * classes` counts and nothing that grows with the items.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::score::Confusion;
/// let mut t = Confusion::new(2)?;
/// t.add_all(&[0, 0, 1], &[0, 1, 1])?;
/// assert_eq!((t.items(), t.agreed()), (3, 2));
/// assert_eq!(t.class(1)?.precision(), Some(Rational::new(1, 2)?));
/// assert_eq!(t.pooled(), Some(Rational::new(2, 3)?));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Confusion {
    classes: usize,
    cells: Vec<u64>,
    items: u64,
}

impl Confusion {
    /// An empty table of `classes` classes. Refused with `OutsideDomain` for no class or more than
    /// [`MAX_CLASSES`].
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::Confusion;
    /// assert_eq!(Confusion::new(3)?.classes(), 3);
    /// assert!(Confusion::new(0).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(classes: usize) -> Result<Self, Error> {
        if classes == 0 || classes > MAX_CLASSES {
            return Err(Error::OutsideDomain {
                operation: TABLE,
                reason: format!("it has {classes} classes, and a table has 1 to {MAX_CLASSES}"),
            });
        }
        Ok(Self {
            classes,
            cells: vec![0; classes * classes],
            items: 0,
        })
    }

    /// The place of a cell, refused where either class is not one of the table's.
    fn at(&self, truth: usize, given: usize) -> Result<usize, Error> {
        match [truth, given].into_iter().find(|c| *c >= self.classes) {
            Some(c) => Err(Error::OutsideDomain {
                operation: TABLE,
                reason: format!(
                    "the class {c} is not below the number of classes, {}",
                    self.classes
                ),
            }),
            None => Ok(truth * self.classes + given),
        }
    }

    /// One more item of true class `truth` given class `given`. Refused with `OutsideDomain` for a
    /// class that is not the table's, and with `Overflow` where the items would pass 64 bits; a
    /// refused call changes nothing.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::Confusion;
    /// let mut t = Confusion::new(2)?;
    /// t.add(0, 1)?;
    /// assert_eq!(t.count(0, 1)?, 1);
    /// assert!(t.add(2, 0).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn add(&mut self, truth: usize, given: usize) -> Result<(), Error> {
        self.add_count(truth, given, 1)
    }

    /// `count` more items of true class `truth` given class `given`: what [`Confusion::add`] gives
    /// called that many times. A count of 0 changes nothing. Refused as [`Confusion::add`] is.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::Confusion;
    /// let mut t = Confusion::new(2)?;
    /// t.add_count(1, 1, 19)?;
    /// assert_eq!((t.count(1, 1)?, t.items()), (19, 19));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn add_count(&mut self, truth: usize, given: usize, count: u64) -> Result<(), Error> {
        let at = self.at(truth, given)?;
        let items = self
            .items
            .checked_add(count)
            .ok_or(Error::Overflow { operation: TABLE })?;
        if let Some(cell) = self.cells.get_mut(at) {
            *cell += count;
            self.items = items;
        }
        Ok(())
    }

    /// Every item of two lists, the true class and the given class of each. Refused with
    /// `OutsideDomain` for lists of different lengths or a class that is not the table's, and with
    /// `Overflow` where the items would pass 64 bits; a refused call changes nothing.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::Confusion;
    /// let mut t = Confusion::new(2)?;
    /// t.add_all(&[0, 1, 1], &[0, 0, 1])?;
    /// assert_eq!(t.counts(), &[1, 0, 1, 1]);
    /// assert!(t.add_all(&[0], &[]).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn add_all(&mut self, truth: &[usize], given: &[usize]) -> Result<(), Error> {
        if truth.len() != given.len() {
            return Err(Error::OutsideDomain {
                operation: TABLE,
                reason: format!(
                    "{} true classes and {} given classes",
                    truth.len(),
                    given.len()
                ),
            });
        }
        for (t, g) in truth.iter().zip(given) {
            self.at(*t, *g)?;
        }
        u64::try_from(truth.len())
            .ok()
            .and_then(|n| self.items.checked_add(n))
            .ok_or(Error::Overflow { operation: TABLE })?;
        for (t, g) in truth.iter().zip(given) {
            self.add_count(*t, *g, 1)?;
        }
        Ok(())
    }

    /// The items of another table of the same classes added to this one: the table of the two
    /// streams together, in any order. Refused with `OutsideDomain` for another number of classes
    /// and with `Overflow` where the items would pass 64 bits; a refused call changes nothing.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::{confusion, Confusion};
    /// let mut left = confusion(&[0, 1], &[0, 0], 2)?;
    /// left.merge(&confusion(&[1], &[1], 2)?)?;
    /// assert_eq!(left, confusion(&[0, 1, 1], &[0, 0, 1], 2)?);
    /// assert!(left.merge(&Confusion::new(3)?).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        if self.classes != other.classes {
            return Err(Error::OutsideDomain {
                operation: TABLE,
                reason: format!(
                    "a table of {} classes and one of {}",
                    self.classes, other.classes
                ),
            });
        }
        self.items = self
            .items
            .checked_add(other.items)
            .ok_or(Error::Overflow { operation: TABLE })?;
        for (cell, more) in self.cells.iter_mut().zip(&other.cells) {
            *cell += more;
        }
        Ok(())
    }

    /// The number of classes.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::Confusion;
    /// assert_eq!(Confusion::new(4)?.classes(), 4);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn classes(&self) -> usize {
        self.classes
    }

    /// The number of items: the sum of every cell.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::confusion;
    /// assert_eq!(confusion(&[0, 1, 1], &[0, 0, 1], 2)?.items(), 3);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn items(&self) -> u64 {
        self.items
    }

    /// The number of items given their true class: the sum of the cells `(c, c)`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::confusion;
    /// assert_eq!(confusion(&[0, 1, 1], &[0, 0, 1], 2)?.agreed(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn agreed(&self) -> u64 {
        self.cells.iter().step_by(self.classes + 1).sum()
    }

    /// The count of one cell. Refused with `OutsideDomain` for a class that is not the table's.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::confusion;
    /// let t = confusion(&[0, 1, 1], &[0, 0, 1], 2)?;
    /// assert_eq!(t.count(1, 0)?, 1);
    /// assert!(t.count(0, 2).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn count(&self, truth: usize, given: usize) -> Result<u64, Error> {
        let at = self.at(truth, given)?;
        Ok(self.cells.get(at).copied().unwrap_or(0))
    }

    /// Every cell, row by row: the cell `(truth, given)` is at `truth * classes + given`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::confusion;
    /// assert_eq!(confusion(&[0, 1, 1], &[0, 0, 1], 2)?.counts(), &[1, 0, 1, 1]);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn counts(&self) -> &[u64] {
        &self.cells
    }

    /// The three counts of one class: `both` its cell `(c, c)`, `true_only` the rest of its row
    /// and `given_only` the rest of its column. Refused with `OutsideDomain` for a class that is
    /// not the table's.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::{confusion, ClassCounts};
    /// let t = confusion(&[0, 1, 1], &[0, 0, 1], 2)?;
    /// assert_eq!(t.class(0)?, ClassCounts::new(1, 1, 0)?);
    /// assert_eq!(t.class(1)?, ClassCounts::new(1, 0, 1)?);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn class(&self, class: usize) -> Result<ClassCounts, Error> {
        let at = self.at(class, class)?;
        let k = self.classes;
        let both = self.cells.get(at).copied().unwrap_or(0);
        let row: u64 = self.cells.iter().skip(class * k).take(k).sum();
        let column: u64 = self.cells.iter().skip(class).step_by(k).sum();
        Ok(ClassCounts {
            both,
            given_only: column - both,
            true_only: row - both,
        })
    }

    /// The share of the items given their true class, `agreed / items`: with one class an item,
    /// precision, recall and F1 pooled over the classes are this one number. None for no items.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::{confusion, Confusion};
    /// assert_eq!(confusion(&[0, 1, 1], &[0, 0, 1], 2)?.pooled(), Some(Rational::new(2, 3)?));
    /// assert_eq!(Confusion::new(2)?.pooled(), None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn pooled(&self) -> Option<Rational> {
        share(u128::from(self.agreed()), u128::from(self.items))
    }

    /// One share over the classes, summed and divided by checked operations.
    fn mean(&self, of: impl Fn(&ClassCounts) -> Option<Rational>) -> Result<ClassMean, Error> {
        let over = |_| Error::Overflow { operation: MEAN };
        let mut sum = Rational::integer(0);
        let mut defined = 0u64;
        for class in 0..self.classes {
            if let Some(s) = of(&self.class(class)?) {
                sum = sum.checked_add(&s).map_err(over)?;
                defined += 1;
            }
        }
        let classes =
            u64::try_from(self.classes).map_err(|_| Error::Overflow { operation: MEAN })?;
        let by = |n: u64| sum.checked_div(&Rational::integer(i128::from(n)));
        Ok(ClassMean {
            sum,
            defined,
            classes,
            over_defined: match defined {
                0 => None,
                n => Some(by(n).map_err(over)?),
            },
            over_all: by(classes).map_err(over)?,
        })
    }

    /// Precision over the classes. The shares are summed in the order of the classes, each step
    /// taken over the least common multiple of the two denominators before it is reduced.
    /// Refused with `Overflow` where that multiple, or the numerator over it, passes 127 bits, or
    /// where either mean does not fit an exact fraction. A step can be refused where its reduced
    /// value would fit, and so can a sum that would fit whole, so renaming the classes can turn a
    /// mean into a refusal or a refusal into a mean; it never gives another value.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::confusion;
    /// let m = confusion(&[0, 0, 1, 1], &[0, 1, 1, 1], 2)?.mean_precision()?;
    /// assert_eq!(m.over_all(), Rational::new(5, 6)?);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn mean_precision(&self) -> Result<ClassMean, Error> {
        self.mean(ClassCounts::precision)
    }

    /// Recall over the classes. Refused as [`Confusion::mean_precision`] is.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::confusion;
    /// let m = confusion(&[0, 0, 1, 1], &[0, 1, 1, 1], 2)?.mean_recall()?;
    /// assert_eq!(m.over_all(), Rational::new(3, 4)?);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn mean_recall(&self) -> Result<ClassMean, Error> {
        self.mean(ClassCounts::recall)
    }

    /// F1 over the classes: the mean of the per-class F1, not the F1 of the mean precision and the
    /// mean recall, which is never the smaller of the two. Refused as
    /// [`Confusion::mean_precision`] is.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::confusion;
    /// let m = confusion(&[0, 0, 1, 1], &[0, 1, 1, 1], 2)?.mean_f1()?;
    /// assert_eq!(m.over_all(), Rational::new(11, 15)?);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn mean_f1(&self) -> Result<ClassMean, Error> {
        self.mean(ClassCounts::f1)
    }

    /// The table as ledger fields: `record score-confusion`, `classes`, `items`, and one `cell`
    /// for each count above 0, row by row, as `<truth> <given> <count>`. A count of 0 is never
    /// written, so equal tables have equal bytes. [`Confusion::read`] reads them back. A `cell`
    /// is at most 39 bytes and the three fields before the cells at most 71, so a table of
    /// [`MAX_CLASSES`] classes with every count above 0 writes up to 40,894,535 bytes, about five
    /// times what the table itself holds.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::confusion;
    /// let t = confusion(&[0, 1], &[0, 0], 2)?;
    /// let text = "record 15\nscore-confusion\nclasses 1\n2\nitems 1\n2\ncell 5\n0 0 1\ncell 5\n1 0 1\n";
    /// assert_eq!(t.bytes(), text.as_bytes());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "score-confusion");
        out.extend(field("classes", &self.classes.to_string()));
        out.extend(field("items", &self.items.to_string()));
        for (at, n) in self.cells.iter().enumerate().filter(|(_, n)| **n > 0) {
            let cell = format!("{} {} {n}", at / self.classes, at % self.classes);
            out.extend(field("cell", &cell));
        }
        out
    }

    /// The SHA-256 of [`Confusion::bytes`], in hex.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::confusion;
    /// let (a, b) = (confusion(&[0, 1], &[0, 0], 2)?, confusion(&[1, 0], &[0, 0], 2)?);
    /// assert_eq!(a.digest(), b.digest());
    /// assert_eq!(a.digest().len(), 64);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// A table read back from [`Confusion::bytes`]. Beside the table it writes the bytes once
    /// more, to compare them with what it was given. Refused with `OutsideDomain`, naming what does
    /// not read: what is not ledger fields, a field missing or out of place, a number of classes
    /// that is not a table's, a cell that is not two classes of the table and a count above 0,
    /// cells out of order, cells that do not sum to `items`, and bytes that do not write back the
    /// same.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::{confusion, Confusion};
    /// let t = confusion(&[0, 1, 1], &[0, 0, 1], 2)?;
    /// assert_eq!(Confusion::read(&t.bytes())?, t);
    /// assert!(Confusion::read(b"").is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, TABLE_BYTES)?;
        f.header("score-confusion")?;
        let classes: usize = f.number("classes")?;
        if classes == 0 || classes > MAX_CLASSES {
            return Err(f.unread(format!(
                "it has {classes} classes, and a table has 1 to {MAX_CLASSES}"
            )));
        }
        let items: u64 = f.number("items")?;
        let mut table = Self {
            classes,
            cells: vec![0; classes * classes],
            items: 0,
        };
        let mut last = None;
        while let Some(value) = f.maybe("cell") {
            let mut parts = value.split(' ');
            let mut number = || parts.next().and_then(|p| p.parse::<u64>().ok());
            let read = (number(), number(), number(), parts.next());
            let cell = match read {
                (Some(t), Some(g), Some(n), None) if n > 0 => usize::try_from(t)
                    .ok()
                    .zip(usize::try_from(g).ok())
                    .filter(|(t, g)| *t < classes && *g < classes)
                    .map(|(t, g)| (t * classes + g, n)),
                _ => None,
            };
            let Some((at, n)) = cell else {
                return Err(f.unread(format!(
                    "a `cell` is not two classes of the table and a count above 0: {value:?}"
                )));
            };
            if last.is_some_and(|l| l >= at) {
                return Err(f.unread(format!("the `cell` {value:?} is out of order")));
            }
            last = Some(at);
            let (Some(total), Some(place)) = (table.items.checked_add(n), table.cells.get_mut(at))
            else {
                return Err(f.unread("its cells sum past the largest count"));
            };
            table.items = total;
            *place = n;
        }
        f.end()?;
        if table.items != items {
            return Err(f.unread(format!(
                "its cells sum to {} where `items` says {items}",
                table.items
            )));
        }
        f.written_back(&table.bytes(), bytes)?;
        Ok(table)
    }
}

/// The table of two lists, the true class and the given class of each item, over `classes`
/// classes. Refused with `OutsideDomain` for no class or more than [`MAX_CLASSES`], for lists of
/// different lengths and for a class that is not below `classes`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::score::confusion;
/// let t = confusion(&[0, 0, 0, 1, 1, 1, 2, 2], &[0, 0, 1, 1, 1, 1, 0, 1], 3)?;
/// assert_eq!(t.class(1)?.f1(), Some(Rational::new(3, 4)?));
/// assert_eq!(t.class(2)?.precision(), None);
/// assert_eq!(t.mean_f1()?.over_all(), Rational::new(17, 36)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn confusion(truth: &[usize], given: &[usize], classes: usize) -> Result<Confusion, Error> {
    let mut table = Confusion::new(classes)?;
    table.add_all(truth, given)?;
    Ok(table)
}

/// Whether `claim` is the table of the two lists, decided without building one: every item is
/// taken out of a copy of the claim's cells, and the claim holds when no cell is asked for more
/// than it has and the cells sum to the number of items. A table of more classes with the same
/// cells holds too: it is the table of the same lists at that number of classes. Refused with
/// `OutsideDomain` for lists of different lengths.
///
/// # Example
///
/// ```
/// use fastwsp::measure::score::{check_confusion, confusion};
/// let (truth, given) = ([0, 1, 1], [0, 0, 1]);
/// assert!(check_confusion(&truth, &given, &confusion(&truth, &given, 2)?)?);
/// assert!(!check_confusion(&truth, &given, &confusion(&given, &truth, 2)?)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_confusion(truth: &[usize], given: &[usize], claim: &Confusion) -> Result<bool, Error> {
    if truth.len() != given.len() {
        return Err(Error::OutsideDomain {
            operation: TABLE,
            reason: format!(
                "{} true classes and {} given classes",
                truth.len(),
                given.len()
            ),
        });
    }
    let classes = claim.classes();
    let mut left = claim.counts().to_vec();
    let total = left.iter().try_fold(0u64, |t, n| t.checked_add(*n));
    if total.is_none() || total != u64::try_from(truth.len()).ok() {
        return Ok(false);
    }
    for (t, g) in truth.iter().zip(given) {
        if *t >= classes || *g >= classes {
            return Ok(false);
        }
        match left.get_mut(*t * classes + *g) {
            Some(cell) if *cell > 0 => *cell -= 1,
            _ => return Ok(false),
        }
    }
    Ok(true)
}

/// The largest number of distinct scores a [`PairsFold`] holds, the two sides together. A fold
/// holds one entry a distinct score and nothing that grows with the items.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::score::{PairsFold, MAX_SCORES};
/// let mut fold = PairsFold::new();
/// for i in 0..MAX_SCORES as i128 {
///     fold.add_high(&Rational::integer(i))?;
/// }
/// assert!(fold.add_low(&Rational::integer(0)).is_ok());
/// assert!(fold.add_low(&Rational::integer(-1)).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub const MAX_SCORES: usize = 65_536;

/// The product of the two sides must stay below 2^126, so that twice a count of pairs, and every
/// sum of the three counts, fits an exact fraction.
const PAIRS_BELOW: u128 = 1 << 126;

/// `high · low`, refused with `Overflow` where it reaches 2^126.
fn pairs_of(high: u64, low: u64) -> Result<u128, Error> {
    let pairs = u128::from(high) * u128::from(low);
    if pairs < PAIRS_BELOW {
        Ok(pairs)
    } else {
        Err(Error::Overflow { operation: PAIRS })
    }
}

/// The pairs of a high side and a low side, folded by their scores: for each distinct score, how
/// many items of each side have it. Items are added one at a time or by count, two folds merge,
/// and any cut and any order of the items gives the same fold; [`PairsFold::result`] counts the
/// pairs in order. It holds one entry a distinct score, at most [`MAX_SCORES`], and never the
/// items. Scores are exact fractions in their own order.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::score::PairsFold;
/// let mut fold = PairsFold::new();
/// for s in [3, 5, 5, 9] {
///     fold.add_high(&Rational::integer(s))?;
/// }
/// for s in [1, 5, 7] {
///     fold.add_low(&Rational::integer(s))?;
/// }
/// let pairs = fold.result()?;
/// assert_eq!((pairs.greater(), pairs.tied(), pairs.less()), (6, 2, 4));
/// assert_eq!(pairs.share(), Some(Rational::new(7, 12)?));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PairsFold {
    counts: BTreeMap<Rational, (u64, u64)>,
    high: u64,
    low: u64,
}

impl PairsFold {
    /// An empty fold: no item on either side.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::PairsFold;
    /// let fold = PairsFold::new();
    /// assert_eq!((fold.high(), fold.low(), fold.scores()), (0, 0, 0));
    /// assert_eq!(fold, PairsFold::default());
    /// ```
    pub fn new() -> Self {
        Self::default()
    }

    /// `count` items of one side with this score; `high` says which side. Refused before
    /// anything changes.
    fn add(&mut self, score: &Rational, count: u64, high: bool) -> Result<(), Error> {
        if count == 0 {
            return Ok(());
        }
        if self.counts.len() >= MAX_SCORES && !self.counts.contains_key(score) {
            return Err(Error::OutsideDomain {
                operation: PAIRS,
                reason: format!(
                    "a fold holds at most {MAX_SCORES} distinct scores, and {score} would be one more"
                ),
            });
        }
        let side = if high { self.high } else { self.low };
        let side = side
            .checked_add(count)
            .ok_or(Error::Overflow { operation: PAIRS })?;
        let entry = self.counts.entry(*score).or_insert((0, 0));
        if high {
            entry.0 += count;
            self.high = side;
        } else {
            entry.1 += count;
            self.low = side;
        }
        Ok(())
    }

    /// One more item of the high side with this score. Refused with `OutsideDomain` where the
    /// score would be one past [`MAX_SCORES`] distinct ones, and with `Overflow` where the side's
    /// items would pass 64 bits; a refused call changes nothing.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::PairsFold;
    /// let mut fold = PairsFold::new();
    /// fold.add_high(&Rational::new(1, 2)?)?;
    /// assert_eq!((fold.high(), fold.scores()), (1, 1));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn add_high(&mut self, score: &Rational) -> Result<(), Error> {
        self.add(score, 1, true)
    }

    /// One more item of the low side with this score. Refused as [`PairsFold::add_high`] is.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::PairsFold;
    /// let mut fold = PairsFold::new();
    /// fold.add_low(&Rational::new(1, 3)?)?;
    /// assert_eq!((fold.low(), fold.scores()), (1, 1));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn add_low(&mut self, score: &Rational) -> Result<(), Error> {
        self.add(score, 1, false)
    }

    /// `count` more items of the high side with this score: what [`PairsFold::add_high`] gives
    /// called that many times. A count of 0 changes nothing and adds no score. Refused as
    /// [`PairsFold::add_high`] is.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::PairsFold;
    /// let mut fold = PairsFold::new();
    /// fold.add_high_count(&Rational::integer(1), u64::MAX)?;
    /// assert!(fold.add_high(&Rational::integer(2)).is_err());
    /// fold.add_high_count(&Rational::integer(2), 0)?;
    /// assert_eq!((fold.high(), fold.scores()), (u64::MAX, 1));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn add_high_count(&mut self, score: &Rational, count: u64) -> Result<(), Error> {
        self.add(score, count, true)
    }

    /// `count` more items of the low side with this score. As [`PairsFold::add_high_count`].
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::PairsFold;
    /// let mut fold = PairsFold::new();
    /// fold.add_low_count(&Rational::integer(0), 3)?;
    /// assert_eq!((fold.low(), fold.scores()), (3, 1));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn add_low_count(&mut self, score: &Rational, count: u64) -> Result<(), Error> {
        self.add(score, count, false)
    }

    /// The items of another fold added to this one: the fold of the two streams together, in any
    /// order. Refused with `OutsideDomain` where the two hold more than [`MAX_SCORES`] distinct
    /// scores together, and with `Overflow` where either side's items would pass 64 bits; a
    /// refused call changes nothing.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::{pairs_in_order, PairsFold};
    /// let q = |n: i128| Rational::integer(n);
    /// let mut left = PairsFold::new();
    /// left.add_high(&q(3))?;
    /// let mut right = PairsFold::new();
    /// right.add_low(&q(1))?;
    /// right.add_low(&q(5))?;
    /// left.merge(&right)?;
    /// assert_eq!(left.result()?, pairs_in_order(&[q(3)], &[q(1), q(5)])?);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn merge(&mut self, other: &Self) -> Result<(), Error> {
        let new = other
            .counts
            .keys()
            .filter(|s| !self.counts.contains_key(s))
            .count();
        let scores = self.counts.len() + new;
        if scores > MAX_SCORES {
            return Err(Error::OutsideDomain {
                operation: PAIRS,
                reason: format!(
                    "the two folds hold {scores} distinct scores together, and a fold holds at most {MAX_SCORES}"
                ),
            });
        }
        let over = || Error::Overflow { operation: PAIRS };
        let high = self.high.checked_add(other.high).ok_or_else(over)?;
        let low = self.low.checked_add(other.low).ok_or_else(over)?;
        for (score, (h, l)) in &other.counts {
            let entry = self.counts.entry(*score).or_insert((0, 0));
            entry.0 += h;
            entry.1 += l;
        }
        (self.high, self.low) = (high, low);
        Ok(())
    }

    /// The items of the high side.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::PairsFold;
    /// let mut fold = PairsFold::new();
    /// fold.add_high_count(&Rational::integer(4), 2)?;
    /// assert_eq!(fold.high(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn high(&self) -> u64 {
        self.high
    }

    /// The items of the low side.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::PairsFold;
    /// let mut fold = PairsFold::new();
    /// fold.add_low_count(&Rational::integer(4), 3)?;
    /// assert_eq!(fold.low(), 3);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn low(&self) -> u64 {
        self.low
    }

    /// How many distinct scores the fold holds, the two sides together.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::PairsFold;
    /// let mut fold = PairsFold::new();
    /// fold.add_high(&Rational::integer(4))?;
    /// fold.add_low(&Rational::integer(4))?;
    /// fold.add_low(&Rational::integer(1))?;
    /// assert_eq!(fold.scores(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn scores(&self) -> usize {
        self.counts.len()
    }

    /// The pairs counted: one walk over the scores in rising order, with the lows below each
    /// score kept as one running count. Refused with `Overflow` where `high · low` reaches 2^126.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::PairsFold;
    /// let mut fold = PairsFold::new();
    /// fold.add_high_count(&Rational::integer(1), 1 << 63)?;
    /// fold.add_low_count(&Rational::integer(0), 1 << 63)?;
    /// assert!(fold.result().is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn result(&self) -> Result<PairsInOrder, Error> {
        let pairs = pairs_of(self.high, self.low)?;
        let (mut greater, mut tied, mut below) = (0u128, 0u128, 0u128);
        for (h, l) in self.counts.values() {
            let (h, l) = (u128::from(*h), u128::from(*l));
            greater += h * below;
            tied += h * l;
            below += l;
        }
        Ok(PairsInOrder {
            greater,
            tied,
            less: pairs - greater - tied,
            high: self.high,
            low: self.low,
        })
    }
}

/// The pairs of one item of the high side and one of the low side, counted by how the score puts
/// them: `greater` where the high item scores above the low one, `tied` where the two score the
/// same, `less` where it scores below. They sum to `high · low`, which is below 2^126.
/// [`PairsInOrder::share`] is the share in order, a tied pair counted one half.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::score::PairsInOrder;
/// let pairs = PairsInOrder::new(6, 2, 4, 4, 3)?;
/// assert_eq!(pairs.twice(), 14);
/// assert_eq!(pairs.share(), Some(Rational::new(7, 12)?));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct PairsInOrder {
    greater: u128,
    tied: u128,
    less: u128,
    high: u64,
    low: u64,
}

impl PairsInOrder {
    /// The five counts. Refused with `Overflow` where `high · low` reaches 2^126, and with
    /// `OutsideDomain` where `greater + tied + less` is not `high · low`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::PairsInOrder;
    /// assert!(PairsInOrder::new(0, 6, 0, 2, 3).is_ok());
    /// assert!(PairsInOrder::new(1, 0, 0, 1, 2).is_err());
    /// assert!(PairsInOrder::new(0, 0, 0, 1 << 63, 1 << 63).is_err());
    /// ```
    pub fn new(greater: u128, tied: u128, less: u128, high: u64, low: u64) -> Result<Self, Error> {
        let pairs = pairs_of(high, low)?;
        let sum = greater.checked_add(tied).and_then(|s| s.checked_add(less));
        if sum != Some(pairs) {
            return Err(Error::OutsideDomain {
                operation: PAIRS,
                reason: format!("greater, tied and less do not sum to high times low, {pairs}"),
            });
        }
        Ok(Self {
            greater,
            tied,
            less,
            high,
            low,
        })
    }

    /// The pairs whose high item scores above the low one.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::PairsInOrder;
    /// assert_eq!(PairsInOrder::new(6, 2, 4, 4, 3)?.greater(), 6);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn greater(&self) -> u128 {
        self.greater
    }

    /// The pairs whose two items score the same.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::PairsInOrder;
    /// assert_eq!(PairsInOrder::new(6, 2, 4, 4, 3)?.tied(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn tied(&self) -> u128 {
        self.tied
    }

    /// The pairs whose high item scores below the low one.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::PairsInOrder;
    /// assert_eq!(PairsInOrder::new(6, 2, 4, 4, 3)?.less(), 4);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn less(&self) -> u128 {
        self.less
    }

    /// The items of the high side.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::PairsInOrder;
    /// assert_eq!(PairsInOrder::new(6, 2, 4, 4, 3)?.high(), 4);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn high(&self) -> u64 {
        self.high
    }

    /// The items of the low side.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::PairsInOrder;
    /// assert_eq!(PairsInOrder::new(6, 2, 4, 4, 3)?.low(), 3);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn low(&self) -> u64 {
        self.low
    }

    /// `2 · greater + tied`: the pairs in order counted in halves, a tied pair one half. Below
    /// 2^127, since `high · low` is below 2^126.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::PairsInOrder;
    /// assert_eq!(PairsInOrder::new(6, 2, 4, 4, 3)?.twice(), 14);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub const fn twice(&self) -> u128 {
        2 * self.greater + self.tied
    }

    /// The share of the pairs in order, a tied pair counted one half: `twice / (2 · high · low)`,
    /// an exact fraction between 0 and 1. None where there is no pair.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::Rational;
    /// use fastwsp::measure::score::PairsInOrder;
    /// assert_eq!(PairsInOrder::new(0, 6, 0, 2, 3)?.share(), Some(Rational::new(1, 2)?));
    /// assert_eq!(PairsInOrder::new(0, 0, 0, 0, 3)?.share(), None);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn share(&self) -> Option<Rational> {
        let pairs = u128::from(self.high) * u128::from(self.low);
        share(self.twice(), 2 * pairs)
    }

    /// The counts as ledger fields: `record score-pairs-in-order`, `high`, `low`, `greater`,
    /// `tied` and `less`, each number in decimal. [`PairsInOrder::read`] reads them back.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::PairsInOrder;
    /// let text = "record 20\nscore-pairs-in-order\nhigh 1\n1\nlow 1\n2\ngreater 1\n2\ntied 1\n0\nless 1\n0\n";
    /// assert_eq!(PairsInOrder::new(2, 0, 0, 1, 2)?.bytes(), text.as_bytes());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = field("record", "score-pairs-in-order");
        out.extend(field("high", &self.high.to_string()));
        out.extend(field("low", &self.low.to_string()));
        out.extend(field("greater", &self.greater.to_string()));
        out.extend(field("tied", &self.tied.to_string()));
        out.extend(field("less", &self.less.to_string()));
        out
    }

    /// The SHA-256 of [`PairsInOrder::bytes`], in hex.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::PairsInOrder;
    /// assert_eq!(PairsInOrder::new(6, 2, 4, 4, 3)?.digest().len(), 64);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// Counts read back from [`PairsInOrder::bytes`]. Refused with `OutsideDomain`, naming what
    /// does not read: what is not ledger fields, a field missing, out of place or not a whole
    /// number, counts that [`PairsInOrder::new`] refuses, and bytes that do not write back the
    /// same.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::measure::score::PairsInOrder;
    /// let pairs = PairsInOrder::new(6, 2, 4, 4, 3)?;
    /// assert_eq!(PairsInOrder::read(&pairs.bytes())?, pairs);
    /// assert!(PairsInOrder::read(b"").is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(bytes: &[u8]) -> Result<Self, Error> {
        let mut f = Fields::of(bytes, PAIRS_BYTES)?;
        f.header("score-pairs-in-order")?;
        let high: u64 = f.number("high")?;
        let low: u64 = f.number("low")?;
        let greater: u128 = f.number("greater")?;
        let tied: u128 = f.number("tied")?;
        let less: u128 = f.number("less")?;
        f.end()?;
        let pairs = Self::new(greater, tied, less, high, low).map_err(|e| match e {
            Error::OutsideDomain { reason, .. } => f.unread(reason),
            _ => f.unread("high times low reaches 2^126"),
        })?;
        f.written_back(&pairs.bytes(), bytes)?;
        Ok(pairs)
    }
}

/// The pairs of two lists of scores, one item of `high` with one of `low`, counted by how the
/// scores put them, through one [`PairsFold`]. Refused with `OutsideDomain` where the two lists
/// hold more than [`MAX_SCORES`] distinct scores together.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::score::pairs_in_order;
/// let q = |n: i128, d: i128| Rational::new(n, d);
/// let pairs = pairs_in_order(&[q(1, 2)?], &[q(1, 3)?, q(1, 2)?, q(2, 3)?])?;
/// assert_eq!((pairs.greater(), pairs.tied(), pairs.less()), (1, 1, 1));
/// assert_eq!(pairs.share(), Some(q(1, 2)?));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn pairs_in_order(high: &[Rational], low: &[Rational]) -> Result<PairsInOrder, Error> {
    let mut fold = PairsFold::new();
    for score in high {
        fold.add_high(score)?;
    }
    for score in low {
        fold.add_low(score)?;
    }
    fold.result()
}

/// Whether `claim` is the pairs of the two lists, decided without a fold: every pair is compared
/// once, and three counts are kept. The claim holds when its sides are the lists' lengths and its
/// three counts are the ones found. Refused with `BudgetSpent`, before any pair is compared, where
/// the pairs, `len(high) · len(low)`, are more than `budget`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::measure::score::{check_pairs, pairs_in_order, PairsInOrder};
/// let (high, low) = ([1, 2].map(Rational::integer), [1, 2].map(Rational::integer));
/// let claim = pairs_in_order(&high, &low)?;
/// assert!(check_pairs(&high, &low, &claim, 4)?);
/// assert!(!check_pairs(&high, &low, &PairsInOrder::new(2, 1, 1, 2, 2)?, 4)?);
/// assert!(check_pairs(&high, &low, &claim, 3).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_pairs(
    high: &[Rational],
    low: &[Rational],
    claim: &PairsInOrder,
    budget: u32,
) -> Result<bool, Error> {
    let lengths = (u64::try_from(high.len()), u64::try_from(low.len()));
    let (Ok(h), Ok(l)) = lengths else {
        return Err(Error::BudgetSpent { budget });
    };
    let pairs = u128::from(h) * u128::from(l);
    if pairs > u128::from(budget) {
        return Err(Error::BudgetSpent { budget });
    }
    if (claim.high(), claim.low()) != (h, l) {
        return Ok(false);
    }
    let sum = claim.greater().checked_add(claim.tied());
    if sum.and_then(|s| s.checked_add(claim.less())) != Some(pairs) {
        return Ok(false);
    }
    let (mut above, mut same, mut below) = (0u128, 0u128, 0u128);
    for x in high {
        for y in low {
            match x.cmp(y) {
                Ordering::Greater => above += 1,
                Ordering::Equal => same += 1,
                Ordering::Less => below += 1,
            }
        }
    }
    Ok((above, same, below) == (claim.greater(), claim.tied(), claim.less()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn table(classes: usize, cells: &[(usize, usize, u64)]) -> Confusion {
        let mut t = Confusion::new(classes).unwrap();
        for (truth, given, n) in cells {
            t.add_count(*truth, *given, *n).unwrap();
        }
        t
    }

    /// A table of Opitz & Burst as they print it: `m[i][j]` counts the items given class `i`
    /// whose true class is `j`.
    fn printed(m: [[u64; 2]; 2]) -> Confusion {
        table(
            2,
            &[
                (0, 0, m[0][0]),
                (1, 0, m[0][1]),
                (0, 1, m[1][0]),
                (1, 1, m[1][1]),
            ],
        )
    }

    fn shares(c: ClassCounts) -> (Option<Rational>, Option<Rational>, Option<Rational>) {
        (c.precision(), c.recall(), c.f1())
    }

    fn outside(e: &Error) -> bool {
        matches!(e, Error::OutsideDomain { operation, .. } if *operation == TABLE)
    }

    #[test]
    fn opitz_and_burst_table_1() {
        let t = printed([[5, 10], [5, 10]]);
        assert_eq!(t.class(0).unwrap(), ClassCounts::new(5, 10, 5).unwrap());
        assert_eq!(
            shares(t.class(0).unwrap()),
            (Some(q(1, 3)), Some(q(1, 2)), Some(q(2, 5)))
        );
        assert_eq!(t.class(1).unwrap(), ClassCounts::new(10, 5, 10).unwrap());
        assert_eq!(
            shares(t.class(1).unwrap()),
            (Some(q(2, 3)), Some(q(1, 2)), Some(q(4, 7)))
        );
        assert_eq!(t.mean_precision().unwrap().over_all(), q(1, 2));
        assert_eq!(t.mean_recall().unwrap().over_all(), q(1, 2));
        let f1 = t.mean_f1().unwrap().over_all();
        assert_eq!(f1, q(17, 35));
        // Printed as 0.49, and the F1 of the two means as 0.5.
        assert_eq!(f1.round(2).unwrap(), q(49, 100));
        assert_eq!((t.items(), t.agreed(), t.pooled()), (30, 15, Some(q(1, 2))));
    }

    #[test]
    fn opitz_and_burst_table_2() {
        let t = printed([[1, 1], [9, 19]]);
        assert_eq!(t.class(0).unwrap(), ClassCounts::new(1, 1, 9).unwrap());
        assert_eq!(
            shares(t.class(0).unwrap()),
            (Some(q(1, 2)), Some(q(1, 10)), Some(q(1, 6)))
        );
        assert_eq!(t.class(1).unwrap(), ClassCounts::new(19, 9, 1).unwrap());
        assert_eq!(
            shares(t.class(1).unwrap()),
            (Some(q(19, 28)), Some(q(19, 20)), Some(q(19, 24)))
        );
        let (p, r) = (
            t.mean_precision().unwrap().over_all(),
            t.mean_recall().unwrap().over_all(),
        );
        assert_eq!((p, r), (q(33, 56), q(21, 40)));
        let f1 = t.mean_f1().unwrap().over_all();
        assert_eq!(f1, q(23, 48));
        assert_eq!(f1.round(2).unwrap(), q(48, 100));
        // The other macro number is the caller's to form and never the smaller. It is printed as
        // 0.55: the first two decimals of 0.5553, not its rounding.
        let two = q(2, 1).checked_mul(&p).unwrap().checked_mul(&r).unwrap();
        let of_means = two.checked_div(&p.checked_add(&r).unwrap()).unwrap();
        assert_eq!(of_means, q(231, 416));
        assert!(of_means >= q(55, 100) && of_means < q(56, 100));
        assert!(of_means >= f1);
        assert_eq!(t.pooled(), Some(q(2, 3)));
    }

    #[test]
    fn opitz_and_burst_tables_3_and_4() {
        let t = printed([[100, 10_000], [0, 100]]);
        assert_eq!(
            shares(t.class(0).unwrap()),
            (Some(q(1, 101)), Some(q(1, 1)), Some(q(1, 51)))
        );
        assert_eq!(
            shares(t.class(1).unwrap()),
            (Some(q(1, 1)), Some(q(1, 101)), Some(q(1, 51)))
        );
        assert_eq!(t.mean_f1().unwrap().over_all(), q(1, 51));
        assert_eq!(q(1, 51).round(4).unwrap(), q(196, 10_000));
        assert_eq!(t.mean_precision().unwrap().over_all(), q(51, 101));
        assert_eq!(t.mean_recall().unwrap().over_all(), q(51, 101));
        assert_eq!(q(51, 101).round(3).unwrap(), q(505, 1000));
        assert_eq!(t.pooled(), Some(q(1, 51)));
        let t = printed([[100, 5000], [5000, 100]]);
        for class in 0..2 {
            let one = Some(q(1, 51));
            assert_eq!(shares(t.class(class).unwrap()), (one, one, one));
        }
        for mean in [t.mean_precision(), t.mean_recall(), t.mean_f1()] {
            let mean = mean.unwrap();
            assert_eq!(
                (mean.over_all(), mean.over_defined()),
                (q(1, 51), Some(q(1, 51)))
            );
        }
    }

    #[test]
    fn three_classes_one_never_given() {
        let t = table(3, &[(0, 0, 2), (0, 1, 1), (1, 1, 3), (2, 0, 1), (2, 1, 1)]);
        assert_eq!(t.class(0).unwrap(), ClassCounts::new(2, 1, 1).unwrap());
        assert_eq!(
            shares(t.class(0).unwrap()),
            (Some(q(2, 3)), Some(q(2, 3)), Some(q(2, 3)))
        );
        assert_eq!(t.class(1).unwrap(), ClassCounts::new(3, 2, 0).unwrap());
        assert_eq!(
            shares(t.class(1).unwrap()),
            (Some(q(3, 5)), Some(q(1, 1)), Some(q(3, 4)))
        );
        assert_eq!(t.class(2).unwrap(), ClassCounts::new(0, 0, 2).unwrap());
        assert_eq!(
            shares(t.class(2).unwrap()),
            (None, Some(q(0, 1)), Some(q(0, 1)))
        );
        let p = t.mean_precision().unwrap();
        assert_eq!((p.sum(), p.defined(), p.classes()), (q(19, 15), 2, 3));
        assert_eq!(
            (p.over_defined(), p.over_all()),
            (Some(q(19, 30)), q(19, 45))
        );
        let r = t.mean_recall().unwrap();
        assert_eq!((r.sum(), r.defined(), r.over_all()), (q(5, 3), 3, q(5, 9)));
        let f = t.mean_f1().unwrap();
        assert_eq!(
            (f.sum(), f.defined(), f.over_all()),
            (q(17, 12), 3, q(17, 36))
        );
        assert_eq!((t.items(), t.agreed(), t.pooled()), (8, 5, Some(q(5, 8))));
    }

    #[test]
    fn the_largest_count_and_the_empty_table() {
        let mut t = table(2, &[(0, 0, u64::MAX)]);
        assert_eq!(t.items(), u64::MAX);
        let one = Some(q(1, 1));
        assert_eq!(shares(t.class(0).unwrap()), (one, one, one));
        assert_eq!(shares(t.class(1).unwrap()), (None, None, None));
        for mean in [t.mean_precision(), t.mean_recall(), t.mean_f1()] {
            let m = mean.unwrap();
            assert_eq!((m.sum(), m.defined()), (q(1, 1), 1));
            assert_eq!((m.over_defined(), m.over_all()), (one, q(1, 2)));
        }
        assert_eq!(t.pooled(), one);
        let before = t.clone();
        assert_eq!(t.add(0, 0), Err(Error::Overflow { operation: TABLE }));
        assert_eq!(
            t.add_all(&[1], &[1]),
            Err(Error::Overflow { operation: TABLE })
        );
        assert_eq!(
            t.merge(&table(2, &[(1, 1, 1)])),
            Err(Error::Overflow { operation: TABLE })
        );
        assert_eq!(t, before);

        let t = table(2, &[(0, 1, u64::MAX)]);
        assert_eq!(
            shares(t.class(0).unwrap()),
            (None, Some(q(0, 1)), Some(q(0, 1)))
        );
        assert_eq!(
            shares(t.class(1).unwrap()),
            (Some(q(0, 1)), None, Some(q(0, 1)))
        );
        let f = t.mean_f1().unwrap();
        assert_eq!((f.sum(), f.defined(), f.over_all()), (q(0, 1), 2, q(0, 1)));
        assert_eq!(t.pooled(), Some(q(0, 1)));

        let t = Confusion::new(1).unwrap();
        assert_eq!((t.items(), t.pooled()), (0, None));
        assert_eq!(shares(t.class(0).unwrap()), (None, None, None));
        for mean in [t.mean_precision(), t.mean_recall(), t.mean_f1()] {
            let m = mean.unwrap();
            assert_eq!((m.sum(), m.defined(), m.classes()), (q(0, 1), 0, 1));
            assert_eq!((m.over_defined(), m.over_all()), (None, q(0, 1)));
        }
        assert_eq!(
            t.bytes(),
            b"record 15\nscore-confusion\nclasses 1\n1\nitems 1\n0\n"
        );
    }

    /// Every pair of label lists of one length over `classes` classes.
    fn lists(classes: usize, length: u32) -> Vec<(Vec<usize>, Vec<usize>)> {
        let pairs = classes * classes;
        (0..pairs.pow(length))
            .map(|mut code| {
                let (mut truth, mut given) = (Vec::new(), Vec::new());
                for _ in 0..length {
                    truth.push(code % pairs / classes);
                    given.push(code % pairs % classes);
                    code /= pairs;
                }
                (truth, given)
            })
            .collect()
    }

    #[test]
    fn the_laws_on_every_small_input() {
        for (classes, longest) in [(2usize, 4u32), (3, 3)] {
            for length in 0..=longest {
                for (truth, given) in lists(classes, length) {
                    let t = confusion(&truth, &given, classes).unwrap();
                    let n = u64::from(length);
                    // Totals.
                    assert_eq!(t.items(), n);
                    assert_eq!(t.counts().iter().sum::<u64>(), n);
                    let each: Vec<ClassCounts> =
                        (0..classes).map(|c| t.class(c).unwrap()).collect();
                    assert_eq!(each.iter().map(ClassCounts::both).sum::<u64>(), t.agreed());
                    let off = t.items() - t.agreed();
                    assert_eq!(each.iter().map(ClassCounts::given_only).sum::<u64>(), off);
                    assert_eq!(each.iter().map(ClassCounts::true_only).sum::<u64>(), off);
                    // Cut anywhere, and any order.
                    for cut in 0..=truth.len() {
                        let mut left = confusion(&truth[..cut], &given[..cut], classes).unwrap();
                        let right = confusion(&truth[cut..], &given[cut..], classes).unwrap();
                        let mut other = right.clone();
                        left.merge(&right).unwrap();
                        other
                            .merge(&confusion(&truth[..cut], &given[..cut], classes).unwrap())
                            .unwrap();
                        assert_eq!(left, t);
                        assert_eq!(other, t);
                        assert_eq!((left.bytes(), left.digest()), (t.bytes(), t.digest()));
                    }
                    // One form.
                    assert_eq!(Confusion::read(&t.bytes()).unwrap(), t);
                    // Shares, and the transpose.
                    let turned = confusion(&given, &truth, classes).unwrap();
                    assert_eq!((turned.agreed(), turned.pooled()), (t.agreed(), t.pooled()));
                    for (c, counts) in each.iter().enumerate() {
                        let (b, g, o) = (
                            i128::from(counts.both()),
                            i128::from(counts.given_only()),
                            i128::from(counts.true_only()),
                        );
                        let (p, r, f) = shares(*counts);
                        assert_eq!(p.is_none(), b + g == 0);
                        assert_eq!(r.is_none(), b + o == 0);
                        assert_eq!(f.is_none(), b + g + o == 0);
                        for (share, d) in [(p, b + g), (r, b + o)] {
                            if let Some(s) = share {
                                assert_eq!(s.checked_mul(&q(d, 1)).unwrap(), q(b, 1));
                                assert!(s >= q(0, 1) && s <= q(1, 1));
                            }
                        }
                        if let Some(f) = f {
                            let d = 2 * b + g + o;
                            assert_eq!(f.checked_mul(&q(d, 1)).unwrap(), q(2 * b, 1));
                            assert_eq!(f, q(1, 1).checked_sub(&q(g + o, d)).unwrap());
                            assert!(f >= q(0, 1) && f <= q(1, 1));
                        }
                        if let (Some(p), Some(r), Some(f)) = (p, r, f) {
                            let sum = p.checked_add(&r).unwrap();
                            if sum > q(0, 1) {
                                let two = q(2, 1).checked_mul(&p).unwrap();
                                let harmonic =
                                    two.checked_mul(&r).unwrap().checked_div(&sum).unwrap();
                                assert_eq!(f, harmonic);
                            }
                        }
                        let back = turned.class(c).unwrap();
                        assert_eq!(shares(back), (r, p, f));
                    }
                    // Means.
                    let means = [t.mean_precision(), t.mean_recall(), t.mean_f1()];
                    let means = means.map(Result::unwrap);
                    for m in &means {
                        let k = q(i128::from(m.classes()), 1);
                        assert_eq!(m.over_all().checked_mul(&k).unwrap(), m.sum());
                        match m.over_defined() {
                            Some(d) => {
                                let n = q(i128::from(m.defined()), 1);
                                assert_eq!(d.checked_mul(&n).unwrap(), m.sum());
                                assert!(m.over_all() <= d);
                                if m.defined() == m.classes() {
                                    assert_eq!(m.over_all(), d);
                                }
                            }
                            None => assert_eq!((m.defined(), m.sum()), (0, q(0, 1))),
                        }
                    }
                    // The two macro numbers: the F1 of the means is never the smaller.
                    let (p, r) = (means[0].over_all(), means[1].over_all());
                    let sum = p.checked_add(&r).unwrap();
                    if sum > q(0, 1) {
                        let two = q(2, 1).checked_mul(&p).unwrap().checked_mul(&r).unwrap();
                        assert!(two.checked_div(&sum).unwrap() >= means[2].over_all());
                    }
                    // Pooled is the precision of the agreed against the rest.
                    let pooled = ClassCounts::new(t.agreed(), off, 0).unwrap();
                    assert_eq!(t.pooled(), pooled.precision());
                    // The checker.
                    assert!(check_confusion(&truth, &given, &t).unwrap());
                    let wider = confusion(&truth, &given, classes + 1).unwrap();
                    assert!(check_confusion(&truth, &given, &wider).unwrap());
                    assert_eq!(
                        check_confusion(&truth, &given, &turned).unwrap(),
                        turned == t
                    );
                }
            }
        }
    }

    #[test]
    fn relabelling_the_classes_keeps_every_mean() {
        let (truth, given) = ([0, 0, 0, 1, 1, 1, 2, 2], [0, 0, 1, 1, 1, 1, 0, 1]);
        let t = confusion(&truth, &given, 3).unwrap();
        for map in [[0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]] {
            let a: Vec<usize> = truth.iter().map(|c| map[*c]).collect();
            let b: Vec<usize> = given.iter().map(|c| map[*c]).collect();
            let u = confusion(&a, &b, 3).unwrap();
            assert_eq!(u.mean_precision(), t.mean_precision());
            assert_eq!(u.mean_recall(), t.mean_recall());
            assert_eq!(u.mean_f1(), t.mean_f1());
            assert_eq!(u.pooled(), t.pooled());
        }
    }

    #[test]
    fn a_count_is_that_many_adds_and_none_changes_nothing() {
        let mut by_one = Confusion::new(3).unwrap();
        for _ in 0..7 {
            by_one.add(2, 1).unwrap();
        }
        let mut by_count = table(3, &[(2, 1, 7)]);
        assert_eq!(by_one, by_count);
        let before = by_count.clone();
        by_count.add_count(0, 0, 0).unwrap();
        assert_eq!(by_count, before);
        assert_eq!(by_count.bytes(), before.bytes());
        let mut same = before.clone();
        same.merge(&Confusion::new(3).unwrap()).unwrap();
        assert_eq!(same, before);
    }

    #[test]
    fn every_refusal_of_a_table() {
        for classes in [0, MAX_CLASSES + 1, usize::MAX] {
            assert!(outside(&Confusion::new(classes).unwrap_err()));
            assert!(outside(&confusion(&[], &[], classes).unwrap_err()));
        }
        assert_eq!(Confusion::new(MAX_CLASSES).unwrap().counts().len(), 1 << 20);
        let mut t = table(2, &[(0, 1, 3)]);
        let before = t.clone();
        for (truth, given) in [(2, 0), (0, 2), (usize::MAX, 0), (0, usize::MAX)] {
            assert!(outside(&t.add(truth, given).unwrap_err()));
            assert!(outside(&t.add_count(truth, given, 0).unwrap_err()));
            assert!(outside(&t.add_all(&[0, truth], &[1, given]).unwrap_err()));
            assert!(outside(&t.count(truth, given).unwrap_err()));
            assert!(outside(&confusion(&[truth], &[given], 2).unwrap_err()));
        }
        assert!(outside(&t.class(2).unwrap_err()));
        assert!(outside(&t.class(usize::MAX).unwrap_err()));
        assert!(outside(&t.add_all(&[0], &[]).unwrap_err()));
        assert!(outside(&confusion(&[0], &[], 2).unwrap_err()));
        assert!(outside(&check_confusion(&[0], &[], &t).unwrap_err()));
        assert!(outside(&t.merge(&Confusion::new(3).unwrap()).unwrap_err()));
        assert_eq!(t, before);
        assert_eq!(
            ClassCounts::new(u64::MAX, 1, 0),
            Err(Error::Overflow { operation: COUNTS })
        );
        assert_eq!(
            ClassCounts::new(1, u64::MAX - 1, 1),
            Err(Error::Overflow { operation: COUNTS })
        );
        assert!(ClassCounts::new(u64::MAX, 0, 0).is_ok());
    }

    #[test]
    fn a_mean_that_does_not_fit_is_refused() {
        let over = Err(Error::Overflow { operation: MEAN });
        let (a, b, c) = ((1u64 << 62) - 57, (1u64 << 62) - 87, (1u64 << 62) - 117);
        let cells = [
            (0, 0, 1),
            (1, 0, a - 1),
            (1, 1, 1),
            (2, 1, b - 1),
            (2, 2, 1),
            (0, 2, c - 1),
        ];
        let t = table(3, &cells);
        assert_eq!(t.items(), 13_835_058_055_282_163_451);
        assert_eq!(t.class(0).unwrap().precision(), Some(q(1, i128::from(a))));
        assert_eq!(t.mean_precision(), over);
        let turned: Vec<_> = cells.iter().map(|(t, g, n)| (*g, *t, *n)).collect();
        assert_eq!(table(3, &turned).mean_recall(), over);
        // The sum fits and so does the mean over two; the mean over three does not.
        let (x, y) = (9_223_372_036_854_775_807u64, 9_223_372_036_854_775_803u64);
        let t = table(3, &[(0, 0, 1), (1, 0, x - 1), (1, 1, 1), (2, 1, y - 1)]);
        assert_eq!(t.items(), 18_446_744_073_709_551_610);
        let sum = q(1, i128::from(x))
            .checked_add(&q(1, i128::from(y)))
            .unwrap();
        assert!(sum.checked_div(&q(2, 1)).is_ok());
        assert!(sum.checked_div(&q(3, 1)).is_err());
        assert_eq!(t.mean_precision(), over);
    }

    #[test]
    fn bytes_read_back_and_what_does_not_read_is_refused() {
        let t = table(3, &[(0, 0, 2), (0, 1, 1), (1, 1, 3), (2, 0, 1), (2, 1, 1)]);
        let bytes = t.bytes();
        let text = String::from_utf8(bytes.clone()).unwrap();
        assert!(text
            .starts_with("record 15\nscore-confusion\nclasses 1\n3\nitems 1\n8\ncell 5\n0 0 2\n"));
        assert_eq!(Confusion::read(&bytes).unwrap(), t);
        assert_eq!(t.digest().len(), 64);
        let big = table(1024, &[(1023, 1023, u64::MAX)]);
        assert_eq!(Confusion::read(&big.bytes()).unwrap(), big);
        let head = |classes: &str, items: &str| {
            let mut out = field("record", "score-confusion");
            out.extend(field("classes", classes));
            out.extend(field("items", items));
            out
        };
        let with = |classes: &str, items: &str, cells: &[&str]| {
            let mut out = head(classes, items);
            for cell in cells {
                out.extend(field("cell", cell));
            }
            out
        };
        assert_eq!(
            Confusion::read(&with("2", "3", &["0 1 1", "1 0 2"])).unwrap(),
            table(2, &[(0, 1, 1), (1, 0, 2)])
        );
        let refused: Vec<Vec<u8>> = vec![
            Vec::new(),
            b"not fields".to_vec(),
            field("record", "selective-fold"),
            with("2", "1", &["0 0 0", "0 1 1"]),
            with("2", "3", &["1 0 2", "0 1 1"]),
            with("2", "2", &["0 1 1", "0 1 1"]),
            with("2", "4", &["0 1 1", "1 0 2"]),
            with("0", "0", &[]),
            with("1025", "0", &[]),
            with("2", "1", &["2 0 1"]),
            with("2", "1", &["0 2 1"]),
            with("2", "1", &["0 0 1 0"]),
            with("2", "1", &["0 0"]),
            with("2", "1", &["0 0 01"]),
            with("02", "1", &["0 0 1"]),
            with("2", "1", &["0 0 -1"]),
            with("2", "18446744073709551616", &[]),
            with("2", "0", &["0 0 18446744073709551615", "0 1 1"]),
            [with("2", "1", &["0 0 1"]), field("more", "1")].concat(),
            bytes[..bytes.len() - 1].to_vec(),
        ];
        for bad in &refused {
            let e = Confusion::read(bad).unwrap_err();
            assert!(
                matches!(&e, Error::OutsideDomain { operation, .. } if *operation == TABLE_BYTES),
                "{e:?} for {:?}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    #[test]
    fn the_checker_refuses_every_forged_table() {
        let (truth, given) = ([0, 0, 0, 1, 1, 1, 2, 2], [0, 0, 1, 1, 1, 1, 0, 1]);
        let t = confusion(&truth, &given, 3).unwrap();
        assert!(check_confusion(&truth, &given, &t).unwrap());
        assert!(check_confusion(&truth, &given, &confusion(&truth, &given, 4).unwrap()).unwrap());
        assert!(check_confusion(&[], &[], &Confusion::new(1).unwrap()).unwrap());
        // One cell one higher and another one lower, the totals kept.
        let forged = table(3, &[(0, 0, 3), (1, 1, 3), (2, 0, 1), (2, 1, 1)]);
        assert_eq!(forged.items(), t.items());
        assert!(!check_confusion(&truth, &given, &forged).unwrap());
        // The table of the transposed input, one more item, one fewer, and too few classes.
        assert!(!check_confusion(&truth, &given, &confusion(&given, &truth, 3).unwrap()).unwrap());
        let mut more = t.clone();
        more.add(0, 0).unwrap();
        assert!(!check_confusion(&truth, &given, &more).unwrap());
        assert!(!check_confusion(&truth[1..], &given[1..], &t).unwrap());
        let narrow = table(2, &[(0, 0, 2), (0, 1, 1), (1, 1, 3), (1, 0, 1), (1, 1, 1)]);
        assert_eq!(narrow.items(), t.items());
        assert!(!check_confusion(&truth, &given, &narrow).unwrap());
        // A claim whose cells sum to the largest count, against no items.
        let full = table(2, &[(0, 0, u64::MAX)]);
        assert!(!check_confusion(&[], &[], &full).unwrap());
        assert!(!check_confusion(&[usize::MAX], &[0], &table(2, &[(0, 0, 1)])).unwrap());
    }

    #[test]
    fn renaming_the_classes_can_turn_a_mean_into_a_refusal_and_never_into_another_value() {
        // Precisions 3/7, 1/a, 1/b and 4/7 in the order of the classes. The four sum to
        // 1 + 1/a + 1/b, which fits, and so does its quarter; but the first three are brought to
        // the denominator 7ab, which is past 127 bits, so the sum is refused at its third step.
        let (a, b) = ((1u64 << 62) - 57, (1u64 << 63) - 25);
        let cells = [
            (0, 0, 3),
            (1, 0, 4),
            (1, 1, 1),
            (2, 1, a - 1),
            (2, 2, 1),
            (0, 2, b - 1),
            (3, 3, 4),
            (0, 3, 3),
        ];
        let t = table(4, &cells);
        let each: Vec<_> = (0..4).map(|c| t.class(c).unwrap().precision()).collect();
        let (ia, ib) = (i128::from(a), i128::from(b));
        assert_eq!(
            each,
            [Some(q(3, 7)), Some(q(1, ia)), Some(q(1, ib)), Some(q(4, 7))]
        );
        assert_eq!(t.mean_precision(), Err(Error::Overflow { operation: MEAN }));
        // Renamed 0, 2, 3, 1, the two sevenths meet first and every step fits.
        let map = [0usize, 2, 3, 1];
        let renamed: Vec<_> = cells
            .iter()
            .map(|(t, g, n)| (map[*t], map[*g], *n))
            .collect();
        let m = table(4, &renamed).mean_precision().unwrap();
        let sum = q(ia * ib + ia + ib, ia * ib);
        assert_eq!((m.sum(), m.defined(), m.classes()), (sum, 4, 4));
        assert_eq!(m.over_all(), sum.checked_div(&q(4, 1)).unwrap());
        assert_eq!(m.over_defined(), Some(m.over_all()));
        // Every renaming that is given at all gives that one value.
        let mut given = 0;
        for map in [
            [0usize, 1, 2, 3],
            [0, 1, 3, 2],
            [0, 2, 1, 3],
            [0, 2, 3, 1],
            [0, 3, 1, 2],
            [0, 3, 2, 1],
            [1, 0, 2, 3],
            [1, 2, 0, 3],
            [1, 2, 3, 0],
            [2, 0, 1, 3],
            [2, 3, 0, 1],
            [3, 2, 1, 0],
        ] {
            let renamed: Vec<_> = cells
                .iter()
                .map(|(t, g, n)| (map[*t], map[*g], *n))
                .collect();
            match table(4, &renamed).mean_precision() {
                Ok(other) => {
                    assert_eq!(other, m);
                    given += 1;
                }
                Err(e) => assert_eq!(e, Error::Overflow { operation: MEAN }),
            }
        }
        assert!(given > 0 && given < 12);
    }

    #[test]
    fn the_bytes_of_a_table_are_at_most_39_a_cell_beside_71() {
        // The longest field of each kind: four digits of classes, twenty of items, and a cell of
        // two classes of four digits with a count of twenty.
        let longest = table(MAX_CLASSES, &[(1023, 1023, u64::MAX)]);
        assert_eq!(longest.bytes().len(), 71 + 39);
        assert_eq!(71 + 39 * MAX_CLASSES * MAX_CLASSES, 40_894_535);
        for (truth, given) in lists(3, 3) {
            let t = confusion(&truth, &given, 3).unwrap();
            let above = t.counts().iter().filter(|n| **n > 0).count();
            assert!(t.bytes().len() <= 71 + 39 * above);
        }
        // A full table of the most classes that fits a quick test: every cell above 0.
        let mut full = Confusion::new(64).unwrap();
        for truth in 0..64 {
            for given in 0..64 {
                full.add_count(truth, given, u64::MAX / 4096).unwrap();
            }
        }
        assert!(full.bytes().len() <= 71 + 39 * 4096);
        assert_eq!(Confusion::read(&full.bytes()).unwrap(), full);
    }

    #[test]
    fn a_step_is_refused_over_its_common_multiple_where_the_reduced_sum_would_fit() {
        // Precisions 1/(p q0), 1/(p q1) and u/(p q2), with p a prime below 2^20 and each q a
        // prime below 2^41, u chosen so that p divides the numerator of the three summed. The
        // exact sum is N/(q0 q1 q2), 123 bits below, and every step before it fits; the last step
        // is taken over p q0 q1 q2, 143 bits, before it is reduced, so the mean is refused.
        let p = 1_048_573u64;
        let qs = [2_199_023_255_531u64, 2_199_023_255_521, 2_199_023_255_497];
        let us = [1u64, 1, 672_147];
        let mut cells = Vec::new();
        for c in 0..3 {
            cells.push((c, c, us[c]));
            cells.push(((c + 1) % 3, c, p * qs[c] - us[c]));
        }
        let t = table(3, &cells);
        for c in 0..3 {
            let below = i128::from(p) * i128::from(qs[c]);
            assert_eq!(
                t.class(c).unwrap().precision(),
                Some(q(i128::from(us[c]), below))
            );
        }
        let exact = q(
            3_099_749_013_979_716_916_591_617,
            10_633_823_965_761_906_732_443_115_966_118_720_547,
        );
        let den: i128 = qs.iter().map(|x| i128::from(*x)).product();
        assert_eq!(exact, q(3_099_749_013_979_716_916_591_617, den));
        assert_eq!(t.mean_precision(), Err(Error::Overflow { operation: MEAN }));
    }

    // --- SCORE-PAIRS-IN-ORDER ----------------------------------------------------------------

    fn whole(scores: &[i128]) -> Vec<Rational> {
        scores.iter().map(|s| Rational::integer(*s)).collect()
    }

    fn counts(p: &PairsInOrder) -> (u128, u128, u128, u64, u64) {
        (p.greater(), p.tied(), p.less(), p.high(), p.low())
    }

    /// The three counts by comparing every pair, written apart from both the fold and the checker.
    fn by_pairs(high: &[Rational], low: &[Rational]) -> (u128, u128, u128) {
        let above = high.iter().flat_map(|h| low.iter().map(move |l| h > l));
        let same = high.iter().flat_map(|h| low.iter().map(move |l| h == l));
        let g = above.filter(|b| *b).count() as u128;
        let t = same.filter(|b| *b).count() as u128;
        (g, t, (high.len() * low.len()) as u128 - g - t)
    }

    fn outside_pairs(e: &Error) -> bool {
        matches!(e, Error::OutsideDomain { operation, .. } if *operation == PAIRS)
    }

    #[test]
    fn the_worked_pairs() {
        type Worked<'a> = (&'a [i128], &'a [i128], (u128, u128, u128), Option<Rational>);
        let cases: [Worked; 7] = [
            (&[3, 5, 5, 9], &[1, 5, 7], (6, 2, 4), Some(q(7, 12))),
            (&[2, 3], &[1, 1, 0], (6, 0, 0), Some(q(1, 1))),
            (&[0], &[1, 2], (0, 0, 2), Some(q(0, 1))),
            (&[4, 4], &[4, 4, 4], (0, 6, 0), Some(q(1, 2))),
            (&[], &[1, 2], (0, 0, 0), None),
            (&[], &[], (0, 0, 0), None),
            (&[1, 2, 3, 4], &[1, 2, 3, 4], (6, 4, 6), Some(q(1, 2))),
        ];
        for (high, low, (g, t, l), share) in cases {
            let p = pairs_in_order(&whole(high), &whole(low)).unwrap();
            let sides = (high.len() as u64, low.len() as u64);
            assert_eq!(counts(&p), (g, t, l, sides.0, sides.1));
            assert_eq!(p.twice(), 2 * g + t);
            assert_eq!(p.share(), share);
        }
        let p = pairs_in_order(&whole(&[3, 5, 5, 9]), &whole(&[1, 5, 7])).unwrap();
        assert_eq!(p.twice(), 14);
        // The extremes of a score, and fractions.
        let ends = [i128::MAX, i128::MIN];
        let p = pairs_in_order(&whole(&ends), &whole(&[i128::MIN, i128::MAX, 0])).unwrap();
        assert_eq!((counts(&p), p.twice()), ((2, 2, 2, 2, 3), 6));
        assert_eq!(p.share(), Some(q(1, 2)));
        let p = pairs_in_order(&[q(1, 2)], &[q(1, 3), q(1, 2), q(2, 3)]).unwrap();
        assert_eq!((counts(&p), p.share()), ((1, 1, 1, 1, 3), Some(q(1, 2))));
        // The most pairs a value holds: 2^63 - 1 highs above 2^63 lows.
        let mut fold = PairsFold::new();
        fold.add_high_count(&q(1, 1), (1 << 63) - 1).unwrap();
        fold.add_low_count(&q(0, 1), 1 << 63).unwrap();
        let p = fold.result().unwrap();
        assert_eq!(
            p.greater(),
            85_070_591_730_234_615_856_620_279_821_087_277_056
        );
        assert_eq!((p.tied(), p.less(), p.share()), (0, 0, Some(q(1, 1))));
        assert_eq!(p.twice(), (1u128 << 127) - (1 << 64));
        fold.add_high(&q(1, 1)).unwrap();
        assert_eq!(fold.result(), Err(Error::Overflow { operation: PAIRS }));
    }

    #[test]
    fn the_bytes_of_pairs_in_order() {
        let p = PairsInOrder::new(6, 2, 4, 4, 3).unwrap();
        let text = "record 20\nscore-pairs-in-order\nhigh 1\n4\nlow 1\n3\ngreater 1\n6\ntied 1\n2\nless 1\n4\n";
        assert_eq!(p.bytes(), text.as_bytes());
        assert_eq!(
            p.digest(),
            "28dabb998986d3577a03733f5544503b688add22a78e7eb8bfd243a23ed27b97"
        );
        assert_eq!(PairsInOrder::read(&p.bytes()).unwrap(), p);
        let none = PairsInOrder::new(0, 0, 0, 0, 0).unwrap();
        assert_eq!(PairsInOrder::read(&none.bytes()).unwrap(), none);
        // The most pairs a value holds reads back.
        let most = PairsInOrder::new((1 << 126) - (1 << 63), 0, 0, (1 << 63) - 1, 1 << 63).unwrap();
        assert_eq!(PairsInOrder::read(&most.bytes()).unwrap(), most);
        let with = |fields: &[(&str, &str)]| -> Vec<u8> {
            let mut out = field("record", "score-pairs-in-order");
            for (name, value) in fields {
                out.extend(field(name, value));
            }
            out
        };
        let good = [
            ("high", "1"),
            ("low", "2"),
            ("greater", "1"),
            ("tied", "0"),
            ("less", "1"),
        ];
        assert_eq!(
            PairsInOrder::read(&with(&good)).unwrap(),
            PairsInOrder::new(1, 0, 1, 1, 2).unwrap()
        );
        let refused: Vec<Vec<u8>> = vec![
            Vec::new(),
            b"not fields".to_vec(),
            field("record", "score-confusion"),
            with(&good[..4]),
            with(&[
                ("high", "1"),
                ("low", "2"),
                ("greater", "1"),
                ("tied", "0"),
                ("less", "0"),
            ]),
            with(&[
                ("low", "2"),
                ("high", "1"),
                ("greater", "1"),
                ("tied", "0"),
                ("less", "1"),
            ]),
            with(&[
                ("high", "01"),
                ("low", "2"),
                ("greater", "1"),
                ("tied", "0"),
                ("less", "1"),
            ]),
            with(&[
                ("high", "+1"),
                ("low", "2"),
                ("greater", "1"),
                ("tied", "0"),
                ("less", "1"),
            ]),
            with(&[
                ("high", "-1"),
                ("low", "2"),
                ("greater", "1"),
                ("tied", "0"),
                ("less", "1"),
            ]),
            with(&[
                ("high", "18446744073709551616"),
                ("low", "0"),
                ("greater", "0"),
                ("tied", "0"),
                ("less", "0"),
            ]),
            with(&[
                ("high", "9223372036854775808"),
                ("low", "9223372036854775808"),
                ("greater", "0"),
                ("tied", "0"),
                ("less", "0"),
            ]),
            [with(&good), field("more", "1")].concat(),
            text.as_bytes()[..text.len() - 1].to_vec(),
        ];
        for bad in &refused {
            let e = PairsInOrder::read(bad).unwrap_err();
            assert!(
                matches!(&e, Error::OutsideDomain { operation, .. } if *operation == PAIRS_BYTES),
                "{e:?} for {:?}",
                String::from_utf8_lossy(bad)
            );
        }
    }

    #[test]
    fn the_laws_of_pairs_on_every_small_input() {
        // Every list of length 0 to 4 over the scores 0, 1 and 2: 121 lists, 14,641 pairs of them.
        let mut lists: Vec<Vec<Rational>> = Vec::new();
        for length in 0..=4u32 {
            for mut code in 0..3usize.pow(length) {
                let mut list = Vec::new();
                for _ in 0..length {
                    list.push(Rational::integer((code % 3) as i128));
                    code /= 3;
                }
                lists.push(list);
            }
        }
        assert_eq!(lists.len(), 121);
        let half = Some(q(1, 2));
        for high in &lists {
            for low in &lists {
                let p = pairs_in_order(high, low).unwrap();
                let (g, t, l) = by_pairs(high, low);
                let (h, w) = (high.len() as u64, low.len() as u64);
                assert_eq!(counts(&p), (g, t, l, h, w));
                // The sum, the halves and the share.
                assert_eq!(g + t + l, u128::from(h * w));
                assert_eq!(p.twice(), 2 * g + t);
                match p.share() {
                    Some(s) => {
                        let pairs = q(2 * i128::from(h * w), 1);
                        assert_eq!(s.checked_mul(&pairs).unwrap(), q(p.twice() as i128, 1));
                        assert!(s >= q(0, 1) && s <= q(1, 1));
                    }
                    None => assert_eq!(h * w, 0),
                }
                // The sides swapped.
                let back = pairs_in_order(low, high).unwrap();
                assert_eq!(counts(&back), (l, t, g, w, h));
                if let (Some(a), Some(b)) = (p.share(), back.share()) {
                    assert_eq!(a.checked_add(&b).unwrap(), q(1, 1));
                }
                // A rising map changes nothing; negation swaps greater and less.
                let map = |list: &[Rational], f: &dyn Fn(&Rational) -> Rational| -> Vec<Rational> {
                    list.iter().map(f).collect()
                };
                let shift = |s: &Rational| s.checked_add(&q(-7, 3)).unwrap();
                let double = |s: &Rational| s.checked_mul(&q(2, 1)).unwrap();
                let negate = |s: &Rational| s.checked_neg().unwrap();
                assert_eq!(
                    pairs_in_order(&map(high, &shift), &map(low, &shift)).unwrap(),
                    p
                );
                assert_eq!(
                    pairs_in_order(&map(high, &double), &map(low, &double)).unwrap(),
                    p
                );
                let turned = pairs_in_order(&map(high, &negate), &map(low, &negate)).unwrap();
                assert_eq!(counts(&turned), (l, t, g, h, w));
                // One form.
                assert_eq!(PairsInOrder::read(&p.bytes()).unwrap(), p);
                assert_eq!(PairsInOrder::new(g, t, l, h, w).unwrap(), p);
                // The checker passes the value at any budget of the pairs or more, and refuses
                // every count changed by one where `new` takes it.
                let pairs = (h * w) as u32;
                assert!(check_pairs(high, low, &p, pairs).unwrap());
                assert!(check_pairs(high, low, &p, u32::MAX).unwrap());
                if pairs > 0 {
                    assert_eq!(
                        check_pairs(high, low, &p, pairs - 1),
                        Err(Error::BudgetSpent { budget: pairs - 1 })
                    );
                }
                for forged in [
                    (g + 1, t, l.wrapping_sub(1)),
                    (g.wrapping_sub(1), t + 1, l),
                    (g, t + 1, l.wrapping_sub(1)),
                    (l, t, g),
                ] {
                    if let Ok(claim) = PairsInOrder::new(forged.0, forged.1, forged.2, h, w) {
                        assert_eq!(check_pairs(high, low, &claim, pairs).unwrap(), claim == p);
                    }
                }
                for (fh, fw) in [(h + 1, w), (h, w + 1)] {
                    let other = PairsInOrder::new(0, 0, u128::from(fh * fw), fh, fw).unwrap();
                    assert!(!check_pairs(high, low, &other, u32::MAX).unwrap());
                }
            }
            // Every score the same, every high above, every high below.
            let n = high.len();
            let same = pairs_in_order(high, &whole(&[1, 1])).unwrap();
            if high.iter().all(|s| *s == q(1, 1)) && n > 0 {
                assert_eq!(same.share(), half);
            }
            let above = pairs_in_order(&map_up(high), high).unwrap();
            let below = pairs_in_order(high, &map_up(high)).unwrap();
            if n > 0 {
                assert_eq!(
                    (above.share(), below.share()),
                    (Some(q(1, 1)), Some(q(0, 1)))
                );
            }
        }
    }

    /// Every score raised past every score of the small inputs.
    fn map_up(list: &[Rational]) -> Vec<Rational> {
        list.iter()
            .map(|s| s.checked_add(&q(3, 1)).unwrap())
            .collect()
    }

    #[test]
    fn a_fold_cut_anywhere_merges_to_the_same_pairs() {
        // A stream of (side, score) items, cut at every place and in two orders.
        let stream: Vec<(bool, Rational)> = [
            (true, 3),
            (false, 1),
            (true, 5),
            (false, 5),
            (true, 5),
            (false, 7),
            (true, 9),
            (false, 5),
        ]
        .iter()
        .map(|(h, s)| (*h, Rational::integer(*s)))
        .collect();
        let fold_of = |items: &[(bool, Rational)]| {
            let mut f = PairsFold::new();
            for (high, s) in items {
                if *high {
                    f.add_high(s).unwrap();
                } else {
                    f.add_low(s).unwrap();
                }
            }
            f
        };
        let whole_fold = fold_of(&stream);
        for cut in 0..=stream.len() {
            let (a, b) = (fold_of(&stream[..cut]), fold_of(&stream[cut..]));
            let mut left = a.clone();
            left.merge(&b).unwrap();
            let mut right = b.clone();
            right.merge(&a).unwrap();
            assert_eq!(left, whole_fold);
            assert_eq!(right, whole_fold);
        }
        let mut reversed = stream.clone();
        reversed.reverse();
        assert_eq!(fold_of(&reversed), whole_fold);
        let mut same = whole_fold.clone();
        same.merge(&PairsFold::new()).unwrap();
        assert_eq!(same, whole_fold);
        let p = whole_fold.result().unwrap();
        assert_eq!(counts(&p), (7, 4, 5, 4, 4));
        // A count is that many adds, and a count of 0 adds nothing, not even a score.
        let mut by_one = PairsFold::new();
        for _ in 0..5 {
            by_one.add_high(&q(2, 3)).unwrap();
            by_one.add_low(&q(1, 3)).unwrap();
        }
        let mut by_count = PairsFold::new();
        by_count.add_high_count(&q(2, 3), 5).unwrap();
        by_count.add_low_count(&q(1, 3), 5).unwrap();
        assert_eq!(by_one, by_count);
        by_count.add_high_count(&q(9, 1), 0).unwrap();
        by_count.add_low_count(&q(-9, 1), 0).unwrap();
        assert_eq!((by_count.scores(), by_count), (2, by_one));
    }

    #[test]
    fn every_refusal_of_pairs() {
        // The most distinct scores a fold holds, and one more, on either side and by merge.
        let mut full = PairsFold::new();
        for i in 0..MAX_SCORES as i128 {
            full.add_high(&Rational::integer(i)).unwrap();
        }
        assert_eq!(full.scores(), MAX_SCORES);
        let before = full.clone();
        let one_more = Rational::integer(MAX_SCORES as i128);
        assert!(outside_pairs(&full.add_high(&one_more).unwrap_err()));
        assert!(outside_pairs(&full.add_low(&one_more).unwrap_err()));
        assert!(outside_pairs(
            &full.add_high_count(&one_more, u64::MAX).unwrap_err()
        ));
        assert!(outside_pairs(
            &full.add_low_count(&one_more, 1).unwrap_err()
        ));
        let mut other = PairsFold::new();
        other.add_low(&one_more).unwrap();
        assert!(outside_pairs(&full.merge(&other).unwrap_err()));
        assert_eq!(full, before);
        // A score already held is taken at the cap.
        full.add_low(&Rational::integer(0)).unwrap();
        full.add_low_count(&one_more, 0).unwrap();
        assert_eq!((full.scores(), full.low()), (MAX_SCORES, 1));
        let scores: Vec<Rational> = (0..=MAX_SCORES as i128).map(Rational::integer).collect();
        assert!(pairs_in_order(&scores[..MAX_SCORES], &[]).is_ok());
        let e = pairs_in_order(&scores, &[]).unwrap_err();
        assert_eq!(
            e.to_string(),
            "pairs in order is not defined here: a fold holds at most 65536 distinct scores, and 65536 would be one more"
        );
        assert!(outside_pairs(
            &pairs_in_order(&scores[1..], &scores[..1]).unwrap_err()
        ));
        // A side past 64 bits.
        let mut fold = PairsFold::new();
        fold.add_high_count(&q(1, 1), u64::MAX).unwrap();
        fold.add_low_count(&q(1, 1), u64::MAX).unwrap();
        let before = fold.clone();
        let over = Err(Error::Overflow { operation: PAIRS });
        assert_eq!(fold.add_high(&q(1, 1)), over);
        assert_eq!(fold.add_low(&q(2, 1)), over);
        assert_eq!(fold.add_high_count(&q(3, 1), 1), over);
        assert_eq!(fold.merge(&fold.clone()), over);
        assert_eq!(fold, before);
        assert_eq!(fold.result(), Err(Error::Overflow { operation: PAIRS }));
        // The pairs at 2^126 and one below.
        assert_eq!(
            PairsInOrder::new(0, 0, 0, 1 << 63, 1 << 63),
            Err(Error::Overflow { operation: PAIRS })
        );
        assert!(PairsInOrder::new((1 << 126) - (1 << 63), 0, 0, (1 << 63) - 1, 1 << 63).is_ok());
        // Counts that do not sum to the pairs, a sum past 128 bits among them.
        for (g, t, l, h, w) in [(1, 0, 0, 1, 2), (0, 0, 3, 1, 2), (u128::MAX, 2, 0, 1, 1)] {
            let e = PairsInOrder::new(g, t, l, h, w).unwrap_err();
            assert!(outside_pairs(&e), "{e:?}");
        }
        // The checker's budget, before any pair is compared.
        let (high, low) = (whole(&[1, 2]), whole(&[1, 2]));
        let claim = pairs_in_order(&high, &low).unwrap();
        assert_eq!(
            check_pairs(&high, &low, &claim, 3),
            Err(Error::BudgetSpent { budget: 3 })
        );
        let empty = pairs_in_order(&[], &[]).unwrap();
        assert!(check_pairs(&[], &[], &empty, 0).unwrap());
        assert!(check_pairs(&[], &high, &pairs_in_order(&[], &high).unwrap(), 0).unwrap());
    }

    /// The arrangements of `n` x's and `m` y's at the places 0 to `n + m - 1`, each with its
    /// statistic U counted as pairs in order: the x's the high side.
    fn statistics(n: usize, m: usize) -> Vec<u128> {
        let places = n + m;
        (0u32..1 << places)
            .filter(|mask| mask.count_ones() as usize == n)
            .map(|mask| {
                let (x, y): (Vec<_>, Vec<_>) = (0..places).partition(|p| mask & (1 << p) != 0);
                let x: Vec<Rational> = x.iter().map(|p| Rational::integer(*p as i128)).collect();
                let y: Vec<Rational> = y.iter().map(|p| Rational::integer(*p as i128)).collect();
                pairs_in_order(&x, &y).unwrap().greater()
            })
            .collect()
    }

    #[test]
    fn mann_and_whitney_1947() {
        // Page 60: "x1x2x3x4x5y1x6y2y3y4y5y6", one y before one x, so U = 1, and P(U <= 1) = .002
        // for six of each; with every x first U = 0.
        let x = whole(&[1, 2, 3, 4, 5, 7]);
        let y = whole(&[6, 8, 9, 10, 11, 12]);
        let p = pairs_in_order(&x, &y).unwrap();
        assert_eq!((p.greater(), p.tied(), p.share()), (1, 0, Some(q(1, 36))));
        assert_eq!(
            pairs_in_order(&whole(&[1, 2, 3, 4, 5, 6]), &whole(&[7, 8, 9, 10, 11, 12]))
                .unwrap()
                .greater(),
            0
        );
        // Page 51: U = mn + m(m + 1)/2 - T, T the sum of the ranks of the y's.
        let t: i128 = [6, 8, 9, 10, 11, 12].iter().sum();
        assert_eq!(36 + 21 - t, 1);
        // Table I, pages 52 to 54: the probability of a U not larger than that tabulated, for
        // n = m from 3 to 8, each printed figure the exact share rounded to three places. At
        // n = m = 8, U = 3, the share is 7/12870, printed .001.
        let printed: [(usize, &[u16]); 6] = [
            (3, &[50, 100, 200, 350, 500, 650]),
            (4, &[14, 29, 57, 100, 171, 243, 343, 443, 557]),
            (
                5,
                &[4, 8, 16, 28, 48, 75, 111, 155, 210, 274, 345, 421, 500, 579],
            ),
            (
                6,
                &[
                    1, 2, 4, 8, 13, 21, 32, 47, 66, 90, 120, 155, 197, 242, 294, 350, 409, 469, 531,
                ],
            ),
            (
                7,
                &[
                    0, 1, 1, 2, 3, 6, 9, 13, 19, 27, 36, 49, 64, 82, 104, 130, 159, 191, 228, 267,
                    310, 355, 402, 451, 500, 549,
                ],
            ),
            (
                8,
                &[
                    0, 0, 0, 1, 1, 1, 2, 3, 5, 7, 10, 14, 19, 25, 32, 41, 52, 65, 80, 97, 117, 139,
                    164, 191, 221, 253, 287, 323, 360, 399, 439, 480, 520,
                ],
            ),
        ];
        for (n, column) in printed {
            let all = statistics(n, n);
            let total = all.len() as i128;
            for (u, figure) in column.iter().enumerate() {
                let at_most = all.iter().filter(|s| **s <= u as u128).count() as i128;
                let share = q(at_most, total);
                let figure = q(i128::from(*figure), 1000);
                let off = share.checked_sub(&figure).unwrap();
                let rounded = off <= q(1, 2000) && off >= q(-1, 2000);
                assert!(rounded, "n = m = {n}, U = {u}");
            }
        }
        // Equations (2) and (5), page 51 and page 55: the mean of U over the arrangements is
        // nm/2, and the mean of (U - nm/2)^2 is nm(n + m + 1)/12.
        for n in 1..=6usize {
            for m in 1..=6usize {
                let all = statistics(n, m);
                let (count, nm) = (all.len() as i128, (n * m) as i128);
                let sum: i128 = all.iter().map(|u| *u as i128).sum();
                assert_eq!(2 * sum, count * nm);
                let squares: i128 = all.iter().map(|u| (2 * *u as i128 - nm).pow(2)).sum();
                assert_eq!(3 * squares, count * nm * (n + m + 1) as i128);
            }
        }
        // On every arrangement of nine places, with no tie, U = mn + m(m + 1)/2 - T.
        for mask in 0u32..1 << 9 {
            let (x, y): (Vec<i128>, Vec<i128>) = (1..=9).partition(|r| mask & (1 << (r - 1)) != 0);
            let (n, m) = (x.len() as i128, y.len() as i128);
            let t: i128 = y.iter().sum();
            let u = pairs_in_order(&whole(&x), &whole(&y)).unwrap().greater();
            assert_eq!(u as i128, m * n + m * (m + 1) / 2 - t);
        }
    }

    #[test]
    fn the_pairs_checker_calls_nothing_of_what_it_checks() {
        let source = include_str!("score.rs");
        for text in [
            source.to_string(),
            source.replace("\r\n", "\n").replace('\n', "\r\n"),
        ] {
            let start = text.find("pub fn check_pairs(").expect("the checker");
            let close = if text.contains("\r\n") {
                "\r\n}\r\n"
            } else {
                "\n}\n"
            };
            let end = start + text[start..].find(close).expect("its end");
            let checker = &text[start..end];
            assert!(checker.len() > 400, "{checker}");
            // Every item of the fold and every private function and constant of the method: the
            // two bounds, the operation's words and the byte form's limits among them.
            for name in [
                "PairsFold",
                "pairs_in_order",
                "result(",
                "add_",
                "merge(",
                "scores(",
                "counts",
                "pairs_of(",
                "PAIRS",
                "MAX_SCORES",
                "share(",
                "twice(",
                "BTreeMap",
                "Vec",
            ] {
                assert!(!checker.contains(name), "{name} in {checker}");
            }
            // The budget: 40 lines, the signature and the closing line counted.
            assert!(checker.lines().count() < 40, "{}", checker.lines().count());
        }
    }
}
