//! `concept`: the closed sets of a table of objects and attributes, one after another in one
//! order, and the fewest rules that hold in the table and entail every other.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - CONCEPT-CLOSURE every group that is all the items sharing some attributes, each named by what it shares, in one order: [`Context`], [`Listing`], [`next_intent`], [`concepts`], [`verify_listing`], [`MAX_OBJECTS`], [`MAX_ATTRIBUTES`], [`MAX_CELLS`], [`MAX_LISTED`], implemented
//! - CONCEPT-IMPLICATIONS the fewest rules that hold in a table and entail every other: [`Basis`], [`implications`], [`verify_basis`], [`MAX_RULES`], implemented
//!
//! **A table** ([`Context`]) is `n` objects and `m` attributes, with a yes or no for each pair;
//! an object's row is the set of attributes it has. Objects and attributes are numbers: what
//! they stand for is the caller's. For a set `B` of attributes, its group ([`Context::extent`])
//! is every object whose row holds all of `B`; for a set `A` of objects, what they share
//! ([`Context::intent`]) is every attribute in all their rows, all `m` when `A` is empty; the
//! closure of `B` ([`Context::closure`]) is what its group shares. `B` is closed when it is its
//! own closure: its group is then exactly all the objects that share it, and it is everything
//! they share. The closed sets are the whole attribute set and every intersection of rows.
//!
//! **The order.** Of two different sets of attributes, take the smallest attribute in exactly
//! one of them: the set that holds it comes later. The empty set is first and the whole set
//! last, and a set comes before every set that contains it. [`next_intent`] gives the closed set
//! that follows any set, closed or not, holding nothing between calls; [`concepts`] lists the
//! next `limit` of them as a [`Listing`], which goes on from its last set.
//!
//! **Rules.** A rule `P gives Q` holds in a table when every object that has all of `P` has all
//! of `Q`. [`implications`] gives the canonical base ([`Basis`]): one rule for each pseudo-closed
//! set `P`, a set that is not closed and holds the closure of every pseudo-closed set inside it
//! but not equal to it, its conclusion what the closure of `P` adds to `P`. Every rule of the
//! table follows from the base, and no list of fewer rules has both properties. The walk meets
//! the closed and the pseudo-closed sets in the order, one unit of a stated budget each, and is
//! refused past the budget or past [`MAX_RULES`] rules: a part of a base is no base.
//!
//! **Checks.** [`verify_listing`] and [`verify_basis`] read the table through [`Context::row`]
//! and close each set by their own scan; neither calls what made the value.

use crate::error::amount;
use crate::ground::bits::Bits;
use crate::ground::text::{hex, sha256};
use crate::Error;
use std::cmp::Ordering;

/// The most objects (rows) of one table, `2^16`.
pub const MAX_OBJECTS: usize = 1 << 16;
/// The most attributes of one table, `2^10`.
pub const MAX_ATTRIBUTES: usize = 1 << 10;
/// The most cells of one table, objects times attributes, `2^22`.
pub const MAX_CELLS: usize = 1 << 22;
/// The most closed sets one listing holds, `2^16`.
pub const MAX_LISTED: usize = 1 << 16;
/// The most rules one base holds, `2^16`.
pub const MAX_RULES: usize = 1 << 16;

const TABLE: &str = "a table";
const LISTING: &str = "a listing";
const BASE: &str = "an implication base";

fn refuse(operation: &'static str, reason: String) -> Error {
    Error::OutsideDomain { operation, reason }
}

/// A set as its text: its members increasing, one space apart, or `none`.
fn set_text(b: &Bits) -> String {
    if b.is_empty() {
        return "none".into();
    }
    let members: Vec<String> = b.members().map(|x| x.to_string()).collect();
    members.join(" ")
}

/// Refused unless the set's capacity is `want`.
fn sized(
    operation: &'static str,
    what: &str,
    b: &Bits,
    want: usize,
    of: &str,
) -> Result<(), Error> {
    if b.capacity() == want {
        Ok(())
    } else {
        Err(refuse(
            operation,
            format!(
                "{what} is a set below {} where the table has {}",
                b.capacity(),
                amount(want, of)
            ),
        ))
    }
}

/// Whether `a` comes before `b` in the order: the smallest member in exactly one of them is in
/// `b`. Equal sets come before neither.
fn before(a: &Bits, b: &Bits) -> bool {
    for (x, y) in a.words().iter().zip(b.words()) {
        let d = x ^ y;
        if d != 0 {
            return (y >> d.trailing_zeros()) & 1 != 0;
        }
    }
    false
}

/// Whether every member of `a` is in `b` (one capacity).
fn inside(a: &Bits, b: &Bits) -> bool {
    a.words().iter().zip(b.words()).all(|(x, y)| x & !y == 0)
}

/// Whether `a` and `b` hold the same members below `i`.
fn agree_below(a: &Bits, b: &Bits, i: usize) -> bool {
    let (w, bit) = (i / 64, i % 64);
    let (x, y) = (a.words(), b.words());
    if x[..w] != y[..w] {
        return false;
    }
    if bit == 0 {
        return true;
    }
    let mask = (1u64 << bit) - 1;
    x[w] & mask == y[w] & mask
}

/// A table of objects and attributes (CONCEPT-CLOSURE): one row an object, each the set of the
/// attributes it has. Built by [`Context::new`], which takes the rows and copies nothing.
///
/// # Example
///
/// ```
/// use fastwsp::ground::bits::Bits;
/// use fastwsp::make::concept::Context;
///
/// let rows = vec![Bits::from_members(3, &[0, 1])?, Bits::from_members(3, &[1, 2])?];
/// let c = Context::new(3, rows)?;
/// assert_eq!((c.objects(), c.attributes()), (2, 3));
/// // Attribute 1 is had by both objects, and they share nothing else.
/// let group = c.extent(&Bits::from_members(3, &[1])?)?;
/// assert_eq!(group.members().collect::<Vec<_>>(), vec![0, 1]);
/// assert_eq!(c.closure(&Bits::from_members(3, &[1])?)?, Bits::from_members(3, &[1])?);
/// // The group of attribute 0 is object 0, which has 0 and 1.
/// assert_eq!(c.closure(&Bits::from_members(3, &[0])?)?, Bits::from_members(3, &[0, 1])?);
/// assert_eq!(c.text(), "concept-context\nobjects 2\nattributes 3\nrow 0 1\nrow 1 2\n");
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Context {
    attributes: usize,
    rows: Vec<Bits>,
}

impl Context {
    /// The table of `attributes` attributes whose objects have the rows `rows`, in the objects'
    /// order. Refused with `OutsideDomain`: more than [`MAX_ATTRIBUTES`] attributes; then more
    /// than [`MAX_OBJECTS`] rows; then more than [`MAX_CELLS`] cells; then a row whose capacity
    /// is not `attributes`.
    pub fn new(attributes: usize, rows: Vec<Bits>) -> Result<Self, Error> {
        if attributes > MAX_ATTRIBUTES {
            return Err(refuse(
                TABLE,
                format!(
                    "{} is more than the {MAX_ATTRIBUTES} a table may have",
                    amount(attributes, "attribute")
                ),
            ));
        }
        if rows.len() > MAX_OBJECTS {
            return Err(refuse(
                TABLE,
                format!(
                    "{} is more than the {MAX_OBJECTS} a table may have",
                    amount(rows.len(), "row")
                ),
            ));
        }
        let cells = rows.len().saturating_mul(attributes);
        if cells > MAX_CELLS {
            return Err(refuse(
                TABLE,
                format!(
                    "{} is more than the {MAX_CELLS} a table may have",
                    amount(cells, "cell")
                ),
            ));
        }
        for (g, row) in rows.iter().enumerate() {
            sized(TABLE, &format!("row {g}"), row, attributes, "attribute")?;
        }
        Ok(Self { attributes, rows })
    }

    /// The number of objects, `n`.
    pub fn objects(&self) -> usize {
        self.rows.len()
    }

    /// The number of attributes, `m`.
    pub fn attributes(&self) -> usize {
        self.attributes
    }

    /// The row of `object`: the attributes it has; None past the last object.
    pub fn row(&self, object: usize) -> Option<&Bits> {
        self.rows.get(object)
    }

    /// The group of `attributes`: every object whose row holds all of them, a set below
    /// `objects()`. Refused with `OutsideDomain` for a set whose capacity is not the attributes.
    pub fn extent(&self, attributes: &Bits) -> Result<Bits, Error> {
        sized(TABLE, "the set", attributes, self.attributes, "attribute")?;
        let mut out = Bits::new(self.rows.len())?;
        for (g, row) in self.rows.iter().enumerate() {
            if inside(attributes, row) {
                out.insert(g)?;
            }
        }
        Ok(out)
    }

    /// What `objects` share: every attribute in all their rows, all of them when `objects` is
    /// empty. Refused with `OutsideDomain` for a set whose capacity is not the objects.
    pub fn intent(&self, objects: &Bits) -> Result<Bits, Error> {
        sized(TABLE, "the set", objects, self.rows.len(), "object")?;
        let mut out = Bits::full(self.attributes)?;
        for g in objects.members() {
            out.intersect_with(&self.rows[g])?;
        }
        Ok(out)
    }

    /// The closure of `attributes`: what its group shares. Refused with `OutsideDomain` for a
    /// set whose capacity is not the attributes.
    pub fn closure(&self, attributes: &Bits) -> Result<Bits, Error> {
        sized(TABLE, "the set", attributes, self.attributes, "attribute")?;
        self.close(attributes)
    }

    fn close(&self, b: &Bits) -> Result<Bits, Error> {
        let mut out = Bits::full(self.attributes)?;
        for row in &self.rows {
            if inside(b, row) {
                out.intersect_with(row)?;
            }
        }
        Ok(out)
    }

