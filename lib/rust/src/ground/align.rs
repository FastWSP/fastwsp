//! `align`: two token sequences set side by side, by the script that turns one into the other.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - ALIGN-EDIT the fewest substitutions, deletions and insertions between two token sequences, with the script: [`edit_distance`], [`edit_script`], [`error_rate`], [`Script`], [`Step`], [`Kind`], [`MAX_CELLS`], implemented
//! - ALIGN-DIFF the longest common subsequence's length and a shortest script of deletions and insertions only: [`common_length`], [`diff_script`], implemented
//!
//! **A script.** A [`Script`] turns a first sequence of `m` tokens into a second of `n`, read from
//! left to right with one cursor in each: [`Step::Keep`] takes a token of the first that equals
//! the token of the second and moves both cursors, [`Step::Substitute`] replaces a token of the
//! first by a different token of the second and moves both, [`Step::Delete`] drops a token of the
//! first, and [`Step::Insert`] puts a token of the second. Its cost is the number of steps that
//! are not kept. A script holds steps only, as runs of one step: it holds no token and no copy of
//! either sequence, and its lengths and its cost are counted from its runs, never stated beside
//! them. [`Script::check`] reads a script against two sequences in one pass, so a script is the
//! proof that its cost is reached.
//!
//! **The table.** Let `D[i][j]` be the least cost between the first `i` tokens of the first
//! sequence and the first `j` of the second. A script for `(i, j)` ends in one step, so
//! `D[i][0] = i`, `D[0][j] = j`, and `D[i][j]` is `D[i-1][j-1]` where the two last tokens are
//! equal and otherwise one more than the least of `D[i-1][j-1]` (a substitution), `D[i-1][j]` (a
//! deletion) and `D[i][j-1]` (an insertion). A script of [`Kind::Diff`] has no substitution, which
//! is the same table without its first term; its kept tokens are then a common subsequence, and
//! its cost is `m + n` less twice their number, so the least cost is reached by the longest.
//!
//! **Which script.** Of several least scripts the functions give one, always the same: walking
//! back from `(m, n)`, a kept token is taken before a substitution, a substitution before a
//! deletion, and a deletion before an insertion.
//!
//! **The paper.** The distance is Wagner and Fischer's (1974): the least cost of a sequence of
//! changes, deletions and insertions (their §2, p. 169), by the table of their Theorems 2 and 3
//! (p. 171), which their Algorithm X fills (pp. 171–172); here every edit costs 1, where they
//! allow any nonnegative cost. Their Algorithm Y (p. 172) reads a least trace back from the table
//! trying a deletion first and then an insertion, so `a` against `aa` is `keep 1, insert 1` by it
//! and `insert 1, keep 1` here. The longest common subsequence from the same table, a change of
//! two unequal symbols priced 2, is their §5 (p. 173); here it is a kind of script, and the common
//! length is also computed directly.
//!
//! **Memory and refusal.** A value ([`edit_distance`], [`common_length`], [`error_rate`]) needs
//! two rows along the shorter sequence. A script needs one byte for each of the
//! `(m + 1) x (n + 1)` cells and the same two rows. Every function takes the caller's stated
//! product `cells` and refuses, before any work, a table of more cells; the two script functions
//! refuse past [`MAX_CELLS`] whatever the caller states. Tokens are compared whole, by their own
//! equality, and never hashed.

use crate::ground::num::Rational;
use crate::ground::text::{hex, sha256};
use crate::Error;

/// The most cells a script's table may have, 67,108,864: one byte a cell, so 64 MiB, beside two
/// rows of counts along the shorter sequence.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::{edit_script, MAX_CELLS};
/// assert_eq!(MAX_CELLS, 67_108_864);
/// // `u64::MAX` for the caller's product asks for this ceiling.
/// assert_eq!(edit_script(&["a"], &["a"], u64::MAX)?.cost(), 0);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub const MAX_CELLS: u64 = 1 << 26;

const OP: &str = "an alignment";
const OP_SCRIPT: &str = "a script";
const OP_LENGTHS: &str = "a script's lengths";

fn refuse(operation: &'static str, reason: impl Into<String>) -> Error {
    Error::OutsideDomain {
        operation,
        reason: reason.into(),
    }
}

fn overflow() -> Error {
    Error::Overflow {
        operation: OP_LENGTHS,
    }
}

/// One step of a script.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::Step;
/// assert!(Step::Keep < Step::Substitute && Step::Delete < Step::Insert);
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Step {
    /// The token of the first sequence equals the token of the second: both cursors move.
    Keep,
    /// The token of the first sequence is replaced by a different token of the second: both
    /// cursors move.
    Substitute,
    /// The token of the first sequence is dropped: its cursor moves.
    Delete,
    /// The token of the second sequence is put: its cursor moves.
    Insert,
}

impl Step {
    /// The step's word, as a script's text writes it.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::Step;
    /// let words = [Step::Keep, Step::Substitute, Step::Delete, Step::Insert].map(Step::name);
    /// assert_eq!(words, ["keep", "substitute", "delete", "insert"]);
    /// ```
    pub const fn name(self) -> &'static str {
        match self {
            Self::Keep => "keep",
            Self::Substitute => "substitute",
            Self::Delete => "delete",
            Self::Insert => "insert",
        }
    }

    fn named(word: &str) -> Option<Self> {
        [Self::Keep, Self::Substitute, Self::Delete, Self::Insert]
            .into_iter()
            .find(|step| step.name() == word)
    }
}

/// Which steps a script may hold.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::{Kind, Script, Step};
/// assert!(Script::new(Kind::Edit, &[(Step::Substitute, 1)]).is_ok());
/// assert!(Script::new(Kind::Diff, &[(Step::Substitute, 1)]).is_err());
/// ```
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    /// All four steps.
    Edit,
    /// No substitution: kept tokens, deletions and insertions only.
    Diff,
}

impl Kind {
    /// The kind's word, as a script's text writes it.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::Kind;
    /// assert_eq!([Kind::Edit.name(), Kind::Diff.name()], ["edit", "diff"]);
    /// ```
    pub const fn name(self) -> &'static str {
        match self {
            Self::Edit => "edit",
            Self::Diff => "diff",
        }
    }
}

/// The steps that turn a first token sequence into a second, as runs of one step.
///
/// It holds no token: [`Script::check`] reads it against the two sequences. Its text is the line
/// `alignment`, the line `kind edit` or `kind diff`, then one line a run, the step's word and its
/// count.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::{edit_script, Kind, Script, Step};
/// let (first, second) = (["the", "cat", "sat"], ["the", "dog", "sat", "down"]);
/// let script = edit_script(&first, &second, 100)?;
/// assert_eq!(
///     script,
///     Script::new(Kind::Edit, &[(Step::Keep, 1), (Step::Substitute, 1), (Step::Keep, 1), (Step::Insert, 1)])?
/// );
/// assert_eq!(script.text(), "alignment\nkind edit\nkeep 1\nsubstitute 1\nkeep 1\ninsert 1\n");
/// assert_eq!(script.check(&first, &second), Ok(()));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Script {
    kind: Kind,
    runs: Vec<(Step, u64)>,
    kept: u64,
    substituted: u64,
    deleted: u64,
    inserted: u64,
}

