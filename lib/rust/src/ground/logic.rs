//! `logic`: formulas over linear comparisons: one text, one normal form of rows, clauses.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - LOGIC-FORMULA formulas over linear comparisons: one text, one normal form of rows, clauses: [`parse`], [`render`], [`clauses`], [`Claims`], [`Formula`], [`Kind`], [`Relation`], [`Clauses`], [`Linear`], [`BaseRow`], [`LIMIT`], [`DEPTH`], [`canonical`], [`digest`], [`value`], [`rows`], implemented
//!
//! A value, [`Claims`], is a list of declarations and a list of named claims. A declaration names
//! a yes/no statement or a number, real or whole. A claim is a formula over them: declared
//! statements and comparisons of two linear sides, joined by `not`, `and`, `or`, `implies` and
//! `iff`. Nothing here searches or decides: a value is read, written, answered at a full
//! assignment, and brought to one normal form that a search or a linear program can take.
//!
//! **The text.** One line a declaration, then one line a claim, each ended by a line feed:
//!
//! ```text
//! declaration := kind name                 kind: statement | real | whole
//! claim       := name ":" formula
//! formula     := implies [ "iff" implies ]             (two sides only)
//! implies     := or [ "implies" implies ]              (to the right)
//! or          := and { "or" and }
//! and         := unary { "and" unary }
//! unary       := "not" unary | "(" formula ")" | statement-name | linear rel linear
//! rel         := "<=" | "<" | ">=" | ">" | "=" | "!="
//! linear      := [ "-" ] term { ( "+" | "-" ) term }
//! term        := number | number name | name
//! ```
//!
//! - the text is cut at line feeds only; a line that is empty or only spaces is skipped and
//!   counted; a last line without its line feed is read;
//! - a number is digits `0` to `9`, a fraction `p/q` or a decimal `p.ddd`, the longest that reads,
//!   and a `-` before it is read with it (see [`Rational`]'s grammar);
//! - a name is one or more characters, none a space, a control character (below U+0020, or
//!   U+007F) or one of `( ) : < > = ! + - * / . ,`; its first is not a digit `0` to `9`, and it is
//!   none of the eight words `statement real whole not and or implies iff`. Names are compared
//!   byte for byte: nothing is folded or normalised;
//! - spaces separate tokens and are needed only between two names or words;
//! - declarations come first, and declarations and claims share one space of names; a name is
//!   declared on a line above its use;
//! - a name where a formula may begin is a statement if it was declared one; otherwise a
//!   comparison begins. Parentheses go round a formula, never round one side of a comparison,
//!   and leave no trace in the value: `a and b and c` is one `and` of three parts, and
//!   `(a and b) and c` an `and` of two, the first of them an `and`.
//!
//! **One unreadable line refuses the whole text**, and every unreadable line is reported with its
//! number, counted from 1 with the blank ones, and the first thing wrong with it. A line that
//! holds a control character is refused before anything else of it is read. A line whose first
//! token is `statement`, `real` or `whole` is a declaration; a line whose first two tokens are a
//! name and `:` is a claim, and counts as one, for the rule that declarations come first, whether
//! or not the rest of it reads. A name is taken only by a line that reads.
//!
//! **The canonical text** is what [`render`] writes, and [`parse`] reads it back to the same
//! value: `kind name` a declaration, `name: formula` a claim, one space between tokens, a
//! parenthesis only where the grammar needs it, a coefficient of 1 not written, a term below
//! zero after the first written with ` - `, and every number as [`Rational`] prints it. A value's
//! bytes are that text in UTF-8, and its digest their SHA-256. No value has a text over
//! [`LIMIT`] bytes: [`parse`] and [`Claims::new`] refuse one that would.
//!
//! **The normal form of a comparison.** With `n` declared numbers, a comparison becomes a row
//! `a · x ≤ β` or `a · x < β` over them and a sign:
//! 1. `a_j` is the sum of the coefficients of number `j` on the left less those on the right, and
//!    `β` the constants on the right less those on the left;
//! 2. where some `a_j` is not zero, both are multiplied by the positive factor that makes `a`
//!    whole numbers with no common divisor; where every `a_j` is zero, `β` becomes −1, 0 or 1,
//!    as it is below zero, zero or above it;
//! 3. where the first `a_j` that is not zero is below zero, both change sign and the relation
//!    turns round.
//!
//! So two comparisons that ask the same question, written with another positive factor, with a
//! term on the other side or with the terms in another order, give the same row. Over the two
//! base rows `le`, `a · x ≤ β`, and `lt`, `a · x < β`: `<=` is `le`; `<` is `lt`; `>` is not
//! `le`; `>=` is not `lt`; `=` is "`le` and not `lt`"; `!=` is "`lt` or not `le`". A comparison
//! with no number left in it stays a row of zeros with its `β`.
//!
//! **The clauses.** [`clauses`] numbers the variables from 1: the declared statements, then the
//! base rows in order of first meeting, then one definition for each joined part (`and`, `or`,
//! `implies`, `iff`, `=` and `!=`; a `not` only changes a sign). A literal is `+v` or `−v`. Each
//! definition `d` is given both ways, so that in every truth of the statements and the base rows
//! exactly one truth of the definitions satisfies the clauses, and in it each claim's literal is
//! true exactly when the claim is:
//! - `and` of `p_1 … p_k`: `[−d, p_i]` for each part, then `[d, −p_1, …, −p_k]`;
//! - `or` of `p_1 … p_k`: `[−d, p_1, …, p_k]`, then `[d, −p_i]` for each part;
//! - `p implies q`: `[−d, −p, q]`, `[d, p]`, `[d, −q]`;
//! - `p iff q`: `[−d, −p, q]`, `[−d, p, −q]`, `[d, p, q]`, `[d, −p, −q]`;
//! - `=`: `[−d, le]`, `[−d, −lt]`, `[d, −le, lt]`; `!=`: `[−d, lt, −le]`, `[d, −lt]`, `[d, le]`.
//!
//! No claim is asserted: a caller adds the clause `[tops[j]]` for each claim it wants to hold.
//! [`Clauses::rows_of`] turns literals of base rows into rows and strict marks, the two arguments
//! of [`crate::ground::lp::feasible`].

use crate::ground::num::{primitive_factor, Rational};
use crate::ground::text::{hex, Sha256};
use crate::Error;
use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt;
use std::str::FromStr;

/// The most bytes of a text, the most nodes and terms of a value, and the most cells of the base
/// rows, a cell being one number of one row.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{parse, LIMIT};
/// assert_eq!(LIMIT, 1 << 20);
/// assert!(parse(&" ".repeat(LIMIT)).is_ok());
/// assert_eq!(parse(&" ".repeat(LIMIT + 1)).unwrap_err().name(), "OutsideDomain");
/// ```
pub const LIMIT: usize = 1_048_576;

/// The deepest formula. A statement or a comparison has depth 1; any other node, 1 more than its
/// deepest part. [`Claims::new`] refuses a formula of depth above it. [`parse`] refuses a line
/// whose formula has depth above it, or that holds more than this many parentheses open at once;
/// the two are counted apart. [`render`] never opens more than `DEPTH − 1` at once.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{parse, DEPTH};
/// let nested = |nots: usize| format!("statement p\nc: {}p\n", "not ".repeat(nots));
/// assert!(parse(&nested(DEPTH - 1)).is_ok());
/// assert_eq!(parse(&nested(DEPTH)).unwrap_err().name(), "GrammarError");
/// ```
pub const DEPTH: usize = 64;

/// The operation every refusal of this module names.
const OP: &str = "reading claims";
/// The eight words of the grammar, none of which is a name.
const WORDS: [&str; 8] = [
    "statement",
    "real",
    "whole",
    "not",
    "and",
    "or",
    "implies",
    "iff",
];
const TOO_DEEP: &str = "nested deeper than 64";
const NEEDS_RELATION: &str = "a comparison needs one of <= < >= > = !=";

fn outside(reason: String) -> Error {
    Error::OutsideDomain {
        operation: OP,
        reason,
    }
}

/// An arithmetic result of this module: whatever it could not hold is an `Overflow` of its own.
fn held<T>(result: Result<T, Error>) -> Result<T, Error> {
    result.map_err(|_| Error::Overflow { operation: OP })
}

/// What a declaration declares.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{parse, Kind};
/// let claims = parse("statement p\nreal x\nwhole n\n")?;
/// let kinds: Vec<Kind> = claims.declarations().iter().map(|(kind, _)| *kind).collect();
/// assert_eq!(kinds, [Kind::Statement, Kind::Real, Kind::Whole]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// A statement that is true or false.
    Statement,
    /// A number: any exact fraction.
    Real,
    /// A number that is whole. The kind is recorded, and [`Claims::value`] refuses a fraction
    /// for it; the rows of [`clauses`] do not carry it.
    Whole,
}

impl Kind {
    const fn word(self) -> &'static str {
        match self {
            Self::Statement => "statement",
            Self::Real => "real",
            Self::Whole => "whole",
        }
    }
}

/// The relation of a comparison, written `<=`, `<`, `>=`, `>`, `=` and `!=`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{parse, Formula, Relation};
/// let claims = parse("real x\na: x != 1\n")?;
/// assert!(matches!(&claims.claims()[0].1, Formula::Compare(_, Relation::Ne, _)));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Relation {
    /// `<=`: at most.
    Le,
    /// `<`: below.
    Lt,
    /// `>=`: at least.
    Ge,
    /// `>`: above.
    Gt,
    /// `=`: equal.
    Eq,
    /// `!=`: not equal.
    Ne,
}

impl Relation {
    const fn mark(self) -> &'static str {
        match self {
            Self::Le => "<=",
            Self::Lt => "<",
            Self::Ge => ">=",
            Self::Gt => ">",
            Self::Eq => "=",
            Self::Ne => "!=",
        }
    }

    fn of(mark: &str) -> Option<Self> {
        [Self::Le, Self::Lt, Self::Ge, Self::Gt, Self::Eq, Self::Ne]
            .into_iter()
            .find(|r| r.mark() == mark)
    }

    /// Whether the relation holds where the left side compares so with the right.
    fn holds(self, order: Ordering) -> bool {
        match self {
            Self::Le => order != Ordering::Greater,
            Self::Lt => order == Ordering::Less,
            Self::Ge => order != Ordering::Less,
            Self::Gt => order == Ordering::Greater,
            Self::Eq => order == Ordering::Equal,
            Self::Ne => order != Ordering::Equal,
        }
    }

    /// The relation after both sides change sign.
    const fn turned(self) -> Self {
        match self {
            Self::Le => Self::Ge,
            Self::Lt => Self::Gt,
            Self::Ge => Self::Le,
            Self::Gt => Self::Lt,
            Self::Eq => Self::Eq,
            Self::Ne => Self::Ne,
        }
    }
}

/// One side of a comparison, kept as written: each term a coefficient and the place of a
/// declared number among the declarations, or `None` for a constant.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{parse, Formula, Linear};
/// use fastwsp::ground::num::Rational;
/// let claims = parse("statement p\nreal x\na: 2 x - 1/2 <= x\n")?;
/// let Formula::Compare(left, _, right) = &claims.claims()[0].1 else { unreachable!() };
/// let want: Linear = vec![(Rational::integer(2), Some(1)), (Rational::new(-1, 2)?, None)];
/// assert_eq!((left, right), (&want, &vec![(Rational::ONE, Some(1))]));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub type Linear = Vec<(Rational, Option<u32>)>;

/// A formula: a declared statement, a comparison of two linear sides, or formulas joined.
///
/// Its `Clone`, `==`, `Debug` and drop go as deep as the value; a value deeper than [`DEPTH`] is
/// refused by [`Claims::new`] and is its maker's to take apart.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{parse, Formula};
/// let claims = parse("statement p\nstatement q\nc: not p or q\n")?;
/// let want = Formula::Or(vec![Formula::Not(Box::new(Formula::Statement(0))), Formula::Statement(1)]);
/// assert_eq!(claims.claims()[0].1, want);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Formula {
    /// A declared statement, by its place among the declarations.
    Statement(u32),
    /// A comparison: the left side, the relation, the right side.
    Compare(Linear, Relation, Linear),
    /// Not the part.
    Not(Box<Formula>),
    /// Every part: two parts or more.
    And(Vec<Formula>),
    /// Some part: two parts or more.
    Or(Vec<Formula>),
    /// The first implies the second.
    Implies(Box<Formula>, Box<Formula>),
    /// The two are true together or false together.
    Iff(Box<Formula>, Box<Formula>),
}

/// Declarations and named claims over them: the value this module reads, writes and brings to
/// its normal form. Every value has one canonical text, at most [`LIMIT`] bytes of it.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{parse, render};
/// let text = "whole n\nstatement p\nc1: n <= 25\nc2: p implies n >= 32\n";
/// let claims = parse(text)?;
/// assert_eq!(render(&claims), text);
/// assert_eq!(claims.value(&[true], &[30.into()])?, [false, false]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Claims {
    declarations: Vec<(Kind, String)>,
    claims: Vec<(String, Formula)>,
}

/// Whether a character may stand in a name.
fn name_char(c: char) -> bool {
    !(c <= ' ' || c == '\u{7f}' || "():<>=!+-*/.,".contains(c))
}