    /// Its text, in the one canonical form: `concept-context`, `objects`, `attributes`, then a
    /// line `row` an object, in the objects' order.
    pub fn text(&self) -> String {
        let mut out = format!(
            "concept-context\nobjects {}\nattributes {}\n",
            self.rows.len(),
            self.attributes
        );
        for row in &self.rows {
            out += &format!("row {}\n", set_text(row));
        }
        out
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// The closed set after `b`, by the closure `close`: for `i` from the last attribute down, not
/// in `b`, the closure of the members of `b` below `i` with `i`, where it adds nothing below `i`.
/// `close` is given the candidate, the members of `b` below `i` and `i`, and answers None where
/// its closure adds a member below `i`.
fn step(
    m: usize,
    b: &Bits,
    mut close: impl FnMut(&Bits, &Bits, usize) -> Result<Option<Bits>, Error>,
) -> Result<Option<Bits>, Error> {
    let mut below = b.clone();
    for i in (0..m).rev() {
        let had = below.remove(i);
        if had {
            continue;
        }
        let mut candidate = below.clone();
        candidate.insert(i)?;
        if let Some(f) = close(&candidate, &below, i)? {
            return Ok(Some(f));
        }
    }
    Ok(None)
}

/// The table's closure of `x`, where it adds no member below `i` to `below`.
fn table_step(context: &Context, x: &Bits, below: &Bits, i: usize) -> Result<Option<Bits>, Error> {
    let f = context.close(x)?;
    Ok(agree_below(&f, below, i).then_some(f))
}

/// The closed set that follows `after` in the order (CONCEPT-CLOSURE); the first closed set,
/// the closure of the empty set, when `after` is None; None when no closed set follows, which is
/// exactly when `after` is the whole attribute set. `after` need not be closed. Holds nothing
/// between calls. Refused with `OutsideDomain` for a set whose capacity is not the attributes.
///
/// # Example
///
/// ```
/// use fastwsp::ground::bits::Bits;
/// use fastwsp::make::concept::{next_intent, Context};
///
/// let set = |m: &[usize]| Bits::from_members(3, m);
/// let c = Context::new(3, vec![set(&[0])?, set(&[0, 1])?, set(&[0, 1, 2])?])?;
/// let first = next_intent(&c, None)?.unwrap();
/// assert_eq!(first, set(&[0])?); // every object has attribute 0
/// assert_eq!(next_intent(&c, Some(&first))?, Some(set(&[0, 1])?));
/// assert_eq!(next_intent(&c, Some(&set(&[0, 1, 2])?))?, None);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn next_intent(context: &Context, after: Option<&Bits>) -> Result<Option<Bits>, Error> {
    let m = context.attributes;
    match after {
        None => Ok(Some(context.close(&Bits::new(m)?)?)),
        Some(b) => {
            sized(TABLE, "the set after", b, m, "attribute")?;
            step(m, b, |x, below, i| table_step(context, x, below, i))
        }
    }
}

/// Closed sets that follow one another in the order (CONCEPT-CLOSURE): the set it starts after,
/// or none when it starts at the first closed set, and the sets listed. Built by [`concepts`],
/// or by [`Listing::new`] as a value to be checked by [`verify_listing`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::bits::Bits;
/// use fastwsp::make::concept::Listing;
///
/// let set = |m: &[usize]| Bits::from_members(2, m);
/// let l = Listing::new(2, None, vec![set(&[])?, set(&[0, 1])?])?;
/// assert!(l.ended() && l.whole());
/// assert_eq!(l.text(), "concept-listing\nattributes 2\nafter start\nintent none\nintent 0 1\n");
/// // {1} comes before {0}: the smallest attribute they differ in is 0, which {0} holds.
/// assert!(Listing::new(2, None, vec![set(&[0])?, set(&[1])?]).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listing {
    attributes: usize,
    after: Option<Bits>,
    intents: Vec<Bits>,
}

impl Listing {
    /// A listing over `attributes` attributes of the sets `intents`, after `after` (from the
    /// first closed set when None). Refused with `OutsideDomain`: more than [`MAX_ATTRIBUTES`]
    /// attributes; more than [`MAX_LISTED`] sets; a capacity, of `after` or of a listed set, that
    /// is not `attributes`; sets not strictly rising in the order; the first not after `after`.
    pub fn new(attributes: usize, after: Option<Bits>, intents: Vec<Bits>) -> Result<Self, Error> {
        if attributes > MAX_ATTRIBUTES {
            return Err(refuse(
                LISTING,
                format!(
                    "{} is more than the {MAX_ATTRIBUTES} a table may have",
                    amount(attributes, "attribute")
                ),
            ));
        }
        if intents.len() > MAX_LISTED {
            return Err(refuse(
                LISTING,
                format!(
                    "{} is more than the {MAX_LISTED} a listing may hold",
                    amount(intents.len(), "set")
                ),
            ));
        }
        if let Some(a) = &after {
            sized(LISTING, "the set after", a, attributes, "attribute")?;
        }
        for (k, b) in intents.iter().enumerate() {
            sized(
                LISTING,
                &format!("listed set {k}"),
                b,
                attributes,
                "attribute",
            )?;
        }
        for (k, pair) in intents.windows(2).enumerate() {
            if !before(&pair[0], &pair[1]) {
                return Err(refuse(
                    LISTING,
                    format!(
                        "listed set {} does not come after listed set {k} in the order",
                        k + 1
                    ),
                ));
            }
        }
        if let (Some(a), Some(first)) = (&after, intents.first()) {
            if !before(a, first) {
                return Err(refuse(
                    LISTING,
                    "the first listed set does not come after the set it starts after".into(),
                ));
            }
        }
        Ok(Self {
            attributes,
            after,
            intents,
        })
    }

    /// The number of attributes of its table.
    pub fn attributes(&self) -> usize {
        self.attributes
    }

    /// The set it starts after; None: it starts at the first closed set.
    pub fn after(&self) -> Option<&Bits> {
        self.after.as_ref()
    }

    /// The sets listed, in the order.
    pub fn intents(&self) -> &[Bits] {
        &self.intents
    }

    /// The number of sets listed.
    pub fn len(&self) -> usize {
        self.intents.len()
    }

    /// True when no set is listed.
    pub fn is_empty(&self) -> bool {
        self.intents.is_empty()
    }

    /// The set to go on from: the last listed, else the set it starts after.
    pub fn last(&self) -> Option<&Bits> {
        self.intents.last().or(self.after.as_ref())
    }

    /// True when `last()` is the whole attribute set: no closed set follows.
    pub fn ended(&self) -> bool {
        self.last().is_some_and(|b| b.count() == self.attributes)
    }

    /// True when it starts at the first closed set and has ended: every closed set of its table.
    pub fn whole(&self) -> bool {
        self.after.is_none() && self.ended()
    }

    /// Its text, in the one canonical form: `concept-listing`, `attributes`, `after` (`start`
    /// when it starts at the first closed set), then a line `intent` a listed set.
    pub fn text(&self) -> String {
        let after = self.after.as_ref().map_or("start".into(), set_text);
        let mut out = format!(
            "concept-listing\nattributes {}\nafter {after}\n",
            self.attributes
        );
        for b in &self.intents {
            out += &format!("intent {}\n", set_text(b));
        }
        out
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// The first `limit` closed sets after `after`, in the order (CONCEPT-CLOSURE), from the first
/// closed set when `after` is None; fewer only where they end. With `after` None and `limit` at
/// least their number it is every closed set of the table, once: [`Listing::whole`]. Refused
/// with `OutsideDomain` for an `after` whose capacity is not the attributes, then for `limit`
/// past [`MAX_LISTED`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::bits::Bits;
/// use fastwsp::make::concept::{concepts, Context};
///
/// let set = |m: &[usize]| Bits::from_members(3, m);
/// let c = Context::new(3, vec![set(&[0])?, set(&[1])?, set(&[2])?])?;
/// let all = concepts(&c, None, 10)?;
/// assert!(all.whole());
/// let text: Vec<_> = all.intents().iter().map(|b| b.members().collect::<Vec<_>>()).collect();
/// assert_eq!(text, vec![vec![], vec![2], vec![1], vec![0], vec![0, 1, 2]]);
/// // Two, then the rest from where they stopped: the same sets.
/// let two = concepts(&c, None, 2)?;
/// let rest = concepts(&c, two.last(), 10)?;
/// assert_eq!([two.intents(), rest.intents()].concat(), all.intents());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn concepts(context: &Context, after: Option<&Bits>, limit: usize) -> Result<Listing, Error> {
    let m = context.attributes;
    if let Some(a) = after {
        sized(TABLE, "the set after", a, m, "attribute")?;
    }
    if limit > MAX_LISTED {
        return Err(refuse(
            TABLE,
            format!("a limit of {limit} is more than the {MAX_LISTED} sets a listing may hold"),
        ));
    }
    let mut intents: Vec<Bits> = Vec::new();
    while intents.len() < limit {
        let next = match intents.last().or(after) {
            None => Some(context.close(&Bits::new(m)?)?),
            Some(b) => step(m, b, |x, below, i| table_step(context, x, below, i))?,
        };
        match next {
            Some(b) => intents.push(b),
            None => break,
        }
    }
    Ok(Listing {
        attributes: m,
        after: after.cloned(),
        intents,
    })
}

// The checkers' own functions: they share nothing with what makes a listing or a base.

/// Whether every member of `set` is in `row`, word by word.
fn holds(row: &Bits, set: &Bits) -> bool {
    row.words()
        .iter()
        .zip(set.words())
        .all(|(r, s)| s & !r == 0)
}

/// What the objects whose rows hold `set` share, read row by row: all attributes when none does.
fn scan_closure(context: &Context, set: &Bits) -> Result<Bits, Error> {
    let mut out = Bits::full(context.attributes())?;
    let mut g = 0;
    while let Some(row) = context.row(g) {
        if holds(row, set) {
            out.intersect_with(row)?;
        }
        g += 1;
    }
    Ok(out)
}

/// The members of `b` below `j`, with `j`.
fn below_with(b: &Bits, j: usize) -> Result<Bits, Error> {
    let mut out = Bits::new(b.capacity())?;
    for x in b.members().take_while(|&x| x < j) {
        out.insert(x)?;
    }
    out.insert(j)?;
    Ok(out)
}

/// The smallest member in exactly one of `a` and `b`, if they differ.
fn first_difference(a: &Bits, b: &Bits) -> Option<usize> {
    a.words()
        .iter()
        .zip(b.words())
        .enumerate()
        .find(|(_, (x, y))| x != y)
        .map(|(k, (x, y))| k * 64 + (x ^ y).trailing_zeros() as usize)
}

/// A set as the checkers write it in a reason: its members increasing, or `none`.
fn shown(b: &Bits) -> String {
    let mut out = String::new();
    for x in b.members() {
        if !out.is_empty() {
            out.push(' ');
        }
        out += &x.to_string();
    }
    if out.is_empty() {
        out += "none";
    }
    out
}

/// `a` against `b` in the order.
fn rank(a: &Bits, b: &Bits) -> Ordering {
    match first_difference(a, b) {
        None => Ordering::Equal,
        Some(i) if b.contains(i) => Ordering::Less,
        Some(_) => Ordering::Greater,
    }
}

/// The reasons `listing` is not closed sets of `context` that follow one another in the order
/// from its start (CONCEPT-CLOSURE), read from the table alone; empty when it is. Each step gives
/// at most one reason: the counts of attributes (alone, if they differ), every set closed, the
/// first set when it starts at the first, and then, for a listing that is [`Listing::whole`],
/// every set met with every row listed, or else each set the next after the one before. Never
/// refused: what does not fit is a reason.
///
/// # Example
///
/// ```
/// use fastwsp::ground::bits::Bits;
/// use fastwsp::make::concept::{concepts, verify_listing, Context, Listing};
///
/// let set = |m: &[usize]| Bits::from_members(3, m);
/// let c = Context::new(3, vec![set(&[0])?, set(&[1])?, set(&[2])?])?;
/// assert!(verify_listing(&c, &concepts(&c, None, 10)?)?.is_empty());
/// // {1} is closed, but {2} comes between it and the empty set.
/// let short = Listing::new(3, None, vec![set(&[])?, set(&[1])?])?;
/// assert!(!verify_listing(&c, &short)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_listing(context: &Context, listing: &Listing) -> Result<Vec<String>, Error> {
    let m = context.attributes();
    let mut reasons = Vec::new();
    if listing.attributes() != m {
        reasons.push(format!(
            "the listing is over {} and the table has {}",
            amount(listing.attributes(), "attribute"),
            amount(m, "attribute")
        ));
        return Ok(reasons);
    }
    let sets = listing.intents();
    for (k, b) in sets.iter().enumerate() {
        if scan_closure(context, b)? != *b {
            reasons.push(format!(
                "listed set {k}, {}, is not closed in the table",
                shown(b)
            ));
            break;
        }
    }
    if listing.after().is_none() {
        if let Some(first) = sets.first() {
            let least = scan_closure(context, &Bits::new(m)?)?;
            if *first != least {
                reasons.push(format!(
                    "the listing starts at the first closed set, {}, and lists {} first",
                    shown(&least),
                    shown(first)
                ));
            }
        }
    }
    if listing.whole() {
        'whole: for b in sets {
            let mut g = 0;
            while let Some(row) = context.row(g) {
                let meet = b.intersection(row)?;
                if sets.binary_search_by(|probe| rank(probe, &meet)).is_err() {
                    reasons.push(format!(
                        "the closed set {}, listed set {} met with row {g}, is not listed",
                        shown(&meet),
                        shown(b)
                    ));
                    break 'whole;
                }
                g += 1;
            }
        }
        return Ok(reasons);
    }
    let firsts = listing.after().into_iter().chain(sets.iter());
    let pairs = firsts.zip(sets.iter().skip(usize::from(listing.after().is_none())));
    for (b, c) in pairs {
        if let Some(reason) = not_next(context, b, c)? {
            reasons.push(reason);
            break;
        }
    }
    Ok(reasons)
}