impl Script {
    /// A script of this kind from runs, neighbouring runs of one step joined into one.
    ///
    /// Refused with `OutsideDomain`: a run of count 0, or a substitution under [`Kind::Diff`].
    /// Refused with `Overflow`: a joined run, either length or the cost past `u64::MAX`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::{Kind, Script, Step};
    /// let script = Script::new(Kind::Diff, &[(Step::Keep, 2), (Step::Keep, 1), (Step::Insert, 4)])?;
    /// assert_eq!(script.runs(), [(Step::Keep, 3), (Step::Insert, 4)]);
    /// assert!(Script::new(Kind::Edit, &[(Step::Keep, 0)]).is_err());
    /// assert!(Script::new(Kind::Edit, &[(Step::Delete, u64::MAX), (Step::Keep, 1)]).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(kind: Kind, runs: &[(Step, u64)]) -> Result<Self, Error> {
        let mut joined: Vec<(Step, u64)> = Vec::new();
        for (at, &(step, count)) in runs.iter().enumerate() {
            if count == 0 {
                return Err(refuse(OP_SCRIPT, format!("run {} has the count 0", at + 1)));
            }
            if kind == Kind::Diff && step == Step::Substitute {
                return Err(refuse(
                    OP_SCRIPT,
                    format!(
                        "run {} is a substitution, which a script of kind diff does not hold",
                        at + 1
                    ),
                ));
            }
            match joined.last_mut() {
                Some((last, total)) if *last == step => {
                    *total = total.checked_add(count).ok_or_else(overflow)?;
                }
                _ => joined.push((step, count)),
            }
        }
        Self::counted(kind, joined)
    }

    /// The script of runs already joined, its four counts taken and its lengths and cost held
    /// inside `u64`.
    fn counted(kind: Kind, runs: Vec<(Step, u64)>) -> Result<Self, Error> {
        let (mut kept, mut substituted, mut deleted, mut inserted) = (0u64, 0u64, 0u64, 0u64);
        for &(step, count) in &runs {
            let sum = match step {
                Step::Keep => &mut kept,
                Step::Substitute => &mut substituted,
                Step::Delete => &mut deleted,
                Step::Insert => &mut inserted,
            };
            *sum = sum.checked_add(count).ok_or_else(overflow)?;
        }
        let fits = |a: u64, b: u64, c: u64| {
            a.checked_add(b)
                .and_then(|sum| sum.checked_add(c))
                .ok_or_else(overflow)
        };
        fits(kept, substituted, deleted)?;
        fits(kept, substituted, inserted)?;
        fits(substituted, deleted, inserted)?;
        Ok(Self {
            kind,
            runs,
            kept,
            substituted,
            deleted,
            inserted,
        })
    }

    /// Which steps it may hold.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::{diff_script, Kind};
    /// assert_eq!(diff_script(&["a"], &["b"], 4)?.kind(), Kind::Diff);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// The runs, in order: no count is 0 and no two neighbours are of one step.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::{edit_script, Step};
    /// let script = edit_script(&["a", "b", "c"], &["a", "b"], 12)?;
    /// assert_eq!(script.runs(), [(Step::Keep, 2), (Step::Delete, 1)]);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn runs(&self) -> &[(Step, u64)] {
        &self.runs
    }

    /// The tokens kept. Under [`Kind::Diff`] they are a common subsequence of the two sequences.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::diff_script;
    /// assert_eq!(diff_script(&["a", "b", "c"], &["a", "x", "c"], 16)?.kept(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn kept(&self) -> u64 {
        self.kept
    }

    /// The tokens substituted.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::edit_script;
    /// assert_eq!(edit_script(&["a", "b", "c"], &["a", "x", "c"], 16)?.substituted(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn substituted(&self) -> u64 {
        self.substituted
    }

    /// The tokens deleted from the first sequence.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::edit_script;
    /// assert_eq!(edit_script(&["a", "b"], &["a"], 6)?.deleted(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn deleted(&self) -> u64 {
        self.deleted
    }

    /// The tokens inserted from the second sequence.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::edit_script;
    /// assert_eq!(edit_script(&["a"], &["a", "b"], 6)?.inserted(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn inserted(&self) -> u64 {
        self.inserted
    }

    /// The cost: the substitutions, deletions and insertions together.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::{diff_script, edit_script};
    /// let (first, second) = (["a", "b", "c"], ["a", "x", "c"]);
    /// assert_eq!(edit_script(&first, &second, 16)?.cost(), 1);
    /// assert_eq!(diff_script(&first, &second, 16)?.cost(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn cost(&self) -> u64 {
        self.substituted + self.deleted + self.inserted
    }

    /// The length of the first sequence it reads: kept, substituted and deleted.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::edit_script;
    /// assert_eq!(edit_script(&["a", "b", "c"], &["c"], 8)?.first_len(), 3);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn first_len(&self) -> u64 {
        self.kept + self.substituted + self.deleted
    }

    /// The length of the second sequence it writes: kept, substituted and inserted.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::edit_script;
    /// assert_eq!(edit_script(&["a", "b", "c"], &["c"], 8)?.second_len(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn second_len(&self) -> u64 {
        self.kept + self.substituted + self.inserted
    }

    /// Its text, in the one canonical form.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::{Kind, Script, Step};
    /// let script = Script::new(Kind::Diff, &[(Step::Delete, 1), (Step::Keep, 3)])?;
    /// assert_eq!(script.text(), "alignment\nkind diff\ndelete 1\nkeep 3\n");
    /// assert_eq!(Script::new(Kind::Edit, &[])?.text(), "alignment\nkind edit\n");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn text(&self) -> String {
        let mut out = format!("alignment\nkind {}\n", self.kind.name());
        for (step, count) in &self.runs {
            out += &format!("{} {count}\n", step.name());
        }
        out
    }

    /// Its bytes: its text, UTF-8.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::{Kind, Script};
    /// assert_eq!(Script::new(Kind::Edit, &[])?.bytes(), b"alignment\nkind edit\n");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 digest of its bytes, in lower-case hex.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::{Kind, Script};
    /// assert_eq!(
    ///     Script::new(Kind::Edit, &[])?.digest(),
    ///     "2c1c8c6ea379028af9a628c2818ba430d4e20395c64d9f4bd974f2c3313b99dd"
    /// );
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// Read a script from its text. Only the canonical text of a script is accepted: any other is
    /// refused whole with `GrammarError`, every wrong line named by its number from 1.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::{edit_script, Script};
    /// let script = edit_script(&["a", "b"], &["b", "a"], 9)?;
    /// assert_eq!(Script::read(&script.text())?, script);
    /// assert!(Script::read("alignment\nkind edit\nkeep 03\n").is_err());
    /// assert!(Script::read("alignment\nkind diff\nsubstitute 1\n").is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(text: &str) -> Result<Self, Error> {
        const TOP: u128 = u64::MAX as u128;
        let mut lines: Vec<&str> = text.split('\n').collect();
        let ended = lines.len() > 1 && lines.last() == Some(&"");
        if ended {
            lines.pop();
        }
        let mut errors: Vec<(usize, String)> = Vec::new();
        if lines.first() != Some(&"alignment") {
            errors.push((1, "the first line is `alignment`".into()));
        }
        let kind = match lines.get(1) {
            Some(&"kind edit") => Some(Kind::Edit),
            Some(&"kind diff") => Some(Kind::Diff),
            _ => {
                errors.push((2, "the second line is `kind edit` or `kind diff`".into()));
                None
            }
        };
        let mut runs: Vec<(Step, u64)> = Vec::new();
        let mut previous: Option<Step> = None;
        let (mut first, mut second, mut cost) = (0u128, 0u128, 0u128);
        let mut past = false;
        for (at, line) in lines.iter().enumerate().skip(2) {
            let number = at + 1;
            let before = previous.take();
            let Some((step, digits)) = line
                .split_once(' ')
                .and_then(|(word, digits)| Some((Step::named(word)?, digits)))
            else {
                errors.push((
                    number,
                    "a line is a step (`keep`, `substitute`, `delete` or `insert`), one space \
                     and a count"
                        .into(),
                ));
                continue;
            };
            previous = Some(step);
            let count = match digits.parse::<u64>() {
                Ok(count) if count > 0 && count.to_string() == digits => count,
                _ => {
                    errors.push((
                        number,
                        "a count is a whole number from 1 to 18446744073709551615, with no sign \
                         and no leading zero"
                            .into(),
                    ));
                    continue;
                }
            };
            if before == Some(step) {
                errors.push((
                    number,
                    "two neighbouring runs of one step are written as one".into(),
                ));
            }
            if kind == Some(Kind::Diff) && step == Step::Substitute {
                errors.push((number, "a script of kind `diff` has no substitution".into()));
            }
            let count_wide = u128::from(count);
            match step {
                Step::Keep => (first, second) = (first + count_wide, second + count_wide),
                Step::Substitute => {
                    (first, second, cost) =
                        (first + count_wide, second + count_wide, cost + count_wide);
                }
                Step::Delete => (first, cost) = (first + count_wide, cost + count_wide),
                Step::Insert => (second, cost) = (second + count_wide, cost + count_wide),
            }
            if !past && (first > TOP || second > TOP || cost > TOP) {
                past = true;
                errors.push((
                    number,
                    "a length or the cost passes 18446744073709551615".into(),
                ));
            }
            runs.push((step, count));
        }
        if !ended {
            errors.push((lines.len(), "every line ends with a line feed".into()));
        }
        let (Some(kind), true) = (kind, errors.is_empty()) else {
            errors.sort();
            return Err(Error::GrammarError { errors });
        };
        let not_canonical = |line: usize| Error::GrammarError {
            errors: vec![(line, "the text is not a script's canonical text".into())],
        };
        let script = Self::counted(kind, runs).map_err(|_| not_canonical(lines.len()))?;
        // The last step: what was read is written again and compared with the text, byte for byte.
        let written = script.text();
        if written != text {
            let differs = written
                .split('\n')
                .zip(text.split('\n'))
                .position(|(ours, theirs)| ours != theirs);
            return Err(not_canonical(differs.map_or(lines.len(), |at| at + 1)));
        }
        Ok(script)
    }

    /// Check the script against two sequences, in one pass and with no table: `Ok(())` where it
    /// turns `first` into `second`.
    ///
    /// An accepted script proves that its [`cost`](Script::cost) is reached, so the distance of
    /// its kind is at most that, and under [`Kind::Diff`] that the two sequences have a common
    /// subsequence of [`kept`](Script::kept) tokens. It does not prove that no cheaper script
    /// exists. Refused with `OutsideDomain`: a length that is not the sequence's (tested first),
    /// then a kept token over two unequal tokens or a substitution over two equal ones, the
    /// reason naming the step by its number from 1 and both positions.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::{Kind, Script, Step};
    /// // Delete all, insert all: a true script, though not the least.
    /// let plain = Script::new(Kind::Diff, &[(Step::Delete, 2), (Step::Insert, 2)])?;
    /// assert_eq!(plain.check(&["a", "b"], &["a", "c"]), Ok(()));
    /// let forged = Script::new(Kind::Edit, &[(Step::Keep, 2)])?;
    /// assert!(forged.check(&["a", "b"], &["a", "c"]).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn check<T: Eq>(&self, first: &[T], second: &[T]) -> Result<(), Error> {
        let refused = |reason: String| {
            Err(Error::OutsideDomain {
                operation: OP_SCRIPT,
                reason,
            })
        };
        let (m, n) = (first.len() as u128, second.len() as u128);
        let (from, to) = (u128::from(self.first_len()), u128::from(self.second_len()));
        if (m, n) != (from, to) {
            return refused(format!(
                "the script turns {from} tokens into {to}, and the sequences have {m} and {n}"
            ));
        }
        let (mut i, mut j, mut number) = (0usize, 0usize, 0u128);
        for &(step, count) in &self.runs {
            match step {
                Step::Delete => i = i.saturating_add(count as usize),
                Step::Insert => j = j.saturating_add(count as usize),
                Step::Keep | Step::Substitute => {
                    for done in 0..count {
                        let equal =
                            matches!((first.get(i), second.get(j)), (Some(a), Some(b)) if a == b);
                        if equal != (step == Step::Keep) {
                            let found = if equal { "equal" } else { "unequal" };
                            let (at, word) = (number + u128::from(done) + 1, step.name());
                            return refused(format!(
                                "step {at} is `{word}` over two {found} tokens, at {i} of the \
                                 first sequence and {j} of the second"
                            ));
                        }
                        (i, j) = (i + 1, j + 1);
                    }
                }
            }
            number += u128::from(count);
        }
        Ok(())
    }
}