/// Whether a text is a name of the grammar.
fn is_name(text: &str) -> bool {
    text.chars().next().is_some_and(|c| !c.is_ascii_digit())
        && text.chars().all(name_char)
        && !WORDS.contains(&text)
}

/// For each declaration its place among those of its sort, a statement among the statements and
/// a number among the numbers; then the count of statements and of numbers.
fn places(declarations: &[(Kind, String)]) -> (Vec<u32>, u32, u32) {
    let (mut statements, mut numbers) = (0u32, 0u32);
    let places = declarations
        .iter()
        .map(|(kind, _)| {
            let count = if *kind == Kind::Statement {
                &mut statements
            } else {
                &mut numbers
            };
            let place = *count;
            *count = count.saturating_add(1);
            place
        })
        .collect();
    (places, statements, numbers)
}

/// The depth and the size of one formula, walked with a stack of its own: every node no deeper
/// than [`DEPTH`], every place a declaration of the right kind, every join of enough parts, and
/// the nodes and terms counted into `count`, which may not pass [`LIMIT`].
fn measure(
    formula: &Formula,
    declarations: &[(Kind, String)],
    count: &mut usize,
) -> Result<(), String> {
    let over = || format!("more than {LIMIT} nodes and terms");
    let kind = |place: u32| {
        usize::try_from(place)
            .ok()
            .and_then(|i| declarations.get(i))
            .map(|(kind, _)| *kind)
    };
    let mut stack: Vec<(&Formula, usize)> = vec![(formula, 1)];
    while let Some((node, depth)) = stack.pop() {
        if depth > DEPTH {
            return Err(TOO_DEEP.into());
        }
        *count = count.saturating_add(1);
        let waiting = count.saturating_add(stack.len());
        match node {
            Formula::Statement(place) => match kind(*place) {
                Some(Kind::Statement) => {}
                Some(_) => return Err(format!("place {place} is a number, not a statement")),
                None => return Err(format!("place {place} is no declaration")),
            },
            Formula::Compare(left, _, right) => {
                for side in [left, right] {
                    if side.is_empty() {
                        return Err("a comparison with an empty side".into());
                    }
                    *count = count.saturating_add(side.len());
                    for (_, place) in side {
                        match place.map(|p| (p, kind(p))) {
                            None | Some((_, Some(Kind::Real | Kind::Whole))) => {}
                            Some((p, Some(_))) => {
                                return Err(format!("place {p} is a statement, not a number"))
                            }
                            Some((p, None)) => return Err(format!("place {p} is no declaration")),
                        }
                    }
                }
            }
            Formula::Not(part) => stack.push((&**part, depth + 1)),
            Formula::And(parts) | Formula::Or(parts) => {
                if parts.len() < 2 {
                    return Err(format!("a join of {} parts, not two or more", parts.len()));
                }
                if waiting.saturating_add(parts.len()) > LIMIT {
                    return Err(over());
                }
                stack.extend(parts.iter().map(|part| (part, depth + 1)));
            }
            Formula::Implies(first, second) | Formula::Iff(first, second) => {
                stack.push((&**first, depth + 1));
                stack.push((&**second, depth + 1));
            }
        }
        if *count > LIMIT {
            return Err(over());
        }
    }
    Ok(())
}

/// A sink that only counts what is written to it, and stops past [`LIMIT`] bytes.
struct Counted(usize);

impl fmt::Write for Counted {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0 = self.0.saturating_add(text.len());
        if self.0 > LIMIT {
            Err(fmt::Error)
        } else {
            Ok(())
        }
    }
}

/// A sink that hashes what is written to it.
struct Hashed(Sha256);

impl fmt::Write for Hashed {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.0.update(text.as_bytes());
        Ok(())
    }
}

/// Refuses declarations and claims whose canonical text would be over [`LIMIT`] bytes.
fn fits(declarations: &[(Kind, String)], claims: &[(String, Formula)]) -> Result<(), Error> {
    write_claims(&mut Counted(0), declarations, claims)
        .map_err(|_| outside(format!("the value's text is over {LIMIT} bytes")))
}

fn write_claims<W: fmt::Write>(
    out: &mut W,
    declarations: &[(Kind, String)],
    claims: &[(String, Formula)],
) -> fmt::Result {
    for (kind, name) in declarations {
        writeln!(out, "{} {name}", kind.word())?;
    }
    for (name, formula) in claims {
        write!(out, "{name}: ")?;
        write_formula(out, formula, declarations)?;
        out.write_char('\n')?;
    }
    Ok(())
}

/// A part of a join: as it is where `bare`, in parentheses otherwise.
fn write_part<W: fmt::Write>(
    out: &mut W,
    part: &Formula,
    bare: bool,
    declarations: &[(Kind, String)],
) -> fmt::Result {
    if bare {
        return write_formula(out, part, declarations);
    }
    out.write_char('(')?;
    write_formula(out, part, declarations)?;
    out.write_char(')')
}

fn write_formula<W: fmt::Write>(
    out: &mut W,
    formula: &Formula,
    declarations: &[(Kind, String)],
) -> fmt::Result {
    fn tight(formula: &Formula) -> bool {
        matches!(
            formula,
            Formula::Statement(_) | Formula::Compare(..) | Formula::Not(_)
        )
    }
    match formula {
        Formula::Statement(place) => out.write_str(name_at(declarations, *place)),
        Formula::Compare(left, relation, right) => {
            write_linear(out, left, declarations)?;
            write!(out, " {} ", relation.mark())?;
            write_linear(out, right, declarations)
        }
        Formula::Not(part) => {
            out.write_str("not ")?;
            write_part(out, part, tight(part), declarations)
        }
        Formula::And(parts) => {
            for (k, part) in parts.iter().enumerate() {
                if k > 0 {
                    out.write_str(" and ")?;
                }
                write_part(out, part, tight(part), declarations)?;
            }
            Ok(())
        }
        Formula::Or(parts) => {
            for (k, part) in parts.iter().enumerate() {
                if k > 0 {
                    out.write_str(" or ")?;
                }
                let bare = tight(part) || matches!(part, Formula::And(_));
                write_part(out, part, bare, declarations)?;
            }
            Ok(())
        }
        Formula::Implies(first, second) => {
            let bare = !matches!(**first, Formula::Implies(..) | Formula::Iff(..));
            write_part(out, first, bare, declarations)?;
            out.write_str(" implies ")?;
            let bare = !matches!(**second, Formula::Iff(..));
            write_part(out, second, bare, declarations)
        }
        Formula::Iff(first, second) => {
            let bare = !matches!(**first, Formula::Iff(..));
            write_part(out, first, bare, declarations)?;
            out.write_str(" iff ")?;
            let bare = !matches!(**second, Formula::Iff(..));
            write_part(out, second, bare, declarations)
        }
    }
}

fn name_at(declarations: &[(Kind, String)], place: u32) -> &str {
    usize::try_from(place)
        .ok()
        .and_then(|i| declarations.get(i))
        .map_or("", |(_, name)| name.as_str())
}

/// One side of a comparison. The sign of a term is written apart from its size, so no number is
/// negated to write it.
fn write_linear<W: fmt::Write>(
    out: &mut W,
    side: &Linear,
    declarations: &[(Kind, String)],
) -> fmt::Result {
    for (k, (coefficient, place)) in side.iter().enumerate() {
        let below = coefficient.numerator() < 0;
        match (k, below) {
            (0, false) => {}
            (0, true) => out.write_char('-')?,
            (_, false) => out.write_str(" + ")?,
            (_, true) => out.write_str(" - ")?,
        }
        let size = coefficient.numerator().unsigned_abs();
        let one = size == 1 && coefficient.is_integer();
        if !(one && place.is_some()) {
            write!(out, "{size}")?;
            if !coefficient.is_integer() {
                write!(out, "/{}", coefficient.denominator())?;
            }
        }
        if let Some(place) = place {
            if !one {
                out.write_char(' ')?;
            }
            out.write_str(name_at(declarations, *place))?;
        }
    }
    Ok(())
}

impl Claims {
    /// The value of these declarations, each a kind and a name, and these claims, each a name and
    /// a formula. Refused with `OutsideDomain`: a name that is not a name of the grammar, or used
    /// twice among the declarations and the claims; a place that is no declaration, or of the
    /// wrong kind; an `And` or `Or` of fewer than two parts; a comparison with an empty side; a
    /// formula deeper than [`DEPTH`]; more than [`LIMIT`] nodes and terms; and a value whose text
    /// would be over [`LIMIT`] bytes. A formula is measured with a stack of its own before any
    /// part of it is copied, so one nested too deep is refused and never walked by recursion.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::logic::{render, Claims, Formula, Kind, Relation};
    /// use fastwsp::ground::num::Rational;
    /// let declarations = [(Kind::Real, "x".to_string())];
    /// let below = Formula::Compare(vec![(Rational::ONE, Some(0))], Relation::Lt, vec![(Rational::integer(3), None)]);
    /// let claims = Claims::new(&declarations, &[("a".to_string(), below)])?;
    /// assert_eq!(render(&claims), "real x\na: x < 3\n");
    /// let empty = Formula::And(vec![]);
    /// assert_eq!(Claims::new(&declarations, &[("a".to_string(), empty)]).unwrap_err().name(), "OutsideDomain");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(
        declarations: &[(Kind, String)],
        claims: &[(String, Formula)],
    ) -> Result<Self, Error> {
        let mut names = BTreeSet::new();
        let declared = declarations.iter().map(|(_, name)| name);
        for name in declared.chain(claims.iter().map(|(name, _)| name)) {
            if !is_name(name) {
                return Err(outside(format!("{name:?} is not a name")));
            }
            if !names.insert(name.as_str()) {
                return Err(outside(format!("{name} is used twice")));
            }
        }
        let mut count = 0;
        for (name, formula) in claims {
            measure(formula, declarations, &mut count)
                .map_err(|reason| outside(format!("claim {name}: {reason}")))?;
        }
        fits(declarations, claims)?;
        Ok(Self {
            declarations: declarations.to_vec(),
            claims: claims.to_vec(),
        })
    }

    /// The declarations, in order: each a kind and a name.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::logic::{parse, Kind};
    /// let claims = parse("real x\nstatement p\n")?;
    /// assert_eq!(claims.declarations(), [(Kind::Real, "x".to_string()), (Kind::Statement, "p".to_string())]);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn declarations(&self) -> &[(Kind, String)] {
        &self.declarations
    }

    /// The claims, in order: each a name and a formula.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::logic::{parse, Formula};
    /// let claims = parse("statement p\nc: p\n")?;
    /// assert_eq!(claims.claims(), [("c".to_string(), Formula::Statement(0))]);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn claims(&self) -> &[(String, Formula)] {
        &self.claims
    }

    /// Each claim's answer at a full assignment: `statements` holds one truth for each declared
    /// statement and `numbers` one number for each declared `real` or `whole`, both in the order
    /// of the declarations. A side of a comparison is the sum of its terms as written, and every
    /// comparison of every claim is computed. Refused with `OutsideDomain` when either list has
    /// the wrong length or a `whole` number is given a fraction, and with `Overflow` when a
    /// product or a sum needs more than 128 bits.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::logic::parse;
    /// use fastwsp::ground::num::Rational;
    /// let claims = parse("statement p\nreal x\na: p implies x < 100\nb: 2 x = 1\n")?;
    /// assert_eq!(claims.value(&[true], &[Rational::new(1, 2)?])?, [true, true]);
    /// assert_eq!(claims.value(&[true], &[Rational::integer(100)])?, [false, false]);
    /// assert_eq!(claims.value(&[], &[Rational::ONE]).unwrap_err().name(), "OutsideDomain");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn value(&self, statements: &[bool], numbers: &[Rational]) -> Result<Vec<bool>, Error> {
        let (places, s, n) = places(&self.declarations);
        if u32::try_from(statements.len()) != Ok(s) {
            return Err(outside(format!(
                "{} truths for {s} declared statements",
                statements.len()
            )));
        }
        if u32::try_from(numbers.len()) != Ok(n) {
            return Err(outside(format!(
                "{} numbers for {n} declared numbers",
                numbers.len()
            )));
        }
        let at = Point {
            places: &places,
            statements,
            numbers,
        };
        for (place, (kind, name)) in self.declarations.iter().enumerate() {
            let given = at.number(u32::try_from(place).unwrap_or(u32::MAX));
            if *kind == Kind::Whole && !given.is_integer() {
                return Err(outside(format!("{name} is whole and was given {given}")));
            }
        }
        self.claims
            .iter()
            .map(|(_, formula)| at.answer(formula))
            .collect()
    }

    /// The SHA-256 of the canonical text, in lowercase hex. Two values are equal exactly when
    /// their digests are.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::logic::parse;
    /// let digest = parse("")?.digest();
    /// assert_eq!(digest, "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855");
    /// assert_eq!(parse("real x\na:2x<=1")?.digest(), parse("real x\na: 2 x <= 1\n")?.digest());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        let mut hashed = Hashed(Sha256::new());
        // A hash refuses nothing that is written to it.
        let _ = write_claims(&mut hashed, &self.declarations, &self.claims);
        hex(&hashed.0.finish())
    }
}