/// Why `c` is not the closed set next after `b` in the order, if it is not.
fn not_next(context: &Context, b: &Bits, c: &Bits) -> Result<Option<String>, Error> {
    let (bt, ct) = (shown(b), shown(c));
    let i = match first_difference(b, c) {
        Some(i) if c.contains(i) => i,
        _ => return Ok(Some(format!("{ct} does not come after {bt} in the order"))),
    };
    if scan_closure(context, &below_with(b, i)?)? != *c {
        return Ok(Some(format!(
            "{ct} is not the closure of what {bt} holds below {i}, with {i}"
        )));
    }
    for j in (i + 1)..b.capacity() {
        if b.contains(j) {
            continue;
        }
        let f = scan_closure(context, &below_with(b, j)?)?;
        let adds_below = f.members().take_while(|&x| x < j).any(|x| !b.contains(x));
        if !adds_below {
            return Ok(Some(format!(
                "a closed set comes between {bt} and {ct}: the closure of what {bt} holds below {j}, with {j}"
            )));
        }
    }
    Ok(None)
}

/// Rules that hold in a table (CONCEPT-IMPLICATIONS), each a premise and what it gives, the
/// premises strictly rising in the order. Built by [`implications`], or by [`Basis::new`] as a
/// value to be checked by [`verify_basis`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::bits::Bits;
/// use fastwsp::make::concept::{implications, Context};
///
/// let set = |m: &[usize]| Bits::from_members(3, m);
/// // A chain: every object has 0, and whoever has 2 has 1.
/// let c = Context::new(3, vec![set(&[0])?, set(&[0, 1])?, set(&[0, 1, 2])?])?;
/// let base = implications(&c, 100)?;
/// assert_eq!(base.rules(), &[(set(&[])?, set(&[0])?), (set(&[0, 2])?, set(&[1])?)]);
/// assert_eq!(base.closure(&set(&[2])?)?, set(&[0, 1, 2])?);
/// assert_eq!(base.text(), "concept-basis\nattributes 3\npremise none\ngives 0\npremise 0 2\ngives 1\n");
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Basis {
    attributes: usize,
    rules: Vec<(Bits, Bits)>,
}

/// The least set that holds `x` and keeps every rule of `rules`, the latest rules tried first;
/// with `stop` given as `(below, i)`, None as soon as it gains a member below `i` that `below`
/// lacks.
fn under_rules(
    rules: &[(Bits, Bits)],
    x: &Bits,
    stop: Option<(&Bits, usize)>,
) -> Result<Option<Bits>, Error> {
    let mut cur = x.clone();
    let whole = cur.capacity();
    loop {
        let mut grew = false;
        for (p, q) in rules.iter().rev() {
            if inside(p, &cur) && !inside(q, &cur) {
                cur.union_with(q)?;
                grew = true;
                if let Some((below, i)) = stop {
                    if !agree_below(&cur, below, i) {
                        return Ok(None);
                    }
                }
            }
        }
        if !grew || cur.count() == whole {
            return Ok(Some(cur));
        }
    }
}

impl Basis {
    /// A list of rules over `attributes` attributes, each `(premise, conclusion)`. Refused with
    /// `OutsideDomain`: more than [`MAX_ATTRIBUTES`] attributes; more than [`MAX_RULES`] rules; a
    /// capacity, of a premise or of a conclusion, that is not `attributes`; an empty conclusion;
    /// a conclusion that shares a member with its premise; premises not strictly rising in the
    /// order.
    pub fn new(attributes: usize, rules: Vec<(Bits, Bits)>) -> Result<Self, Error> {
        if attributes > MAX_ATTRIBUTES {
            return Err(refuse(
                BASE,
                format!(
                    "{} is more than the {MAX_ATTRIBUTES} a table may have",
                    amount(attributes, "attribute")
                ),
            ));
        }
        if rules.len() > MAX_RULES {
            return Err(refuse(
                BASE,
                format!(
                    "{} is more than the {MAX_RULES} a base may hold",
                    amount(rules.len(), "rule")
                ),
            ));
        }
        for (k, (p, q)) in rules.iter().enumerate() {
            sized(
                BASE,
                &format!("the premise of rule {k}"),
                p,
                attributes,
                "attribute",
            )?;
            sized(
                BASE,
                &format!("the conclusion of rule {k}"),
                q,
                attributes,
                "attribute",
            )?;
        }
        for (k, (p, q)) in rules.iter().enumerate() {
            if q.is_empty() {
                return Err(refuse(BASE, format!("rule {k} gives nothing")));
            }
            if q.words().iter().zip(p.words()).any(|(x, y)| x & y != 0) {
                return Err(refuse(
                    BASE,
                    format!("rule {k} gives what its premise already holds"),
                ));
            }
        }
        for (k, pair) in rules.windows(2).enumerate() {
            if !before(&pair[0].0, &pair[1].0) {
                return Err(refuse(
                    BASE,
                    format!(
                        "the premise of rule {} does not come after that of rule {k} in the order",
                        k + 1
                    ),
                ));
            }
        }
        Ok(Self { attributes, rules })
    }

    /// The number of attributes of its table.
    pub fn attributes(&self) -> usize {
        self.attributes
    }

    /// The rules, `(premise, conclusion)`, the premises in the order.
    pub fn rules(&self) -> &[(Bits, Bits)] {
        &self.rules
    }

    /// The number of rules.
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    /// True when there is no rule.
    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    /// The least set that holds `attributes` and keeps every rule: one that does not hold all of
    /// a premise, or holds all of its conclusion. Refused with `OutsideDomain` for a set whose
    /// capacity is not the attributes.
    pub fn closure(&self, attributes: &Bits) -> Result<Bits, Error> {
        sized(BASE, "the set", attributes, self.attributes, "attribute")?;
        let closed = under_rules(&self.rules, attributes, None)?;
        Ok(closed.unwrap_or_else(|| attributes.clone()))
    }