/// Refuse a table of more than `limit` cells, before any work.
fn admit(m: usize, n: usize, limit: u64) -> Result<(), Error> {
    match (m as u128 + 1).checked_mul(n as u128 + 1) {
        Some(product) if product <= u128::from(limit) => Ok(()),
        Some(product) => Err(refuse(
            OP,
            format!(
                "sequences of {m} and {n} tokens make a table of {product} cells, and the limit \
                 is {limit}"
            ),
        )),
        None => Err(refuse(
            OP,
            format!(
                "sequences of {m} and {n} tokens make a table of more than 2^128 - 1 cells, and \
                 the limit is {limit}"
            ),
        )),
    }
}

/// Two rows of `width + 1` counts, reserved or refused.
fn two_rows(width: usize) -> Result<(Vec<u64>, Vec<u64>), Error> {
    let mut rows = (Vec::new(), Vec::new());
    for row in [&mut rows.0, &mut rows.1] {
        row.try_reserve_exact(width.saturating_add(1))
            .map_err(|_| {
                refuse(
                    OP,
                    format!("two rows of {width} counts and one more cannot be reserved"),
                )
            })?;
        row.resize(width.saturating_add(1), 0u64);
    }
    Ok(rows)
}

/// The longer sequence, then the shorter: the rows run along the shorter.
fn longer_first<'a, T>(first: &'a [T], second: &'a [T]) -> (&'a [T], &'a [T]) {
    if first.len() < second.len() {
        (second, first)
    } else {
        (first, second)
    }
}

/// The least cost between two sequences, with or without substitutions, in two rows.
fn least_cost<T: Eq>(first: &[T], second: &[T], kind: Kind) -> Result<u64, Error> {
    let (long, short) = longer_first(first, second);
    let (mut previous, mut current) = two_rows(short.len())?;
    for (j, cell) in previous.iter_mut().enumerate() {
        *cell = j as u64;
    }
    for (i, a) in long.iter().enumerate() {
        current[0] = i as u64 + 1;
        for (j, b) in short.iter().enumerate() {
            current[j + 1] = if a == b {
                previous[j]
            } else {
                let least = previous[j + 1].min(current[j]);
                1 + match kind {
                    Kind::Edit => least.min(previous[j]),
                    Kind::Diff => least,
                }
            };
        }
        std::mem::swap(&mut previous, &mut current);
    }
    Ok(previous[short.len()])
}

/// The canonical least script of a kind: the table's steps, one byte a cell, read back from its
/// end. The costs are kept in two rows along the shorter sequence, so the table is filled row by
/// row when the second sequence is the shorter and column by column when the first is: each cell
/// comes from the same three cells either way and takes the same step, so the table, and the
/// script read from it, do not depend on the way it was filled. Its memory is
/// `(m + 1)·(n + 1) + 16·(min(m, n) + 1)` bytes and 16 bytes a run.
fn least_script<T: Eq>(first: &[T], second: &[T], cells: u64, kind: Kind) -> Result<Script, Error> {
    let (m, n) = (first.len(), second.len());
    admit(m, n, cells.min(MAX_CELLS))?;
    let width = n + 1;
    let size = (m + 1) * width;
    let reserved = |what: &str| refuse(OP, format!("{what} cannot be reserved"));
    let mut taken: Vec<Step> = Vec::new();
    taken
        .try_reserve_exact(size)
        .map_err(|_| reserved("a table of one byte a cell"))?;
    // Row 0 only inserts, column 0 only deletes.
    taken.resize(size, Step::Insert);
    for i in 1..=m {
        taken[i * width] = Step::Delete;
    }
    // The step the rule takes at a cell, from the costs of the cell before both tokens, the cell
    // before the first's token and the cell before the second's.
    let rule = |same: bool, substitute: u64, delete: u64, insert: u64| {
        if same {
            (substitute, Step::Keep)
        } else if kind == Kind::Edit && substitute <= delete && substitute <= insert {
            (substitute + 1, Step::Substitute)
        } else if delete <= insert {
            (delete + 1, Step::Delete)
        } else {
            (insert + 1, Step::Insert)
        }
    };
    if n <= m {
        let (mut previous, mut current) = two_rows(n)?;
        for (j, cell) in previous.iter_mut().enumerate() {
            *cell = j as u64;
        }
        for (i, a) in first.iter().enumerate() {
            current[0] = i as u64 + 1;
            for (j, b) in second.iter().enumerate() {
                let (cost, step) = rule(a == b, previous[j], previous[j + 1], current[j]);
                current[j + 1] = cost;
                taken[(i + 1) * width + j + 1] = step;
            }
            std::mem::swap(&mut previous, &mut current);
        }
    } else {
        let (mut previous, mut current) = two_rows(m)?;
        for (i, cell) in previous.iter_mut().enumerate() {
            *cell = i as u64;
        }
        for (j, b) in second.iter().enumerate() {
            current[0] = j as u64 + 1;
            for (i, a) in first.iter().enumerate() {
                let (cost, step) = rule(a == b, previous[i], current[i], previous[i + 1]);
                current[i + 1] = cost;
                taken[(i + 1) * width + j + 1] = step;
            }
            std::mem::swap(&mut previous, &mut current);
        }
    }
    let mut runs: Vec<(Step, u64)> = Vec::new();
    let (mut i, mut j) = (m, n);
    while i > 0 || j > 0 {
        let step = taken[i * width + j];
        match step {
            Step::Keep | Step::Substitute => (i, j) = (i - 1, j - 1),
            Step::Delete => i -= 1,
            Step::Insert => j -= 1,
        }
        match runs.last_mut() {
            Some((last, count)) if *last == step => *count += 1,
            _ => {
                runs.try_reserve(1)
                    .map_err(|_| reserved("a script's runs"))?;
                runs.push((step, 1));
            }
        }
    }
    runs.reverse();
    Script::counted(kind, runs)
}