/// A full assignment, read by a declaration's place.
struct Point<'a> {
    places: &'a [u32],
    statements: &'a [bool],
    numbers: &'a [Rational],
}

impl Point<'_> {
    fn place(&self, declaration: u32) -> Option<usize> {
        let place = self.places.get(usize::try_from(declaration).ok()?)?;
        usize::try_from(*place).ok()
    }

    fn number(&self, declaration: u32) -> Rational {
        self.place(declaration)
            .and_then(|i| self.numbers.get(i))
            .copied()
            .unwrap_or(Rational::ZERO)
    }

    fn sum(&self, side: &Linear) -> Result<Rational, Error> {
        let mut total = Rational::ZERO;
        for (coefficient, place) in side {
            let term = match place {
                Some(place) => held(coefficient.checked_mul(&self.number(*place)))?,
                None => *coefficient,
            };
            total = held(total.checked_add(&term))?;
        }
        Ok(total)
    }

    fn answer(&self, formula: &Formula) -> Result<bool, Error> {
        Ok(match formula {
            Formula::Statement(place) => self
                .place(*place)
                .and_then(|i| self.statements.get(i))
                .copied()
                .unwrap_or(false),
            Formula::Compare(left, relation, right) => {
                relation.holds(self.sum(left)?.cmp(&self.sum(right)?))
            }
            Formula::Not(part) => !self.answer(part)?,
            Formula::And(parts) => {
                let mut all = true;
                for part in parts {
                    all &= self.answer(part)?;
                }
                all
            }
            Formula::Or(parts) => {
                let mut any = false;
                for part in parts {
                    any |= self.answer(part)?;
                }
                any
            }
            Formula::Implies(first, second) => {
                let (first, second) = (self.answer(first)?, self.answer(second)?);
                !first || second
            }
            Formula::Iff(first, second) => self.answer(first)? == self.answer(second)?,
        })
    }
}

/// A token of a line.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    /// One of `( ) : <= < >= > = != + -`.
    Mark(&'a str),
    /// Digits, with a fraction's or a decimal's second run of digits.
    Number(&'a str),
    /// A name, or one of the eight words.
    Word(&'a str),
    /// A character that begins no token: `*`, `/`, `.`, `,`, or a `!` without its `=`.
    Other(&'a str),
}

impl<'a> Token<'a> {
    const fn text(self) -> &'a str {
        match self {
            Self::Mark(text) | Self::Number(text) | Self::Word(text) | Self::Other(text) => text,
        }
    }

    /// The name this token is, if it is one: a word that is none of the eight.
    fn name(self) -> Option<&'a str> {
        match self {
            Self::Word(word) if !WORDS.contains(&word) => Some(word),
            _ => None,
        }
    }
}

/// The tokens of a line, one at a time.
struct Lexer<'a> {
    rest: &'a str,
}

impl<'a> Lexer<'a> {
    fn token(&mut self) -> Option<Token<'a>> {
        let rest = self.rest.trim_start_matches(' ');
        let first = rest.chars().next()?;
        let (token, len) = if first.is_ascii_digit() {
            let bytes = rest.as_bytes();
            let digits = |from: usize| {
                bytes
                    .iter()
                    .skip(from)
                    .take_while(|b| b.is_ascii_digit())
                    .count()
            };
            let mut len = digits(0);
            if matches!(bytes.get(len), Some(b'/' | b'.')) {
                let more = digits(len + 1);
                if more > 0 {
                    len += 1 + more;
                }
            }
            (Token::Number(&rest[..len]), len)
        } else if ["<=", ">=", "!="].iter().any(|m| rest.starts_with(m)) {
            (Token::Mark(&rest[..2]), 2)
        } else if "():<>=+-".contains(first) {
            (Token::Mark(&rest[..1]), 1)
        } else {
            match rest.find(|c| !name_char(c)).unwrap_or(rest.len()) {
                0 => {
                    let len = first.len_utf8();
                    (Token::Other(&rest[..len]), len)
                }
                len => (Token::Word(&rest[..len]), len),
            }
        };
        self.rest = &rest[len..];
        Some(token)
    }
}

/// What a name of the text is.
#[derive(Clone, Copy)]
enum Named {
    /// A declared statement, at this place among the declarations.
    Statement(u32),
    /// A declared number, at this place among the declarations.
    Number(u32),
    /// A claim.
    Claim,
}

/// One past the depth of a node's deepest part, or the refusal of a formula too deep.
fn deeper(depth: usize) -> Result<usize, String> {
    if depth < DEPTH {
        Ok(depth + 1)
    } else {
        Err(TOO_DEEP.into())
    }
}

/// The reader of one claim's formula. Each function gives a formula and its depth, or the first
/// thing wrong. It recurses only through a parenthesis, of which at most [`DEPTH`] are open at
/// once; a run of `not` and a run of `implies` are read in a loop.
struct Reader<'a, 'n> {
    lexer: Lexer<'a>,
    next: Option<Token<'a>>,
    names: &'n BTreeMap<&'a str, Named>,
    open: usize,
}

impl Reader<'_, '_> {
    fn advance(&mut self) {
        self.next = self.lexer.token();
    }

    fn word(&mut self, word: &str) -> bool {
        let found = matches!(self.next, Some(Token::Word(w)) if w == word);
        if found {
            self.advance();
        }
        found
    }

    fn mark(&mut self, mark: &str) -> bool {
        let found = matches!(self.next, Some(Token::Mark(m)) if m == mark);
        if found {
            self.advance();
        }
        found
    }

    fn unexpected(&self) -> String {
        match self.next {
            Some(token) => format!("unexpected {}", token.text()),
            None => "unexpected end of line".into(),
        }
    }

    fn formula(&mut self) -> Result<(Formula, usize), String> {
        let (left, depth) = self.implies()?;
        if !self.word("iff") {
            return Ok((left, depth));
        }
        let (right, other) = self.implies()?;
        let depth = deeper(depth.max(other))?;
        Ok((Formula::Iff(Box::new(left), Box::new(right)), depth))
    }

    fn implies(&mut self) -> Result<(Formula, usize), String> {
        let mut parts = vec![self.or()?];
        while self.word("implies") {
            parts.push(self.or()?);
        }
        // Joined from the right: a implies b implies c is a implies (b implies c).
        let mut joined: Option<(Formula, usize)> = None;
        while let Some((part, depth)) = parts.pop() {
            joined = Some(match joined {
                None => (part, depth),
                Some((right, other)) => (
                    Formula::Implies(Box::new(part), Box::new(right)),
                    deeper(depth.max(other))?,
                ),
            });
        }
        joined.ok_or_else(|| self.unexpected())
    }

    fn or(&mut self) -> Result<(Formula, usize), String> {
        let (first, mut depth) = self.and()?;
        if !matches!(self.next, Some(Token::Word("or"))) {
            return Ok((first, depth));
        }
        let mut parts = vec![first];
        while self.word("or") {
            let (part, other) = self.and()?;
            depth = depth.max(other);
            parts.push(part);
        }
        parts.shrink_to_fit();
        Ok((Formula::Or(parts), deeper(depth)?))
    }

    fn and(&mut self) -> Result<(Formula, usize), String> {
        let (first, mut depth) = self.unary()?;
        if !matches!(self.next, Some(Token::Word("and"))) {
            return Ok((first, depth));
        }
        let mut parts = vec![first];
        while self.word("and") {
            let (part, other) = self.unary()?;
            depth = depth.max(other);
            parts.push(part);
        }
        parts.shrink_to_fit();
        Ok((Formula::And(parts), deeper(depth)?))
    }

    fn unary(&mut self) -> Result<(Formula, usize), String> {
        let mut nots = 0usize;
        while self.word("not") {
            nots = nots.saturating_add(1);
        }
        let (mut formula, depth) = self.atom()?;
        if nots > DEPTH.saturating_sub(depth) {
            return Err(TOO_DEEP.into());
        }
        for _ in 0..nots {
            formula = Formula::Not(Box::new(formula));
        }
        Ok((formula, depth + nots))
    }

    fn atom(&mut self) -> Result<(Formula, usize), String> {
        match self.next {
            Some(Token::Mark("(")) => {
                if self.open == DEPTH {
                    return Err(TOO_DEEP.into());
                }
                self.open += 1;
                self.advance();
                let inner = self.formula()?;
                if !self.mark(")") {
                    return Err(self.unexpected());
                }
                self.open -= 1;
                Ok(inner)
            }
            Some(Token::Number(_) | Token::Mark("-")) => self.compare(),
            Some(token) => match token.name() {
                Some(name) => match self.names.get(name) {
                    Some(Named::Statement(place)) => {
                        let place = *place;
                        self.advance();
                        Ok((Formula::Statement(place), 1))
                    }
                    _ => self.compare(),
                },
                None => Err(self.unexpected()),
            },
            None => Err(self.unexpected()),
        }
    }

    fn compare(&mut self) -> Result<(Formula, usize), String> {
        let left = self.linear()?;
        let relation = match self.next {
            Some(Token::Mark(mark)) => match Relation::of(mark) {
                Some(relation) => relation,
                None if mark == ")" => return Err(NEEDS_RELATION.into()),
                None => return Err(self.unexpected()),
            },
            // Where a formula may end, the comparison is what is not whole.
            None | Some(Token::Word("and" | "or" | "implies" | "iff")) => {
                return Err(NEEDS_RELATION.into())
            }
            Some(_) => return Err(self.unexpected()),
        };
        self.advance();
        let right = self.linear()?;
        Ok((Formula::Compare(left, relation, right), 1))
    }

    fn linear(&mut self) -> Result<Linear, String> {
        let mut terms = Vec::new();
        let mut below = self.mark("-");
        loop {
            terms.push(self.term(below)?);
            if self.mark("+") {
                below = false;
            } else if self.mark("-") {
                below = true;
            } else {
                break;
            }
        }
        terms.shrink_to_fit();
        Ok(terms)
    }

    /// One term; `below` where a `-` stands before it, which is read with its number.
    fn term(&mut self, below: bool) -> Result<(Rational, Option<u32>), String> {
        let Some(token) = self.next else {
            return Err(self.unexpected());
        };
        if let Token::Number(digits) = token {
            let sign = if below { "-" } else { "" };
            let read = if below {
                Rational::from_str(&format!("-{digits}"))
            } else {
                Rational::from_str(digits)
            };
            let coefficient = read.map_err(|_| format!("{sign}{digits} is not a number"))?;
            self.advance();
            let Some(name) = self.next.and_then(Token::name) else {
                return Ok((coefficient, None));
            };
            let place = self.number(name)?;
            self.advance();
            return Ok((coefficient, Some(place)));
        }
        let Some(name) = token.name() else {
            return Err(self.unexpected());
        };
        let place = self.number(name)?;
        self.advance();
        let one = Rational::integer(if below { -1 } else { 1 });
        Ok((one, Some(place)))
    }

    /// The place of a declared number, by its name.
    fn number(&self, name: &str) -> Result<u32, String> {
        match self.names.get(name) {
            Some(Named::Number(place)) => Ok(*place),
            Some(Named::Statement(_)) => Err(format!("{name} is a statement, not a number")),
            Some(Named::Claim) | None => Err(format!("{name} is not declared")),
        }
    }
}

/// What has been read of a text so far.
struct Read<'a> {
    names: BTreeMap<&'a str, Named>,
    declarations: Vec<(Kind, String)>,
    claims: Vec<(String, Formula)>,
    claim_seen: bool,
}

impl<'a> Read<'a> {
    /// One line that is not blank: a declaration or a claim taken, or the first thing wrong.
    fn line(&mut self, line: &'a str) -> Result<(), String> {
        if line.chars().any(|c| c < ' ' || c == '\u{7f}') {
            return Err("a control character".into());
        }
        let mut lexer = Lexer { rest: line };
        let first = lexer.token();
        let kind = match first {
            Some(Token::Word("statement")) => Some(Kind::Statement),
            Some(Token::Word("real")) => Some(Kind::Real),
            Some(Token::Word("whole")) => Some(Kind::Whole),
            _ => None,
        };
        if let Some(kind) = kind {
            if self.claim_seen {
                return Err("a declaration after a claim".into());
            }
            let name = match lexer.token() {
                None => return Err("unexpected end of line".into()),
                Some(token) => token
                    .name()
                    .ok_or_else(|| format!("{} is not a name", token.text()))?,
            };
            if self.names.contains_key(name) {
                return Err(format!("{name} is declared twice"));
            }
            if let Some(token) = lexer.token() {
                return Err(format!("unexpected {}", token.text()));
            }
            let place = u32::try_from(self.declarations.len())
                .map_err(|_| "too many declarations".to_string())?;
            let named = if kind == Kind::Statement {
                Named::Statement(place)
            } else {
                Named::Number(place)
            };
            self.names.insert(name, named);
            self.declarations.push((kind, name.to_string()));
            return Ok(());
        }
        let neither = || "neither a declaration nor a claim".to_string();
        let name = first.and_then(Token::name).ok_or_else(neither)?;
        if lexer.token() != Some(Token::Mark(":")) {
            return Err(neither());
        }
        self.claim_seen = true;
        if self.names.contains_key(name) {
            return Err(format!("{name} is declared twice"));
        }
        let mut reader = Reader {
            lexer,
            next: None,
            names: &self.names,
            open: 0,
        };
        reader.advance();
        let (formula, _) = reader.formula()?;
        if reader.next.is_some() {
            return Err(reader.unexpected());
        }
        self.names.insert(name, Named::Claim);
        self.claims.push((name.to_string(), formula));
        Ok(())
    }
}