    /// Its text, in the one canonical form: `concept-basis`, `attributes`, then two lines a rule,
    /// `premise` and `gives`, in the order of the premises.
    pub fn text(&self) -> String {
        let mut out = format!("concept-basis\nattributes {}\n", self.attributes);
        for (p, q) in &self.rules {
            out += &format!("premise {}\ngives {}\n", set_text(p), set_text(q));
        }
        out
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// The canonical base of the rules that hold in `context` (CONCEPT-IMPLICATIONS): one rule for
/// each pseudo-closed set, the set as its premise and what its closure adds as its conclusion,
/// the premises in the order. Every rule that holds in the table follows from it, and no list of
/// fewer rules does. The walk meets the closed and the pseudo-closed sets in the order, `t` of
/// them, each costing one unit of `budget` before it is looked at. Refused with `OutsideDomain`
/// where the (`MAX_RULES` + 1)-th pseudo-closed set is met within the budget, and else with
/// `BudgetSpent` where `budget` is less than `t`: a part of a base is no base.
///
/// # Example
///
/// ```
/// use fastwsp::ground::bits::Bits;
/// use fastwsp::make::concept::{implications, Context};
/// use fastwsp::Error;
///
/// let set = |m: &[usize]| Bits::from_members(3, m);
/// // Each object has one attribute: any two of them give the third.
/// let c = Context::new(3, vec![set(&[0])?, set(&[1])?, set(&[2])?])?;
/// let base = implications(&c, 8)?; // 5 closed sets and 3 pseudo-closed: t = 8
/// assert_eq!(base.len(), 3);
/// assert_eq!(base.rules()[0], (set(&[1, 2])?, set(&[0])?));
/// assert_eq!(implications(&c, 7), Err(Error::BudgetSpent { budget: 7 }));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn implications(context: &Context, budget: u32) -> Result<Basis, Error> {
    let m = context.attributes;
    let mut rules: Vec<(Bits, Bits)> = Vec::new();
    let mut p = Bits::new(m)?;
    let mut spent: u32 = 0;
    loop {
        if spent == budget {
            return Err(Error::BudgetSpent { budget });
        }
        spent += 1;
        let c = context.close(&p)?;
        if c != p {
            if rules.len() == MAX_RULES {
                return Err(refuse(
                    BASE,
                    format!("the base of the table holds more than {MAX_RULES} rules"),
                ));
            }
            let gives = c.difference(&p)?;
            rules.push((p.clone(), gives));
        }
        match step(m, &p, |x, below, i| {
            under_rules(&rules, x, Some((below, i)))
        })? {
            Some(q) => p = q,
            None => break,
        }
    }
    Ok(Basis {
        attributes: m,
        rules,
    })
}

/// The least set that holds `x` and keeps every rule of `basis`, by the checker's own loop.
fn kept(basis: &Basis, x: &Bits) -> Result<Bits, Error> {
    let mut out = x.clone();
    let mut moved = true;
    while moved {
        moved = false;
        for (p, q) in basis.rules() {
            if holds(&out, p) && !holds(&out, q) {
                out.union_with(q)?;
                moved = true;
            }
        }
    }
    Ok(out)
}

/// The reasons `basis` is not the canonical base of `context` (CONCEPT-IMPLICATIONS), proved
/// from the table and `listing`, which must be every closed set of the table
/// ([`Listing::whole`]); empty when it is. Each step gives at most one reason: the counts of
/// attributes and a whole listing (alone, if either fails), the listing's own reasons, each
/// conclusion what the closure of its premise adds, each premise keeping every rule whose
/// premise is inside it, and every set the rules close being closed. Never refused: what does
/// not fit is a reason.
///
/// # Example
///
/// ```
/// use fastwsp::ground::bits::Bits;
/// use fastwsp::make::concept::{concepts, implications, verify_basis, Basis, Context, MAX_LISTED};
///
/// let set = |m: &[usize]| Bits::from_members(3, m);
/// let c = Context::new(3, vec![set(&[0])?, set(&[0, 1])?, set(&[0, 1, 2])?])?;
/// let all = concepts(&c, None, MAX_LISTED)?;
/// assert!(verify_basis(&c, &all, &implications(&c, 100)?)?.is_empty());
/// // Without its first rule the list no longer gives attribute 0 from nothing.
/// let short = Basis::new(3, vec![(set(&[0, 2])?, set(&[1])?)])?;
/// assert!(!verify_basis(&c, &all, &short)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_basis(
    context: &Context,
    listing: &Listing,
    basis: &Basis,
) -> Result<Vec<String>, Error> {
    let m = context.attributes();
    let mut reasons = Vec::new();
    if listing.attributes() != m || basis.attributes() != m {
        reasons.push(format!(
            "the table has {}, the listing {} and the base {}",
            amount(m, "attribute"),
            listing.attributes(),
            basis.attributes()
        ));
    }
    if !listing.whole() {
        reasons.push("the listing is not every closed set of a table".into());
    }
    if !reasons.is_empty() {
        return Ok(reasons);
    }
    reasons.extend(verify_listing(context, listing)?);
    let rules = basis.rules();
    for (k, (p, q)) in rules.iter().enumerate() {
        let adds = scan_closure(context, p)?.difference(p)?;
        if *q != adds {
            reasons.push(format!(
                "rule {k} gives {} where the table gives {} from {}",
                shown(q),
                shown(&adds),
                shown(p)
            ));
            break;
        }
    }
    'pairs: for (j, (pj, qj)) in rules.iter().enumerate() {
        for (k, (pk, _)) in rules.iter().enumerate() {
            if j != k && holds(pk, pj) && !holds(pk, qj) {
                reasons.push(format!(
                    "the premise of rule {k} holds that of rule {j} and not what it gives"
                ));
                break 'pairs;
            }
        }
    }
    let sets = listing.intents();
    let empty = Bits::new(m)?;
    let mut fault = match sets.first() {
        Some(first) if !holds(&kept(basis, &empty)?, first) => Some(format!(
            "the rules give {} from nothing, short of the first closed set {}",
            shown(&kept(basis, &empty)?),
            shown(first)
        )),
        _ => None,
    };
    if fault.is_none() {
        'sets: for b in sets {
            for a in 0..m {
                if b.contains(a) {
                    continue;
                }
                let mut x = b.clone();
                x.insert(a)?;
                if !holds(&kept(basis, &x)?, &scan_closure(context, &x)?) {
                    fault = Some(format!(
                        "the rules do not close {}, which the table closes further",
                        shown(&x)
                    ));
                    break 'sets;
                }
            }
        }
    }
    reasons.extend(fault);
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn set(m: usize, members: &[usize]) -> Bits {
        Bits::from_members(m, members).unwrap()
    }

    fn table(m: usize, rows: &[&[usize]]) -> Context {
        Context::new(m, rows.iter().map(|r| set(m, r)).collect()).unwrap()
    }

    fn lists(l: &Listing) -> Vec<Vec<usize>> {
        l.intents().iter().map(|b| b.members().collect()).collect()
    }

    fn rules_of(b: &Basis) -> Vec<(Vec<usize>, Vec<usize>)> {
        b.rules()
            .iter()
            .map(|(p, q)| (p.members().collect(), q.members().collect()))
            .collect()
    }

    /// The closed sets found apart: every set tested, in the order (small tables only).
    fn closed_by_brute(c: &Context) -> Vec<Bits> {
        let m = c.attributes();
        let mut all: Vec<Bits> = (0..1usize << m)
            .map(|x| set(m, &(0..m).filter(|i| x >> i & 1 == 1).collect::<Vec<_>>()))
            .filter(|b| c.closure(b).unwrap() == *b)
            .collect();
        all.sort_by(rank);
        all
    }

    /// The pseudo-closed sets straight from their definition, by size (small tables only).
    fn pseudo_by_brute(c: &Context) -> Vec<Bits> {
        let m = c.attributes();
        let mut by_size: Vec<Bits> = (0..1usize << m)
            .map(|x| set(m, &(0..m).filter(|i| x >> i & 1 == 1).collect::<Vec<_>>()))
            .collect();
        by_size.sort_by_key(|b| b.count());
        let mut pseudo: Vec<Bits> = Vec::new();
        for p in by_size {
            let cl = c.closure(&p).unwrap();
            if cl == p {
                continue;
            }
            let ok = pseudo
                .iter()
                .filter(|q| inside(q, &p) && **q != p)
                .all(|q| inside(&c.closure(q).unwrap(), &p));
            if ok {
                pseudo.push(p);
            }
        }
        pseudo.sort_by(rank);
        pseudo
    }

    struct Example {
        m: usize,
        rows: &'static [&'static [usize]],
        closed: &'static [&'static [usize]],
        rules: &'static [(&'static [usize], &'static [usize])],
        t: u32,
        context: (usize, &'static str),
        listing: (usize, &'static str),
        basis: (usize, &'static str),
    }

    const EXAMPLES: &[Example] = &[
        Example {
            m: 4,
            rows: &[&[0, 1], &[0, 2], &[1, 2, 3], &[0, 1, 2]],
            closed: &[
                &[],
                &[2],
                &[1],
                &[1, 2],
                &[1, 2, 3],
                &[0],
                &[0, 2],
                &[0, 1],
                &[0, 1, 2],
                &[0, 1, 2, 3],
            ],
            rules: &[(&[3], &[1, 2])],
            t: 11,
            context: (
                75,
                "16e29860b9dad9af93e0b3d0c5fdb28455adb541188e414e8a375c2d3a989329",
            ),
            listing: (
                154,
                "19bf39736cf58d24ff37e57b9c0509f8366274861e6137244bd024fcc32ad8b5",
            ),
            basis: (
                47,
                "4d38ab9666b572bb22c9ba6939a8d4209d86257d60f65870e6c8c2d11861e167",
            ),
        },
        Example {
            m: 3,
            rows: &[&[1, 2], &[0, 2], &[0, 1]],
            closed: &[&[], &[2], &[1], &[1, 2], &[0], &[0, 2], &[0, 1], &[0, 1, 2]],
            rules: &[],
            t: 8,
            context: (
                63,
                "3f21324a5bd725193cf1162a1293253a8d062c8da89df673ce43fe636a12173b",
            ),
            listing: (
                126,
                "1ed7538124f11a21a0543f55ee51668747f433e77d0925bb05fe1f55c8b4c45c",
            ),
            basis: (
                27,
                "05537c1d32e8db22611b120538e661bd3dc1dd44aa329dcd859c892867961107",
            ),
        },
        Example {
            m: 3,
            rows: &[&[0], &[1], &[2]],
            closed: &[&[], &[2], &[1], &[0], &[0, 1, 2]],
            rules: &[(&[1, 2], &[0]), (&[0, 2], &[1]), (&[0, 1], &[2])],
            t: 8,
            context: (
                57,
                "c34bb5727a782b7531d581320607854eb231a0f3777d0737d935e2782b020bab",
            ),
            listing: (
                93,
                "243d10fd086a461b5bf6f2afc17be084316b412deb7a894ef562c538b9448896",
            ),
            basis: (
                87,
                "7c35838ac285601700d18c9ccc9ed3e8c3fd16bfd13d7feb84a0327d54d0f99b",
            ),
        },
        Example {
            m: 3,
            rows: &[],
            closed: &[&[0, 1, 2]],
            rules: &[(&[], &[0, 1, 2])],
            t: 2,
            context: (
                39,
                "587e7755a5d1e8352b82d1e75ef7591e19112562b39f90c9fb9fac0cc330195c",
            ),
            listing: (
                54,
                "b43d0b196823ec903bd49f3e0edaeb7e7bcfbcf444060c83e1576c2f30416d1c",
            ),
            basis: (
                52,
                "da9b98cf3e718b479a70c2c56b49554b5dbe7bc0fe3bfeb2b2793c27734297c5",
            ),
        },
        Example {
            m: 0,
            rows: &[&[], &[]],
            closed: &[&[]],
            rules: &[],
            t: 1,
            context: (
                57,
                "ce813a0a9dc86e1b934e1ae6d0cb459ac41f6011055642f77efe6a2c738701d3",
            ),
            listing: (
                53,
                "7d808191a2fb334602e5f0bf166da85a55ef5c4f17cbf42fecee1b25c9768f57",
            ),
            basis: (
                27,
                "f07d9c3a0a17b8d7a6d1aefc120a3570d187260f51d2a8f886a7b9c92a3cf71c",
            ),
        },
        Example {
            m: 0,
            rows: &[],
            closed: &[&[]],
            rules: &[],
            t: 1,
            context: (
                39,
                "a8e6c6bafd3b8a05617e8a689ce1896eb6ed78e31cd2af47e0297c02df8147ad",
            ),
            listing: (
                53,
                "7d808191a2fb334602e5f0bf166da85a55ef5c4f17cbf42fecee1b25c9768f57",
            ),
            basis: (
                27,
                "f07d9c3a0a17b8d7a6d1aefc120a3570d187260f51d2a8f886a7b9c92a3cf71c",
            ),
        },
        Example {
            m: 2,
            rows: &[&[]],
            closed: &[&[], &[0, 1]],
            rules: &[(&[1], &[0]), (&[0], &[1])],
            t: 4,
            context: (
                48,
                "2b945d8912e1a166bc34fe2799e56a637edefbb43d7b7cd508cb60350b542224",
            ),
            listing: (
                64,
                "5191a55aa5c8207e0c7889ccf3470f565937443621a6f2cbee1020fdd75a45f3",
            ),
            basis: (
                63,
                "6bb22460ac395b6ceab1ada350d03ba078c8d8448aa2cec79ceb72276357d593",
            ),
        },
        Example {
            m: 3,
            rows: &[&[0], &[0, 1], &[0, 1, 2]],
            closed: &[&[0], &[0, 1], &[0, 1, 2]],
            rules: &[(&[], &[0]), (&[0, 2], &[1])],
            t: 5,
            context: (
                63,
                "825d9a5a0c2e78756238bccef657be65ea600ce829457f94a74220afd62c7de9",
            ),
            listing: (
                74,
                "71d269cd3e060e1d754d2c83602b6334347923ef998aac39da155e9862302932",
            ),
            basis: (
                68,
                "438cc7b5b0b760f2aa3ccffcd27b207b11155e0ca51e427d169f947128f77e07",
            ),
        },
        Example {
            m: 5,
            rows: &[&[0, 1, 4], &[0, 2], &[1, 2, 3], &[0, 1, 2, 4], &[3]],
            closed: &[
                &[],
                &[3],
                &[2],
                &[1],
                &[1, 2],
                &[1, 2, 3],
                &[0],
                &[0, 2],
                &[0, 1, 4],
                &[0, 1, 2, 4],
                &[0, 1, 2, 3, 4],
            ],
            rules: &[
                (&[4], &[0, 1]),
                (&[2, 3], &[1]),
                (&[1, 3], &[2]),
                (&[0, 3], &[1, 2, 4]),
                (&[0, 1], &[4]),
            ],
            t: 16,
            context: (
                85,
                "0eae327140695e3b2c23f6521b6d975385d41fb86f684bdc3ecdb15c05c89c7c",
            ),
            listing: (
                169,
                "64a38b6c26dd0efe17480a9b8cafe055ff1591b9eff0d773462f81f6a24979fb",
            ),
            basis: (
                131,
                "1273ae03d3ccb4f2f3edabaf38424608237ffb5a8a7f5abc83c4522ab3f83e1f",
            ),
        },
        Example {
            m: 1,
            rows: &[&[0]],
            closed: &[&[0]],
            rules: &[(&[], &[0])],
            t: 2,
            context: (
                45,
                "2506463f46a3a2b8248f47b9e36aad0ed782835fa13a17204cc038fb7e565c2c",
            ),
            listing: (
                50,
                "5392c893007a8fa5adb4b9660fdb3eb9345662d9864aed101de1b48462477518",
            ),
            basis: (
                48,
                "5d7ba15975ea8fd64e05bcbebb312324436dfbe7e5b7967700e8ac0337e092fc",
            ),
        },
        Example {
            m: 1,
            rows: &[&[]],
            closed: &[&[], &[0]],
            rules: &[],
            t: 2,
            context: (
                48,
                "d90b71a270b36bfcdd22e1f505e9632d946faab98544172d84aaa009302e4a8e",
            ),
            listing: (
                62,
                "55b41b5ed158334397a0129b68e0aea414a892d546d9948ae68ff09121721a04",
            ),
            basis: (
                27,
                "7d56e6ead2551ea48888eccc610df8b32c4487a01b79a5b92681cf499a3a9d0c",
            ),
        },
    ];

    #[test]
    fn the_worked_examples_hold_to_the_byte_and_the_digest() {
        for (k, e) in EXAMPLES.iter().enumerate() {
            let c = table(e.m, e.rows);
            assert_eq!((c.objects(), c.attributes()), (e.rows.len(), e.m));
            assert_eq!(
                (c.bytes().len(), c.digest().as_str()),
                e.context,
                "context {k}"
            );
            let l = concepts(&c, None, MAX_LISTED).unwrap();
            let want: Vec<Vec<usize>> = e.closed.iter().map(|s| s.to_vec()).collect();
            assert_eq!(lists(&l), want, "closed sets {k}");
            assert!(l.whole(), "{k}");
            assert_eq!(
                (l.bytes().len(), l.digest().as_str()),
                e.listing,
                "listing {k}"
            );
            let b = implications(&c, e.t).unwrap();
            let want: Vec<(Vec<usize>, Vec<usize>)> = e
                .rules
                .iter()
                .map(|(p, q)| (p.to_vec(), q.to_vec()))
                .collect();
            assert_eq!(rules_of(&b), want, "rules {k}");
            assert_eq!((b.bytes().len(), b.digest().as_str()), e.basis, "basis {k}");
            assert_eq!(
                implications(&c, e.t - 1),
                Err(Error::BudgetSpent { budget: e.t - 1 }),
                "t {k}"
            );
            assert_eq!(b.len(), e.rules.len());
            assert_eq!(b.is_empty(), e.rules.is_empty());
            assert!(verify_listing(&c, &l).unwrap().is_empty(), "{k}");
            assert!(verify_basis(&c, &l, &b).unwrap().is_empty(), "{k}");
        }
    }

    #[test]
    fn the_texts_are_as_printed() {
        let c = table(3, &[&[0], &[1], &[2]]);
        assert_eq!(
            c.text(),
            "concept-context\nobjects 3\nattributes 3\nrow 0\nrow 1\nrow 2\n"
        );
        let b = implications(&c, 8).unwrap();
        assert_eq!(
            b.text(),
            "concept-basis\nattributes 3\npremise 1 2\ngives 0\npremise 0 2\ngives 1\npremise 0 1\ngives 2\n"
        );
        assert_eq!(b.bytes(), b.text().into_bytes());
        let c = table(3, &[]);
        assert_eq!(c.text(), "concept-context\nobjects 0\nattributes 3\n");
        let l = concepts(&c, None, 5).unwrap();
        assert_eq!(
            l.text(),
            "concept-listing\nattributes 3\nafter start\nintent 0 1 2\n"
        );
        assert_eq!(
            implications(&c, 2).unwrap().text(),
            "concept-basis\nattributes 3\npremise none\ngives 0 1 2\n"
        );
        let c = table(0, &[&[], &[]]);
        assert_eq!(
            c.text(),
            "concept-context\nobjects 2\nattributes 0\nrow none\nrow none\n"
        );
        assert_eq!(
            concepts(&c, None, 1).unwrap().text(),
            "concept-listing\nattributes 0\nafter start\nintent none\n"
        );
        let c = table(1, &[&[]]);
        assert_eq!(
            c.text(),
            "concept-context\nobjects 1\nattributes 1\nrow none\n"
        );
        let c = table(2, &[&[]]);
        assert_eq!(
            implications(&c, 4).unwrap().text(),
            "concept-basis\nattributes 2\npremise 1\ngives 0\npremise 0\ngives 1\n"
        );
    }

    fn nine() -> Context {
        table(5, &[&[0, 1, 4], &[0, 2], &[1, 2, 3], &[0, 1, 2, 4], &[3]])
    }

    #[test]
    fn the_further_vectors_on_the_five_by_five_table_hold() {
        let c = nine();
        let s = |m: &[usize]| set(5, m);
        // 13
        assert_eq!(next_intent(&c, Some(&s(&[1]))).unwrap(), Some(s(&[1, 2])));
        assert_eq!(next_intent(&c, Some(&s(&[4]))).unwrap(), Some(s(&[3])));
        assert_eq!(
            next_intent(&c, Some(&s(&[0, 3]))).unwrap(),
            Some(s(&[0, 2]))
        );
        assert_eq!(next_intent(&c, Some(&s(&[0, 1, 2, 3, 4]))).unwrap(), None);
        // 14
        let l = concepts(&c, None, 4).unwrap();
        assert_eq!(lists(&l), vec![vec![], vec![3], vec![2], vec![1]]);
        assert!(!l.ended());
        assert_eq!(l.last(), Some(&s(&[1])));
        assert_eq!(
            l.digest(),
            "65dbeb3d798d985e510d6b37fb74f912bf22e1f4090c4250b5204fa31ed83506"
        );
        // 15
        let l = concepts(&c, Some(&s(&[2])), 2).unwrap();
        assert_eq!(
            l.text(),
            "concept-listing\nattributes 5\nafter 2\nintent 1\nintent 1 2\n"
        );
        assert_eq!(
            l.digest(),
            "9fdf7588f29470027de19a9d3beb4796412506d7588049899205fb1954f10eff"
        );
        assert_eq!(l.after(), Some(&s(&[2])));
        // 16
        let l = concepts(&c, None, 0).unwrap();
        assert!(l.is_empty() && l.last().is_none());
        assert_eq!(l.text(), "concept-listing\nattributes 5\nafter start\n");
        assert_eq!(
            l.digest(),
            "0a94263aa07e123c03a067d690f027e3a217da1967cdb321f71cfea36e0a61a4"
        );
        // 18
        assert_eq!(implications(&c, 15), Err(Error::BudgetSpent { budget: 15 }));
        let b = implications(&c, 16).unwrap();
        assert_eq!(b.len(), 5);
        // 19
        for (x, want) in [
            (&[3][..], &[3][..]),
            (&[0, 3], &[0, 1, 2, 3, 4]),
            (&[0, 1], &[0, 1, 4]),
            (&[2, 4], &[0, 1, 2, 4]),
        ] {
            assert_eq!(b.closure(&s(x)).unwrap(), s(want));
            assert_eq!(c.closure(&s(x)).unwrap(), s(want));
        }
        // their groups, in the order of the closed sets
        let groups: Vec<Vec<usize>> = concepts(&c, None, 20)
            .unwrap()
            .intents()
            .iter()
            .map(|b| c.extent(b).unwrap().members().collect())
            .collect();
        let want: Vec<Vec<usize>> = vec![
            vec![0, 1, 2, 3, 4],
            vec![2, 4],
            vec![1, 2, 3],
            vec![0, 2, 3],
            vec![2, 3],
            vec![2],
            vec![0, 1, 3],
            vec![1, 3],
            vec![0, 3],
            vec![3],
            vec![],
        ];
        assert_eq!(groups, want);
    }

    #[test]
    fn the_walk_meets_the_closed_and_the_pseudo_closed_sets_in_the_order() {
        // 17: none, 4*, 3, 2, 2 3*, 1, 1 3*, 1 2, 1 2 3, 0, 0 3*, 0 2, 0 1*, 0 1 4, 0 1 2 4, all
        let c = nine();
        let closed = closed_by_brute(&c);
        let pseudo = pseudo_by_brute(&c);
        assert_eq!(closed.len() + pseudo.len(), 16);
        let premises: Vec<Bits> = implications(&c, 16)
            .unwrap()
            .rules()
            .iter()
            .map(|r| r.0.clone())
            .collect();
        assert_eq!(premises, pseudo);
        assert_eq!(
            implications(&c, u32::MAX).unwrap(),
            implications(&c, 16).unwrap()
        );
    }

    #[test]
    fn two_words_and_a_bit_wide() {
        // 10 and 20
        let c = table(130, &[&[0, 64, 129], &[64, 65, 129]]);
        assert_eq!(
            (c.bytes().len(), c.digest().as_str()),
            (
                68,
                "ed61ab954d17f1dfc057237548b1c92a2c2c4e10c6a5fbce5606d9fbe2dee074"
            )
        );
        let l = concepts(&c, None, 10).unwrap();
        assert_eq!(l.len(), 4);
        assert_eq!(
            lists(&l)[..3],
            [vec![64, 129], vec![64, 65, 129], vec![0, 64, 129]]
        );
        assert_eq!(l.intents()[3].count(), 130);
        assert_eq!(
            (l.bytes().len(), l.digest().as_str()),
            (
                507,
                "61121fee7e6ea2b6d97664f9578cb6ebdc7009a225d6bf407a37640938d58bd4"
            )
        );
        assert_eq!(
            implications(&c, 131),
            Err(Error::BudgetSpent { budget: 131 })
        );
        let b = implications(&c, 132).unwrap();
        assert_eq!(b.len(), 128);
        assert_eq!(
            (b.bytes().len(), b.digest().as_str()),
            (
                53903,
                "9eb6fdebf83541f451d0c0068e27f7bde5c51a6300687ad3c212a538d912d651"
            )
        );
        let r = rules_of(&b);
        assert_eq!(r[0], (vec![], vec![64, 129]));
        assert_eq!(r[1].0, vec![64, 128, 129]);
        assert_eq!(r[126].0, vec![1, 64, 129]);
        assert_eq!(r[127].0, vec![0, 64, 65, 129]);
        assert!(r.iter().all(|(_, q)| [2, 126, 127].contains(&q.len())));
        assert!(verify_listing(&c, &l).unwrap().is_empty());
        assert!(verify_basis(&c, &l, &b).unwrap().is_empty());
    }

    #[test]
    fn one_attribute_each_gives_the_counts_printed() {
        // 21 and C6's 2^n for the table where object g lacks attribute g
        let want = [
            (1, 1, 2),
            (4, 0, 4),
            (5, 3, 8),
            (6, 6, 12),
            (7, 10, 17),
            (8, 15, 23),
        ];
        for (n, &(closed, rules, t)) in (1..=6).zip(&want) {
            let rows: Vec<Bits> = (0..n).map(|g| set(n, &[g])).collect();
            let c = Context::new(n, rows).unwrap();
            assert_eq!(concepts(&c, None, 100).unwrap().len(), closed);
            assert_eq!(implications(&c, t).unwrap().len(), rules);
            assert!(implications(&c, t - 1).is_err());
        }
        for (n, want) in [
            (1, 2),
            (2, 4),
            (3, 8),
            (4, 16),
            (5, 32),
            (6, 64),
            (10, 1024),
            (12, 4096),
        ] {
            let rows: Vec<Bits> = (0..n)
                .map(|g| set(n, &(0..n).filter(|&a| a != g).collect::<Vec<_>>()))
                .collect();
            let c = Context::new(n, rows).unwrap();
            assert_eq!(
                concepts(&c, None, MAX_LISTED).unwrap().len(),
                want,
                "n = {n}"
            );
        }
    }

    #[test]
    fn a_thousand_and_twenty_four_attributes() {
        // 22
        let c = table(1024, &[&[0, 1023], &[1, 1023], &[0, 1, 2]]);
        let l = concepts(&c, None, 100).unwrap();
        assert_eq!(l.len(), 8);
        assert_eq!(
            lists(&l)[..7],
            [
                vec![],
                vec![1023],
                vec![1],
                vec![1, 1023],
                vec![0],
                vec![0, 1023],
                vec![0, 1, 2]
            ]
        );
        assert_eq!(l.intents()[7].count(), 1024);
        assert!(verify_listing(&c, &l).unwrap().is_empty());
    }

    #[test]
    fn the_table_of_guigues_and_duquenne_page_8() {
        // Their table of six subjects and five traits a to e, read as attributes 0 to 4:
        // 1 ab, 2 bcd, 3 de, 4 c, 5 ac, 6 abcde (page 8).
        let c = table(
            5,
            &[
                &[0, 1],
                &[1, 2, 3],
                &[3, 4],
                &[2],
                &[0, 2],
                &[0, 1, 2, 3, 4],
            ],
        );
        // Fig. 1, page 8: the ten concepts, as (intent, extent) with subjects counted from 0.
        let l = concepts(&c, None, 100).unwrap();
        let mut got: Vec<(Vec<usize>, Vec<usize>)> = l
            .intents()
            .iter()
            .map(|b| {
                (
                    b.members().collect(),
                    c.extent(b).unwrap().members().collect(),
                )
            })
            .collect();
        got.sort();
        let mut want: Vec<(Vec<usize>, Vec<usize>)> = vec![
            (vec![], vec![0, 1, 2, 3, 4, 5]),
            (vec![0], vec![0, 4, 5]),
            (vec![1], vec![0, 1, 5]),
            (vec![2], vec![1, 3, 4, 5]),
            (vec![3], vec![1, 2, 5]),
            (vec![0, 1], vec![0, 5]),
            (vec![0, 2], vec![4, 5]),
            (vec![1, 2, 3], vec![1, 5]),
            (vec![3, 4], vec![2, 5]),
            (vec![0, 1, 2, 3, 4], vec![5]),
        ];
        want.sort();
        assert_eq!(got, want);
        // Page 16: the minimal nodes e, ad, bc, bd, cd, bcde, and six implications.
        let b = implications(&c, u32::MAX).unwrap();
        let mut premises: Vec<Vec<usize>> =
            b.rules().iter().map(|r| r.0.members().collect()).collect();
        premises.sort();
        let mut nodes = vec![
            vec![4],
            vec![0, 3],
            vec![1, 2],
            vec![1, 3],
            vec![2, 3],
            vec![1, 2, 3, 4],
        ];
        nodes.sort();
        assert_eq!(premises, nodes);
        assert_eq!(b.len(), 6);
        // e gives d; ad gives the rest; bc, cd and bd each give the third of bcd; bcde gives a.
        assert_eq!(
            rules_of(&b),
            vec![
                (vec![4], vec![3]),
                (vec![2, 3], vec![1]),
                (vec![1, 3], vec![2]),
                (vec![1, 2], vec![3]),
                (vec![1, 2, 3, 4], vec![0]),
                (vec![0, 3], vec![1, 2, 4]),
            ]
        );
        assert!(verify_basis(&c, &l, &b).unwrap().is_empty());
    }

    #[test]
    fn closure_is_a_closure_and_closed_sets_are_named_by_their_groups() {
        // C1, C2, C6 on every set of every table of up to 3 objects and 3 attributes.
        for m in 0..=3usize {
            for n in 0..=3usize {
                for code in 0..1usize << (n * m) {
                    let rows: Vec<Bits> = (0..n)
                        .map(|g| {
                            set(
                                m,
                                &(0..m)
                                    .filter(|a| code >> (g * m + a) & 1 == 1)
                                    .collect::<Vec<_>>(),
                            )
                        })
                        .collect();
                    let c = Context::new(m, rows.clone()).unwrap();
                    let listed = concepts(&c, None, MAX_LISTED).unwrap();
                    assert_eq!(listed.intents(), &closed_by_brute(&c)[..]);
                    assert!(listed.whole());
                    for x in 0..1usize << m {
                        let b = set(m, &(0..m).filter(|i| x >> i & 1 == 1).collect::<Vec<_>>());
                        let cl = c.closure(&b).unwrap();
                        assert!(inside(&b, &cl));
                        assert_eq!(c.closure(&cl).unwrap(), cl);
                        assert_eq!(c.intent(&c.extent(&b).unwrap()).unwrap(), cl);
                        for y in 0..1usize << m {
                            let d = set(m, &(0..m).filter(|i| y >> i & 1 == 1).collect::<Vec<_>>());
                            if inside(&b, &d) {
                                assert!(inside(&cl, &c.closure(&d).unwrap()));
                            }
                        }
                        // C3: the next closed set after any set
                        let next = next_intent(&c, Some(&b)).unwrap();
                        let want = listed
                            .intents()
                            .iter()
                            .find(|s| rank(&b, s) == Ordering::Less)
                            .cloned();
                        assert_eq!(next, want);
                    }
                    // the closed sets are the whole set and the intersections of rows
                    for b in listed.intents() {
                        let rows_in: Vec<&Bits> = rows.iter().filter(|r| inside(b, r)).collect();
                        let mut meet = Bits::full(m).unwrap();
                        for r in rows_in {
                            meet.intersect_with(r).unwrap();
                        }
                        assert_eq!(&meet, b);
                    }
                    let base = implications(&c, u32::MAX).unwrap();
                    let pseudo = pseudo_by_brute(&c);
                    let premises: Vec<Bits> = base.rules().iter().map(|r| r.0.clone()).collect();
                    assert_eq!(premises, pseudo);
                    let t = (listed.len() + pseudo.len()) as u32;
                    // I4: no list of one rule fewer, each `X gives closure(X) less X` with
                    // different premises, entails the table's closure of every set.
                    let open: Vec<Bits> = (0..1usize << m)
                        .map(|x| set(m, &(0..m).filter(|i| x >> i & 1 == 1).collect::<Vec<_>>()))
                        .filter(|b| c.closure(b).unwrap() != *b)
                        .collect();
                    let r = base.len();
                    for pick in 0..1usize << open.len() {
                        if r == 0 || pick.count_ones() as usize != r - 1 {
                            continue;
                        }
                        let mut fewer: Vec<(Bits, Bits)> = (0..open.len())
                            .filter(|k| pick >> k & 1 == 1)
                            .map(|k| {
                                let x = open[k].clone();
                                let q = c.closure(&x).unwrap().difference(&x).unwrap();
                                (x, q)
                            })
                            .collect();
                        fewer.sort_by(|a, b| rank(&a.0, &b.0));
                        let fewer = Basis::new(m, fewer).unwrap();
                        let entails = (0..1usize << m).all(|x| {
                            let b = set(m, &(0..m).filter(|i| x >> i & 1 == 1).collect::<Vec<_>>());
                            fewer.closure(&b).unwrap() == c.closure(&b).unwrap()
                        });
                        assert!(!entails, "a smaller base");
                    }
                    assert_eq!(implications(&c, t).unwrap(), base);
                    assert_eq!(
                        implications(&c, t - 1),
                        Err(Error::BudgetSpent { budget: t - 1 })
                    );
                    for x in 0..1usize << m {
                        let b = set(m, &(0..m).filter(|i| x >> i & 1 == 1).collect::<Vec<_>>());
                        assert_eq!(base.closure(&b).unwrap(), c.closure(&b).unwrap());
                    }
                    assert!(verify_listing(&c, &listed).unwrap().is_empty());
                    assert!(verify_basis(&c, &listed, &base).unwrap().is_empty());
                }
            }
        }
    }

    #[test]
    fn going_on_changes_nothing() {
        // C5 on example 9, every split.
        let c = nine();
        let all = concepts(&c, None, MAX_LISTED).unwrap();
        for j in 0..=12 {
            for k in 0..=12 {
                let a = concepts(&c, None, j).unwrap();
                let b = concepts(&c, a.last(), k).unwrap();
                let both = concepts(&c, None, j + k).unwrap();
                assert_eq!([a.intents(), b.intents()].concat(), both.intents());
                assert!(verify_listing(&c, &a).unwrap().is_empty());
                assert!(verify_listing(&c, &b).unwrap().is_empty());
            }
        }
        assert_eq!(all.len(), 11);
        // After the whole set: an empty listing that has ended.
        let whole = set(5, &[0, 1, 2, 3, 4]);
        let l = concepts(&c, Some(&whole), 3).unwrap();
        assert!(l.is_empty() && l.ended() && !l.whole());
        assert_eq!(l.last(), Some(&whole));
        // limit 0 after a set: empty, and its last is that set.
        let l = concepts(&c, Some(&set(5, &[2])), 0).unwrap();
        assert_eq!(l.last(), Some(&set(5, &[2])));
    }

    #[test]
    fn reordering_objects_or_repeating_a_row_changes_no_closed_set_and_no_rule() {
        // C7 and I6
        let c = nine();
        let r: Vec<Bits> = (0..5).map(|g| c.row(g).unwrap().clone()).collect();
        let shuffled = Context::new(
            5,
            vec![
                r[3].clone(),
                r[0].clone(),
                r[4].clone(),
                r[1].clone(),
                r[2].clone(),
                r[0].clone(),
            ],
        )
        .unwrap();
        assert_ne!(shuffled.digest(), c.digest());
        assert_eq!(
            concepts(&shuffled, None, 100).unwrap(),
            concepts(&c, None, 100).unwrap()
        );
        assert_eq!(
            implications(&shuffled, 100).unwrap().bytes(),
            implications(&c, 100).unwrap().bytes()
        );
        assert_eq!(c.row(5), None);
        assert_eq!(c.row(0), Some(&set(5, &[0, 1, 4])));
    }

    #[test]
    fn a_forged_listing_is_refused_and_a_true_one_passes() {
        // C8 and the control.
        let c = nine();
        let all = concepts(&c, None, MAX_LISTED).unwrap();
        let sets = all.intents().to_vec();
        // Rebuilt through the constructor: accepted.
        let again = Listing::new(5, None, sets.clone()).unwrap();
        assert!(verify_listing(&c, &again).unwrap().is_empty());
        // Each closed set but the last left out: refused; the last left out: the true first ten.
        for k in 0..sets.len() {
            let mut fewer = sets.clone();
            fewer.remove(k);
            let l = Listing::new(5, None, fewer).unwrap();
            let reasons = verify_listing(&c, &l).unwrap();
            assert_eq!(reasons.is_empty(), k == sets.len() - 1, "{k}");
            assert!(reasons.len() <= 5);
        }
        // A set that is not closed put in at its place.
        for x in 0..32usize {
            let b = set(5, &(0..5).filter(|i| x >> i & 1 == 1).collect::<Vec<_>>());
            if sets.contains(&b) {
                continue;
            }
            let mut more = sets.clone();
            let at = more
                .iter()
                .position(|s| rank(&b, s) == Ordering::Less)
                .unwrap();
            more.insert(at, b);
            let l = Listing::new(5, None, more).unwrap();
            assert!(!verify_listing(&c, &l).unwrap().is_empty());
        }
        // From the start, not starting with the first closed set.
        let l = Listing::new(5, None, sets[1..3].to_vec()).unwrap();
        assert!(!verify_listing(&c, &l).unwrap().is_empty());
        // A set between `after` and the first listed left out (the critic's F9).
        let l = Listing::new(5, Some(set(5, &[2])), vec![set(5, &[1, 2])]).unwrap();
        assert!(!verify_listing(&c, &l).unwrap().is_empty());
        // A neighbour's next left out in a part.
        let l = Listing::new(5, Some(set(5, &[3])), vec![set(5, &[2]), set(5, &[1, 2])]).unwrap();
        assert!(!verify_listing(&c, &l).unwrap().is_empty());
        // Another table's count of attributes: one reason.
        let other = table(4, &[&[0]]);
        assert_eq!(verify_listing(&other, &all).unwrap().len(), 1);
        // The words of a count of one.
        let one = table(1, &[&[0]]);
        let reason = &verify_listing(&one, &all).unwrap()[0];
        assert!(
            reason.contains("1 attribute") && !reason.contains("1 attributes"),
            "{reason}"
        );
    }

    #[test]
    fn a_forged_basis_is_refused_and_a_true_one_passes() {
        // I7 and the control.
        let c = nine();
        let all = concepts(&c, None, MAX_LISTED).unwrap();
        let base = implications(&c, 100).unwrap();
        let rules = base.rules().to_vec();
        let again = Basis::new(5, rules.clone()).unwrap();
        assert!(verify_basis(&c, &all, &again).unwrap().is_empty());
        for k in 0..rules.len() {
            let mut fewer = rules.clone();
            fewer.remove(k);
            let b = Basis::new(5, fewer).unwrap();
            assert!(
                !verify_basis(&c, &all, &b).unwrap().is_empty(),
                "left out {k}"
            );
            // its conclusion short of one attribute
            let (p, q) = &rules[k];
            for a in q.members() {
                let mut forged = rules.clone();
                let mut short = q.clone();
                short.remove(a);
                if short.is_empty() {
                    continue;
                }
                forged[k] = (p.clone(), short);
                let b = Basis::new(5, forged).unwrap();
                assert!(!verify_basis(&c, &all, &b).unwrap().is_empty());
            }
            // its premise changed by one attribute, the conclusion made true again
            for a in 0..5 {
                let mut p2 = p.clone();
                if !p2.remove(a) {
                    p2.insert(a).unwrap();
                }
                let q2 = c.closure(&p2).unwrap().difference(&p2).unwrap();
                if q2.is_empty() {
                    continue;
                }
                let mut forged = rules.clone();
                forged[k] = (p2, q2);
                forged.sort_by(|x, y| rank(&x.0, &y.0));
                if let Ok(b) = Basis::new(5, forged) {
                    assert!(
                        !verify_basis(&c, &all, &b).unwrap().is_empty(),
                        "premise {k} by {a}"
                    );
                }
            }
        }
        // A rule more, true, its premise not pseudo-closed.
        let mut more = rules.clone();
        more.push((set(5, &[0, 1, 2, 3]), set(5, &[4])));
        more.sort_by(|x, y| rank(&x.0, &y.0));
        let b = Basis::new(5, more).unwrap();
        let reasons = verify_basis(&c, &all, &b).unwrap();
        assert!(!reasons.is_empty() && reasons.len() <= 8);
        // A part of the listing is no proof; nor another table's base.
        let part = concepts(&c, None, 4).unwrap();
        assert_eq!(verify_basis(&c, &part, &base).unwrap().len(), 1);
        let other = Basis::new(4, vec![]).unwrap();
        assert_eq!(verify_basis(&c, &all, &other).unwrap().len(), 1);
        // A listing that is whole but not the table's: its reasons are passed on.
        let forged = Listing::new(5, None, vec![set(5, &[]), set(5, &[0, 1, 2, 3, 4])]).unwrap();
        assert!(!verify_basis(&c, &forged, &base).unwrap().is_empty());
    }

    #[test]
    fn the_constructors_refuse_in_order() {
        let outside = |r: Result<Context, Error>| {
            matches!(
                r,
                Err(Error::OutsideDomain {
                    operation: "a table",
                    ..
                })
            )
        };
        // 1: attributes 1,025; 65,537 rows of capacity 0; 4,097 rows of 1,024; a row of 3 at 4.
        assert!(outside(Context::new(1025, vec![])));
        assert!(Context::new(1024, vec![]).is_ok());
        assert!(outside(Context::new(
            0,
            vec![Bits::new(0).unwrap(); MAX_OBJECTS + 1]
        )));
        assert!(Context::new(0, vec![Bits::new(0).unwrap(); MAX_OBJECTS]).is_ok());
        assert!(outside(Context::new(
            1024,
            vec![Bits::new(1024).unwrap(); 4097]
        )));
        assert!(Context::new(1024, vec![Bits::new(1024).unwrap(); 4096]).is_ok());
        assert!(outside(Context::new(4, vec![Bits::new(3).unwrap()])));
        // In order: too many attributes is told before a row of the wrong size.
        let e = Context::new(1025, vec![Bits::new(3).unwrap()]).unwrap_err();
        assert!(e.to_string().contains("1025 attributes"), "{e}");
        let e = Context::new(2, vec![Bits::new(0).unwrap(); MAX_OBJECTS + 1]).unwrap_err();
        assert!(e.to_string().contains("65537 rows"), "{e}");
        let e = Context::new(4, vec![Bits::new(4).unwrap(), Bits::new(3).unwrap()]).unwrap_err();
        assert!(e.to_string().contains("row 1"), "{e}");
        let e = Context::new(1, vec![Bits::new(2).unwrap()]).unwrap_err();
        assert!(
            e.to_string().contains("1 attribute") && !e.to_string().contains("1 attributes"),
            "{e}"
        );
        // 2 and 3
        let c = table(4, &[&[0], &[1]]);
        let three = Bits::new(3).unwrap();
        assert!(matches!(c.extent(&three), Err(Error::OutsideDomain { .. })));
        assert!(matches!(
            c.closure(&three),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            next_intent(&c, Some(&three)),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(matches!(
            concepts(&c, Some(&three), 1),
            Err(Error::OutsideDomain { .. })
        ));
        let b = implications(&c, 100).unwrap();
        assert!(matches!(
            b.closure(&three),
            Err(Error::OutsideDomain {
                operation: "an implication base",
                ..
            })
        ));
        assert!(matches!(
            c.intent(&Bits::new(1).unwrap()),
            Err(Error::OutsideDomain { .. })
        ));
        assert_eq!(
            c.intent(&Bits::new(2).unwrap()).unwrap(),
            Bits::full(4).unwrap()
        );
        // 4, after 2
        assert!(matches!(
            concepts(&c, None, MAX_LISTED + 1),
            Err(Error::OutsideDomain { .. })
        ));
        assert!(concepts(&c, Some(&three), MAX_LISTED + 1)
            .unwrap_err()
            .to_string()
            .contains("below 3"));
        assert!(concepts(&c, None, MAX_LISTED).is_ok());
        // 5
        let lst = |r: Result<Listing, Error>| {
            matches!(
                r,
                Err(Error::OutsideDomain {
                    operation: "a listing",
                    ..
                })
            )
        };
        assert!(lst(Listing::new(1025, None, vec![])));
        assert!(lst(Listing::new(
            0,
            None,
            vec![Bits::new(0).unwrap(); MAX_LISTED + 1]
        )));
        assert!(lst(Listing::new(4, Some(Bits::new(3).unwrap()), vec![])));
        assert!(lst(Listing::new(4, None, vec![Bits::new(3).unwrap()])));
        assert!(lst(Listing::new(3, None, vec![set(3, &[1]), set(3, &[2])])));
        assert!(lst(Listing::new(3, None, vec![set(3, &[1]), set(3, &[1])])));
        assert!(lst(Listing::new(3, Some(set(3, &[0])), vec![set(3, &[1])])));
        assert!(Listing::new(3, Some(set(3, &[1])), vec![set(3, &[0])]).is_ok());
        assert!(Listing::new(0, None, vec![Bits::new(0).unwrap()]).is_ok());
        // 6
        let bas = |r: Result<Basis, Error>| {
            matches!(
                r,
                Err(Error::OutsideDomain {
                    operation: "an implication base",
                    ..
                })
            )
        };
        let rule = (set(2, &[0]), set(2, &[1]));
        assert!(bas(Basis::new(1025, vec![])));
        assert!(bas(Basis::new(2, vec![rule.clone(); MAX_RULES + 1])));
        assert!(bas(Basis::new(
            2,
            vec![(Bits::new(3).unwrap(), set(2, &[1]))]
        )));
        assert!(bas(Basis::new(
            2,
            vec![(set(2, &[0]), Bits::new(3).unwrap())]
        )));
        assert!(bas(Basis::new(2, vec![(set(2, &[0]), set(2, &[]))])));
        assert!(bas(Basis::new(2, vec![(set(2, &[0]), set(2, &[0, 1]))])));
        assert!(bas(Basis::new(2, vec![rule.clone(), rule.clone()])));
        assert!(bas(Basis::new(
            2,
            vec![(set(2, &[0]), set(2, &[1])), (set(2, &[1]), set(2, &[0]))]
        )));
        assert!(Basis::new(
            2,
            vec![(set(2, &[1]), set(2, &[0])), (set(2, &[0]), set(2, &[1]))]
        )
        .is_ok());
        let e = Basis::new(2, vec![rule.clone(); MAX_RULES + 1]).unwrap_err();
        assert!(e.to_string().contains("65537 rules"), "{e}");
        let base = Basis::new(1024, vec![]).unwrap();
        assert_eq!(
            (base.attributes(), base.len(), base.is_empty()),
            (1024, 0, true)
        );
    }

    #[test]
    fn the_budget_is_spent_before_each_set_is_looked_at() {
        for e in EXAMPLES {
            let c = table(e.m, e.rows);
            assert_eq!(implications(&c, 0), Err(Error::BudgetSpent { budget: 0 }));
            assert!(implications(&c, e.t).is_ok());
            assert!(implications(&c, u32::MAX).is_ok());
        }
    }

    #[test]
    fn the_word_boundaries_hold_against_the_brute_force() {
        // m = 63, 64, 65, 127, 128, 129: a table whose closed sets cross a word.
        for m in [63usize, 64, 65, 127, 128, 129] {
            let rows = vec![
                set(m, &[0, m - 1]),
                set(m, &[1, m - 1, m / 2]),
                set(m, &[0, 1, m - 2]),
                set(m, &(0..m).filter(|a| a % 2 == 0).collect::<Vec<_>>()),
            ];
            let c = Context::new(m, rows.clone()).unwrap();
            let l = concepts(&c, None, MAX_LISTED).unwrap();
            // closed sets: the whole set and every intersection of rows, by subsets of rows
            let mut want: Vec<Bits> = vec![Bits::full(m).unwrap()];
            for x in 1..16usize {
                let mut meet = Bits::full(m).unwrap();
                for (g, r) in rows.iter().enumerate() {
                    if x >> g & 1 == 1 {
                        meet.intersect_with(r).unwrap();
                    }
                }
                if !want.contains(&meet) {
                    want.push(meet);
                }
            }
            want.sort_by(rank);
            assert_eq!(l.intents(), &want[..], "m = {m}");
            assert!(verify_listing(&c, &l).unwrap().is_empty());
            let b = implications(&c, u32::MAX).unwrap();
            assert!(verify_basis(&c, &l, &b).unwrap().is_empty(), "m = {m}");
        }
    }

    #[test]
    fn the_most_rules_and_one_more() {
        // 362 objects and attributes, g with g alone: 65,341 rules (t = 65,705); 363: refused.
        if cfg!(debug_assertions) {
            return;
        }
        let diagonal = |n: usize| Context::new(n, (0..n).map(|g| set(n, &[g])).collect()).unwrap();
        let c = diagonal(362);
        assert!(matches!(
            implications(&c, 65_704),
            Err(Error::BudgetSpent { budget: 65_704 })
        ));
        let b = implications(&c, 65_705).unwrap();
        assert_eq!(b.len(), 65_341);
        let c = diagonal(363);
        assert!(matches!(
            implications(&c, u32::MAX),
            Err(Error::OutsideDomain {
                operation: "an implication base",
                ..
            })
        ));
    }

    #[test]
    fn the_longest_listing_and_one_more() {
        // g with every attribute but g: every one of the 2^m sets is closed. At 16 the whole listing
        // is the longest there can be; at 17 a listing stops at the same length, a part.
        if cfg!(debug_assertions) {
            return;
        }
        let all_but = |m: usize| {
            let rows = (0..m)
                .map(|g| set(m, &(0..m).filter(|&a| a != g).collect::<Vec<usize>>()))
                .collect();
            Context::new(m, rows).unwrap()
        };
        let c = all_but(16);
        let all = concepts(&c, None, MAX_LISTED).unwrap();
        assert_eq!(all.len(), MAX_LISTED);
        assert!(all.whole());
        assert!(verify_listing(&c, &all).unwrap().is_empty());
        assert_eq!(Listing::new(16, None, all.intents().to_vec()).unwrap(), all);
        assert!(matches!(
            concepts(&c, None, MAX_LISTED + 1),
            Err(Error::OutsideDomain { .. })
        ));
        let c = all_but(17);
        let part = concepts(&c, None, MAX_LISTED).unwrap();
        assert_eq!(part.len(), MAX_LISTED);
        assert!(!part.ended() && !part.whole());
        // Every set without attribute 0 comes before every set with it.
        assert_eq!(
            part.last(),
            Some(&set(17, &(1..17).collect::<Vec<usize>>()))
        );
        assert!(verify_listing(&c, &part).unwrap().is_empty());
        // Its sets as premises, each giving attribute 0: a list of exactly the most rules a base may hold.
        let rules: Vec<(Bits, Bits)> = part
            .intents()
            .iter()
            .map(|p| (p.clone(), set(17, &[0])))
            .collect();
        assert_eq!(Basis::new(17, rules).unwrap().len(), MAX_RULES);
        let next = concepts(&c, part.last(), MAX_LISTED).unwrap();
        assert_eq!(next.len(), MAX_LISTED);
        assert_eq!(next.intents()[0], set(17, &[0]));
        assert!(next.ended());
        assert!(verify_listing(&c, &next).unwrap().is_empty());
    }

    #[test]
    fn the_checkers_share_nothing_with_what_makes_the_values() {
        // The source as it is checked out, and with a carriage return before every line feed, as
        // a checkout on Windows writes it.
        let source = include_str!("concept.rs");
        for text in [source.to_string(), source.replace('\n', "\r\n")] {
            let end = text.find("#[cfg(test)]").expect("the tests");
            let body = |head: &str| {
                let start = text[..end].find(head).expect(head);
                let rest = &text[start..end];
                let close = rest.find("\n}").expect("its end");
                rest[..close + 2].to_string()
            };
            let checkers = [
                ("pub fn verify_listing(", 110),
                ("fn not_next(", 110),
                ("pub fn verify_basis(", 90),
                ("fn kept(", 90),
                ("fn holds(", 90),
                ("fn scan_closure(", 90),
                ("fn below_with(", 90),
                ("fn first_difference(", 90),
                ("fn rank(", 90),
                ("fn shown(", 90),
            ];
            for (head, most) in checkers {
                let b = body(head);
                assert!(b.lines().count() <= most, "{head} {}", b.lines().count());
                for item in [
                    "set_text(",
                    "inside(",
                    "agree_below(",
                    "before(",
                    "step(",
                    "table_step(",
                    "under_rules(",
                    ".close(",
                    ".closure(",
                    "next_intent(",
                    "concepts(",
                    "implications(",
                    "sized(",
                    "refuse(",
                    "Listing::new(",
                    "Basis::new(",
                    "Listing {",
                    "Basis {",
                    ".text()",
                ] {
                    assert!(!b.contains(item), "{head} names {item}");
                }
            }
            // The two checkers within their budgets, each with the functions only it calls.
            let lines =
                |heads: &[&str]| heads.iter().map(|h| body(h).lines().count()).sum::<usize>();
            assert!(lines(&["pub fn verify_listing(", "fn not_next("]) <= 110);
            assert!(lines(&["pub fn verify_basis(", "fn kept("]) <= 90);
            // And what makes the values calls none of the checkers' own functions.
            for head in [
                "pub fn next_intent(",
                "pub fn concepts(",
                "pub fn implications(",
                "fn step(",
                "fn table_step(",
                "fn under_rules(",
                "fn set_text(",
                "    fn close(",
                "    pub fn text(",
            ] {
                let b = body(head);
                for item in [
                    "holds(",
                    "scan_closure(",
                    "below_with(",
                    "first_difference(",
                    "rank(",
                    "kept(",
                    "not_next(",
                    "shown(",
                    "verify_",
                ] {
                    assert!(!b.contains(item), "{head} names {item}");
                }
            }
        }
    }
}