/// The fewest substitutions, deletions and insertions that turn `first` into `second`
/// (ALIGN-EDIT), in two rows along the shorter sequence.
///
/// Refused with `OutsideDomain`, before any work, where `(m + 1) x (n + 1)` is more than `cells`;
/// and where the two rows cannot be reserved.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::edit_distance;
/// let first: Vec<char> = "kitten".chars().collect();
/// let second: Vec<char> = "sitting".chars().collect();
/// assert_eq!(edit_distance(&first, &second, 56)?, 3);
/// assert!(edit_distance(&first, &second, 55).is_err());
/// // Tokens are compared whole.
/// assert_eq!(edit_distance(&["ab", "c"], &["a", "bc"], 9)?, 2);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn edit_distance<T: Eq>(first: &[T], second: &[T], cells: u64) -> Result<u64, Error> {
    admit(first.len(), second.len(), cells)?;
    least_cost(first, second, Kind::Edit)
}

/// The least script of substitutions, deletions and insertions that turns `first` into `second`
/// (ALIGN-EDIT): of several, the one read back from the end of the table, a kept token before a
/// substitution before a deletion before an insertion.
///
/// Refused with `OutsideDomain`, before any work, where `(m + 1) x (n + 1)` is more than `cells`
/// or more than [`MAX_CELLS`] (67,108,864), or where the table, its two rows or the runs cannot be
/// reserved.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::{edit_script, Step};
/// let first: Vec<char> = "kitten".chars().collect();
/// let second: Vec<char> = "sitting".chars().collect();
/// let script = edit_script(&first, &second, u64::MAX)?;
/// assert_eq!(
///     script.runs(),
///     [(Step::Substitute, 1), (Step::Keep, 3), (Step::Substitute, 1), (Step::Keep, 1), (Step::Insert, 1)]
/// );
/// assert_eq!(script.cost(), 3);
/// assert_eq!(script.check(&first, &second), Ok(()));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn edit_script<T: Eq>(first: &[T], second: &[T], cells: u64) -> Result<Script, Error> {
    least_script(first, second, cells, Kind::Edit)
}

/// The edit distance of a hypothesis from a reference, over the reference's length (ALIGN-EDIT):
/// what is called the word error rate when the tokens are words. It is exact, and it can pass 1.
///
/// Refused with `OutsideDomain`: more than `cells` cells, as [`edit_distance`]; an empty
/// reference.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::error_rate;
/// use fastwsp::ground::num::Rational;
/// let reference = ["the", "cat", "sat", "on", "the", "mat"];
/// let hypothesis = ["the", "cat", "sat", "down", "on", "a", "mat"];
/// assert_eq!(error_rate(&reference, &hypothesis, 56)?, Rational::new(1, 3)?);
/// assert_eq!(error_rate(&["a"], &["b", "c", "d"], 8)?, Rational::new(3, 1)?);
/// assert!(error_rate::<&str>(&[], &["a"], 10).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn error_rate<T: Eq>(reference: &[T], hypothesis: &[T], cells: u64) -> Result<Rational, Error> {
    admit(reference.len(), hypothesis.len(), cells)?;
    if reference.is_empty() {
        return Err(refuse(
            OP,
            "the reference is empty, so the rate has no denominator",
        ));
    }
    let distance = least_cost(reference, hypothesis, Kind::Edit)?;
    Rational::new(i128::from(distance), reference.len() as i128)
}

/// The length of the longest common subsequence of two sequences (ALIGN-DIFF), in two rows along
/// the shorter.
///
/// Refused with `OutsideDomain`, before any work, where `(m + 1) x (n + 1)` is more than `cells`;
/// and where the two rows cannot be reserved.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::common_length;
/// let first: Vec<char> = "ABCABBA".chars().collect();
/// let second: Vec<char> = "CBABAC".chars().collect();
/// assert_eq!(common_length(&first, &second, 56)?, 4);
/// assert!(common_length::<&str>(&[], &[], 0).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn common_length<T: Eq>(first: &[T], second: &[T], cells: u64) -> Result<u64, Error> {
    admit(first.len(), second.len(), cells)?;
    let (long, short) = longer_first(first, second);
    let (mut previous, mut current) = two_rows(short.len())?;
    for a in long {
        for (j, b) in short.iter().enumerate() {
            current[j + 1] = if a == b {
                previous[j] + 1
            } else {
                previous[j + 1].max(current[j])
            };
        }
        std::mem::swap(&mut previous, &mut current);
    }
    Ok(previous[short.len()])
}