/// The value a text writes. Refused with `GrammarError` when a line does not read, every such
/// line named with its number, counted from 1 with the blank ones, and the first thing wrong
/// with it; and with `OutsideDomain` when the text is over [`LIMIT`] bytes, which is tested
/// before anything is read, or its canonical text would be. The module's documentation gives
/// the grammar.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{parse, render};
/// use fastwsp::Error;
/// let claims = parse("real x\nreal y\n\na:  ((1 x+ 2/4 y>=0.50))")?;
/// assert_eq!(render(&claims), "real x\nreal y\na: x + 1/2 y >= 1/2\n");
/// let refused = parse("real x\nc: y <= 1\nreal x\nd: x <\n").unwrap_err();
/// let Error::GrammarError { errors } = refused else { unreachable!() };
/// assert_eq!(errors[0], (2, "y is not declared".to_string()));
/// assert_eq!(errors[1], (3, "a declaration after a claim".to_string()));
/// assert_eq!(errors[2], (4, "unexpected end of line".to_string()));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn parse(text: &str) -> Result<Claims, Error> {
    if text.len() > LIMIT {
        return Err(outside(format!(
            "a text of {} bytes is over {LIMIT}",
            text.len()
        )));
    }
    let mut read = Read {
        names: BTreeMap::new(),
        declarations: Vec::new(),
        claims: Vec::new(),
        claim_seen: false,
    };
    let mut errors = Vec::new();
    // Cut at line feeds only; what follows the last one is a line unless it is empty.
    let body = text.strip_suffix('\n').unwrap_or(text);
    for (index, line) in body.split('\n').enumerate() {
        if line.bytes().all(|b| b == b' ') {
            continue;
        }
        if let Err(reason) = read.line(line) {
            errors.push((index + 1, reason));
        }
    }
    if !errors.is_empty() {
        return Err(Error::GrammarError { errors });
    }
    fits(&read.declarations, &read.claims)?;
    Ok(Claims {
        declarations: read.declarations,
        claims: read.claims,
    })
}

/// The canonical text of a value: one line a declaration, `kind name`, then one line a claim,
/// `name: formula`, each ended by a line feed, and nothing else; the empty text for no value.
/// [`parse`] reads it back to the same value.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{parse, render};
/// let claims = parse("statement p\nstatement q\nreal x\nc:(p and q)and not(x-1>=-x)\n")?;
/// let text = render(&claims);
/// assert_eq!(text, "statement p\nstatement q\nreal x\nc: (p and q) and not x - 1 >= -x\n");
/// assert_eq!(parse(&text)?, claims);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn render(claims: &Claims) -> String {
    let mut text = String::new();
    // A text refuses nothing that is written to it.
    let _ = write_claims(&mut text, &claims.declarations, &claims.claims);
    text
}

/// A base row `a · x ≤ β`, or `a · x < β` where the mark is true: `((a, β), strict)`, with one
/// number of `a` for each declared number.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{clauses, parse, BaseRow};
/// use fastwsp::ground::num::Rational;
/// let found = clauses(&parse("real x\nreal y\na: -1/2 x + 1/3 y < 1/4\n")?)?;
/// let row: BaseRow = ((vec![3.into(), (-2).into()], Rational::new(-3, 2)?), false);
/// assert_eq!((found.rows, found.tops), (vec![row], vec![-1]));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub type BaseRow = ((Vec<Rational>, Rational), bool);

/// The normal form of claims: variables numbered from 1, the declared statements first, then
/// the base rows, then the definitions; clauses over them; and one literal a claim.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{clauses, parse};
/// let found = clauses(&parse("statement p\nreal x\nc: p implies x < 100\n")?)?;
/// assert_eq!((found.statements, found.rows.len(), found.definitions), (1, 1, 1));
/// assert_eq!(found.clauses, [vec![-3, -1, 2], vec![3, 1], vec![3, -2]]);
/// assert_eq!(found.tops, [3]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[non_exhaustive]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Clauses {
    /// The count of declared statements: variables `1 ..= statements`, in order.
    pub statements: u32,
    /// The base rows, in order of first meeting: variables `statements + 1 ..=
    /// statements + rows.len()`.
    pub rows: Vec<BaseRow>,
    /// The count of definitions, the variables after those: one a joined part.
    pub definitions: u32,
    /// The clauses: each a list of literals, `+v` or `−v`.
    pub clauses: Vec<Vec<i32>>,
    /// One literal a claim, in order: true exactly when the claim is.
    pub tops: Vec<i32>,
}

/// More cells than [`LIMIT`]: `rows` rows of `numbers` numbers, each with its right side.
fn cells(rows: usize, numbers: usize) -> Result<(), Error> {
    match numbers
        .checked_add(1)
        .and_then(|width| rows.checked_mul(width))
    {
        Some(cells) if cells <= LIMIT => Ok(()),
        _ => Err(outside(format!(
            "{rows} rows of {numbers} numbers are over {LIMIT} cells"
        ))),
    }
}

impl Clauses {
    /// The rows and the strict marks that these literals of base rows say, in their order: `+v`
    /// is the row as it is, and `−v` the row that holds exactly where it does not, `−a · x < −β`
    /// for `a · x ≤ β` and `−a · x ≤ −β` for `a · x < β`. The pair is the two arguments of
    /// [`crate::ground::lp::feasible`]. Refused with `OutsideDomain` when a literal is 0 or is
    /// not a base row's variable, or the rows asked for hold more than [`LIMIT`] cells; and with
    /// `Overflow` when a number changed in sign needs more than 128 bits.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::logic::{clauses, parse};
    /// use fastwsp::ground::lp::{feasible, Feasible};
    /// let found = clauses(&parse("whole n\nc1: n <= 25\nc2: n >= 32\n")?)?;
    /// assert_eq!(found.tops, [1, -2]);
    /// let (rows, strict) = found.rows_of(&found.tops)?;
    /// assert_eq!(rows, [(vec![1.into()], 25.into()), (vec![(-1).into()], (-32).into())]);
    /// assert_eq!(strict, [false, false]);
    /// // No number is at most 25 and at least 32: the two rows, added, say 0 ≤ −7.
    /// assert_eq!(feasible(&rows, &strict)?, Feasible::None { y: vec![1.into(), 1.into()] });
    /// assert_eq!(found.rows_of(&[3]).unwrap_err().name(), "OutsideDomain");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    #[allow(clippy::type_complexity)]
    pub fn rows_of(
        &self,
        literals: &[i32],
    ) -> Result<(Vec<(Vec<Rational>, Rational)>, Vec<bool>), Error> {
        let width = self.rows.first().map_or(0, |((a, _), _)| a.len());
        cells(literals.len(), width)?;
        let mut rows = Vec::with_capacity(literals.len());
        let mut strict = Vec::with_capacity(literals.len());
        for &literal in literals {
            let found = u64::from(literal.unsigned_abs())
                .checked_sub(u64::from(self.statements) + 1)
                .and_then(|place| usize::try_from(place).ok())
                .and_then(|place| self.rows.get(place));
            let Some(((a, beta), mark)) = found else {
                return Err(outside(format!("{literal} is not a base row")));
            };
            if literal > 0 {
                rows.push((a.clone(), *beta));
                strict.push(*mark);
            } else {
                let turned: Result<Vec<Rational>, Error> =
                    a.iter().map(|v| held(v.checked_neg())).collect();
                rows.push((turned?, held(beta.checked_neg())?));
                strict.push(!*mark);
            }
        }
        Ok((rows, strict))
    }
}

/// The normal form of one comparison: the row's coefficients, one a declared number, its right
/// side, and the relation that now stands between them.
fn normal(
    left: &Linear,
    relation: Relation,
    right: &Linear,
    places: &[u32],
    numbers: usize,
) -> Result<(Vec<Rational>, Rational, Relation), Error> {
    let mut a = vec![Rational::ZERO; numbers];
    let mut beta = Rational::ZERO;
    for (side, on_left) in [(left, true), (right, false)] {
        for (coefficient, place) in side {
            // A coefficient counts as it is on the left of a row, a constant on the right.
            let slot = match place {
                Some(place) => usize::try_from(*place)
                    .ok()
                    .and_then(|i| places.get(i))
                    .and_then(|column| usize::try_from(*column).ok())
                    .and_then(|column| a.get_mut(column)),
                None => Some(&mut beta),
            };
            let Some(slot) = slot else { continue };
            *slot = held(if on_left == place.is_some() {
                slot.checked_add(coefficient)
            } else {
                slot.checked_sub(coefficient)
            })?;
        }
    }
    let zero = Rational::ZERO;
    if a.iter().any(|v| *v != zero) {
        let factor = primitive_factor(&a).ok_or(Error::Overflow { operation: OP })?;
        for v in &mut a {
            *v = held(v.checked_mul(&factor))?;
        }
        beta = held(beta.checked_mul(&factor))?;
    } else {
        beta = Rational::integer(match beta.cmp(&zero) {
            Ordering::Less => -1,
            Ordering::Equal => 0,
            Ordering::Greater => 1,
        });
    }
    if a.iter().find(|v| **v != zero).is_some_and(|v| *v < zero) {
        for v in &mut a {
            *v = held(v.checked_neg())?;
        }
        beta = held(beta.checked_neg())?;
        return Ok((a, beta, relation.turned()));
    }
    Ok((a, beta, relation))
}

/// The first walk: every base row the comparisons use, kept once, in order of first meeting,
/// and for each comparison, in order, its relation and the places of its rows.
struct Met<'a> {
    places: &'a [u32],
    numbers: usize,
    rows: BTreeMap<BaseRow, u32>,
    comparisons: Vec<(Relation, u32, u32)>,
}

impl Met<'_> {
    fn keep(&mut self, row: BaseRow) -> Result<u32, Error> {
        if let Some(place) = self.rows.get(&row) {
            return Ok(*place);
        }
        cells(self.rows.len().saturating_add(1), self.numbers)?;
        let place = held(u32::try_from(self.rows.len()).map_err(|_| outside(String::new())))?;
        self.rows.insert(row, place);
        Ok(place)
    }

    fn walk(&mut self, formula: &Formula) -> Result<(), Error> {
        match formula {
            Formula::Statement(_) => {}
            Formula::Compare(left, relation, right) => {
                let (a, beta, relation) =
                    normal(left, *relation, right, self.places, self.numbers)?;
                let met = match relation {
                    Relation::Le | Relation::Gt => (self.keep(((a, beta), false))?, 0),
                    Relation::Lt | Relation::Ge => (self.keep(((a, beta), true))?, 0),
                    Relation::Eq => {
                        let le = self.keep(((a.clone(), beta), false))?;
                        (le, self.keep(((a, beta), true))?)
                    }
                    Relation::Ne => {
                        let lt = self.keep(((a.clone(), beta), true))?;
                        (lt, self.keep(((a, beta), false))?)
                    }
                };
                self.comparisons.push((relation, met.0, met.1));
            }
            Formula::Not(part) => self.walk(part)?,
            Formula::And(parts) | Formula::Or(parts) => {
                for part in parts {
                    self.walk(part)?;
                }
            }
            Formula::Implies(first, second) | Formula::Iff(first, second) => {
                self.walk(first)?;
                self.walk(second)?;
            }
        }
        Ok(())
    }
}

/// The second walk: each formula's literal, and the clauses of each definition as it is made.
struct Written<'a> {
    places: &'a [u32],
    statements: u32,
    rows: u32,
    definitions: u32,
    clauses: Vec<Vec<i32>>,
    comparisons: std::vec::IntoIter<(Relation, u32, u32)>,
}

impl Written<'_> {
    /// The variable that stands `place` past `before` others, counted from 1.
    fn variable(before: u32, place: u32) -> Result<i32, Error> {
        let variable = u64::from(before) + u64::from(place) + 1;
        held(i32::try_from(variable).map_err(|_| outside(String::new())))
    }

    fn define(&mut self) -> Result<i32, Error> {
        let d = Self::variable(self.statements.saturating_add(self.rows), self.definitions)?;
        self.definitions = self.definitions.saturating_add(1);
        Ok(d)
    }

    fn literal(&mut self, formula: &Formula) -> Result<i32, Error> {
        match formula {
            Formula::Statement(place) => {
                let place = usize::try_from(*place)
                    .ok()
                    .and_then(|i| self.places.get(i));
                Self::variable(0, place.copied().unwrap_or(0))
            }
            Formula::Compare(..) => {
                let (relation, first, second) = self
                    .comparisons
                    .next()
                    .ok_or(Error::Overflow { operation: OP })?;
                let first = Self::variable(self.statements, first)?;
                match relation {
                    Relation::Le | Relation::Lt => Ok(first),
                    Relation::Gt | Relation::Ge => Ok(-first),
                    Relation::Eq => {
                        let (le, lt) = (first, Self::variable(self.statements, second)?);
                        let d = self.define()?;
                        self.clauses
                            .extend([vec![-d, le], vec![-d, -lt], vec![d, -le, lt]]);
                        Ok(d)
                    }
                    Relation::Ne => {
                        let (lt, le) = (first, Self::variable(self.statements, second)?);
                        let d = self.define()?;
                        self.clauses
                            .extend([vec![-d, lt, -le], vec![d, -lt], vec![d, le]]);
                        Ok(d)
                    }
                }
            }
            Formula::Not(part) => Ok(-self.literal(part)?),
            Formula::And(parts) | Formula::Or(parts) => {
                let mut literals = Vec::with_capacity(parts.len() + 1);
                for part in parts {
                    literals.push(self.literal(part)?);
                }
                let d = self.define()?;
                if matches!(formula, Formula::And(_)) {
                    self.clauses.extend(literals.iter().map(|p| vec![-d, *p]));
                    let mut all = vec![d];
                    all.extend(literals.iter().map(|p| -p));
                    self.clauses.push(all);
                } else {
                    let mut some = vec![-d];
                    some.extend(&literals);
                    self.clauses.push(some);
                    self.clauses.extend(literals.iter().map(|p| vec![d, -p]));
                }
                Ok(d)
            }
            Formula::Implies(first, second) => {
                let (p, q) = (self.literal(first)?, self.literal(second)?);
                let d = self.define()?;
                self.clauses
                    .extend([vec![-d, -p, q], vec![d, p], vec![d, -q]]);
                Ok(d)
            }
            Formula::Iff(first, second) => {
                let (p, q) = (self.literal(first)?, self.literal(second)?);
                let d = self.define()?;
                self.clauses.extend([
                    vec![-d, -p, q],
                    vec![-d, p, -q],
                    vec![d, p, q],
                    vec![d, -p, -q],
                ]);
                Ok(d)
            }
        }
    }
}

/// The normal form of a value: its base rows, its clauses and one literal a claim, as the
/// module's documentation sets them out. The output is fixed by the value: the same claims give
/// the same rows, variables and clauses, in the same order. It holds at most 4 clauses a node
/// of the formulas. Refused with `OutsideDomain` when the base rows would hold more than
/// [`LIMIT`] cells, `r` rows of `n` declared numbers counting `r × (n + 1)`, tested each time a
/// new row would be kept; and with `Overflow` when a sum, a product, the factor of a row or a
/// change of sign needs more than 128 bits.
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::{clauses, parse};
/// let found = clauses(&parse("real x\nreal y\na: x + 1/2 y >= 1/2\nb: 4 x > 2 - 2 y\n")?)?;
/// // Both claims ask about the one row 2 x + y, at 1: at least it, and above it.
/// assert_eq!(found.rows.len(), 2);
/// assert_eq!(found.rows[0], ((vec![2.into(), 1.into()], 1.into()), true));
/// assert_eq!(found.rows[1], ((vec![2.into(), 1.into()], 1.into()), false));
/// assert_eq!((found.tops, found.definitions), (vec![-1, -2], 0));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn clauses(claims: &Claims) -> Result<Clauses, Error> {
    let (places, statements, numbers) = places(&claims.declarations);
    let mut met = Met {
        places: &places,
        numbers: usize::try_from(numbers).unwrap_or(usize::MAX),
        rows: BTreeMap::new(),
        comparisons: Vec::new(),
    };
    for (_, formula) in &claims.claims {
        met.walk(formula)?;
    }
    let Met {
        rows, comparisons, ..
    } = met;
    let mut written = Written {
        places: &places,
        statements,
        rows: u32::try_from(rows.len()).unwrap_or(u32::MAX),
        definitions: 0,
        clauses: Vec::new(),
        comparisons: comparisons.into_iter(),
    };
    let mut tops = Vec::with_capacity(claims.claims.len());
    for (_, formula) in &claims.claims {
        tops.push(written.literal(formula)?);
    }
    let mut rows: Vec<(u32, BaseRow)> = rows.into_iter().map(|(row, place)| (place, row)).collect();
    rows.sort_unstable_by_key(|(place, _)| *place);
    Ok(Clauses {
        statements,
        rows: rows.into_iter().map(|(_, row)| row).collect(),
        definitions: written.definitions,
        clauses: written.clauses,
        tops,
    })
}

/// The canonical text of the value a text writes: [`parse`], then [`render`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::canonical;
/// assert_eq!(canonical("real x\na:0.50x>=-x+2/4")?, "real x\na: 1/2 x >= -x + 1/2\n");
/// assert_eq!(canonical("a: x <= 1\n").unwrap_err().name(), "GrammarError");
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn canonical(text: &str) -> Result<String, Error> {
    Ok(render(&parse(text)?))
}

/// The digest of the value a text writes: [`parse`], then [`Claims::digest`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::digest;
/// assert_eq!(digest("whole n\nc1: n <= 25\nc2: n >= 32\n")?, "79e57dc9a32d1fb975abe3cddb23c6422eef9a11c83fd03aa6f5869f8b48ae29");
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn digest(text: &str) -> Result<String, Error> {
    Ok(parse(text)?.digest())
}

/// Each claim's answer at a full assignment, for the value a text writes: [`parse`], then
/// [`Claims::value`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::value;
/// let text = "whole n\nreal x\nstatement p\nc1: n <= 25\nc2: p implies x < 100\n";
/// assert_eq!(value(text, &[true], &[30.into(), 50.into()])?, [false, true]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn value(text: &str, statements: &[bool], numbers: &[Rational]) -> Result<Vec<bool>, Error> {
    parse(text)?.value(statements, numbers)
}