/// A shortest script of deletions and insertions only that turns `first` into `second`
/// (ALIGN-DIFF): its kept tokens are a longest common subsequence, and its cost is the two
/// lengths less twice their number. Of several it is the one read back from the end of the
/// table, a kept token before a deletion before an insertion.
///
/// Refused with `OutsideDomain`, before any work, where `(m + 1) x (n + 1)` is more than `cells`
/// or more than [`MAX_CELLS`] (67,108,864), or where the table, its two rows or the runs cannot be
/// reserved.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::{diff_script, Kind, Step};
/// let script = diff_script(&["a", "b"], &["b", "a"], u64::MAX)?;
/// assert_eq!(script.kind(), Kind::Diff);
/// assert_eq!(script.runs(), [(Step::Insert, 1), (Step::Keep, 1), (Step::Delete, 1)]);
/// assert_eq!((script.kept(), script.cost()), (1, 2));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn diff_script<T: Eq>(first: &[T], second: &[T], cells: u64) -> Result<Script, Error> {
    least_script(first, second, cells, Kind::Diff)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ROOM: u64 = u64::MAX;

    fn chars(text: &str) -> Vec<char> {
        text.chars().collect()
    }

    /// A script's runs as the vectors write them: `keep 3, insert 1`.
    fn written(script: &Script) -> String {
        let runs: Vec<String> = script
            .runs()
            .iter()
            .map(|(step, count)| format!("{} {count}", step.name()))
            .collect();
        runs.join(", ")
    }

    /// Every sequence over the first `letters` letters, of length 0 to `longest`.
    fn sequences(letters: u8, longest: usize) -> Vec<Vec<u8>> {
        let mut all: Vec<Vec<u8>> = vec![Vec::new()];
        let mut from = 0;
        for _ in 0..longest {
            let until = all.len();
            for at in from..until {
                for letter in 0..letters {
                    let mut longer = all[at].clone();
                    longer.push(letter);
                    all.push(longer);
                }
            }
            from = until;
        }
        all
    }

    fn outside(result: Result<impl std::fmt::Debug, Error>, operation: &str) -> String {
        match result {
            Err(Error::OutsideDomain {
                operation: named,
                reason,
            }) if named == operation => reason,
            other => panic!("expected OutsideDomain of {operation}, found {other:?}"),
        }
    }

    fn grammar_lines(text: &str) -> Vec<usize> {
        match Script::read(text) {
            Err(Error::GrammarError { errors }) => {
                errors.into_iter().map(|(line, _)| line).collect()
            }
            other => panic!("expected GrammarError, found {other:?}"),
        }
    }

    // The vectors: first, second, the edit script's cost and runs, the diff script's cost and
    // runs. Each was computed apart from this code, by the table and the walk back.
    const VECTORS: [(&str, &str, u64, &str, u64, &str); 12] = [
        (
            "kitten",
            "sitting",
            3,
            "substitute 1, keep 3, substitute 1, keep 1, insert 1",
            5,
            "insert 1, delete 1, keep 3, insert 1, delete 1, keep 1, insert 1",
        ),
        (
            "Sunday",
            "Saturday",
            3,
            "keep 1, insert 2, keep 1, substitute 1, keep 3",
            4,
            "keep 1, insert 2, keep 1, insert 1, delete 1, keep 3",
        ),
        (
            "flaw",
            "lawn",
            2,
            "delete 1, keep 3, insert 1",
            2,
            "delete 1, keep 3, insert 1",
        ),
        (
            "uninformed",
            "uniformed",
            1,
            "keep 3, delete 1, keep 6",
            1,
            "keep 3, delete 1, keep 6",
        ),
        ("", "", 0, "", 0, ""),
        ("", "abc", 3, "insert 3", 3, "insert 3"),
        ("abc", "", 3, "delete 3", 3, "delete 3"),
        ("abc", "abc", 0, "keep 3", 0, "keep 3"),
        (
            "ABCABBA",
            "CBABAC",
            4,
            "substitute 1, keep 1, delete 1, keep 2, substitute 2",
            5,
            "insert 1, delete 1, keep 1, delete 1, keep 1, delete 1, keep 2, insert 1",
        ),
        (
            "ab",
            "ba",
            2,
            "substitute 2",
            2,
            "insert 1, keep 1, delete 1",
        ),
        (
            "a",
            "bcd",
            3,
            "insert 2, substitute 1",
            4,
            "insert 3, delete 1",
        ),
        ("aa", "a", 1, "delete 1, keep 1", 1, "delete 1, keep 1"),
    ];

    #[test]
    fn the_vectors_give_their_costs_and_their_canonical_scripts() {
        for (first, second, edit_cost, edit_runs, diff_cost, diff_runs) in VECTORS {
            let (a, b) = (chars(first), chars(second));
            let edit = edit_script(&a, &b, ROOM).unwrap();
            let diff = diff_script(&a, &b, ROOM).unwrap();
            assert_eq!(
                (edit.cost(), written(&edit).as_str()),
                (edit_cost, edit_runs),
                "{first} {second}"
            );
            assert_eq!(
                (diff.cost(), written(&diff).as_str()),
                (diff_cost, diff_runs),
                "{first} {second}"
            );
            assert_eq!(edit_distance(&a, &b, ROOM).unwrap(), edit_cost);
            let common = common_length(&a, &b, ROOM).unwrap();
            assert_eq!(diff_cost, (a.len() + b.len()) as u64 - 2 * common);
            assert_eq!((edit.kind(), diff.kind()), (Kind::Edit, Kind::Diff));
            assert_eq!(edit.check(&a, &b), Ok(()));
            assert_eq!(diff.check(&a, &b), Ok(()));
        }
    }

    #[test]
    fn words_are_tokens_and_tokens_are_compared_whole() {
        let reference = ["the", "cat", "sat", "on", "the", "mat"];
        let hypothesis = ["the", "cat", "sat", "down", "on", "a", "mat"];
        let edit = edit_script(&reference, &hypothesis, ROOM).unwrap();
        let diff = diff_script(&reference, &hypothesis, ROOM).unwrap();
        assert_eq!(
            written(&edit),
            "keep 3, insert 1, keep 1, substitute 1, keep 1"
        );
        assert_eq!(
            written(&diff),
            "keep 3, insert 1, keep 1, insert 1, delete 1, keep 1"
        );
        assert_eq!(
            edit.digest(),
            "17e333c59f048161e66900c234ab897f5c073cdb22f4f143a465d1a614104e77"
        );
        assert_eq!(
            diff.digest(),
            "f2b7cbe7a757414580fb407961252f0585054be3e3238218b3d4465ea39d84a5"
        );
        // "ab", "c" against "a", "bc": the same letters, and no token in common.
        let (first, second) = (["ab", "c"], ["a", "bc"]);
        assert_eq!(edit_distance(&first, &second, ROOM).unwrap(), 2);
        assert_eq!(
            written(&edit_script(&first, &second, ROOM).unwrap()),
            "substitute 2"
        );
        let apart = diff_script(&first, &second, ROOM).unwrap();
        assert_eq!(written(&apart), "insert 2, delete 2");
        assert_eq!(
            apart.digest(),
            "68bfae5b6b0c6ec0f4ea8e2cf043670c7b0d09e84e14336a11ebf48482bd8226"
        );
        assert_eq!(common_length(&first, &second, ROOM).unwrap(), 0);
    }

    #[test]
    fn the_texts_and_digests_are_the_computed_ones() {
        let digests = |first: &str, second: &str| {
            let (a, b) = (chars(first), chars(second));
            (
                edit_script(&a, &b, ROOM).unwrap().digest(),
                diff_script(&a, &b, ROOM).unwrap().digest(),
            )
        };
        let kitten = edit_script(&chars("kitten"), &chars("sitting"), ROOM).unwrap();
        assert_eq!(
            kitten.text(),
            "alignment\nkind edit\nsubstitute 1\nkeep 3\nsubstitute 1\nkeep 1\ninsert 1\n"
        );
        assert_eq!(kitten.bytes(), kitten.text().into_bytes());
        assert_eq!(
            digests("kitten", "sitting"),
            (
                "acb83bc0dd0e671cd6a1b8e45f5dffb5c7c2ccef18d6211c6bb7a609591495c7".to_string(),
                "f532e53511f0fce7e9240a6c15417a3faddbb43b650c8e0869437bb1c39e1988".to_string()
            )
        );
        assert_eq!(
            digests("", ""),
            (
                "2c1c8c6ea379028af9a628c2818ba430d4e20395c64d9f4bd974f2c3313b99dd".to_string(),
                "52ce7216c4d73685c4923e876951c92c78b0e9f3b8e293d5a2bac32f7b965898".to_string()
            )
        );
        assert_eq!(
            digests("ABCABBA", "CBABAC"),
            (
                "661b4671075877de4f9f0269413a98e5c141554e0fea41e507b0537ff118fffe".to_string(),
                "b9433d5e91e5c5a693215eb03356036fed0b5f6d1ffad94aa92dfa7146c27d17".to_string()
            )
        );
        assert_eq!(
            digests("ab", "ba"),
            (
                "730b89b52d3f272adfbf3994fc34c7aeb3acb9b29783c951c5c0b2c762aa3621".to_string(),
                "ea29649be3f0251fb2b70ba4d2995dd398aefc67db968b99d9c6d2c8b77f8e0f".to_string()
            )
        );
    }

    #[test]
    fn every_pair_of_short_sequences_keeps_the_laws() {
        // Alphabet of 3, lengths 0 to 5: 364 sequences, 132,496 ordered pairs.
        let all = sequences(3, 5);
        assert_eq!(all.len(), 364);
        let (mut edits, mut diffs) = (0u64, 0u64);
        for a in &all {
            for b in &all {
                let (m, n) = (a.len() as u64, b.len() as u64);
                let edit = edit_script(a, b, ROOM).unwrap();
                let diff = diff_script(a, b, ROOM).unwrap();
                let distance = edit_distance(a, b, ROOM).unwrap();
                let common = common_length(a, b, ROOM).unwrap();
                // Laws 1 to 4.
                assert_eq!(edit.check(a, b), Ok(()));
                assert_eq!(diff.check(a, b), Ok(()));
                assert_eq!(edit.cost(), distance);
                assert_eq!(
                    (diff.kind(), diff.substituted(), diff.kept()),
                    (Kind::Diff, 0, common)
                );
                assert_eq!(diff.cost(), m + n - 2 * common);
                assert_eq!((edit.first_len(), edit.second_len()), (m, n));
                assert_eq!((diff.first_len(), diff.second_len()), (m, n));
                // Law 5.
                assert!(m.abs_diff(n) <= distance && distance <= m.max(n));
                assert!(distance <= diff.cost() && diff.cost() <= 2 * distance);
                assert_eq!(diff.cost() % 2, (m + n) % 2);
                assert!(common <= m.min(n));
                // Law 6.
                assert_eq!(distance == 0, a == b);
                if a == b {
                    let whole: &[(Step, u64)] = if m == 0 { &[] } else { &[(Step::Keep, m)] };
                    assert_eq!((edit.runs(), diff.runs()), (whole, whole));
                }
                // Law 7.
                assert_eq!(distance, edit_distance(b, a, ROOM).unwrap());
                assert_eq!(common, common_length(b, a, ROOM).unwrap());
                // Law 11.
                assert_eq!(Script::read(&edit.text()).unwrap(), edit);
                assert_eq!(Script::new(Kind::Diff, diff.runs()).unwrap(), diff);
                edits += distance;
                diffs += diff.cost();
            }
        }
        // The sums a reference written apart gives for these 132,496 pairs.
        assert_eq!((edits, diffs), (399_384, 568_026));
    }

    #[test]
    fn the_common_length_is_the_computed_one_over_two_letters() {
        // Alphabet of 2, lengths 0 to 6: 127 sequences, 16,129 pairs.
        let all = sequences(2, 6);
        assert_eq!(all.len(), 127);
        let mut sum = 0u64;
        for a in &all {
            for b in &all {
                sum += common_length(a, b, ROOM).unwrap();
            }
        }
        assert_eq!(sum, 51_144);
    }

    #[test]
    fn three_sequences_keep_the_triangle() {
        // Alphabet of 2, lengths 0 to 4: 31 sequences, 29,791 triples.
        let all = sequences(2, 4);
        let table = |cost: &dyn Fn(&[u8], &[u8]) -> u64| -> Vec<Vec<u64>> {
            all.iter()
                .map(|a| all.iter().map(|b| cost(a, b)).collect())
                .collect()
        };
        let edit = table(&|a, b| edit_distance(a, b, ROOM).unwrap());
        let diff = table(&|a, b| diff_script(a, b, ROOM).unwrap().cost());
        for a in 0..all.len() {
            for b in 0..all.len() {
                for c in 0..all.len() {
                    assert!(edit[a][c] <= edit[a][b] + edit[b][c]);
                    assert!(diff[a][c] <= diff[a][b] + diff[b][c]);
                }
            }
        }
    }

    #[test]
    fn the_error_rate_is_the_distance_over_the_reference() {
        let rate = |r: &str, h: &str| error_rate(&chars(r), &chars(h), ROOM);
        assert_eq!(rate("a", "bcd").unwrap(), Rational::new(3, 1).unwrap());
        assert_eq!(rate("abc", "").unwrap(), Rational::new(1, 1).unwrap());
        assert_eq!(rate("abc", "abc").unwrap(), Rational::new(0, 1).unwrap());
        assert_eq!(
            rate("kitten", "sitting").unwrap(),
            Rational::new(1, 2).unwrap()
        );
        for (first, second, ..) in VECTORS {
            let (r, h) = (chars(first), chars(second));
            if r.is_empty() {
                continue;
            }
            let distance = edit_distance(&r, &h, ROOM).unwrap();
            assert_eq!(
                error_rate(&r, &h, ROOM).unwrap(),
                Rational::new(i128::from(distance), r.len() as i128).unwrap()
            );
        }
        let reason = outside(error_rate::<&str>(&[], &["a"], 10), OP);
        assert!(reason.contains("the reference is empty"), "{reason}");
        // The stated product is read before the reference.
        let reason = outside(error_rate::<&str>(&[], &["a"], 1), OP);
        assert!(reason.contains("2 cells"), "{reason}");
    }

    #[test]
    fn a_table_past_the_stated_product_is_refused_before_any_work() {
        // One token against one token is four cells.
        assert_eq!(edit_distance(&["a"], &["b"], 4).unwrap(), 1);
        assert_eq!(common_length(&["a"], &["b"], 4).unwrap(), 0);
        assert_eq!(
            error_rate(&["a"], &["b"], 4).unwrap(),
            Rational::new(1, 1).unwrap()
        );
        assert_eq!(edit_script(&["a"], &["b"], 4).unwrap().cost(), 1);
        assert_eq!(diff_script(&["a"], &["b"], 4).unwrap().cost(), 2);
        for cells in [0, 3] {
            let reason = outside(edit_distance(&["a"], &["b"], cells), OP);
            assert!(reason.contains("4 cells") && reason.contains(&format!("limit is {cells}")));
            outside(common_length(&["a"], &["b"], cells), OP);
            outside(error_rate(&["a"], &["b"], cells), OP);
            outside(edit_script(&["a"], &["b"], cells), OP);
            outside(diff_script(&["a"], &["b"], cells), OP);
        }
        // Two empty sequences are one cell.
        outside(common_length::<&str>(&[], &[], 0), OP);
        outside(edit_script::<&str>(&[], &[], 0), OP);
        assert_eq!(common_length::<&str>(&[], &[], 1).unwrap(), 0);
        assert_eq!(edit_script::<&str>(&[], &[], 1).unwrap().runs(), []);
        assert_eq!(
            diff_script::<&str>(&[], &[], 1).unwrap().text(),
            "alignment\nkind diff\n"
        );
    }

    #[test]
    fn a_script_past_the_ceiling_is_refused_whatever_the_caller_states() {
        // 8,193 x 8,193 = 67,125,249 cells, past 67,108,864: refused before any table is made.
        let long = vec![0u8; 8_192];
        for script in [
            edit_script(&long, &long, ROOM),
            diff_script(&long, &long, ROOM),
        ] {
            let reason = outside(script, OP);
            assert!(reason.contains("67125249 cells") && reason.contains("limit is 67108864"));
        }
        // A smaller stated product still binds.
        outside(edit_script(&long, &long, 1_000), OP);
        // A table at a quarter of the ceiling is made (4,096 x 4,097 cells).
        let (a, b) = (vec![1u8; 4_095], vec![1u8; 4_096]);
        let script = diff_script(&a, &b, ROOM).unwrap();
        // Walking back, a kept token comes before an insertion, so the insertion is the first step.
        assert_eq!(script.runs(), [(Step::Insert, 1), (Step::Keep, 4_095)]);
    }

    #[test]
    fn a_product_past_128_bits_is_refused_and_never_wraps() {
        // A token of no size: a slice of usize::MAX of them takes no memory.
        let most = [(); usize::MAX];
        let most = &most[..];
        let reason = outside(edit_distance(most, most, ROOM), OP);
        if usize::BITS == 64 {
            assert!(reason.contains("more than 2^128 - 1 cells"), "{reason}");
        }
        outside(common_length(most, most, ROOM), OP);
        outside(error_rate(most, most, ROOM), OP);
        outside(edit_script(most, most, ROOM), OP);
        outside(diff_script(most, most, ROOM), OP);
        // One such sequence against an empty one: 2^64 cells, one past the largest product.
        outside(edit_distance(most, &[], ROOM), OP);
        outside(diff_script(&[], most, ROOM), OP);
        // check compares the lengths in 128 bits.
        let script = Script::new(Kind::Edit, &[(Step::Delete, u64::MAX)]).unwrap();
        outside(script.check(most, most), OP_SCRIPT);
        outside(script.check::<()>(&[], &[]), OP_SCRIPT);
    }

    #[test]
    fn a_script_is_made_from_runs_joined_and_counted() {
        let script = Script::new(
            Kind::Edit,
            &[
                (Step::Keep, 2),
                (Step::Keep, 3),
                (Step::Substitute, 1),
                (Step::Delete, 4),
                (Step::Insert, 6),
            ],
        )
        .unwrap();
        assert_eq!(
            script.runs(),
            [
                (Step::Keep, 5),
                (Step::Substitute, 1),
                (Step::Delete, 4),
                (Step::Insert, 6)
            ]
        );
        assert_eq!(
            (
                script.kept(),
                script.substituted(),
                script.deleted(),
                script.inserted()
            ),
            (5, 1, 4, 6)
        );
        assert_eq!(
            (script.cost(), script.first_len(), script.second_len()),
            (11, 10, 12)
        );
        assert_eq!(script.kind(), Kind::Edit);
        assert_eq!(Script::new(Kind::Edit, script.runs()).unwrap(), script);
        // The same runs under another kind are another script.
        let runs = [(Step::Keep, 1), (Step::Delete, 1)];
        assert_ne!(
            Script::new(Kind::Edit, &runs).unwrap(),
            Script::new(Kind::Diff, &runs).unwrap()
        );
        let reason = outside(
            Script::new(Kind::Edit, &[(Step::Keep, 1), (Step::Keep, 0)]),
            OP_SCRIPT,
        );
        assert!(reason.contains("run 2 has the count 0"), "{reason}");
        let reason = outside(Script::new(Kind::Diff, &[(Step::Substitute, 1)]), OP_SCRIPT);
        assert!(reason.contains("run 1 is a substitution"), "{reason}");
    }

    #[test]
    fn a_script_past_the_largest_count_is_refused_as_overflow() {
        let top = u64::MAX;
        let overflow = Err(Error::Overflow {
            operation: OP_LENGTHS,
        });
        // The first length, a joined run, the cost, the second length.
        assert_eq!(
            Script::new(Kind::Edit, &[(Step::Delete, top), (Step::Keep, 1)]),
            overflow
        );
        assert_eq!(
            Script::new(Kind::Edit, &[(Step::Insert, top), (Step::Insert, 1)]),
            overflow
        );
        assert_eq!(
            Script::new(Kind::Edit, &[(Step::Delete, top), (Step::Insert, 1)]),
            overflow
        );
        assert_eq!(
            Script::new(Kind::Diff, &[(Step::Keep, top), (Step::Insert, 1)]),
            overflow
        );
        assert_eq!(
            Script::new(
                Kind::Edit,
                &[(Step::Keep, top), (Step::Delete, 1), (Step::Keep, top)]
            ),
            overflow
        );
        // The largest run alone is a script.
        for step in [Step::Keep, Step::Substitute, Step::Delete, Step::Insert] {
            let script = Script::new(Kind::Edit, &[(step, top)]).unwrap();
            assert_eq!(script.cost(), if step == Step::Keep { 0 } else { top });
            assert_eq!(Script::read(&script.text()).unwrap(), script);
        }
        let script = Script::new(Kind::Edit, &[(Step::Insert, top)]).unwrap();
        assert_eq!(
            (script.cost(), script.first_len(), script.second_len()),
            (top, 0, top)
        );
        assert_eq!(
            script.text(),
            "alignment\nkind edit\ninsert 18446744073709551615\n"
        );
    }

    #[test]
    fn only_the_canonical_text_is_read() {
        let text = "alignment\nkind edit\nsubstitute 1\nkeep 3\ndelete 2\ninsert 1\n";
        let script = Script::read(text).unwrap();
        assert_eq!(script.text(), text);
        assert_eq!(
            (script.kind(), script.cost(), script.kept()),
            (Kind::Edit, 4, 3)
        );
        assert_eq!(Script::read("alignment\nkind diff\n").unwrap().runs(), []);
        // Each refusal names its line.
        for (text, lines) in [
            ("alignment\nkind edit\nkeep 03\n", vec![3]),
            ("alignment\nkind diff\nsubstitute 1\n", vec![3]),
            ("alignment\nkind edit\nkeep 1\nkeep 1\n", vec![4]),
            (
                "alignment\nkind edit\ninsert 18446744073709551616\n",
                vec![3],
            ),
            ("alignment\nkind edit\nkeep 0\n", vec![3]),
            ("alignment\nkind edit\nkeep +1\n", vec![3]),
            ("alignment\nkind edit\nkeep -1\n", vec![3]),
            ("alignment\nkind edit\nkeep 1 \n", vec![3]),
            ("alignment\nkind edit\nkeep  1\n", vec![3]),
            ("alignment\nkind edit\n keep 1\n", vec![3]),
            ("alignment\nkind edit\nkeep\n", vec![3]),
            ("alignment\nkind edit\nmerge 1\n", vec![3]),
            ("alignment\nkind edit\nKeep 1\n", vec![3]),
            ("alignment\nkind edit\nkeep 1\n\n", vec![4]),
            ("alignment\nkind edit\n\nkeep 1\n", vec![3]),
            ("alignment\nkind edit\nkeep 1\r\n", vec![3]),
            ("alignment\r\nkind edit\r\n", vec![1, 2]),
            ("alignment\nkind edit\nkeep 1", vec![3]),
            ("alignment\nkind edit", vec![2]),
            ("alignment\nkind merge\nkeep 1\n", vec![2]),
            ("alignment\nkind edit \n", vec![2]),
            ("alignment\n", vec![2]),
            ("Alignment\nkind edit\n", vec![1]),
            ("pieces\nkind edit\nkeep 0\ninsert x\n", vec![1, 3, 4]),
            ("", vec![1, 1, 2]),
            ("\n", vec![1, 2]),
            // A length or the cost past 64 bits is named where the total first passes.
            (
                "alignment\nkind edit\ndelete 18446744073709551615\nkeep 1\ninsert 5\n",
                vec![4],
            ),
            (
                "alignment\nkind edit\ninsert 18446744073709551615\nkeep 1\n",
                vec![4],
            ),
            (
                "alignment\nkind edit\ndelete 18446744073709551615\ninsert 1\n",
                vec![4],
            ),
        ] {
            assert_eq!(grammar_lines(text), lines, "{text:?}");
        }
        // A kind edit text relabelled kind diff is refused where it substitutes.
        let edit = edit_script(&chars("kitten"), &chars("sitting"), ROOM).unwrap();
        let relabelled = edit.text().replace("kind edit", "kind diff");
        assert_eq!(grammar_lines(&relabelled), [3, 5]);
    }

    #[test]
    fn a_forged_script_is_refused_and_a_true_one_passes() {
        let (first, second) = (["a", "b", "c"], ["a", "x", "c", "d"]);
        let script = |runs: &[(Step, u64)]| Script::new(Kind::Edit, runs).unwrap();
        // The control: true scripts, the least and one that is not.
        assert_eq!(
            edit_script(&first, &second, ROOM)
                .unwrap()
                .check(&first, &second),
            Ok(())
        );
        assert_eq!(
            script(&[(Step::Delete, 3), (Step::Insert, 4)]).check(&first, &second),
            Ok(())
        );
        // A kept token over two unequal tokens: step 2, at 1 and 1.
        let reason = outside(
            script(&[(Step::Keep, 3), (Step::Insert, 1)]).check(&first, &second),
            OP_SCRIPT,
        );
        assert!(reason.contains("step 2 is `keep` over two unequal tokens, at 1 of the first sequence and 1 of the second"), "{reason}");
        // A substitution over two equal tokens: step 1.
        let reason = outside(
            script(&[(Step::Substitute, 3), (Step::Insert, 1)]).check(&first, &second),
            OP_SCRIPT,
        );
        assert!(
            reason.contains("step 1 is `substitute` over two equal tokens, at 0"),
            "{reason}"
        );
        // A step after a deletion and an insertion is numbered and placed past them.
        let reason = outside(
            script(&[(Step::Delete, 1), (Step::Insert, 2), (Step::Keep, 2)]).check(&first, &second),
            OP_SCRIPT,
        );
        assert!(reason.contains("step 4 is `keep` over two unequal tokens, at 1 of the first sequence and 2 of the second"), "{reason}");
        // A count raised by one, and a deletion exchanged for an insertion: the lengths are wrong.
        for runs in [
            [
                (Step::Keep, 1),
                (Step::Substitute, 1),
                (Step::Keep, 2),
                (Step::Insert, 1),
            ],
            [
                (Step::Keep, 1),
                (Step::Substitute, 1),
                (Step::Keep, 1),
                (Step::Delete, 1),
            ],
        ] {
            let reason = outside(script(&runs).check(&first, &second), OP_SCRIPT);
            assert!(reason.contains("the sequences have 3 and 4"), "{reason}");
        }
        // The three smallest: one step, and one step too many.
        outside(script(&[(Step::Keep, 1)]).check(&["a"], &["b"]), OP_SCRIPT);
        outside(
            script(&[(Step::Substitute, 1)]).check(&["a"], &["a"]),
            OP_SCRIPT,
        );
        outside(script(&[(Step::Keep, 2)]).check(&["a"], &["a"]), OP_SCRIPT);
        // The empty script is the script of two empty sequences only.
        assert_eq!(script(&[]).check::<&str>(&[], &[]), Ok(()));
        outside(script(&[]).check(&["a"], &[]), OP_SCRIPT);
    }

    #[test]
    fn the_rows_run_along_the_shorter_sequence_and_give_the_same_values() {
        let (long, short) = (
            chars("the quick brown fox jumps over the lazy dog"),
            chars("quack"),
        );
        let distance = edit_distance(&long, &short, ROOM).unwrap();
        assert_eq!(distance, edit_distance(&short, &long, ROOM).unwrap());
        assert_eq!(distance, edit_script(&long, &short, ROOM).unwrap().cost());
        assert_eq!(distance, edit_script(&short, &long, ROOM).unwrap().cost());
        let common = common_length(&long, &short, ROOM).unwrap();
        assert_eq!(common, diff_script(&short, &long, ROOM).unwrap().kept());
        assert_eq!(common, common_length(&short, &long, ROOM).unwrap());
        // Exchanging the sequences exchanges deletions and insertions.
        let (there, back) = (
            diff_script(&long, &short, ROOM).unwrap(),
            diff_script(&short, &long, ROOM).unwrap(),
        );
        assert_eq!(
            (there.deleted(), there.inserted()),
            (back.inserted(), back.deleted())
        );
    }

    #[test]
    fn the_names_are_the_words_of_the_text() {
        let steps = [Step::Keep, Step::Substitute, Step::Delete, Step::Insert];
        assert_eq!(
            steps.map(Step::name),
            ["keep", "substitute", "delete", "insert"]
        );
        for step in steps {
            assert_eq!(Step::named(step.name()), Some(step));
        }
        assert_eq!(Step::named("merge"), None);
        assert_eq!([Kind::Edit.name(), Kind::Diff.name()], ["edit", "diff"]);
        assert_eq!(MAX_CELLS, 67_108_864);
        // A script's table holds one step a cell, and a step is one byte.
        assert_eq!(std::mem::size_of::<Step>(), 1);
    }

    /// Algorithm X of Wagner & Fischer 1974 (pp. 171–172), as printed: the whole table `D`,
    /// under the cost `change` of a change and 1 for a deletion or an insertion.
    fn algorithm_x(a: &[u8], b: &[u8], change: impl Fn(u8, u8) -> u64) -> Vec<Vec<u64>> {
        let mut d = vec![vec![0u64; b.len() + 1]; a.len() + 1];
        for i in 1..=a.len() {
            d[i][0] = d[i - 1][0] + 1;
        }
        for j in 1..=b.len() {
            d[0][j] = d[0][j - 1] + 1;
        }
        for i in 1..=a.len() {
            for j in 1..=b.len() {
                let m1 = d[i - 1][j - 1] + change(a[i - 1], b[j - 1]);
                let m2 = d[i - 1][j] + 1;
                let m3 = d[i][j - 1] + 1;
                d[i][j] = m1.min(m2).min(m3);
            }
        }
        d
    }

    /// A script's runs.
    type Runs = Vec<(Step, u64)>;

    /// Algorithm Y (p. 172), as printed, and read forward as a script: from `(|A|, |B|)` a
    /// deletion where its test holds, else an insertion where its test holds, else the pair
    /// `(i, j)` is printed, kept or changed; where `i` or `j` reaches 0 the rest of the other
    /// sequence is touched by no line. Gives the script's runs and the pairs printed.
    fn algorithm_y(a: &[u8], b: &[u8], d: &[Vec<u64>]) -> (Runs, Vec<(usize, usize)>) {
        let (mut i, mut j) = (a.len(), b.len());
        let (mut back, mut pairs) = (Vec::new(), Vec::new());
        while i != 0 && j != 0 {
            if d[i][j] == d[i - 1][j] + 1 {
                back.push(Step::Delete);
                i -= 1;
            } else if d[i][j] == d[i][j - 1] + 1 {
                back.push(Step::Insert);
                j -= 1;
            } else {
                pairs.push((i, j));
                back.push(if a[i - 1] == b[j - 1] {
                    Step::Keep
                } else {
                    Step::Substitute
                });
                (i, j) = (i - 1, j - 1);
            }
        }
        back.extend(std::iter::repeat_n(Step::Delete, i));
        back.extend(std::iter::repeat_n(Step::Insert, j));
        let mut runs: Vec<(Step, u64)> = Vec::new();
        for step in back.into_iter().rev() {
            match runs.last_mut() {
                Some((last, count)) if *last == step => *count += 1,
                _ => runs.push((step, 1)),
            }
        }
        pairs.reverse();
        (runs, pairs)
    }

    fn unit(x: u8, y: u8) -> u64 {
        u64::from(x != y)
    }

    #[test]
    fn wagner_and_fischer_page_169_a_trace_and_page_171_its_split() {
        // The trace of p. 169, from A = xyzwtwxzx to B = ywxzxyxw, with the lines (2, 1), (3, 4),
        // (4, 5) and (6, 8): its edit sequence (P1, p. 170) changes w at 4 to x, deletes the five
        // positions of A that no line touches and inserts the four of B. At a cost of 1 an edit
        // it costs 10, and the least is 6: the paper draws a trace, not a least one.
        let (a, b) = (b"xyzwtwxzx", b"ywxzxyxw");
        let (keep, change, delete, insert) =
            (Step::Keep, Step::Substitute, Step::Delete, Step::Insert);
        let trace = [(delete, 1), (keep, 1), (insert, 2), (keep, 1), (change, 1)]
            .into_iter()
            .chain([(delete, 1), (insert, 2), (keep, 1), (delete, 3)]);
        let trace = Script::new(Kind::Edit, &trace.collect::<Vec<_>>()).unwrap();
        assert_eq!(trace.check(a, b), Ok(()));
        assert_eq!(
            (
                trace.cost(),
                trace.substituted(),
                trace.deleted(),
                trace.inserted()
            ),
            (10, 1, 5, 4)
        );
        // Split after A(2) and B(3), as p. 171 draws it: A1 = xy, B1 = ywx and A2 = zwtwxzx,
        // B2 = zxyxw. cost(T) = cost(T1) + cost(T2).
        let first = Script::new(Kind::Edit, &[(delete, 1), (keep, 1), (insert, 2)]).unwrap();
        let second = [
            (keep, 1),
            (change, 1),
            (delete, 1),
            (insert, 2),
            (keep, 1),
            (delete, 3),
        ];
        let second = Script::new(Kind::Edit, &second).unwrap();
        assert_eq!(first.check(&a[..2], &b[..3]), Ok(()));
        assert_eq!(second.check(&a[2..], &b[3..]), Ok(()));
        assert_eq!((first.cost(), second.cost()), (3, 7));
        assert_eq!(first.cost() + second.cost(), trace.cost());
        // Algorithm X gives the least, 6, and the script given here reaches it.
        assert_eq!(algorithm_x(a, b, unit)[9][8], 6);
        let least = edit_script(a, b, ROOM).unwrap();
        assert_eq!((least.cost(), least.check(a, b)), (6, Ok(())));
        assert_eq!(edit_distance(a, b, ROOM), Ok(6));
    }

    #[test]
    fn wagner_and_fischer_algorithms_x_and_y_give_the_least_cost_and_another_least_script() {
        // Algorithm X is the distance. Algorithm Y's trace tries a deletion first, then an
        // insertion, and the crate's walk tries a kept token first: both reach the least cost,
        // and they part where a kept token and a deletion or an insertion tie. `a` against `aa`
        // is `keep 1, insert 1` by Algorithm Y and `insert 1, keep 1` here.
        let every = sequences(3, 4);
        let mut parted = 0;
        for a in &every {
            for b in &every {
                let d = algorithm_x(a, b, unit);
                assert_eq!(edit_distance(a, b, ROOM), Ok(d[a.len()][b.len()]));
                let (runs, pairs) = algorithm_y(a, b, &d);
                let paper = Script::new(Kind::Edit, &runs).unwrap();
                assert_eq!(paper.check(a, b), Ok(()), "{a:?} {b:?}");
                assert_eq!(paper.cost(), d[a.len()][b.len()]);
                assert_eq!(paper.kept() + paper.substituted(), pairs.len() as u64);
                let here = edit_script(a, b, ROOM).unwrap();
                assert_eq!(here.cost(), paper.cost());
                parted += usize::from(here != paper);
            }
        }
        assert_eq!(every.len() * every.len(), 14_641);
        assert!(parted > 0, "{parted}");
        let (a, aa) = (b"a", b"aa");
        let (runs, pairs) = algorithm_y(a, aa, &algorithm_x(a, aa, unit));
        assert_eq!(
            (runs, pairs),
            (vec![(Step::Keep, 1), (Step::Insert, 1)], vec![(1, 1)])
        );
        assert_eq!(
            written(&edit_script(a, aa, ROOM).unwrap()),
            "insert 1, keep 1"
        );
    }

    #[test]
    fn wagner_and_fischer_page_173_the_longest_common_subsequence_from_the_same_table() {
        // §5: an insertion or a deletion costs 1, and a change 0 where the two symbols are
        // equal and 2 where they are not. A least trace then costs |A| + |B| − 2ρ(A, B), and
        // Algorithm Y prints only equal pairs, a longest common subsequence. The diff script
        // is that table's least, and the common length is ρ.
        let two = |x: u8, y: u8| 2 * u64::from(x != y);
        let every = sequences(3, 4);
        for a in &every {
            for b in &every {
                let d = algorithm_x(a, b, two);
                let (m, n) = (a.len() as u64, b.len() as u64);
                let rho = common_length(a, b, ROOM).unwrap();
                assert_eq!(d[a.len()][b.len()], m + n - 2 * rho, "{a:?} {b:?}");
                assert_eq!(diff_script(a, b, ROOM).unwrap().cost(), d[a.len()][b.len()]);
                let (runs, pairs) = algorithm_y(a, b, &d);
                assert!(pairs.iter().all(|&(i, j)| a[i - 1] == b[j - 1]));
                assert_eq!(pairs.len() as u64, rho);
                assert!(runs.iter().all(|&(step, _)| step != Step::Substitute));
            }
        }
        let (a, b) = (b"xyzwtwxzx", b"ywxzxyxw");
        assert_eq!(common_length(a, b, ROOM), Ok(5));
        assert_eq!(algorithm_x(a, b, two)[9][8], 9 + 8 - 2 * 5);
    }
}