/// The rows and strict marks that literals of base rows say, for the value a text writes:
/// [`parse`], then [`clauses`], then [`Clauses::rows_of`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::logic::rows;
/// let (found, strict) = rows("whole n\nc1: n <= 25\nc2: n >= 32\n", &[1, -2])?;
/// assert_eq!(found, [(vec![1.into()], 25.into()), (vec![(-1).into()], (-32).into())]);
/// assert_eq!(strict, [false, false]);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[allow(clippy::type_complexity)]
pub fn rows(
    text: &str,
    literals: &[i32],
) -> Result<(Vec<(Vec<Rational>, Rational)>, Vec<bool>), Error> {
    clauses(&parse(text)?)?.rows_of(literals)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ground::lp;

    const T1: &str = "whole n\nreal x\nstatement p\nc1: n <= 25\nc2: n >= 32\nc3: p implies x < 100\nc4: not (2 n - 3 x = 1 or p)\n";
    const T3: &str = "whole n\nc1: n <= 25\nc2: n >= 32\n";
    const MAX: &str = "170141183460469231731687303715884105727";
    const MIN: &str = "-170141183460469231731687303715884105728";
    const RELATIONS: [Relation; 6] = [
        Relation::Le,
        Relation::Lt,
        Relation::Ge,
        Relation::Gt,
        Relation::Eq,
        Relation::Ne,
    ];

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn wholes(numbers: &[i128]) -> Vec<Rational> {
        numbers.iter().map(|n| Rational::integer(*n)).collect()
    }

    fn row(a: &[i128], beta: i128, strict: bool) -> BaseRow {
        ((wholes(a), Rational::integer(beta)), strict)
    }

    /// The lines a text is refused for.
    fn unread(text: &str) -> Vec<(usize, String)> {
        match parse(text) {
            Err(Error::GrammarError { errors }) => errors,
            other => panic!("{text:?} gave {other:?}"),
        }
    }

    /// What a refusal of this module says lies outside its domain.
    fn outside_of<T: fmt::Debug>(result: Result<T, Error>) -> String {
        match result {
            Err(Error::OutsideDomain { operation, reason }) => {
                assert_eq!(operation, "reading claims");
                reason
            }
            other => panic!("{other:?}"),
        }
    }

    fn overflows<T: fmt::Debug>(result: Result<T, Error>) -> bool {
        matches!(
            result,
            Err(Error::Overflow {
                operation: "reading claims"
            })
        )
    }

    fn dot(a: &[Rational], x: &[Rational]) -> Rational {
        a.iter().zip(x).fold(Rational::ZERO, |sum, (a, x)| {
            sum.checked_add(&a.checked_mul(x).unwrap()).unwrap()
        })
    }

    /// The truth of every variable at a point, read from the rows and the clauses alone: the
    /// statements as given, each base row at the point, and for each definition the one truth
    /// its clauses allow. Place 0 is not a variable.
    fn truths(found: &Clauses, statements: &[bool], x: &[Rational]) -> Vec<bool> {
        let mut truth = vec![false];
        truth.extend_from_slice(statements);
        for ((a, beta), strict) in &found.rows {
            let sum = dot(a, x);
            truth.push(if *strict { sum < *beta } else { sum <= *beta });
        }
        extend(found, truth)
    }

    /// The definitions' truths after those of the first variables: exactly one fits each.
    fn extend(found: &Clauses, mut truth: Vec<bool>) -> Vec<bool> {
        assert_eq!(
            truth.len(),
            1 + found.statements as usize + found.rows.len()
        );
        for _ in 0..found.definitions {
            let d = truth.len();
            let fits = |value: bool| {
                found
                    .clauses
                    .iter()
                    .filter(|clause| clause.iter().all(|l| l.unsigned_abs() as usize <= d))
                    .filter(|clause| clause.iter().any(|l| l.unsigned_abs() as usize == d))
                    .all(|clause| {
                        clause.iter().any(|l| {
                            let v = l.unsigned_abs() as usize;
                            (if v == d { value } else { truth[v] }) == (*l > 0)
                        })
                    })
            };
            let (no, yes) = (fits(false), fits(true));
            assert!(no != yes, "definition {d} has exactly one truth");
            truth.push(yes);
        }
        for clause in &found.clauses {
            assert!(clause
                .iter()
                .any(|l| truth[l.unsigned_abs() as usize] == (*l > 0)));
        }
        truth
    }

    fn lit(truth: &[bool], literal: i32) -> bool {
        truth[literal.unsigned_abs() as usize] == (literal > 0)
    }

    /// F4, F5, F6 and F7 at one point: the claims' literals are the claims' answers, each row
    /// of a literal holds exactly where the literal does, and the sizes are as promised.
    fn holds_at(claims: &Claims, found: &Clauses, statements: &[bool], x: &[Rational]) {
        let truth = truths(found, statements, x);
        let tops: Vec<bool> = found.tops.iter().map(|l| lit(&truth, *l)).collect();
        assert_eq!(tops, claims.value(statements, x).unwrap(), "{claims:?}");
        let first = found.statements as i32 + 1;
        let literals: Vec<i32> = (first..first + found.rows.len() as i32)
            .flat_map(|v| [v, -v])
            .collect();
        let (rows, strict) = found.rows_of(&literals).unwrap();
        for ((literal, (a, beta)), strict) in literals.iter().zip(&rows).zip(&strict) {
            let sum = dot(a, x);
            let met = if *strict { sum < *beta } else { sum <= *beta };
            assert_eq!(met, lit(&truth, *literal));
        }
    }

    fn nodes(formula: &Formula) -> usize {
        1 + match formula {
            Formula::Statement(_) | Formula::Compare(..) => 0,
            Formula::Not(part) => nodes(part),
            Formula::And(parts) | Formula::Or(parts) => parts.iter().map(nodes).sum(),
            Formula::Implies(a, b) | Formula::Iff(a, b) => nodes(a) + nodes(b),
        }
    }

    fn sized(claims: &Claims, found: &Clauses) {
        let count: usize = claims.claims().iter().map(|(_, f)| nodes(f)).sum();
        assert!(found.clauses.len() <= 4 * count);
        let last = found.statements + found.rows.len() as u32 + found.definitions;
        let within = |l: &i32| *l != 0 && l.unsigned_abs() <= last;
        assert!(found.clauses.iter().flatten().all(within));
        assert!(found.tops.iter().all(within));
        assert_eq!(found.tops.len(), claims.claims().len());
    }

    #[test]
    fn the_worked_text_reads_writes_answers_and_has_its_clauses() {
        let claims = parse(T1).unwrap();
        assert_eq!((render(&claims), T1.len()), (T1.to_string(), 102));
        assert_eq!(canonical(T1).unwrap(), T1);
        let digest_of_t1 = "e29ed5513951970af04cdbbce4121a6a08236bc17ae750adb3d943b492a22aed";
        assert_eq!(claims.digest(), digest_of_t1);
        assert_eq!(digest(T1).unwrap(), digest_of_t1);
        assert_eq!(
            claims.declarations(),
            [
                (Kind::Whole, "n".to_string()),
                (Kind::Real, "x".to_string()),
                (Kind::Statement, "p".to_string())
            ]
        );
        let names: Vec<&str> = claims.claims().iter().map(|(n, _)| n.as_str()).collect();
        assert_eq!(names, ["c1", "c2", "c3", "c4"]);
        let want = [false, false, true, false];
        assert_eq!(claims.value(&[true], &wholes(&[30, 50])).unwrap(), want);
        assert_eq!(value(T1, &[true], &wholes(&[30, 50])).unwrap(), want);
        let found = clauses(&claims).unwrap();
        assert_eq!((found.statements, found.definitions), (1, 3));
        assert_eq!(
            found.rows,
            [
                row(&[1, 0], 25, false),
                row(&[1, 0], 32, true),
                row(&[0, 1], 100, true),
                row(&[2, -3], 1, false),
                row(&[2, -3], 1, true)
            ]
        );
        let want: [&[i32]; 9] = [
            &[-7, -1, 4],
            &[7, 1],
            &[7, -4],
            &[-8, 5],
            &[-8, -6],
            &[8, -5, 6],
            &[-9, 8, 1],
            &[9, -8],
            &[9, -1],
        ];
        assert_eq!(found.clauses, want);
        assert_eq!(found.tops, [2, -3, 7, -9]);
        sized(&claims, &found);
        assert_eq!(found.clauses.len(), 9);
    }

    #[test]
    fn a_join_of_three_and_an_iff_have_the_clauses_their_steps_give() {
        // Written out by hand from the steps: `and` gives one clause a part, then the clause
        // that makes its definition true; `iff` gives four. Both claims use the one base row.
        let text = "statement p\nstatement q\nreal x\na: p and q and x <= 1\nb: p iff x <= 1\n";
        let claims = parse(text).unwrap();
        assert_eq!(render(&claims), text);
        let found = clauses(&claims).unwrap();
        assert_eq!((found.statements, found.definitions), (2, 2));
        assert_eq!(found.rows, [row(&[1], 1, false)]);
        let want: [&[i32]; 8] = [
            &[-4, 1],
            &[-4, 2],
            &[-4, 3],
            &[4, -1, -2, -3],
            &[-5, -1, 3],
            &[-5, 1, -3],
            &[5, 1, 3],
            &[5, -1, -3],
        ];
        assert_eq!(found.clauses, want);
        assert_eq!(found.tops, [4, 5]);
        sized(&claims, &found);
        // In every truth of p, q and the row, the one truth of each definition is its formula.
        for bits in 0..8u32 {
            let mut truth = vec![false];
            truth.extend((0..3).map(|k| bits >> k & 1 == 1));
            let t = extend(&found, truth);
            assert_eq!((t[4], t[5]), (t[1] && t[2] && t[3], t[1] == t[3]));
        }
    }

    #[test]
    fn the_two_gates_the_account_gives_are_the_clauses_of_and_and_or() {
        // The article "Tseytin transformation" of the English Wikipedia (read 2026-12-24) gives
        // for C = A·B "(A‾∨B‾∨C)∧(A∨C‾)∧(B∨C‾)" and for C = A+B "(A∨B∨C‾)∧(A‾∨C)∧(B‾∨C)". With A
        // and B the statements 1 and 2 and C the definition 3, the clauses are those three.
        let set = |clauses: &[Vec<i32>]| -> BTreeSet<Vec<i32>> {
            let sorted = |clause: &Vec<i32>| {
                let mut clause = clause.clone();
                clause.sort_unstable();
                clause
            };
            clauses.iter().map(sorted).collect()
        };
        let gate = |join: &str| {
            let text = format!("statement a\nstatement b\nc: a {join} b\n");
            let found = clauses(&parse(&text).unwrap()).unwrap();
            assert_eq!((found.definitions, found.tops.as_slice()), (1, &[3][..]));
            set(&found.clauses)
        };
        assert_eq!(
            gate("and"),
            set(&[vec![-1, -2, 3], vec![1, -3], vec![2, -3]])
        );
        assert_eq!(gate("or"), set(&[vec![1, 2, -3], vec![-1, 3], vec![-2, 3]]));
    }

    #[test]
    fn each_join_adds_at_most_two_clauses_more_than_its_parts() {
        // `and` and `or` of k parts add k + 1, `implies` 3 and `iff` 4, two more than its
        // parts; a comparison `=` or `!=` adds 3. So no node adds more than 4 a node allows.
        let own = |formula: &str| {
            let text = format!("statement p\nstatement q\nstatement r\nreal x\nc: {formula}\n");
            let claims = parse(&text).unwrap();
            let found = clauses(&claims).unwrap();
            sized(&claims, &found);
            found.clauses.len()
        };
        assert_eq!(own("p and q and r"), 4);
        assert_eq!(own("p or q or r"), 4);
        assert_eq!(own("p implies q"), 3);
        assert_eq!(own("p iff q"), 4);
        assert_eq!(own("x = 1"), 3);
        assert_eq!(own("x != 1"), 3);
        // Three nodes, an iff of two equalities: 4 + 3 + 3 = 10 clauses, within 12.
        assert_eq!(own("x = 1 iff x != 2"), 10);
    }

    #[test]
    fn every_truth_of_the_first_variables_has_one_truth_of_the_definitions() {
        // F6 on the worked text: all 64 truths of p and the five base rows, whether or not a
        // point gives them, the claims read by hand from the rows' truths.
        let found = clauses(&parse(T1).unwrap()).unwrap();
        for bits in 0..64u32 {
            let mut truth = vec![false];
            truth.extend((0..6).map(|k| bits >> k & 1 == 1));
            let t = extend(&found, truth);
            let (p, le25, lt32, lt100, le, lt) = (t[1], t[2], t[3], t[4], t[5], t[6]);
            let claims = [le25, !lt32, !p || lt100, !((le && !lt) || p)];
            let tops: Vec<bool> = found.tops.iter().map(|l| lit(&t, *l)).collect();
            assert_eq!(tops, claims);
        }
    }

    #[test]
    fn rows_of_literals_are_the_two_arguments_of_the_linear_program() {
        let claims = parse(T3).unwrap();
        assert_eq!((render(&claims).len(), T3.len()), (32, 32));
        assert_eq!(
            claims.digest(),
            "79e57dc9a32d1fb975abe3cddb23c6422eef9a11c83fd03aa6f5869f8b48ae29"
        );
        let found = clauses(&claims).unwrap();
        assert_eq!((found.statements, found.definitions), (0, 0));
        assert_eq!(found.rows, [row(&[1], 25, false), row(&[1], 32, true)]);
        assert_eq!((found.clauses.len(), found.tops.clone()), (0, vec![1, -2]));
        let (rows_found, strict) = found.rows_of(&[1, -2]).unwrap();
        let want = [
            (wholes(&[1]), Rational::integer(25)),
            (wholes(&[-1]), Rational::integer(-32)),
        ];
        assert_eq!(
            (rows_found.as_slice(), strict.as_slice()),
            (&want[..], &[false, false][..])
        );
        assert_eq!(
            rows(T3, &[1, -2]).unwrap(),
            (rows_found.clone(), strict.clone())
        );
        assert_eq!(
            lp::feasible(&rows_found, &strict).unwrap(),
            lp::Feasible::None { y: wholes(&[1, 1]) }
        );
        // The other way round, not strict against strict: a point, 25 < n does not hold with n ≤ 25.
        let (other, marks) = found.rows_of(&[-1, 2]).unwrap();
        assert_eq!(marks, [true, true]);
        assert!(matches!(
            lp::feasible(&other, &marks).unwrap(),
            lp::Feasible::Point { .. }
        ));
        for refused in [3, 0, -3, i32::MIN, i32::MAX] {
            let reason = outside_of(found.rows_of(&[1, refused]));
            assert_eq!(reason, format!("{refused} is not a base row"));
        }
        let worked = clauses(&parse(T1).unwrap()).unwrap();
        for refused in [1, -1, 7, 9, 10] {
            assert!(worked.rows_of(&[refused]).is_err());
        }
        assert_eq!(worked.rows_of(&[]).unwrap(), (vec![], vec![]));
        let many = vec![1; LIMIT];
        assert_eq!(
            outside_of(found.rows_of(&many)),
            "1048576 rows of 1 numbers are over 1048576 cells"
        );
    }

    #[test]
    fn loose_text_reads_to_one_canonical_text() {
        let loose = "real x\nreal y\n\na:  ((1 x+ 2/4 y>=0.50))";
        let claims = parse(loose).unwrap();
        let text = "real x\nreal y\na: x + 1/2 y >= 1/2\n";
        assert_eq!((render(&claims), text.len()), (text.to_string(), 34));
        assert_eq!(
            claims.digest(),
            "a414fee8853048875d3e791cc05d4e36210b85291397be0489f5e0d3657895bb"
        );
        assert_eq!(parse(text).unwrap(), claims);
        let found = clauses(&claims).unwrap();
        assert_eq!(
            (found.rows.clone(), found.tops.clone()),
            (vec![row(&[2, 1], 1, true)], vec![-1])
        );
        // The same value from other spellings, and another value from another order of terms.
        for same in [
            "real x\nreal y\na:x+1/2y>=1/2",
            "real x\n   \nreal y\na: 01 x + 0.5 y >= 3/6\n",
        ] {
            assert_eq!(parse(same).unwrap(), claims, "{same}");
            assert_eq!(digest(same).unwrap(), claims.digest());
        }
        let other = parse("real x\nreal y\na: 1/2 y + x >= 1/2\n").unwrap();
        assert!(other != claims && other.digest() != claims.digest());
        assert_eq!(clauses(&other).unwrap(), found);
    }

    #[test]
    fn a_comparison_has_one_normal_form() {
        let form = |declared: &str, comparison: &str| {
            let text = format!("{declared}a: {comparison}\n");
            let found = clauses(&parse(&text).unwrap()).unwrap();
            assert_eq!(found.clauses.len(), 0, "{comparison}");
            (found.rows, found.tops)
        };
        let two = "real x\nreal y\n";
        let want = (vec![((wholes(&[3, -2]), q(-3, 2)), false)], vec![-1]);
        assert_eq!(form(two, "-1/2 x + 1/3 y < 1/4"), want);
        // F8: a positive factor, a term on the other side, another order of terms.
        for same in [
            "-x + 2/3 y < 1/2",
            "1/3 y < 1/4 + 1/2 x",
            "1/3 y - 1/2 x < 1/4",
            "0 < 1/4 + 1/2 x - 1/3 y",
            "6 x - 4 y > -3",
            "x + x + x - 2 y + 3/2 > 0",
        ] {
            assert_eq!(form(two, same), want, "{same}");
        }
        let one = "real x\n";
        assert_eq!(
            form(one, "x + 1 <= x + 2"),
            (vec![row(&[0], 1, false)], vec![1])
        );
        assert_eq!(
            form(one, "2 x + 2 <= 2 x + 4"),
            (vec![row(&[0], 1, false)], vec![1])
        );
        assert_eq!(
            form(one, "x + 1 >= x + 2"),
            (vec![row(&[0], 1, true)], vec![-1])
        );
        assert_eq!(
            form(one, "x + 1/3 < x"),
            (vec![row(&[0], -1, true)], vec![1])
        );
        assert_eq!(form(one, "x > x"), (vec![row(&[0], 0, false)], vec![-1]));
        assert_eq!(form("", "1 < 2"), (vec![row(&[], 1, true)], vec![1]));
        assert_eq!(
            form(one, &format!("{MAX} x <= 0")),
            (vec![row(&[1], 0, false)], vec![1])
        );
        // Each relation's literal over the two base rows of x and 1, and the two definitions.
        assert_eq!(form(one, "x <= 1").1, [1]);
        assert_eq!(form(one, "x < 1"), (vec![row(&[1], 1, true)], vec![1]));
        assert_eq!(form(one, "x > 1"), (vec![row(&[1], 1, false)], vec![-1]));
        assert_eq!(form(one, "-x <= -1"), (vec![row(&[1], 1, true)], vec![-1]));
        let equal = clauses(&parse("real x\na: x = 1\nb: 2 != 2 x\n").unwrap()).unwrap();
        assert_eq!(equal.rows, [row(&[1], 1, false), row(&[1], 1, true)]);
        let want: [&[i32]; 6] = [
            &[-3, 1],
            &[-3, -2],
            &[3, -1, 2],
            &[-4, 2, -1],
            &[4, -2],
            &[4, 1],
        ];
        assert_eq!(
            (equal.clauses.as_slice(), equal.tops.as_slice()),
            (&want.map(<[i32]>::to_vec)[..], &[3, 4][..])
        );
        // For != the strict row is met first.
        let differs = clauses(&parse("real x\nb: x != 1\n").unwrap()).unwrap();
        assert_eq!(differs.rows, [row(&[1], 1, true), row(&[1], 1, false)]);
        let want: [&[i32]; 3] = [&[-3, 1, -2], &[3, -1], &[3, 2]];
        assert_eq!(differs.clauses, want);
    }

    #[test]
    fn the_ends_of_the_numbers_read_and_what_does_not_fit_is_refused() {
        let text = format!("real x\na: {MIN} x <= 0\n");
        let claims = parse(&text).unwrap();
        assert_eq!((render(&claims), text.len()), (text.clone(), 58));
        assert_eq!(
            claims.digest(),
            "8c8ac1912965d3dcc59f081216956fd8f80befcf9fb41b31b29957868231bb29"
        );
        assert!(overflows(clauses(&claims)));
        assert!(overflows(claims.value(&[], &wholes(&[2]))));
        assert_eq!(claims.value(&[], &wholes(&[1])).unwrap(), [true]);
        assert!(overflows(rows(&text, &[1])));
        // Every place a number may stand takes both ends, and writes them back.
        let ends =
            format!("real x\na: {MIN} x + {MAX} - {MAX} x {MIN} >= {MIN}\nb: {MAX} = {MAX} x\n");
        let spaced = ends.replace(&format!("x {MIN} >="), &format!("x - {} >=", &MIN[1..]));
        assert_eq!(canonical(&ends).unwrap(), spaced);
        assert_eq!(canonical(&spaced).unwrap(), spaced);
        assert_eq!(
            parse(&ends).unwrap().value(&[], &wholes(&[0])).unwrap(),
            [true, false]
        );
        // One past either end is not a number.
        let past = "170141183460469231731687303715884105728";
        assert_eq!(
            unread(&format!("real x\na: {past} x <= 0\nb: x <= -{past}9\n")),
            [
                (2, format!("{past} is not a number")),
                (3, format!("-{past}9 is not a number"))
            ]
        );
        // A sum past 128 bits, a factor past them, and a change of sign past them.
        assert!(overflows(clauses(
            &parse(&format!("real x\na: {MAX} x + {MAX} x <= 0\n")).unwrap()
        )));
        assert!(overflows(clauses(
            &parse(&format!("real x\na: 1/{MAX} x <= {MAX}\n")).unwrap()
        )));
        assert!(overflows(clauses(
            &parse(&format!("real x\na: 0 <= {MIN} x\n")).unwrap()
        )));
        let edge =
            clauses(&parse(&format!("real x\nreal y\na: x {MIN} y <= 0\n")).unwrap()).unwrap();
        assert!(edge.rows_of(&[1]).is_ok());
        assert!(overflows(edge.rows_of(&[-1])));
    }

    #[test]
    fn the_empty_text_is_the_value_of_nothing() {
        for text in ["", "\n", "   \n\n  "] {
            let claims = parse(text).unwrap();
            assert_eq!(claims, Claims::new(&[], &[]).unwrap());
            assert_eq!(render(&claims), "");
            assert_eq!(
                claims.digest(),
                "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
            );
            assert_eq!(claims.value(&[], &[]).unwrap(), Vec::<bool>::new());
            let found = clauses(&claims).unwrap();
            assert_eq!(
                (found.statements, found.rows.len(), found.definitions),
                (0, 0, 0)
            );
            assert!(found.clauses.is_empty() && found.tops.is_empty());
        }
    }

    #[test]
    fn every_unreadable_line_is_reported_with_its_first_fault() {
        assert_eq!(
            unread("real x\nc: y <= 1\nreal x\nd: x <\n"),
            [
                (2, "y is not declared".to_string()),
                (3, "a declaration after a claim".to_string()),
                (4, "unexpected end of line".to_string())
            ]
        );
        let head = "statement a\nstatement b\nreal x\nreal y\n";
        let relation = "a comparison needs one of <= < >= > = !=";
        for (line, reason) in [
            ("a", "neither a declaration nor a claim"),
            ("a b", "neither a declaration nor a claim"),
            ("x <= 1", "neither a declaration nor a claim"),
            ("and: x <= 1", "neither a declaration nor a claim"),
            (": x <= 1", "neither a declaration nor a claim"),
            ("2: x <= 1", "neither a declaration nor a claim"),
            ("real x", "x is declared twice"),
            ("whole a", "a is declared twice"),
            ("a: x <= 1", "a is declared twice"),
            ("c: z <= 1", "z is not declared"),
            ("c: x <= z", "z is not declared"),
            ("c: c", "c is not declared"),
            ("c: 2 a <= 1", "a is a statement, not a number"),
            ("c: x + b <= 1", "b is a statement, not a number"),
            ("c: 1/0 x <= 1", "1/0 is not a number"),
            ("c: x <= - 2/0", "-2/0 is not a number"),
            ("c: x", relation),
            ("c: (x + 1) <= 2", relation),
            ("c: x and a", relation),
            ("c: 3 implies a", relation),
            ("real and", "and is not a name"),
            ("real 2", "2 is not a name"),
            ("statement (", "( is not a name"),
            ("whole x,y", "x is declared twice"),
            ("whole z,y", "unexpected ,"),
            ("real", "unexpected end of line"),
            ("real z w", "unexpected w"),
            ("c: a iff b iff a", "unexpected iff"),
            ("c: 2 x y <= 1", "unexpected y"),
            ("c: 2 x * y <= 1", "unexpected *"),
            ("c: (a", "unexpected end of line"),
            ("c: a)", "unexpected )"),
            ("c:", "unexpected end of line"),
            ("c: a and", "unexpected end of line"),
            ("c: not", "unexpected end of line"),
            ("c: a b", "unexpected b"),
            ("c: a <= 1", "unexpected <="),
            ("c: x <= 1 <= y", "unexpected <="),
            ("c: x + - 1 <= y", "unexpected -"),
            ("c: x ! = 1", "unexpected !"),
            ("c: x <= 1.", "unexpected ."),
            ("c: x <= 1 2", "unexpected 2"),
            ("c: and a", "unexpected and"),
            ("c: x <= real", "unexpected real"),
            ("c: a\tand b", "a control character"),
            ("c: a\r", "a control character"),
            ("\u{7f}", "a control character"),
            ("\t", "a control character"),
        ] {
            let text = format!("{head}{line}\n");
            assert_eq!(unread(&text), [(5, reason.to_string())], "{line:?}");
        }
        // A claim counts as one, for declarations coming first, whether or not it reads; and it
        // is tested before the name and what follows it.
        assert_eq!(
            unread("real x\nc: \nreal x y\nwhole 2\n"),
            [
                (2, "unexpected end of line".to_string()),
                (3, "a declaration after a claim".to_string()),
                (4, "a declaration after a claim".to_string())
            ]
        );
        // A name is taken only by a line that reads; blank lines are counted.
        assert_eq!(
            unread("real x\n\n   \nc: y <= 1\nc: x <= 1\nreal 2\n"),
            [
                (4, "y is not declared".to_string()),
                (6, "a declaration after a claim".to_string())
            ]
        );
        assert_eq!(
            unread("real 2\nreal x\na: x <= 1\n"),
            [(1, "2 is not a name".to_string())]
        );
        // The text is cut at line feeds only: a carriage return is a control character.
        assert_eq!(unread("real x\r\na: x <= 1\r\n").len(), 2);
        let display = parse("x\ny\n").unwrap_err().to_string();
        assert!(display.contains("line 1 does not read: neither a declaration nor a claim"));
    }

    #[test]
    fn names_are_compared_byte_for_byte_and_need_no_spaces_but_from_each_other() {
        let text = "statement é\nstatement e\u{301}\nreal x_1\nreal ２\nwhole a'b\nc: é and not e\u{301} or 2x_1<=3２+a'b\n";
        let claims = parse(text).unwrap();
        assert_eq!(claims.declarations().len(), 5);
        assert_eq!(
            render(&claims),
            "statement é\nstatement e\u{301}\nreal x_1\nreal ２\nwhole a'b\nc: é and not e\u{301} or 2 x_1 <= 3 ２ + a'b\n"
        );
        assert_eq!(parse(&render(&claims)).unwrap(), claims);
        // A word of the grammar is a name once anything is joined to it.
        let words = parse("statement nota\nstatement andb\nc: not nota and andb\n").unwrap();
        assert_eq!(words.value(&[false, true], &[]).unwrap(), [true]);
        for word in WORDS {
            assert!(!is_name(word));
            assert!(is_name(&format!("{word}s")));
        }
        for bad in [
            "", "2x", "a b", "a(b", "a.b", "a,b", "a/b", "a*b", "a:b", "a\tb", "a\u{7f}", "x!",
            "a-b", "a+b", "a=b", "a<b", "a>b",
        ] {
            assert!(!is_name(bad), "{bad:?}");
            let refused = Claims::new(&[(Kind::Real, bad.to_string())], &[]);
            assert_eq!(outside_of(refused), format!("{bad:?} is not a name"));
        }
        assert!(is_name("x2") && is_name("_") && is_name("\u{a0}") && is_name("x\u{2028}y"));
    }

    #[test]
    fn a_value_is_written_with_a_parenthesis_only_where_the_grammar_needs_it() {
        let declared = [
            (Kind::Statement, "a".to_string()),
            (Kind::Statement, "b".to_string()),
            (Kind::Real, "x".to_string()),
        ];
        let (a, b) = (Formula::Statement(0), Formula::Statement(1));
        let less = Formula::Compare(
            vec![
                (q(1, 1), Some(2)),
                (q(-1, 2), None),
                (q(-1, 1), Some(2)),
                (q(0, 1), Some(2)),
            ],
            Relation::Lt,
            vec![(q(-3, 1), None), (q(5, 2), Some(2)), (q(1, 1), None)],
        );
        let not = |f: &Formula| Formula::Not(Box::new(f.clone()));
        let and = |f: &Formula, g: &Formula| Formula::And(vec![f.clone(), g.clone()]);
        let or = |f: &Formula, g: &Formula| Formula::Or(vec![f.clone(), g.clone()]);
        let implies =
            |f: &Formula, g: &Formula| Formula::Implies(Box::new(f.clone()), Box::new(g.clone()));
        let iff = |f: &Formula, g: &Formula| Formula::Iff(Box::new(f.clone()), Box::new(g.clone()));
        let cases = [
            (less.clone(), "x - 1/2 - x + 0 x < -3 + 5/2 x + 1"),
            (not(&not(&a)), "not not a"),
            (not(&less), "not x - 1/2 - x + 0 x < -3 + 5/2 x + 1"),
            (not(&and(&a, &b)), "not (a and b)"),
            (not(&iff(&a, &b)), "not (a iff b)"),
            (and(&and(&a, &b), &a), "(a and b) and a"),
            (and(&a, &and(&b, &a)), "a and (b and a)"),
            (
                Formula::And(vec![a.clone(), b.clone(), not(&a)]),
                "a and b and not a",
            ),
            (and(&or(&a, &b), &a), "(a or b) and a"),
            (
                and(&implies(&a, &b), &iff(&a, &b)),
                "(a implies b) and (a iff b)",
            ),
            (or(&and(&a, &b), &a), "a and b or a"),
            (or(&a, &or(&b, &a)), "a or (b or a)"),
            (or(&implies(&a, &b), &not(&b)), "(a implies b) or not b"),
            (implies(&a, &implies(&b, &a)), "a implies b implies a"),
            (implies(&implies(&a, &b), &a), "(a implies b) implies a"),
            (implies(&or(&a, &b), &and(&a, &b)), "a or b implies a and b"),
            (
                implies(&iff(&a, &b), &iff(&b, &a)),
                "(a iff b) implies (b iff a)",
            ),
            (
                iff(&implies(&a, &b), &implies(&b, &a)),
                "a implies b iff b implies a",
            ),
            (iff(&iff(&a, &b), &iff(&b, &a)), "(a iff b) iff (b iff a)"),
            (iff(&or(&a, &b), &not(&a)), "a or b iff not a"),
        ];
        for (formula, text) in cases {
            let claims = Claims::new(&declared, &[("c".to_string(), formula)]).unwrap();
            let written = render(&claims);
            assert_eq!(
                written,
                format!("statement a\nstatement b\nreal x\nc: {text}\n")
            );
            assert_eq!(parse(&written).unwrap(), claims, "{text}");
        }
    }

    #[test]
    fn depth_and_open_parentheses_are_counted_apart() {
        let nots = |k: usize| format!("statement p\nc: {}p\n", "not ".repeat(k));
        let opened = |k: usize| format!("statement p\nc: {}p{}\n", "(".repeat(k), ")".repeat(k));
        let deep = [(2, TOO_DEEP.to_string())];
        assert_eq!(TOO_DEEP, format!("nested deeper than {DEPTH}"));
        assert!(parse(&nots(63)).is_ok());
        assert_eq!(unread(&nots(64)), deep);
        assert_eq!(canonical(&opened(64)).unwrap(), "statement p\nc: p\n");
        assert_eq!(unread(&opened(65)), deep);
        // Parentheses and nodes together: 64 open at once round a formula of depth 64.
        let both = format!(
            "statement p\nc: {}{}p{}\n",
            "(".repeat(64),
            "not ".repeat(63),
            ")".repeat(64)
        );
        assert_eq!(parse(&both).unwrap(), parse(&nots(63)).unwrap());
        // Joined to the right and to the left, as deep as a value may be, and one deeper.
        let implied = |k: usize| format!("statement p\nc: {}p\n", "p implies ".repeat(k));
        assert_eq!(canonical(&implied(63)).unwrap(), implied(63));
        assert_eq!(unread(&implied(64)), deep);
        let (s, declared) = (Formula::Statement(0), [(Kind::Statement, "s".to_string())]);
        let mut formula = s.clone();
        for _ in 0..63 {
            formula = Formula::And(vec![formula, s.clone()]);
        }
        let claims = Claims::new(&declared, &[("c".to_string(), formula.clone())]).unwrap();
        let text = render(&claims);
        assert!(
            text.contains(&format!(": {}s and s) and s", "(".repeat(62)))
                && !text.contains(&"(".repeat(63))
        );
        assert_eq!(parse(&text).unwrap(), claims);
        let deeper = [("c".to_string(), Formula::And(vec![formula, s]))];
        assert_eq!(
            outside_of(Claims::new(&declared, &deeper)),
            format!("claim c: {TOO_DEEP}")
        );
        // Nothing nested makes the reader recurse: ten thousand of each are refused or read.
        for (text, reads) in [
            (opened(10_000), false),
            (nots(10_000), false),
            (implied(10_000), false),
            (
                format!("statement p\nc: {}p\n", "p and ".repeat(10_000)),
                true,
            ),
            (
                format!("statement p\nc: {}p\n", "p or ".repeat(10_000)),
                true,
            ),
            (
                format!("real x\nc: {}x <= 1\n", "x + ".repeat(10_000)),
                true,
            ),
            (format!("statement p\nc: {}\n", "(".repeat(10_000)), false),
        ] {
            match parse(&text) {
                Ok(claims) => assert!(reads && parse(&render(&claims)).unwrap() == claims),
                Err(Error::GrammarError { errors }) => assert!(!reads && errors.len() == 1),
                other => panic!("{other:?}"),
            }
        }
    }

    #[test]
    fn a_value_nested_too_deep_is_refused_without_being_walked_by_recursion() {
        let declared = [(Kind::Statement, "p".to_string())];
        let mut formula = Formula::Statement(0);
        for _ in 0..100_000 {
            formula = Formula::Not(Box::new(formula));
        }
        let claims = vec![("c".to_string(), formula)];
        let refused = Claims::new(&declared, &claims);
        assert_eq!(outside_of(refused), format!("claim c: {TOO_DEEP}"));
        // The value is its maker's to take apart: its drop would go as deep as it is.
        for (_, mut formula) in claims {
            while let Formula::Not(inner) = formula {
                formula = *inner;
            }
        }
    }

    #[test]
    fn a_value_made_by_hand_is_held_to_what_the_text_is_held_to() {
        let declared = [
            (Kind::Statement, "p".to_string()),
            (Kind::Real, "x".to_string()),
        ];
        let one = |place| vec![(Rational::ONE, place)];
        let claim = |formula: Formula| Claims::new(&declared, &[("c".to_string(), formula)]);
        let compare = |left, right| Formula::Compare(left, Relation::Le, right);
        assert!(claim(compare(one(Some(1)), one(None))).is_ok());
        for (formula, reason) in [
            (Formula::Statement(2), "claim c: place 2 is no declaration"),
            (
                Formula::Statement(u32::MAX),
                "claim c: place 4294967295 is no declaration",
            ),
            (
                Formula::Statement(1),
                "claim c: place 1 is a number, not a statement",
            ),
            (
                compare(one(Some(0)), one(None)),
                "claim c: place 0 is a statement, not a number",
            ),
            (
                compare(one(None), one(Some(7))),
                "claim c: place 7 is no declaration",
            ),
            (
                compare(vec![], one(None)),
                "claim c: a comparison with an empty side",
            ),
            (
                compare(one(None), vec![]),
                "claim c: a comparison with an empty side",
            ),
            (
                Formula::And(vec![]),
                "claim c: a join of 0 parts, not two or more",
            ),
            (
                Formula::Or(vec![Formula::Statement(0)]),
                "claim c: a join of 1 parts, not two or more",
            ),
            (
                Formula::Not(Box::new(Formula::And(vec![]))),
                "claim c: a join of 0 parts, not two or more",
            ),
        ] {
            assert_eq!(outside_of(claim(formula)), reason);
        }
        let p = ("p".to_string(), Formula::Statement(0));
        assert_eq!(
            outside_of(Claims::new(&declared, std::slice::from_ref(&p))),
            "p is used twice"
        );
        let twice = [declared[1].clone(), declared[1].clone()];
        assert_eq!(outside_of(Claims::new(&twice, &[])), "x is used twice");
        let named = |name: &str| [(name.to_string(), Formula::Statement(0))];
        assert_eq!(
            outside_of(Claims::new(&declared, &[named("c"), named("c")].concat())),
            "c is used twice"
        );
        assert_eq!(
            outside_of(Claims::new(&declared, &named("iff"))),
            "\"iff\" is not a name"
        );
        // More nodes and terms than a value may hold, and a text longer than a text may be.
        let wide = Formula::And(vec![Formula::Statement(0); LIMIT]);
        assert_eq!(
            outside_of(claim(wide)),
            "claim c: more than 1048576 nodes and terms"
        );
        let long = [(Kind::Real, "x".repeat(LIMIT - 5))];
        let over = "the value's text is over 1048576 bytes";
        assert_eq!(outside_of(Claims::new(&long, &[])), over);
        let fits = [(Kind::Real, "x".repeat(LIMIT - 6))];
        let largest = Claims::new(&fits, &[]).unwrap();
        assert_eq!(render(&largest).len(), LIMIT);
        assert_eq!(parse(&render(&largest)).unwrap(), largest);
        // A text that reads, whose canonical text would be longer than a text may be.
        let text = format!("real x\na: {}x <= 1\n", "0.1+".repeat(200_000));
        assert!(text.len() < LIMIT);
        assert_eq!(outside_of(parse(&text)), over);
        assert_eq!(
            outside_of(parse(&" ".repeat(LIMIT + 1))),
            "a text of 1048577 bytes is over 1048576"
        );
        assert!(parse(&"\n".repeat(LIMIT)).is_ok());
    }

    #[test]
    fn an_assignment_is_whole_or_refused() {
        let claims = parse(T1).unwrap();
        let half = [q(1, 2), q(0, 1)];
        assert_eq!(
            outside_of(claims.value(&[true], &half)),
            "n is whole and was given 1/2"
        );
        assert_eq!(
            claims.value(&[false], &[q(2, 1), q(1, 2)]).unwrap(),
            [true, false, true, true]
        );
        assert_eq!(
            claims.value(&[false], &[q(2, 1), q(1, 1)]).unwrap(),
            [true, false, true, false]
        );
        assert_eq!(
            outside_of(claims.value(&[], &half)),
            "0 truths for 1 declared statements"
        );
        assert_eq!(
            outside_of(claims.value(&[true, true], &half)),
            "2 truths for 1 declared statements"
        );
        assert_eq!(
            outside_of(claims.value(&[true], &half[..1])),
            "1 numbers for 2 declared numbers"
        );
        assert_eq!(
            outside_of(value(T1, &[true], &[])),
            "0 numbers for 2 declared numbers"
        );
        assert!(matches!(
            value("x", &[], &[]),
            Err(Error::GrammarError { .. })
        ));
        // Every join's table, on two statements.
        let joins = parse("statement a\nstatement b\nn: not a\nc: a and b\nd: a or b\ne: a implies b\nf: a iff b\n").unwrap();
        let table = |a, b| joins.value(&[a, b], &[]).unwrap();
        assert_eq!(table(false, false), [true, false, false, true, true]);
        assert_eq!(table(false, true), [true, false, true, true, false]);
        assert_eq!(table(true, false), [false, false, true, false, false]);
        assert_eq!(table(true, true), [false, true, true, true, true]);
        // Every relation's table, below, at and above.
        let relations =
            parse("real x\na: x <= 1\nb: x < 1\nc: x >= 1\nd: x > 1\ne: x = 1\nf: x != 1\n")
                .unwrap();
        let at = |x| relations.value(&[], &[q(x, 2)]).unwrap();
        assert_eq!(at(1), [true, true, false, false, false, true]);
        assert_eq!(at(2), [true, false, true, false, true, false]);
        assert_eq!(at(3), [false, false, true, true, false, true]);
    }

    #[test]
    fn the_base_rows_are_held_to_the_limit_of_cells() {
        let text = |claims: usize| {
            let mut text = String::new();
            for j in 0..1024 {
                text.push_str(&format!("real x{j}\n"));
            }
            for j in 0..claims {
                text.push_str(&format!("c{j}: x{j} <= 1\n"));
            }
            text
        };
        let refused = clauses(&parse(&text(1024)).unwrap());
        assert_eq!(
            outside_of(refused),
            "1024 rows of 1024 numbers are over 1048576 cells"
        );
        let found = clauses(&parse(&text(1023)).unwrap()).unwrap();
        assert_eq!(
            (found.rows.len(), found.rows[1022].0 .0.len()),
            (1023, 1024)
        );
        assert_eq!(found.rows[5].0 .0[5], Rational::ONE);
        assert_eq!(found.tops, (1..=1023).collect::<Vec<i32>>());
        // A row met again is not kept again, so it is not counted again.
        let mut again = text(1023);
        again.push_str("d: 2 x7 <= 2\ne: -x7 >= -1\n");
        assert_eq!(clauses(&parse(&again).unwrap()).unwrap().rows.len(), 1023);
    }

    #[test]
    fn every_small_comparison_is_its_normal_form_at_every_point_of_a_grid() {
        let declared = [(Kind::Real, "x".to_string()), (Kind::Real, "y".to_string())];
        let grid: Vec<Rational> = (-4..=4).map(|k| q(k, 2)).collect();
        let term = |c: i128, place| (Rational::integer(c), place);
        let mut checks = 0;
        for c1 in -2..=2 {
            for c2 in -2..=2 {
                for c3 in -2..=2 {
                    for relation in RELATIONS {
                        let both = [
                            (
                                vec![term(c1, Some(0)), term(c2, Some(1))],
                                vec![term(c3, None)],
                            ),
                            (
                                vec![term(c1, Some(0))],
                                vec![term(c2, Some(1)), term(c3, None)],
                            ),
                        ];
                        for (left, right) in both {
                            let formula = Formula::Compare(left, relation, right);
                            let claims =
                                Claims::new(&declared, &[("c".to_string(), formula)]).unwrap();
                            assert_eq!(parse(&render(&claims)).unwrap(), claims);
                            let found = clauses(&claims).unwrap();
                            sized(&claims, &found);
                            for x in &grid {
                                for y in &grid {
                                    holds_at(&claims, &found, &[], &[*x, *y]);
                                    checks += 1;
                                }
                            }
                        }
                    }
                }
            }
        }
        assert_eq!(checks, 121_500);
    }

    /// A small generator of its own, so the values are the same on every run.
    struct Draw(u64);

    impl Draw {
        fn below(&mut self, n: u64) -> usize {
            self.0 = self
                .0
                .wrapping_mul(6_364_136_223_846_793_005)
                .wrapping_add(1_442_695_040_888_963_407);
            ((self.0 >> 33) % n) as usize
        }

        fn linear(&mut self) -> Linear {
            let coefficients = [
                q(1, 1),
                q(-1, 1),
                q(2, 1),
                q(-3, 1),
                q(1, 2),
                q(-2, 3),
                q(0, 1),
            ];
            (0..1 + self.below(3))
                .map(|_| {
                    (
                        coefficients[self.below(7)],
                        [None, Some(1), Some(3)][self.below(3)],
                    )
                })
                .collect()
        }

        fn formula(&mut self, depth: u32) -> Formula {
            if depth == 0 || self.below(4) == 0 {
                return match self.below(4) {
                    0 => Formula::Statement(0),
                    1 => Formula::Statement(2),
                    _ => Formula::Compare(self.linear(), RELATIONS[self.below(6)], self.linear()),
                };
            }
            let part = |draw: &mut Self| draw.formula(depth - 1);
            match self.below(5) {
                0 => Formula::Not(Box::new(part(self))),
                1 => Formula::And((0..2 + self.below(2)).map(|_| part(self)).collect()),
                2 => Formula::Or((0..2 + self.below(2)).map(|_| part(self)).collect()),
                3 => Formula::Implies(Box::new(part(self)), Box::new(part(self))),
                _ => Formula::Iff(Box::new(part(self)), Box::new(part(self))),
            }
        }
    }

    #[test]
    fn seeded_values_keep_the_round_trip_and_their_clauses_are_their_claims() {
        let declared = [
            (Kind::Statement, "p".to_string()),
            (Kind::Real, "x".to_string()),
            (Kind::Statement, "é".to_string()),
            (Kind::Whole, "n".to_string()),
        ];
        let mut draw = Draw(2026);
        let mut digests = BTreeMap::new();
        for round in 0..600 {
            let claims: Vec<(String, Formula)> = (0..1 + draw.below(3))
                .map(|k| (format!("c{k}"), draw.formula(4)))
                .collect();
            let claims = Claims::new(&declared, &claims).unwrap();
            // F1 and F2: the text reads back to the value, and writes back to the text.
            let text = render(&claims);
            let read = parse(&text).unwrap();
            assert_eq!(read, claims, "round {round}: {text}");
            assert_eq!(render(&read), text);
            assert_eq!(digest(&text).unwrap(), claims.digest());
            // Two values are equal exactly when their digests are.
            if let Some(other) = digests.insert(claims.digest(), claims.clone()) {
                assert_eq!(other, claims);
            }
            let found = clauses(&claims).unwrap();
            assert_eq!(clauses(&read).unwrap(), found);
            sized(&claims, &found);
            for _ in 0..8 {
                let statements = [draw.below(2) == 1, draw.below(2) == 1];
                let numbers = [
                    q(draw.below(9) as i128 - 4, 2),
                    q(draw.below(5) as i128 - 2, 1),
                ];
                holds_at(&claims, &found, &statements, &numbers);
            }
        }
        assert!(digests.len() > 400, "{}", digests.len());
    }
}
