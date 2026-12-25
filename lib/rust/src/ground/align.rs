//! `align`: two token sequences set side by side, by the script that turns one into the other, by
//! the runs of tokens they share and by the windows of tokens they share.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - ALIGN-EDIT the fewest substitutions, deletions and insertions between two token sequences, with the script: [`edit_distance`], [`edit_script`], [`error_rate`], [`Script`], [`Step`], [`Kind`], [`MAX_CELLS`], implemented
//! - ALIGN-DIFF the longest common subsequence's length and a shortest script of deletions and insertions only: [`common_length`], [`diff_script`], implemented
//! - ALIGN-COMMON-RUN every maximal shared run of at least a stated number of tokens between two sequences, with positions: [`common_runs`], [`SharedRuns`], [`MAX_RUNS`], implemented
//! - ALIGN-RESEMBLANCE the exact overlap of two sequences' sets of windows of a stated width, as counts and fractions: [`overlap`], [`Overlap`], [`MAX_WINDOWS`], implemented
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
//!
//! **Shared runs.** A shared run of a first sequence of `m` tokens and a second of `n` is a triple
//! `(i, j, l)`, `l >= 1`, with `first[i + k] == second[j + k]` for every `k < l`. It is maximal
//! when it cannot be extended: on the left `i == 0`, `j == 0` or `first[i - 1] != second[j - 1]`,
//! and on the right `i + l == m`, `j + l == n` or `first[i + l] != second[j + l]`. A run lies on
//! the diagonal `j - i`, and a maximal run is a maximal stretch of equal pairs along it, so
//! [`common_runs`] walks each of the `m + n - 1` diagonals once, with `m x n` comparisons and no
//! table: the definition applied along each diagonal, with no index. Two maximal runs on one
//! diagonal are apart and runs on two diagonals differ in `j - i`, so no two share both positions
//! and the order by `(i, j)` is strict. A position pair whose windows of `w` tokens are equal is a
//! stretch of `w` equal pairs on its diagonal, so it lies in exactly one maximal run, of `l >= w`
//! tokens, which holds `l - w + 1` such pairs: [`SharedRuns::window_pairs`] counts them.
//!
//! **Windows.** A window of width `w >= 1` is `w` neighbouring tokens; a sequence of `m` tokens has
//! `m - w + 1` of them, or none where `m < w`. [`overlap`] counts the different windows of each
//! sequence, the different windows found in both and the position pairs that hold equal windows,
//! by sorting each sequence's window positions by their windows and merging the two lists. Its
//! three ratios are the resemblance, the shared windows over the windows of either sequence, and
//! the containment of each in the other, the shared windows over its own; a ratio over no window
//! is refused. Nothing is sampled, hashed or estimated: the counts are exact.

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

/// Refuse a table of more than `limit` cells, before any work, as a refusal of `operation`.
fn admit(operation: &'static str, m: usize, n: usize, limit: u64) -> Result<(), Error> {
    match (m as u128 + 1).checked_mul(n as u128 + 1) {
        Some(product) if product <= u128::from(limit) => Ok(()),
        Some(product) => Err(refuse(
            operation,
            format!(
                "sequences of {m} and {n} tokens make a table of {product} {}, and the limit is \
                 {limit}",
                if product == 1 { "cell" } else { "cells" }
            ),
        )),
        None => Err(refuse(
            operation,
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
/// script read from it, do not depend on the way it was filled. Every run but one of deletions
/// takes a token of the second sequence and no two runs of deletions are neighbours, so a script
/// has at most `n` runs of the other steps and `n + 1` of deletions; the same holds of insertions
/// and the first sequence, so it has at most `2·min(m, n) + 1` runs, and room for that many is
/// reserved with the table and the two rows, before the first cell. Its memory is
/// `(m + 1)·(n + 1) + 16·(min(m, n) + 1) + 16·(2·min(m, n) + 1)` bytes.
fn least_script<T: Eq>(first: &[T], second: &[T], cells: u64, kind: Kind) -> Result<Script, Error> {
    let (m, n) = (first.len(), second.len());
    admit(OP, m, n, cells.min(MAX_CELLS))?;
    let width = n + 1;
    let size = (m + 1) * width;
    let reserved = |what: &str| refuse(OP, format!("{what} cannot be reserved"));
    let mut taken: Vec<Step> = Vec::new();
    taken
        .try_reserve_exact(size)
        .map_err(|_| reserved("a table of one byte a cell"))?;
    let shorter = m.min(n);
    let mut runs: Vec<(Step, u64)> = Vec::new();
    runs.try_reserve_exact(2 * shorter + 1)
        .map_err(|_| reserved("a script's runs"))?;
    let (mut previous, mut current) = two_rows(shorter)?;
    for (k, cell) in previous.iter_mut().enumerate() {
        *cell = k as u64;
    }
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
            // Within the room reserved: a script has at most `2·min(m, n) + 1` runs.
            _ => runs.push((step, 1)),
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
    admit(OP, first.len(), second.len(), cells)?;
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
    admit(OP, reference.len(), hypothesis.len(), cells)?;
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
    admit(OP, first.len(), second.len(), cells)?;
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

/// The most runs a [`SharedRuns`] holds, 1,048,576: 24 bytes a run, so 24 MiB.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::{common_runs, MAX_RUNS};
/// assert_eq!(MAX_RUNS, 1_048_576);
/// // `u64::MAX` for the caller's product sets no ceiling on the comparisons.
/// assert_eq!(common_runs(&["a"], &["a"], 1, u64::MAX)?.count(), 1);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub const MAX_RUNS: u64 = 1 << 20;

/// The most windows [`overlap`] reads in its two sequences together, 4,194,304: one position of a
/// word each, so 32 MiB on a 64-bit target and 16 MiB on a 32-bit one.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::{overlap, MAX_WINDOWS};
/// assert_eq!(MAX_WINDOWS, 4_194_304);
/// assert_eq!(overlap(&["a"], &["a"], 1, u64::MAX)?.shared(), 1);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub const MAX_WINDOWS: u64 = 1 << 22;

const OP_RUNS: &str = "shared runs";
const OP_RUN_END: &str = "a shared run's end";
const OP_WINDOW_PAIRS: &str = "shared runs' window pairs";
const OP_OVERLAP: &str = "an overlap";
const OP_COUNTS: &str = "an overlap's counts";

/// A checker's refusal. The checkers share it with each other and with nothing they check.
fn unproved(operation: &'static str, reason: String) -> Result<(), Error> {
    Err(Error::OutsideDomain { operation, reason })
}

/// A count as a text writes it: decimal, no sign and no leading zero.
fn whole(digits: &str) -> Option<u64> {
    digits
        .parse::<u64>()
        .ok()
        .filter(|count| count.to_string() == digits)
}

/// The count of a line that is `key`, one space and a count.
fn keyed(line: Option<&&str>, key: &str) -> Option<u64> {
    whole(line?.strip_prefix(key)?.strip_prefix(' ')?)
}

/// The reason a constructor gave, as a reader names it.
fn reason_of(error: Error) -> String {
    match error {
        Error::OutsideDomain { reason, .. } => reason,
        Error::Overflow { operation } => format!("{operation} passes 18446744073709551615"),
        other => format!("{other:?}"),
    }
}

/// Every maximal shared run of at least a least length between two token sequences (ALIGN-COMMON-RUN),
/// with the two lengths: one run a line, in order of its two positions.
///
/// A run is `(i, j, l)`: the tokens `first[i..i + l]` equal `second[j..j + l]` one by one, and
/// the run cannot be extended on either side. Its text is the line `shared-runs`, the lines
/// `least`, `first` and `second` with their counts, then one line a run, `run i j l`. It holds no
/// token: [`SharedRuns::check`] reads it against the two sequences.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::{common_runs, SharedRuns};
/// let (first, second): (Vec<char>, Vec<char>) = ("ABCABBA".chars().collect(), "CBABAC".chars().collect());
/// let runs = common_runs(&first, &second, 2, u64::MAX)?;
/// assert_eq!(runs.runs(), [(0, 2, 2), (3, 2, 2), (5, 1, 2), (5, 3, 2)]);
/// assert_eq!(
///     runs.text(),
///     "shared-runs\nleast 2\nfirst 7\nsecond 6\nrun 0 2 2\nrun 3 2 2\nrun 5 1 2\nrun 5 3 2\n"
/// );
/// assert_eq!(runs.check(&first, &second), Ok(()));
/// assert_eq!(SharedRuns::read(&runs.text())?, runs);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct SharedRuns {
    least: u64,
    first_len: u64,
    second_len: u64,
    runs: Vec<(u64, u64, u64)>,
}

impl SharedRuns {
    /// Shared runs from their parts, held to the one canonical form; no sequence is read.
    ///
    /// Refused with `OutsideDomain`: a least length of 0; more than [`MAX_RUNS`] runs; a run
    /// shorter than the least length; a run that ends past its sequence; runs that are not
    /// strictly increasing by their two positions. Refused with `Overflow`: a run's end past
    /// `u64::MAX`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::SharedRuns;
    /// let runs = SharedRuns::new(1, 3, 3, &[(0, 1, 2), (2, 0, 1)])?;
    /// assert_eq!((runs.count(), runs.longest()), (2, 2));
    /// assert!(SharedRuns::new(2, 3, 3, &[(0, 0, 1)]).is_err());
    /// assert!(SharedRuns::new(1, 3, 3, &[(1, 0, 1), (0, 1, 1)]).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(
        least: u64,
        first_len: u64,
        second_len: u64,
        runs: &[(u64, u64, u64)],
    ) -> Result<Self, Error> {
        Self::form(least, first_len, second_len, runs).map_err(|(_, error)| error)?;
        let mut held: Vec<(u64, u64, u64)> = Vec::new();
        held.try_reserve_exact(runs.len()).map_err(|_| {
            refuse(
                OP_RUNS,
                format!("{} bytes for the runs cannot be reserved", 24 * runs.len()),
            )
        })?;
        held.extend_from_slice(runs);
        Ok(Self {
            least,
            first_len,
            second_len,
            runs: held,
        })
    }

    /// The first refusal of the canonical form, with the line of the text it falls on.
    fn form(
        least: u64,
        first_len: u64,
        second_len: u64,
        runs: &[(u64, u64, u64)],
    ) -> Result<(), (usize, Error)> {
        if least == 0 {
            let reason = "the least length is 0, and a shared run has at least 1 token";
            return Err((2, refuse(OP_RUNS, reason)));
        }
        if runs.len() as u64 > MAX_RUNS {
            let reason = format!(
                "{} runs are more than {MAX_RUNS}, the most a value holds",
                runs.len()
            );
            return Err((MAX_RUNS as usize + 5, refuse(OP_RUNS, reason)));
        }
        let mut before: Option<(u64, u64)> = None;
        for (at, &(i, j, l)) in runs.iter().enumerate() {
            let (number, line) = (at + 1, at + 5);
            if l < least {
                let reason = format!(
                    "run {number} has a length of {l}, less than the least length, {least}"
                );
                return Err((line, refuse(OP_RUNS, reason)));
            }
            let end = |start: u64| {
                start.checked_add(l).ok_or((
                    line,
                    Error::Overflow {
                        operation: OP_RUN_END,
                    },
                ))
            };
            let (first_end, second_end) = (end(i)?, end(j)?);
            if first_end > first_len || second_end > second_len {
                let reason = format!(
                    "run {number} ends at {first_end} of the first sequence and {second_end} of \
                     the second, past the lengths of the sequences, {first_len} and {second_len}"
                );
                return Err((line, refuse(OP_RUNS, reason)));
            }
            if before.is_some_and(|earlier| earlier >= (i, j)) {
                let reason = format!(
                    "run {number} does not come after run {at} in the order of the two positions"
                );
                return Err((line, refuse(OP_RUNS, reason)));
            }
            before = Some((i, j));
        }
        Ok(())
    }

    /// The least length of a run listed.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::common_runs;
    /// assert_eq!(common_runs(&["a"], &["a"], 3, 4)?.least(), 3);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn least(&self) -> u64 {
        self.least
    }

    /// The length of the first sequence.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::common_runs;
    /// assert_eq!(common_runs(&["a", "b"], &["b"], 1, 6)?.first_len(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn first_len(&self) -> u64 {
        self.first_len
    }

    /// The length of the second sequence.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::common_runs;
    /// assert_eq!(common_runs(&["a", "b"], &["b"], 1, 6)?.second_len(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn second_len(&self) -> u64 {
        self.second_len
    }

    /// The runs, each `(i, j, l)`, strictly increasing by `(i, j)`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::common_runs;
    /// assert_eq!(common_runs(&["a", "b"], &["b", "a"], 1, 9)?.runs(), [(0, 1, 1), (1, 0, 1)]);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn runs(&self) -> &[(u64, u64, u64)] {
        &self.runs
    }

    /// The number of runs.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::common_runs;
    /// assert_eq!(common_runs(&["a", "a"], &["a"], 1, 6)?.count(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn count(&self) -> u64 {
        self.runs.len() as u64
    }

    /// The greatest length of a run, 0 where there is none.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::common_runs;
    /// let words = ["the", "cat", "sat"];
    /// assert_eq!(common_runs(&words, &words, 1, 16)?.longest(), 3);
    /// assert_eq!(common_runs(&words, &["dog"], 1, 8)?.longest(), 0);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn longest(&self) -> u64 {
        self.runs.iter().map(|&(_, _, l)| l).max().unwrap_or(0)
    }

    /// The sum of `l - width + 1` over the runs of at least `width` tokens: for `width` at least
    /// the least length, the number of position pairs at which the two sequences hold the same
    /// window of `width` tokens.
    ///
    /// Refused with `OutsideDomain`: a width of 0, or less than the least length (the runs left
    /// out would count). Refused with `Overflow`: a sum past `u64::MAX`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::common_runs;
    /// let (first, second): (Vec<char>, Vec<char>) = ("ABCABBA".chars().collect(), "CBABAC".chars().collect());
    /// let runs = common_runs(&first, &second, 1, u64::MAX)?;
    /// assert_eq!((runs.window_pairs(1)?, runs.window_pairs(2)?, runs.window_pairs(3)?), (14, 4, 0));
    /// assert!(common_runs(&first, &second, 2, u64::MAX)?.window_pairs(1).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn window_pairs(&self, width: u64) -> Result<u64, Error> {
        if width == 0 {
            return Err(refuse(
                OP_RUNS,
                "a window has at least 1 token, and the width is 0",
            ));
        }
        if width < self.least {
            return Err(refuse(
                OP_RUNS,
                format!(
                    "the runs are those of a length of at least {}, so they do not count the \
                     windows of width {width}",
                    self.least
                ),
            ));
        }
        self.runs
            .iter()
            .filter(|&&(_, _, l)| l >= width)
            .try_fold(0u64, |sum, &(_, _, l)| sum.checked_add(l - (width - 1)))
            .ok_or(Error::Overflow {
                operation: OP_WINDOW_PAIRS,
            })
    }

    /// Its text, in the one canonical form.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::common_runs;
    /// assert_eq!(
    ///     common_runs::<&str>(&[], &[], 1, 1)?.text(),
    ///     "shared-runs\nleast 1\nfirst 0\nsecond 0\n"
    /// );
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn text(&self) -> String {
        let mut out = format!(
            "shared-runs\nleast {}\nfirst {}\nsecond {}\n",
            self.least, self.first_len, self.second_len
        );
        for (i, j, l) in &self.runs {
            out += &format!("run {i} {j} {l}\n");
        }
        out
    }

    /// Its bytes: its text, UTF-8.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::SharedRuns;
    /// assert_eq!(SharedRuns::new(1, 0, 0, &[])?.bytes().len(), 37);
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
    /// use fastwsp::ground::align::SharedRuns;
    /// assert_eq!(
    ///     SharedRuns::new(1, 0, 0, &[])?.digest(),
    ///     "9dcfdb75964d9f2f85a9f5388b130d809b5fe6f466c0cef0d04aab21438e3feb"
    /// );
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// Read shared runs from their text. Only the canonical text is accepted: any other is refused
    /// whole with `GrammarError`, every wrong line named by its number from 1.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::SharedRuns;
    /// let text = "shared-runs\nleast 4\nfirst 7\nsecond 6\nrun 2 1 4\n";
    /// assert_eq!(SharedRuns::read(text)?.runs(), [(2, 1, 4)]);
    /// assert!(SharedRuns::read("shared-runs\nleast 0\nfirst 1\nsecond 1\n").is_err());
    /// assert!(SharedRuns::read("shared-runs\nleast 1\nfirst 01\nsecond 1\n").is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(text: &str) -> Result<Self, Error> {
        let mut lines: Vec<&str> = text.split('\n').collect();
        let ended = lines.len() > 1 && lines.last() == Some(&"");
        if ended {
            lines.pop();
        }
        let mut errors: Vec<(usize, String)> = Vec::new();
        if lines.first() != Some(&"shared-runs") {
            errors.push((1, "the first line is `shared-runs`".into()));
        }
        let mut header = [0u64; 3];
        for (at, key) in ["least", "first", "second"].into_iter().enumerate() {
            match keyed(lines.get(at + 1), key) {
                Some(count) => header[at] = count,
                None => errors.push((
                    at + 2,
                    format!(
                        "line {} is `{key}`, one space and a count from 0 to \
                         18446744073709551615, with no sign and no leading zero",
                        at + 2
                    ),
                )),
            }
        }
        let mut runs: Vec<(u64, u64, u64)> = Vec::new();
        for (at, line) in lines.iter().enumerate().skip(4) {
            let parts: Option<Vec<u64>> = line
                .strip_prefix("run ")
                .and_then(|rest| rest.split(' ').map(whole).collect());
            match parts.as_deref() {
                Some(&[i, j, l]) if runs.len() as u64 <= MAX_RUNS => runs.push((i, j, l)),
                Some(&[_, _, _]) => {}
                _ => errors.push((
                    at + 1,
                    "a line is `run`, then the two positions and the length, each a count with \
                     no sign and no leading zero, one space between"
                        .into(),
                )),
            }
        }
        if !ended {
            errors.push((lines.len(), "every line ends with a line feed".into()));
        }
        if !errors.is_empty() {
            errors.sort();
            return Err(Error::GrammarError { errors });
        }
        let [least, first_len, second_len] = header;
        let not_canonical = |line: usize, reason: String| Error::GrammarError {
            errors: vec![(
                line,
                format!("the text is not the canonical text of shared runs: {reason}"),
            )],
        };
        Self::form(least, first_len, second_len, &runs)
            .map_err(|(line, error)| not_canonical(line, reason_of(error)))?;
        let value = Self {
            least,
            first_len,
            second_len,
            runs,
        };
        // The last step: what was read is written again and compared with the text, byte for byte.
        if value.text() != text {
            return Err(not_canonical(
                lines.len(),
                "it is not written as it reads".into(),
            ));
        }
        Ok(value)
    }

    /// Check the runs against two sequences, by comparison and with no table: `Ok(())` where every
    /// run listed is a shared run of the two that cannot be extended on either side.
    ///
    /// It proves each run listed, not that none is missing. Its work is the sum of the runs'
    /// lengths and two comparisons a run, all read from the value before a token is: for the
    /// value [`common_runs`] gives, at most one comparison for each equal pair of tokens.
    /// Refused with `OutsideDomain`: a length that is not the sequence's (tested first), then,
    /// run by run, an unequal pair inside the run, a run that can be extended on the left, a run
    /// that can be extended on the right, the reason naming the run by its number from 1 and its
    /// two positions.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::SharedRuns;
    /// let (first, second) = (["a", "b"], ["a", "b"]);
    /// assert_eq!(SharedRuns::new(1, 2, 2, &[(0, 0, 2)])?.check(&first, &second), Ok(()));
    /// // Taking a true run out passes: the check proves what is listed.
    /// assert_eq!(SharedRuns::new(1, 2, 2, &[])?.check(&first, &second), Ok(()));
    /// // A run that can be extended on the right is refused.
    /// assert!(SharedRuns::new(1, 2, 2, &[(0, 0, 1)])?.check(&first, &second).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn check<T: Eq>(&self, first: &[T], second: &[T]) -> Result<(), Error> {
        let refused = |reason: String| unproved(OP_RUNS, reason);
        let (m, n) = (first.len() as u128, second.len() as u128);
        if (m, n) != (u128::from(self.first_len), u128::from(self.second_len)) {
            return refused(format!(
                "the runs are of sequences of {} and {} tokens, and the sequences have {m} and {n}",
                self.first_len, self.second_len
            ));
        }
        for (at, &(i, j, l)) in self.runs.iter().enumerate() {
            // The lengths are the sequences', and every run ends inside them: no index is lost.
            let (i, j, l, number) = (i as usize, j as usize, l as usize, at + 1);
            let place =
                || format!("run {number}, at {i} of the first sequence and {j} of the second,");
            if let Some(k) = (0..l).find(|&k| first[i + k] != second[j + k]) {
                return refused(format!(
                    "{} holds two unequal tokens, at {} and {}",
                    place(),
                    i + k,
                    j + k
                ));
            }
            if i > 0 && j > 0 && first[i - 1] == second[j - 1] {
                return refused(format!("{} can be extended on the left", place()));
            }
            if i + l < first.len() && j + l < second.len() && first[i + l] == second[j + l] {
                return refused(format!("{} can be extended on the right", place()));
            }
        }
        Ok(())
    }
}

/// Each maximal stretch of equal pairs along every diagonal of two sequences, of at least `least`
/// pairs, given to `found` as `(i, j, l)` until it answers `false`: `m x n` comparisons.
fn diagonals<T: Eq>(
    first: &[T],
    second: &[T],
    least: u64,
    mut found: impl FnMut((u64, u64, u64)) -> bool,
) {
    let (m, n) = (first.len(), second.len());
    let starts = (0..m).map(|i| (i, 0)).chain((1..n).map(|j| (0, j)));
    for (mut i, mut j) in starts {
        let mut length = 0usize;
        loop {
            let equal = i < m && j < n && first[i] == second[j];
            if equal {
                length += 1;
            } else {
                let run = ((i - length) as u64, (j - length) as u64, length as u64);
                if length > 0 && run.2 >= least && !found(run) {
                    return;
                }
                length = 0;
                if i >= m || j >= n {
                    break;
                }
            }
            (i, j) = (i + 1, j + 1);
        }
    }
}

/// Every maximal shared run of at least `least` tokens between `first` and `second`
/// (ALIGN-COMMON-RUN), in order of the two positions, by walking each diagonal once.
///
/// Two passes along the diagonals: the first counts the runs, the second lists them, so nothing
/// is reserved before their number is known, then they are put in order in place. Memory: 24
/// bytes a run. Tokens are compared whole, by their own equality, and never hashed.
///
/// Refused with `OutsideDomain`: a least length of 0 (tested first); then, before any work,
/// `(m + 1) x (n + 1)` more than `cells`; more than [`MAX_RUNS`] runs, with no partial value (a
/// greater least length gives fewer); a list of runs that cannot be reserved.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::common_runs;
/// let first: Vec<&str> = "a b c d e f g".split(' ').collect();
/// let second: Vec<&str> = "x c d e f y".split(' ').collect();
/// // One shared run of four words, at 2 of the first and 1 of the second.
/// assert_eq!(common_runs(&first, &second, 4, u64::MAX)?.runs(), [(2, 1, 4)]);
/// assert_eq!(common_runs(&first, &second, 5, u64::MAX)?.count(), 0);
/// // One token against one token is four cells.
/// assert!(common_runs(&["a"], &["a"], 1, 4).is_ok());
/// assert!(common_runs(&["a"], &["a"], 1, 3).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn common_runs<T: Eq>(
    first: &[T],
    second: &[T],
    least: u64,
    cells: u64,
) -> Result<SharedRuns, Error> {
    if least == 0 {
        return Err(refuse(
            OP_RUNS,
            "the least length is 0, and a shared run has at least 1 token",
        ));
    }
    admit(OP_RUNS, first.len(), second.len(), cells)?;
    let mut count = 0u64;
    diagonals(first, second, least, |_| {
        count += 1;
        count <= MAX_RUNS
    });
    if count > MAX_RUNS {
        return Err(refuse(
            OP_RUNS,
            format!(
                "the sequences share more than {MAX_RUNS} runs of a length of at least {least}, \
                 the most a value holds; a greater least length gives fewer"
            ),
        ));
    }
    let mut runs: Vec<(u64, u64, u64)> = Vec::new();
    runs.try_reserve_exact(count as usize).map_err(|_| {
        refuse(
            OP_RUNS,
            format!("{} bytes for the runs cannot be reserved", 24 * count),
        )
    })?;
    diagonals(first, second, least, |run| {
        runs.push(run);
        true
    });
    // The keys (i, j) are distinct, so the order is the one canonical order, made in place.
    runs.sort_unstable();
    Ok(SharedRuns {
        least,
        first_len: first.len() as u64,
        second_len: second.len() as u64,
        runs,
    })
}

/// The exact overlap of two token sequences' sets of windows of one width (ALIGN-RESEMBLANCE):
/// the different windows of each, those in both and the position pairs that hold equal windows.
///
/// Its text is the line `overlap`, then the lines `width`, `first`, `second`, `first-distinct`,
/// `second-distinct`, `shared` and `pairs`, each with its count. The ratios are not stored:
/// [`Overlap::resemblance`], [`Overlap::first_contained`] and [`Overlap::second_contained`] count
/// them from the counts.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::{overlap, Overlap};
/// use fastwsp::ground::num::Rational;
/// let (first, second): (Vec<char>, Vec<char>) = ("ABCABBA".chars().collect(), "CBABAC".chars().collect());
/// let value = overlap(&first, &second, 2, u64::MAX)?;
/// assert_eq!(value, Overlap::new(2, 7, 6, 5, 4, 2, 4)?);
/// assert_eq!(value.resemblance()?, Rational::new(2, 7)?);
/// assert_eq!(
///     value.text(),
///     "overlap\nwidth 2\nfirst 7\nsecond 6\nfirst-distinct 5\nsecond-distinct 4\nshared 2\npairs 4\n"
/// );
/// assert_eq!(value.check(&first, &second, u64::MAX), Ok(()));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Overlap {
    width: u64,
    first_len: u64,
    second_len: u64,
    first_distinct: u64,
    second_distinct: u64,
    shared: u64,
    pairs: u64,
}

impl Overlap {
    /// An overlap from its seven counts, held to the one canonical form; no sequence is read.
    ///
    /// With `Wa` and `Wb` the two counts of windows: the width is at least 1; each count of
    /// different windows is at most its count of windows and is 0 exactly when that is; `shared`
    /// is at most both counts of different windows and at most `pairs`, and is 0 exactly when
    /// `pairs` is; `pairs` is at most `Wa x Wb`. Refused with `OutsideDomain` otherwise, and with
    /// `Overflow` where the windows of either sequence, the two counts of different windows less
    /// `shared`, pass `u64::MAX`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::Overlap;
    /// assert_eq!(Overlap::new(1, 2, 2, 1, 1, 1, 4)?.either(), 1);
    /// assert!(Overlap::new(1, 2, 2, 3, 1, 1, 1).is_err());
    /// assert!(Overlap::new(1, 2, 2, 1, 1, 1, 0).is_err());
    /// let top = u64::MAX;
    /// assert!(Overlap::new(1, top, top, top, top, 0, 0).is_err());
    /// assert_eq!(Overlap::new(1, top, top, top, top, top, top)?.either(), top);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(
        width: u64,
        first_len: u64,
        second_len: u64,
        first_distinct: u64,
        second_distinct: u64,
        shared: u64,
        pairs: u64,
    ) -> Result<Self, Error> {
        let value = Self {
            width,
            first_len,
            second_len,
            first_distinct,
            second_distinct,
            shared,
            pairs,
        };
        value.form().map(|()| value)
    }

    /// The four counts, in the order of the text.
    fn counts(&self) -> [u64; 4] {
        [
            self.first_distinct,
            self.second_distinct,
            self.shared,
            self.pairs,
        ]
    }

    /// The first refusal of the canonical form.
    fn form(&self) -> Result<(), Error> {
        if self.width == 0 {
            return Err(refuse(
                OP_OVERLAP,
                "a window has at least 1 token, and the width is 0",
            ));
        }
        let (wa, wb) = (self.first_windows(), self.second_windows());
        let sides = [
            ("first", self.first_distinct, wa),
            ("second", self.second_distinct, wb),
        ];
        for (side, distinct, windows) in sides {
            if distinct > windows {
                return Err(refuse(
                    OP_OVERLAP,
                    format!(
                        "the {side} sequence's count of different windows, {distinct}, passes its \
                         count of windows, {windows}"
                    ),
                ));
            }
            if (distinct == 0) != (windows == 0) {
                return Err(refuse(
                    OP_OVERLAP,
                    format!(
                        "the {side} sequence's count of different windows is {distinct} and its \
                         count of windows {windows}: one is 0 exactly when the other is"
                    ),
                ));
            }
        }
        let (fd, sd, shared, pairs) = (
            self.first_distinct,
            self.second_distinct,
            self.shared,
            self.pairs,
        );
        if shared > fd.min(sd) {
            let reason = format!(
                "the count of shared windows, {shared}, passes a count of different windows, \
                 {fd} or {sd}"
            );
            return Err(refuse(OP_OVERLAP, reason));
        }
        if shared > pairs {
            let reason = format!(
                "the count of shared windows, {shared}, passes the count of window pairs, {pairs}"
            );
            return Err(refuse(OP_OVERLAP, reason));
        }
        if shared == 0 && pairs > 0 {
            let reason = format!(
                "no window is shared, and the count of window pairs is {pairs}, where it is then 0"
            );
            return Err(refuse(OP_OVERLAP, reason));
        }
        let product = u128::from(wa) * u128::from(wb);
        if u128::from(pairs) > product {
            let reason = format!(
                "the count of window pairs, {pairs}, passes the product of the two counts of \
                 windows, {product}"
            );
            return Err(refuse(OP_OVERLAP, reason));
        }
        if u128::from(fd) + u128::from(sd) - u128::from(shared) > u128::from(u64::MAX) {
            return Err(Error::Overflow {
                operation: OP_COUNTS,
            });
        }
        Ok(())
    }

    /// The width of a window, at least 1.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::overlap;
    /// assert_eq!(overlap(&["a"], &["a"], 3, 0)?.width(), 3);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn width(&self) -> u64 {
        self.width
    }

    /// The length of the first sequence.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::overlap;
    /// assert_eq!(overlap(&["a", "b"], &["a"], 1, 3)?.first_len(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn first_len(&self) -> u64 {
        self.first_len
    }

    /// The length of the second sequence.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::overlap;
    /// assert_eq!(overlap(&["a", "b"], &["a"], 1, 3)?.second_len(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn second_len(&self) -> u64 {
        self.second_len
    }

    /// The first sequence's windows: its length less the width and one more, or 0 where it is
    /// shorter than the width.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::Overlap;
    /// assert_eq!(Overlap::new(2, 7, 6, 5, 4, 2, 4)?.first_windows(), 6);
    /// assert_eq!(Overlap::new(4, 3, 0, 0, 0, 0, 0)?.first_windows(), 0);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn first_windows(&self) -> u64 {
        self.first_len.saturating_sub(self.width - 1)
    }

    /// The second sequence's windows, counted as the first's.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::Overlap;
    /// assert_eq!(Overlap::new(2, 7, 6, 5, 4, 2, 4)?.second_windows(), 5);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn second_windows(&self) -> u64 {
        self.second_len.saturating_sub(self.width - 1)
    }

    /// The number of different windows of the first sequence.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::overlap;
    /// assert_eq!(overlap(&["a", "b", "a"], &["c"], 1, 4)?.first_distinct(), 2);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn first_distinct(&self) -> u64 {
        self.first_distinct
    }

    /// The number of different windows of the second sequence.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::overlap;
    /// assert_eq!(overlap(&["a", "b", "a"], &["c"], 1, 4)?.second_distinct(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn second_distinct(&self) -> u64 {
        self.second_distinct
    }

    /// The number of different windows found in both sequences.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::overlap;
    /// assert_eq!(overlap(&["a", "b", "a"], &["a", "c"], 1, 5)?.shared(), 1);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn shared(&self) -> u64 {
        self.shared
    }

    /// The number of different windows of either sequence: the two counts of different windows
    /// less the shared ones.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::overlap;
    /// assert_eq!(overlap(&["a", "b", "a"], &["a", "c"], 1, 5)?.either(), 3);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn either(&self) -> u64 {
        // The constructor holds the sum inside `u64`.
        (u128::from(self.first_distinct) + u128::from(self.second_distinct)
            - u128::from(self.shared)) as u64
    }

    /// The number of position pairs at which the two sequences hold the same window: over the
    /// shared windows, the occurrences in the first times those in the second.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::overlap;
    /// assert_eq!(overlap(&["a", "b", "a"], &["a", "a"], 1, 5)?.pairs(), 4);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn pairs(&self) -> u64 {
        self.pairs
    }

    /// The resemblance: the shared windows over the windows of either sequence, exact and in
    /// lowest terms. Refused with `OutsideDomain` where neither sequence has a window.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::overlap;
    /// use fastwsp::ground::num::Rational;
    /// let (first, second): (Vec<char>, Vec<char>) = ("kitten".chars().collect(), "sitting".chars().collect());
    /// assert_eq!(overlap(&first, &second, 2, u64::MAX)?.resemblance()?, Rational::new(2, 9)?);
    /// assert!(overlap::<&str>(&[], &[], 1, 0)?.resemblance().is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn resemblance(&self) -> Result<Rational, Error> {
        let either = self.either();
        if either == 0 {
            return Err(refuse(
                OP_OVERLAP,
                "neither sequence has a window, so the resemblance has no denominator",
            ));
        }
        Rational::new(i128::from(self.shared), i128::from(either))
    }

    /// The containment of the first sequence in the second: the shared windows over the first's
    /// different windows. Refused with `OutsideDomain` where the first has no window.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::overlap;
    /// use fastwsp::ground::num::Rational;
    /// let (first, second): (Vec<char>, Vec<char>) = ("abc".chars().collect(), "abcabc".chars().collect());
    /// assert_eq!(overlap(&first, &second, 2, u64::MAX)?.first_contained()?, Rational::new(1, 1)?);
    /// assert!(overlap(&["a"], &["a"], 2, 0)?.first_contained().is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn first_contained(&self) -> Result<Rational, Error> {
        if self.first_distinct == 0 {
            return Err(refuse(
                OP_OVERLAP,
                "the first sequence has no window, so its containment has no denominator",
            ));
        }
        Rational::new(i128::from(self.shared), i128::from(self.first_distinct))
    }

    /// The containment of the second sequence in the first: the shared windows over the second's
    /// different windows. Refused with `OutsideDomain` where the second has no window.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::overlap;
    /// use fastwsp::ground::num::Rational;
    /// let (first, second): (Vec<char>, Vec<char>) = ("abc".chars().collect(), "abcabc".chars().collect());
    /// assert_eq!(overlap(&first, &second, 2, u64::MAX)?.second_contained()?, Rational::new(2, 3)?);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn second_contained(&self) -> Result<Rational, Error> {
        if self.second_distinct == 0 {
            return Err(refuse(
                OP_OVERLAP,
                "the second sequence has no window, so its containment has no denominator",
            ));
        }
        Rational::new(i128::from(self.shared), i128::from(self.second_distinct))
    }

    /// Its text, in the one canonical form.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::Overlap;
    /// assert_eq!(
    ///     Overlap::new(1, 0, 0, 0, 0, 0, 0)?.text(),
    ///     "overlap\nwidth 1\nfirst 0\nsecond 0\nfirst-distinct 0\nsecond-distinct 0\nshared 0\npairs 0\n"
    /// );
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn text(&self) -> String {
        format!(
            "overlap\nwidth {}\nfirst {}\nsecond {}\nfirst-distinct {}\nsecond-distinct {}\n\
             shared {}\npairs {}\n",
            self.width,
            self.first_len,
            self.second_len,
            self.first_distinct,
            self.second_distinct,
            self.shared,
            self.pairs
        )
    }

    /// Its bytes: its text, UTF-8.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::Overlap;
    /// assert_eq!(Overlap::new(1, 0, 0, 0, 0, 0, 0)?.bytes().len(), 85);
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
    /// use fastwsp::ground::align::Overlap;
    /// assert_eq!(
    ///     Overlap::new(1, 0, 0, 0, 0, 0, 0)?.digest(),
    ///     "02e379cd40c368045b82473d70a2f83a5c232f2481324210e7c4ddbb6e2b8334"
    /// );
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }

    /// Read an overlap from its text. Only the canonical text is accepted: any other is refused
    /// whole with `GrammarError`, every wrong line named by its number from 1.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::Overlap;
    /// let text = "overlap\nwidth 4\nfirst 8\nsecond 8\nfirst-distinct 3\nsecond-distinct 3\nshared 3\npairs 9\n";
    /// assert_eq!(Overlap::read(text)?.pairs(), 9);
    /// assert!(Overlap::read(&text.replace("width 4", "width 04")).is_err());
    /// assert!(Overlap::read(&text.replace("pairs 9", "pairs 0")).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(text: &str) -> Result<Self, Error> {
        const KEYS: [&str; 7] = [
            "width",
            "first",
            "second",
            "first-distinct",
            "second-distinct",
            "shared",
            "pairs",
        ];
        let mut lines: Vec<&str> = text.split('\n').collect();
        let ended = lines.len() > 1 && lines.last() == Some(&"");
        if ended {
            lines.pop();
        }
        let mut errors: Vec<(usize, String)> = Vec::new();
        if lines.first() != Some(&"overlap") {
            errors.push((1, "the first line is `overlap`".into()));
        }
        let mut counts = [0u64; 7];
        for (at, key) in KEYS.into_iter().enumerate() {
            match keyed(lines.get(at + 1), key) {
                Some(count) => counts[at] = count,
                None => errors.push((
                    at + 2,
                    format!(
                        "line {} is `{key}`, one space and a count from 0 to \
                         18446744073709551615, with no sign and no leading zero",
                        at + 2
                    ),
                )),
            }
        }
        for at in 8..lines.len() {
            errors.push((at + 1, "an overlap's text has eight lines".into()));
        }
        if !ended {
            errors.push((lines.len(), "every line ends with a line feed".into()));
        }
        if !errors.is_empty() {
            errors.sort();
            return Err(Error::GrammarError { errors });
        }
        let [width, first_len, second_len, fd, sd, shared, pairs] = counts;
        let not_canonical = |reason: String| Error::GrammarError {
            errors: vec![(
                lines.len(),
                format!("the text is not an overlap's canonical text: {reason}"),
            )],
        };
        let value = Self::new(width, first_len, second_len, fd, sd, shared, pairs)
            .map_err(|error| not_canonical(reason_of(error)))?;
        // The last step: what was read is written again and compared with the text, byte for byte.
        if value.text() != text {
            return Err(not_canonical("it is not written as it reads".into()));
        }
        Ok(value)
    }

    /// Check the overlap against two sequences by a second, slower method: a direct count by
    /// equality alone, with no order on tokens, no sort and no allocation. `Ok(())` where all four
    /// counts are the ones it finds.
    ///
    /// A window of the first is new when no earlier position of the first holds an equal one; a
    /// new window is shared when some position of the second holds an equal one; `pairs` compares
    /// every position pair. Its work is at most `(Wa + Wb)^2` window comparisons of `width` tokens
    /// each. Refused with `OutsideDomain`: a length that is not the sequence's (tested first);
    /// then `(Wa + Wb)^2 x width` more than `cells`; then a count that differs from the one found,
    /// the reason naming the count and both numbers.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::Overlap;
    /// let (first, second): (Vec<char>, Vec<char>) = ("ABCABBA".chars().collect(), "CBABAC".chars().collect());
    /// let value = Overlap::new(2, 7, 6, 5, 4, 2, 4)?;
    /// // Six and five windows: (6 + 5)^2 x 2 = 242 token comparisons at most.
    /// assert_eq!(value.check(&first, &second, 242), Ok(()));
    /// assert!(value.check(&first, &second, 241).is_err());
    /// assert!(Overlap::new(2, 7, 6, 5, 4, 1, 4)?.check(&first, &second, 242).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn check<T: Eq>(&self, first: &[T], second: &[T], cells: u64) -> Result<(), Error> {
        let (m, n) = (first.len() as u128, second.len() as u128);
        let (a, b) = (self.first_len, self.second_len);
        if (m, n) != (u128::from(a), u128::from(b)) {
            let reason = format!(
                "the overlap is of sequences of {a} and {b} tokens, and the sequences have {m} \
                 and {n}"
            );
            return unproved(OP_OVERLAP, reason);
        }
        let (wa, wb, width) = (self.first_windows(), self.second_windows(), self.width);
        let total = u128::from(wa) + u128::from(wb);
        let work = total
            .checked_mul(total)
            .and_then(|square| square.checked_mul(u128::from(width)));
        if work.is_none_or(|work| work > u128::from(cells)) {
            let work = work.map_or("more than 2^128 - 1".to_string(), |w| w.to_string());
            let reason = format!(
                "the count of windows, {total}, squared and times the width, {width}, is {work}, \
                 and the limit is {cells}"
            );
            return unproved(OP_OVERLAP, reason);
        }
        // With a window on either side the width is at most that side's length, so it fits.
        let (wa, wb, w) = (wa as usize, wb as usize, width as usize);
        fn same<T: Eq>(s: &[T], p: usize, t: &[T], q: usize, w: usize) -> bool {
            s[p..p + w] == t[q..q + w]
        }
        let new = |s: &[T], p: usize| (0..p).all(|e| !same(s, e, s, p, w));
        let met = |p: usize| (0..wb).filter(move |&q| same(first, p, second, q, w));
        let found = [
            (0..wa).filter(|&p| new(first, p)).count() as u64,
            (0..wb).filter(|&q| new(second, q)).count() as u64,
            (0..wa)
                .filter(|&p| new(first, p) && met(p).next().is_some())
                .count() as u64,
            (0..wa).map(|p| met(p).count() as u64).sum::<u64>(),
        ];
        let names = ["first-distinct", "second-distinct", "shared", "pairs"];
        for ((name, stated), found) in names.into_iter().zip(self.counts()).zip(found) {
            if stated != found {
                let reason =
                    format!("the overlap's {name} is {stated}, and a direct count gives {found}");
                return unproved(OP_OVERLAP, reason);
            }
        }
        Ok(())
    }

    /// Check the overlap's `pairs` against shared runs of the same two sequences, reading no
    /// token: `Ok(())` where it is their [`SharedRuns::window_pairs`] at this width.
    ///
    /// With runs that passed [`SharedRuns::check`], this ties `pairs`, and so whether anything is
    /// shared at all, to runs proved by comparison; it does not prove the other three counts. On
    /// the overlap and the runs the two functions give for the same sequences, with a least length
    /// at most the width, it never refuses. Refused with `OutsideDomain`: lengths that differ, or a
    /// least length past the width (tested first); then `pairs` that is not the runs' count. A
    /// refusal of [`SharedRuns::window_pairs`] is returned as it is.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::align::{common_runs, overlap};
    /// let (first, second): (Vec<char>, Vec<char>) = ("ABCABBA".chars().collect(), "CBABAC".chars().collect());
    /// let value = overlap(&first, &second, 2, u64::MAX)?;
    /// // Runs of a smaller least length give the same count.
    /// for least in [1, 2] {
    ///     assert_eq!(value.check_runs(&common_runs(&first, &second, least, u64::MAX)?), Ok(()));
    /// }
    /// assert!(value.check_runs(&common_runs(&first, &second, 3, u64::MAX)?).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn check_runs(&self, runs: &SharedRuns) -> Result<(), Error> {
        let (a, b) = (runs.first_len(), runs.second_len());
        let (m, n) = (self.first_len, self.second_len);
        let (least, width, pairs) = (runs.least(), self.width, self.pairs);
        let reason = if (a, b) != (m, n) {
            format!(
                "the runs are of sequences of {a} and {b} tokens, and the overlap of {m} and {n}"
            )
        } else if least > width {
            format!(
                "the runs are those of a length of at least {least}, so they do not count the \
                 windows of width {width}"
            )
        } else {
            let found = runs.window_pairs(width)?;
            if found == pairs {
                return Ok(());
            }
            format!("the overlap's count of window pairs is {pairs}, and the runs give {found}")
        };
        unproved(OP_OVERLAP, reason)
    }
}

/// The exact overlap of the two sequences' sets of windows of `width` tokens (ALIGN-RESEMBLANCE),
/// counted from the whole of both: no window is sampled, hashed or skipped.
///
/// Each sequence's window positions are sorted by their windows, in place and with no buffer,
/// and the two lists are merged: the order on tokens only groups equal windows, so the answer
/// does not depend on it. Memory: one word a window. Tokens are compared whole.
///
/// Refused with `OutsideDomain`: a width of 0 (tested first); then, before any work, the count of
/// windows of both sequences times the width (the tokens one pass over every window reads) more
/// than `cells`; that count of windows more than [`MAX_WINDOWS`] whatever `cells` says; the two
/// lists of positions that cannot be reserved.
///
/// # Example
///
/// ```
/// use fastwsp::ground::align::overlap;
/// use fastwsp::ground::num::Rational;
/// let words: Vec<&str> = "a rose is a rose is a rose".split(' ').collect();
/// let value = overlap(&words, &words, 4, u64::MAX)?;
/// // Five windows of four words, three of them different.
/// assert_eq!((value.first_windows(), value.first_distinct(), value.pairs()), (5, 3, 9));
/// assert_eq!(value.resemblance()?, Rational::new(1, 1)?);
/// // One token against one: two windows of width 1, two tokens to read.
/// assert!(overlap(&["a"], &["a"], 1, 2).is_ok());
/// assert!(overlap(&["a"], &["a"], 1, 1).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn overlap<T: Ord>(
    first: &[T],
    second: &[T],
    width: u64,
    cells: u64,
) -> Result<Overlap, Error> {
    if width == 0 {
        return Err(refuse(
            OP_OVERLAP,
            "a window has at least 1 token, and the width is 0",
        ));
    }
    let (m, n) = (first.len() as u64, second.len() as u64);
    let (wa, wb) = (m.saturating_sub(width - 1), n.saturating_sub(width - 1));
    let windows = u128::from(wa) + u128::from(wb);
    match windows.checked_mul(u128::from(width)) {
        Some(tokens) if tokens <= u128::from(cells) => {}
        tokens => {
            let tokens = tokens.map_or("more than 2^128 - 1".to_string(), |t| t.to_string());
            return Err(refuse(
                OP_OVERLAP,
                format!(
                    "the count of windows, {windows}, times the width, {width}, is {tokens}, and \
                     the limit is {cells}"
                ),
            ));
        }
    }
    if windows > u128::from(MAX_WINDOWS) {
        return Err(refuse(
            OP_OVERLAP,
            format!(
                "the count of windows of width {width} in the two sequences, {windows}, passes \
                 {MAX_WINDOWS}, the most that is read"
            ),
        ));
    }
    let mut value = Overlap {
        width,
        first_len: m,
        second_len: n,
        first_distinct: 0,
        second_distinct: 0,
        shared: 0,
        pairs: 0,
    };
    if windows == 0 {
        return Ok(value);
    }
    // Under the ceiling every count fits a word, and with a window the width fits too.
    let (wa, wb, w) = (wa as usize, wb as usize, width as usize);
    let mut lists: [Vec<usize>; 2] = [Vec::new(), Vec::new()];
    for (list, count) in lists.iter_mut().zip([wa, wb]) {
        list.try_reserve_exact(count).map_err(|_| {
            refuse(
                OP_OVERLAP,
                format!(
                    "{} bytes for the positions of the windows cannot be reserved",
                    count.saturating_mul(std::mem::size_of::<usize>())
                ),
            )
        })?;
        list.extend(0..count);
    }
    let [a, b] = &mut lists;
    a.sort_unstable_by(|&x, &y| first[x..x + w].cmp(&first[y..y + w]));
    b.sort_unstable_by(|&x, &y| second[x..x + w].cmp(&second[y..y + w]));
    let distinct = |s: &[T], list: &[usize]| {
        1 + list
            .windows(2)
            .filter(|p| s[p[0]..p[0] + w] != s[p[1]..p[1] + w])
            .count() as u64
    };
    if wa > 0 {
        value.first_distinct = distinct(first, &a[..]);
    }
    if wb > 0 {
        value.second_distinct = distinct(second, &b[..]);
    }
    let (mut x, mut y) = (0usize, 0usize);
    while x < a.len() && y < b.len() {
        let (u, v) = (&first[a[x]..a[x] + w], &second[b[y]..b[y] + w]);
        match u.cmp(v) {
            std::cmp::Ordering::Less => x += 1,
            std::cmp::Ordering::Greater => y += 1,
            std::cmp::Ordering::Equal => {
                let here = a[x..]
                    .iter()
                    .take_while(|&&p| first[p..p + w] == *u)
                    .count();
                let there = b[y..]
                    .iter()
                    .take_while(|&&q| second[q..q + w] == *v)
                    .count();
                value.shared += 1;
                value.pairs += here as u64 * there as u64;
                (x, y) = (x + here, y + there);
            }
        }
    }
    Ok(value)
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
        let (mut edits, mut diffs, mut fullest) = (0u64, 0u64, 0u64);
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
                // The room reserved for a script's runs, before its first cell.
                let room = 2 * m.min(n) + 1;
                for script in [&edit, &diff] {
                    let runs = script.runs().len() as u64;
                    assert!(runs <= room, "{a:?} {b:?}: {runs} runs, room for {room}");
                    fullest += u64::from(runs == room);
                }
                edits += distance;
                diffs += diff.cost();
            }
        }
        // The sums a reference written apart gives for these 132,496 pairs.
        assert_eq!((edits, diffs), (399_384, 568_026));
        // The room is met: 3,684 of the 264,992 scripts have exactly that many runs.
        assert_eq!(fullest, 3_684);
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

#[cfg(test)]
mod runs_and_windows {
    use super::*;
    use std::collections::BTreeSet;

    const ROOM: u64 = u64::MAX;
    const TOP: u64 = u64::MAX;

    fn chars(text: &str) -> Vec<String> {
        text.chars().map(String::from).collect()
    }

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    /// Every sequence over the first `letters` letters, of length 0 to `longest`.
    fn every(letters: u8, longest: usize) -> Vec<Vec<u8>> {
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

    fn outside<V: std::fmt::Debug>(result: Result<V, Error>, operation: &str) -> String {
        match result {
            Err(Error::OutsideDomain {
                operation: named,
                reason,
            }) if named == operation => reason,
            other => panic!("expected OutsideDomain of {operation}, found {other:?}"),
        }
    }

    fn grammar<V: std::fmt::Debug>(result: Result<V, Error>) -> Vec<usize> {
        match result {
            Err(Error::GrammarError { errors }) => {
                errors.into_iter().map(|(line, _)| line).collect()
            }
            other => panic!("expected GrammarError, found {other:?}"),
        }
    }

    fn ratio(p: i128, q: i128) -> Option<Rational> {
        Some(Rational::new(p, q).unwrap())
    }

    type Runs = &'static [(u64, u64, u64)];
    type Counts = (u64, [u64; 4], [Option<(i128, i128)>; 3]);
    type Example = (Vec<String>, Vec<String>, Vec<(u64, Runs)>, Vec<Counts>);

    /// The examples: the two sequences, the runs at each least length, the overlap at each width
    /// (`first_distinct, second_distinct, shared, pairs`, then the three ratios, `None` refused).
    /// Every number was computed apart from this code; example 13 is the account's own.
    fn examples() -> Vec<Example> {
        const R1: Runs = &[
            (0, 2, 2),
            (0, 4, 1),
            (1, 1, 1),
            (2, 0, 1),
            (2, 5, 1),
            (3, 2, 2),
            (3, 4, 1),
            (4, 1, 1),
            (5, 1, 2),
            (5, 3, 2),
        ];
        const R1B: Runs = &[(0, 2, 2), (3, 2, 2), (5, 1, 2), (5, 3, 2)];
        const KITTEN: Runs = &[(1, 1, 3), (1, 4, 1), (2, 3, 1), (3, 2, 1), (5, 5, 1)];
        const CAT: Runs = &[(0, 0, 3), (3, 4, 1), (4, 0, 1), (5, 6, 1)];
        const NONE: Runs = &[];
        let one = |p, q| Some((p, q));
        let whole = Some((1, 1));
        let zero = Some((0, 1));
        let kitten_widths = vec![
            (2, [5, 6, 2, 2], [one(2, 9), one(2, 5), one(1, 3)]),
            (3, [4, 5, 1, 1], [one(1, 8), one(1, 4), one(1, 5)]),
            (4, [3, 4, 0, 0], [zero, zero, zero]),
        ];
        let mut cat_widths = vec![(1, [5, 7, 5, 6], [one(5, 7), whole, one(5, 7)])];
        cat_widths.extend(kitten_widths.iter().cloned());
        let mut kitten_all = vec![(1, [5, 5, 3, 7], [one(3, 7), one(3, 5), one(3, 5)])];
        kitten_all.extend(kitten_widths);
        let rose = "a rose is a rose is a rose";
        vec![
            (
                chars("ABCABBA"),
                chars("CBABAC"),
                vec![(1, R1), (2, R1B), (3, NONE)],
                vec![
                    (1, [3, 3, 3, 14], [whole, whole, whole]),
                    (2, [5, 4, 2, 4], [one(2, 7), one(2, 5), one(1, 2)]),
                    (3, [5, 4, 0, 0], [zero, zero, zero]),
                ],
            ),
            (
                chars("kitten"),
                chars("sitting"),
                vec![(1, KITTEN), (2, &[(1, 1, 3)]), (3, &[(1, 1, 3)]), (4, NONE)],
                kitten_all,
            ),
            (
                words("the cat sat on the mat"),
                words("the cat sat down on a mat"),
                vec![(1, CAT), (2, &[(0, 0, 3)]), (3, &[(0, 0, 3)]), (4, NONE)],
                cat_widths,
            ),
            (
                vec![],
                vec![],
                vec![(1, NONE)],
                vec![(1, [0, 0, 0, 0], [None, None, None])],
            ),
            (
                vec![],
                chars("abc"),
                vec![(1, NONE)],
                vec![(1, [0, 3, 0, 0], [zero, None, zero])],
            ),
            (
                chars("abc"),
                chars("abc"),
                vec![(1, &[(0, 0, 3)]), (3, &[(0, 0, 3)]), (4, NONE)],
                vec![
                    (1, [3, 3, 3, 3], [whole, whole, whole]),
                    (3, [1, 1, 1, 1], [whole, whole, whole]),
                    (4, [0, 0, 0, 0], [None, None, None]),
                ],
            ),
            (
                chars("aaa"),
                chars("aa"),
                vec![
                    (1, &[(0, 0, 2), (0, 1, 1), (1, 0, 2), (2, 0, 1)]),
                    (2, &[(0, 0, 2), (1, 0, 2)]),
                ],
                vec![
                    (1, [1, 1, 1, 6], [whole, whole, whole]),
                    (2, [1, 1, 1, 2], [whole, whole, whole]),
                    (3, [1, 0, 0, 0], [zero, zero, None]),
                ],
            ),
            (
                vec!["ab".into(), "c".into()],
                vec!["a".into(), "bc".into()],
                vec![(1, NONE)],
                vec![(1, [2, 2, 0, 0], [zero, zero, zero])],
            ),
            (
                words("a b c d e f g"),
                words("x c d e f y"),
                vec![(1, &[(2, 1, 4)]), (4, &[(2, 1, 4)]), (5, NONE)],
                vec![
                    (4, [4, 3, 1, 1], [one(1, 6), one(1, 4), one(1, 3)]),
                    (5, [3, 2, 0, 0], [zero, zero, zero]),
                ],
            ),
            (
                chars("a"),
                chars("a"),
                vec![(1, &[(0, 0, 1)]), (2, NONE)],
                vec![
                    (1, [1, 1, 1, 1], [whole, whole, whole]),
                    (2, [0, 0, 0, 0], [None, None, None]),
                ],
            ),
            (
                chars("abab"),
                chars("baba"),
                vec![
                    (1, &[(0, 1, 3), (0, 3, 1), (1, 0, 3), (3, 0, 1)]),
                    (2, &[(0, 1, 3), (1, 0, 3)]),
                ],
                vec![
                    (1, [2, 2, 2, 8], [whole, whole, whole]),
                    (2, [2, 2, 2, 4], [whole, whole, whole]),
                ],
            ),
            (
                chars("abcabc"),
                chars("abc"),
                vec![(1, &[(0, 0, 3), (3, 0, 3)]), (3, &[(0, 0, 3), (3, 0, 3)])],
                vec![
                    (1, [3, 3, 3, 6], [whole, whole, whole]),
                    (2, [3, 2, 2, 4], [one(2, 3), one(2, 3), whole]),
                    (3, [3, 1, 1, 2], [one(1, 3), one(1, 3), whole]),
                ],
            ),
            (
                words(rose),
                words(rose),
                vec![(4, &[(0, 0, 8), (0, 3, 5), (3, 0, 5)])],
                vec![(4, [3, 3, 3, 9], [whole, whole, whole])],
            ),
            (
                words(rose),
                words("a rose is a rose"),
                vec![(4, &[(0, 0, 5), (3, 0, 5)])],
                vec![(4, [3, 2, 2, 4], [one(2, 3), one(2, 3), whole])],
            ),
        ]
    }

    #[test]
    fn the_examples_give_their_runs_counts_and_ratios() {
        for (a, b, runs, widths) in examples() {
            for (least, want) in runs {
                let found = common_runs(&a, &b, least, ROOM).unwrap();
                assert_eq!(found.runs(), want, "{a:?} {b:?} at {least}");
                assert_eq!(
                    (found.least(), found.first_len(), found.second_len()),
                    (least, a.len() as u64, b.len() as u64)
                );
                assert_eq!(found.check(&a, &b), Ok(()));
            }
            for (width, [fd, sd, shared, pairs], ratios) in widths {
                let value = overlap(&a, &b, width, ROOM).unwrap();
                let counts = [
                    value.first_distinct(),
                    value.second_distinct(),
                    value.shared(),
                    value.pairs(),
                ];
                assert_eq!(counts, [fd, sd, shared, pairs], "{a:?} {b:?} at {width}");
                assert_eq!(
                    value,
                    Overlap::new(width, a.len() as u64, b.len() as u64, fd, sd, shared, pairs)
                        .unwrap()
                );
                let given = [
                    value.resemblance(),
                    value.first_contained(),
                    value.second_contained(),
                ];
                for (given, want) in given.into_iter().zip(ratios) {
                    match want {
                        Some((p, q)) => {
                            assert_eq!(given.ok(), ratio(p, q), "{a:?} {b:?} at {width}")
                        }
                        None => {
                            outside(given, OP_OVERLAP);
                        }
                    }
                }
                assert_eq!(value.check(&a, &b, ROOM), Ok(()));
                for least in 1..=width {
                    assert_eq!(
                        value.check_runs(&common_runs(&a, &b, least, ROOM).unwrap()),
                        Ok(())
                    );
                }
            }
        }
    }

    #[test]
    fn the_account_gives_three_shingles_of_four_words_to_a_rose_is_a_rose_is_a_rose() {
        // The 4-shingling of (a, rose, is, a, rose, is, a, rose) is the set of three shingles
        // (a, rose, is, a), (rose, is, a, rose) and (is, a, rose, is): five windows, three of them
        // different, and the resemblance of the text with itself is 1.
        let rose = words("a rose is a rose is a rose");
        let value = overlap(&rose, &rose, 4, ROOM).unwrap();
        assert_eq!((value.first_windows(), value.first_distinct()), (5, 3));
        let shingles: BTreeSet<&[String]> = rose.windows(4).collect();
        let printed = [
            ["a", "rose", "is", "a"],
            ["rose", "is", "a", "rose"],
            ["is", "a", "rose", "is"],
        ];
        assert_eq!(shingles.len(), 3);
        assert!(printed.iter().all(|s| shingles
            .iter()
            .any(|t| t.iter().zip(s).all(|(x, y)| x == y))));
        assert_eq!(value.resemblance(), Ok(Rational::new(1, 1).unwrap()));
        assert_eq!(value.first_contained(), Ok(Rational::new(1, 1).unwrap()));
    }

    #[test]
    fn the_texts_and_digests_are_the_computed_ones() {
        let runs = |a: &[String], b: &[String], least| common_runs(a, b, least, ROOM).unwrap();
        let over = |a: &[String], b: &[String], width| overlap(a, b, width, ROOM).unwrap();
        let (abc, cba) = (chars("ABCABBA"), chars("CBABAC"));
        let least2 = runs(&abc, &cba, 2);
        assert_eq!(
            least2.text(),
            "shared-runs\nleast 2\nfirst 7\nsecond 6\nrun 0 2 2\nrun 3 2 2\nrun 5 1 2\nrun 5 3 2\n"
        );
        assert_eq!(least2.bytes(), least2.text().into_bytes());
        let rose = words("a rose is a rose is a rose");
        let cases = [
            (
                least2.digest(),
                least2.bytes().len(),
                "cc281142f11cf8af3c8db484ba9af4246061d5a09e7674c1bf9d64e72ae4a547",
                77,
            ),
            (
                runs(&abc, &cba, 1).digest(),
                runs(&abc, &cba, 1).bytes().len(),
                "871f9a7605edd8af66bdfe936788ab8df36c8a50c0f6a415920134db48d08844",
                137,
            ),
            (
                runs(&abc, &cba, 3).digest(),
                37,
                "5604f1033531fa9dbaee3d61776e794bbf62bf21d2e0e0259d4fb0e195f6de1f",
                37,
            ),
            (
                runs(&[], &[], 1).digest(),
                37,
                "9dcfdb75964d9f2f85a9f5388b130d809b5fe6f466c0cef0d04aab21438e3feb",
                37,
            ),
            (
                runs(
                    &words("the cat sat on the mat"),
                    &words("the cat sat down on a mat"),
                    2,
                )
                .digest(),
                runs(
                    &words("the cat sat on the mat"),
                    &words("the cat sat down on a mat"),
                    2,
                )
                .bytes()
                .len(),
                "3d44a56c7fc7d8feec325383eb282f895b66b9229f84de75e1a6045ed59bad6c",
                47,
            ),
            (
                runs(&chars("aaa"), &chars("aa"), 1).digest(),
                runs(&chars("aaa"), &chars("aa"), 1).bytes().len(),
                "95d1d7ebfb1ed8e82dcdf47210531783199cbc54ec5d1e3e7b7a91cf029ed0e6",
                77,
            ),
            (
                runs(&words("a b c d e f g"), &words("x c d e f y"), 4).digest(),
                47,
                "55b25ccf4ac43e6e351db4cf18033ff669c50735164a5844704c9c20c338f4af",
                47,
            ),
            (
                over(&abc, &cba, 2).digest(),
                over(&abc, &cba, 2).bytes().len(),
                "bd6bae26ebd12e1c435d275d3531f89d3b752e0f29576920e02185113974b812",
                85,
            ),
            (
                over(&abc, &cba, 1).digest(),
                over(&abc, &cba, 1).bytes().len(),
                "d4a3b56719e4aa14f5cb64e6490462656016e09a6d442403dd5abe2709be859b",
                86,
            ),
            (
                over(&chars("kitten"), &chars("sitting"), 2).digest(),
                85,
                "6abf5613e2f624c52f6ad540c36006f8653240abf4d903abfe26fe3a76007ffd",
                85,
            ),
            (
                over(
                    &words("the cat sat on the mat"),
                    &words("the cat sat down on a mat"),
                    2,
                )
                .digest(),
                85,
                "6abf5613e2f624c52f6ad540c36006f8653240abf4d903abfe26fe3a76007ffd",
                85,
            ),
            (
                over(&[], &[], 1).digest(),
                85,
                "02e379cd40c368045b82473d70a2f83a5c232f2481324210e7c4ddbb6e2b8334",
                85,
            ),
            (
                over(&words("a b c d e f g"), &words("x c d e f y"), 4).digest(),
                85,
                "1a31d11ee4a990d7574621ddfbe98738588146c7ae4fa71093f3a32d0a7b41cc",
                85,
            ),
            (
                over(&chars("abcabc"), &chars("abc"), 3).digest(),
                85,
                "7f99c5d1e0c7a1535431d23bd8b4c82140289c6adafc369bfde13abd95a72702",
                85,
            ),
            (
                over(&rose, &rose, 4).digest(),
                over(&rose, &rose, 4).bytes().len(),
                "3953b014faecdb773313992cc88b533bf994cd6f81daa68f04caf008156ccf25",
                85,
            ),
            (
                over(&rose, &words("a rose is a rose"), 4).digest(),
                85,
                "1993266626eaf2169c81a13b924d840cafec744bdd1c5a4b2a7969e936137722",
                85,
            ),
        ];
        for (digest, length, want, want_length) in cases {
            assert_eq!((digest.as_str(), length), (want, want_length));
        }
        assert_eq!(
            over(&rose, &rose, 4).text(),
            "overlap\nwidth 4\nfirst 8\nsecond 8\nfirst-distinct 3\nsecond-distinct 3\nshared 3\npairs 9\n"
        );
    }

    /// The maximal shared runs of at least `least` tokens, by the definition, every triple tried.
    fn brute(a: &[u8], b: &[u8], least: u64) -> Vec<(u64, u64, u64)> {
        let (m, n) = (a.len(), b.len());
        let mut found = Vec::new();
        for i in 0..m {
            for j in 0..n {
                for l in 1..=(m - i).min(n - j) {
                    let shared = (0..l).all(|k| a[i + k] == b[j + k]);
                    let left = i == 0 || j == 0 || a[i - 1] != b[j - 1];
                    let right = i + l == m || j + l == n || a[i + l] != b[j + l];
                    if shared && left && right && l as u64 >= least {
                        found.push((i as u64, j as u64, l as u64));
                    }
                }
            }
        }
        found
    }

    /// The four counts by the two sets of windows, as sets.
    fn by_sets(a: &[u8], b: &[u8], w: usize) -> [u64; 4] {
        let set = |s: &[u8]| -> BTreeSet<Vec<u8>> { s.windows(w).map(<[u8]>::to_vec).collect() };
        let (x, y) = (set(a), set(b));
        let pairs = a
            .windows(w)
            .map(|u| b.windows(w).filter(|v| u == *v).count() as u64)
            .sum();
        [
            x.len() as u64,
            y.len() as u64,
            x.intersection(&y).count() as u64,
            pairs,
        ]
    }

    /// The laws on every pair of a domain, and the sums of the runs, their lengths, `shared` and
    /// `pairs` at least length and width 1, 2 and 3, with the most runs in one value.
    fn laws_on(letters: u8, longest: usize, brute_to: usize) -> ([[u64; 4]; 3], u64) {
        let all = every(letters, longest);
        let mut sums = [[0u64; 4]; 3];
        let mut most = 0;
        for a in &all {
            for b in &all {
                let (m, n) = (a.len() as u64, b.len() as u64);
                let r: Vec<SharedRuns> = (1..=4)
                    .map(|k| common_runs(a, b, k, ROOM).unwrap())
                    .collect();
                most = most.max(r[0].count());
                for (at, runs) in r.iter().enumerate() {
                    let k = at as u64 + 1;
                    // Laws 1 and 3.
                    assert_eq!(runs.check(a, b), Ok(()));
                    assert!(runs
                        .runs()
                        .windows(2)
                        .all(|p| (p[0].0, p[0].1) < (p[1].0, p[1].1)));
                    // Law 2, against the definition, on the shorter sequences.
                    if a.len() <= brute_to && b.len() <= brute_to {
                        assert_eq!(runs.runs(), brute(a, b, k), "{a:?} {b:?} {k}");
                    }
                    // Law 4.
                    if at < 3 {
                        let longer: Vec<_> =
                            runs.runs().iter().copied().filter(|r| r.2 > k).collect();
                        assert_eq!(r[at + 1].runs(), longer);
                    }
                    // Law 5.
                    let mut exchanged: Vec<_> =
                        runs.runs().iter().map(|&(i, j, l)| (j, i, l)).collect();
                    exchanged.sort_unstable();
                    assert_eq!(common_runs(b, a, k, ROOM).unwrap().runs(), exchanged);
                    // Law 7.
                    assert!(runs.longest() <= m.min(n));
                    // Law 8.
                    if a == b && m >= k {
                        assert!(runs.runs().contains(&(0, 0, m)));
                        assert_eq!(runs.runs().iter().filter(|r| r.0 == r.1).count(), 1);
                    }
                    // Law 10.
                    for w in k..=4 {
                        assert_eq!(runs.window_pairs(w).unwrap(), r[0].window_pairs(w).unwrap());
                    }
                    // Law 11.
                    assert_eq!(SharedRuns::read(&runs.text()).unwrap(), *runs);
                    assert_eq!(SharedRuns::new(k, m, n, runs.runs()).unwrap(), *runs);
                    if at < 3 {
                        sums[at][0] += runs.count();
                        sums[at][1] += runs.runs().iter().map(|r| r.2).sum::<u64>();
                    }
                }
                // Law 6.
                let equal = a
                    .iter()
                    .map(|x| b.iter().filter(|y| x == *y).count() as u64)
                    .sum::<u64>();
                assert_eq!(r[0].runs().iter().map(|r| r.2).sum::<u64>(), equal);
                assert!(r[0].longest() <= common_length(a, b, ROOM).unwrap());
                let mut before: Option<Overlap> = None;
                for w in 1..=4u64 {
                    let o = overlap(a, b, w, ROOM).unwrap();
                    // O1, O4, O5.
                    assert_eq!(o.check(a, b, ROOM), Ok(()));
                    for k in 1..=w {
                        assert_eq!(o.pairs(), r[k as usize - 1].window_pairs(w).unwrap());
                        assert_eq!(o.check_runs(&r[k as usize - 1]), Ok(()));
                    }
                    assert_eq!(o.shared() == 0, r[w as usize - 1].count() == 0);
                    // O2, on the shorter sequences.
                    if a.len() <= brute_to && b.len() <= brute_to {
                        let counts = [
                            o.first_distinct(),
                            o.second_distinct(),
                            o.shared(),
                            o.pairs(),
                        ];
                        assert_eq!(counts, by_sets(a, b, w as usize), "{a:?} {b:?} {w}");
                    }
                    // O3.
                    let back = overlap(b, a, w, ROOM).unwrap();
                    assert_eq!(
                        (
                            back.first_len(),
                            back.second_len(),
                            back.first_distinct(),
                            back.second_distinct()
                        ),
                        (
                            o.second_len(),
                            o.first_len(),
                            o.second_distinct(),
                            o.first_distinct()
                        )
                    );
                    assert_eq!(
                        (back.shared(), back.pairs(), back.either()),
                        (o.shared(), o.pairs(), o.either())
                    );
                    assert_eq!(back.resemblance().ok(), o.resemblance().ok());
                    // O6.
                    assert!(o.shared() <= o.first_distinct().min(o.second_distinct()));
                    assert!(
                        o.first_distinct() <= o.first_windows()
                            && o.second_distinct() <= o.second_windows()
                    );
                    assert!(
                        o.shared() <= o.pairs()
                            && o.pairs() <= o.first_windows() * o.second_windows()
                    );
                    if let Some(earlier) = &before {
                        assert!(o.pairs() <= earlier.pairs());
                    }
                    // O7 and O8.
                    if let Ok(resemblance) = o.resemblance() {
                        let equal_sets =
                            o.shared() == o.first_distinct() && o.shared() == o.second_distinct();
                        assert_eq!(resemblance == Rational::new(1, 1).unwrap(), equal_sets);
                        assert_eq!(resemblance == Rational::new(0, 1).unwrap(), o.shared() == 0);
                        if let Ok(contained) = o.first_contained() {
                            assert!(contained >= resemblance);
                            assert_eq!(
                                contained == Rational::new(1, 1).unwrap(),
                                o.shared() == o.first_distinct()
                            );
                        }
                    } else {
                        assert_eq!(o.either(), 0);
                    }
                    if a == b && m >= w {
                        assert_eq!(o.resemblance(), Ok(Rational::new(1, 1).unwrap()));
                    }
                    // O10.
                    if w == 1 {
                        assert_eq!(
                            o.first_distinct(),
                            a.iter().collect::<BTreeSet<_>>().len() as u64
                        );
                    }
                    // O11.
                    assert_eq!(Overlap::read(&o.text()).unwrap(), o);
                    if w <= 3 {
                        sums[w as usize - 1][2] += o.shared();
                        sums[w as usize - 1][3] += o.pairs();
                    }
                    before = Some(o);
                }
            }
        }
        (sums, most)
    }

    #[test]
    fn every_pair_of_short_sequences_keeps_the_laws() {
        // Alphabet of 3, lengths 0 to 5: 364 sequences, 132,496 ordered pairs.
        if cfg!(debug_assertions) {
            let (sums, most) = laws_on(3, 4, 4);
            assert!(sums[0][0] > 0 && most > 0);
            return;
        }
        let (sums, most) = laws_on(3, 5, 5);
        assert_eq!(
            sums,
            [
                [716_151, 897_627, 271_803, 897_627],
                [150_264, 331_740, 138_252, 181_476],
                [27_243, 85_698, 29_529, 31_212],
            ]
        );
        assert_eq!(most, 15);
    }

    #[test]
    fn every_pair_of_two_letters_up_to_seven_gives_the_computed_sums() {
        // Alphabet of 2, lengths 0 to 7: 255 sequences, 65,025 ordered pairs.
        if cfg!(debug_assertions) {
            return;
        }
        let (sums, most) = laws_on(2, 7, 4);
        assert_eq!(
            sums,
            [
                [770_558, 1_182_722, 122_018, 1_182_722],
                [279_036, 691_200, 152_370, 412_164],
                [94_712, 322_552, 94_490, 133_128],
            ]
        );
        assert_eq!(most, 28);
    }

    #[test]
    fn the_answer_depends_on_the_equality_of_tokens_only() {
        // O9: renaming the tokens one to one, one that reverses their order included, gives the
        // same value; and law 9, tokens are compared whole.
        for a in every(3, 4) {
            for b in every(3, 4) {
                let rename =
                    |s: &[u8], f: fn(u8) -> u8| s.iter().map(|&x| f(x)).collect::<Vec<u8>>();
                let maps: [fn(u8) -> u8; 3] =
                    [|x| 200 - x, |x| (x + 1) % 3, |x| [2, 0, 1][x as usize]];
                for f in maps {
                    let (c, d) = (rename(&a, f), rename(&b, f));
                    for w in 1..=3 {
                        assert_eq!(overlap(&a, &b, w, ROOM), overlap(&c, &d, w, ROOM));
                    }
                    assert_eq!(common_runs(&a, &b, 1, ROOM), common_runs(&c, &d, 1, ROOM));
                }
            }
        }
        let (first, second) = (["ab", "c"], ["a", "bc"]);
        assert_eq!(common_runs(&first, &second, 1, ROOM).unwrap().count(), 0);
        let o = overlap(&first, &second, 1, ROOM).unwrap();
        assert_eq!(
            (
                o.first_distinct(),
                o.second_distinct(),
                o.shared(),
                o.pairs()
            ),
            (2, 2, 0, 0)
        );
    }

    #[test]
    fn the_shared_runs_are_refused_in_order_and_in_their_words() {
        // R1, before the product.
        let reason = outside(common_runs(&["a"], &["a"], 0, 9), OP_RUNS);
        assert_eq!(
            reason,
            "the least length is 0, and a shared run has at least 1 token"
        );
        outside(common_runs(&["a"], &["a"], 0, 0), OP_RUNS);
        // R2: one token against one token passes at 4 cells and is refused at 3.
        assert_eq!(
            common_runs(&["a"], &["a"], 1, 4).unwrap().runs(),
            [(0, 0, 1)]
        );
        let reason = outside(common_runs(&["a"], &["a"], 1, 3), OP_RUNS);
        assert_eq!(
            reason,
            "sequences of 1 and 1 tokens make a table of 4 cells, and the limit is 3"
        );
        // One cell is one cell.
        let reason = outside(common_runs::<&str>(&[], &[], 1, 0), OP_RUNS);
        assert_eq!(
            reason,
            "sequences of 0 and 0 tokens make a table of 1 cell, and the limit is 0"
        );
        let reason = outside(common_length::<&str>(&[], &[], 0), OP);
        assert_eq!(
            reason,
            "sequences of 0 and 0 tokens make a table of 1 cell, and the limit is 0"
        );
        assert_eq!(
            common_runs::<&str>(&[], &[], 1, 1).unwrap().text(),
            "shared-runs\nleast 1\nfirst 0\nsecond 0\n"
        );
        // A product past 128 bits: tokens of no size take no memory.
        let most = [(); usize::MAX];
        let reason = outside(common_runs(&most[..], &most[..], 1, ROOM), OP_RUNS);
        if usize::BITS == 64 {
            assert!(reason.contains("more than 2^128 - 1 cells"), "{reason}");
        }
        // The least length past both sequences, or u64::MAX: no run.
        assert_eq!(common_runs(&["a"], &["a"], TOP, ROOM).unwrap().count(), 0);
        assert_eq!(common_runs(&["a"], &["a"], 2, ROOM).unwrap().longest(), 0);
        // All tokens equal, no token shared, one token.
        let same = vec![7u8; 6];
        let all = common_runs(&same, &same, 1, ROOM).unwrap();
        assert_eq!((all.count(), all.window_pairs(1).unwrap()), (11, 36));
        assert_eq!(
            common_runs(&[1u8, 2], &[3u8, 4], 1, ROOM).unwrap().count(),
            0
        );
        // The refusals of the other functions are unchanged in their words.
        let reason = outside(edit_distance(&["a"], &["b"], 3), OP);
        assert!(reason.contains("4 cells"), "{reason}");
    }

    /// `(ab)^1024 d` against `(ac)^1024 d`, or without the `d`s: every `a` meets every `a` in a run
    /// of one token, and the two `d`s make one more.
    fn many(with_end: bool) -> (Vec<u8>, Vec<u8>) {
        let (mut first, mut second) = ([0u8, 1].repeat(1024), [0u8, 2].repeat(1024));
        if with_end {
            first.push(3);
            second.push(3);
        }
        (first, second)
    }

    #[test]
    fn more_than_the_most_runs_is_refused_with_no_partial_value() {
        let (first, second) = many(true);
        let reason = outside(common_runs(&first, &second, 1, ROOM), OP_RUNS);
        assert_eq!(
            reason,
            "the sequences share more than 1048576 runs of a length of at least 1, the most a value \
             holds; a greater least length gives fewer"
        );
        // A greater least length gives fewer: none here.
        assert_eq!(common_runs(&first, &second, 2, ROOM).unwrap().count(), 0);
        let (first, second) = many(false);
        let runs = common_runs(&first, &second, 1, ROOM).unwrap();
        assert_eq!((runs.count(), runs.longest()), (MAX_RUNS, 1));
        assert_eq!(runs.runs()[..2], [(0, 0, 1), (0, 2, 1)]);
        assert_eq!(runs.window_pairs(1), Ok(MAX_RUNS));
        if !cfg!(debug_assertions) {
            assert_eq!(runs.check(&first, &second), Ok(()));
            assert_eq!(SharedRuns::read(&runs.text()).unwrap(), runs);
        }
    }

    #[test]
    fn a_value_of_runs_is_held_to_its_form() {
        // R4.
        let reason = outside(SharedRuns::new(0, 1, 1, &[]), OP_RUNS);
        assert_eq!(
            reason,
            "the least length is 0, and a shared run has at least 1 token"
        );
        let runs: Vec<(u64, u64, u64)> = (0..=MAX_RUNS).map(|i| (i, 0, 1)).collect();
        let reason = outside(SharedRuns::new(1, MAX_RUNS + 1, 1, &runs), OP_RUNS);
        assert_eq!(
            reason,
            "1048577 runs are more than 1048576, the most a value holds"
        );
        assert_eq!(
            SharedRuns::new(1, MAX_RUNS + 1, 1, &runs[..MAX_RUNS as usize])
                .unwrap()
                .count(),
            MAX_RUNS
        );
        let reason = outside(SharedRuns::new(2, 3, 3, &[(0, 0, 1)]), OP_RUNS);
        assert_eq!(
            reason,
            "run 1 has a length of 1, less than the least length, 2"
        );
        let reason = outside(SharedRuns::new(1, 3, 3, &[(2, 0, 2)]), OP_RUNS);
        assert_eq!(
            reason,
            "run 1 ends at 4 of the first sequence and 2 of the second, past the lengths of the \
             sequences, 3 and 3"
        );
        let reason = outside(SharedRuns::new(1, 3, 3, &[(1, 0, 1), (0, 1, 1)]), OP_RUNS);
        assert_eq!(
            reason,
            "run 2 does not come after run 1 in the order of the two positions"
        );
        outside(SharedRuns::new(1, 3, 3, &[(0, 0, 1), (0, 0, 1)]), OP_RUNS);
        // R5.
        let end = Err(Error::Overflow {
            operation: OP_RUN_END,
        });
        assert_eq!(SharedRuns::new(1, TOP, TOP, &[(TOP, 0, 1)]), end);
        assert_eq!(SharedRuns::new(1, TOP, TOP, &[(0, TOP, 1)]), end);
        assert!(SharedRuns::new(1, TOP, TOP, &[(TOP - 1, 0, 1)]).is_ok());
        let longest = SharedRuns::new(1, TOP, TOP, &[(0, 0, TOP)]).unwrap();
        assert_eq!((longest.longest(), longest.window_pairs(1)), (TOP, Ok(TOP)));
        assert_eq!(longest.window_pairs(TOP), Ok(1));
        assert_eq!(SharedRuns::read(&longest.text()).unwrap(), longest);
        // R6.
        let reason = outside(
            SharedRuns::new(2, 5, 5, &[]).unwrap().window_pairs(1),
            OP_RUNS,
        );
        assert_eq!(reason, "the runs are those of a length of at least 2, so they do not count the windows of width 1");
        let reason = outside(
            SharedRuns::new(1, 5, 5, &[]).unwrap().window_pairs(0),
            OP_RUNS,
        );
        assert_eq!(reason, "a window has at least 1 token, and the width is 0");
        let two = SharedRuns::new(1, TOP, TOP, &[(0, 0, TOP), (0, 1, TOP - 1)]).unwrap();
        assert_eq!(
            two.window_pairs(1),
            Err(Error::Overflow {
                operation: OP_WINDOW_PAIRS
            })
        );
        assert_eq!(two.window_pairs(TOP - 1), Ok(3));
    }

    #[test]
    fn only_the_canonical_text_of_runs_is_read() {
        let text = "shared-runs\nleast 1\nfirst 3\nsecond 3\nrun 0 1 2\nrun 2 0 1\n";
        assert_eq!(SharedRuns::read(text).unwrap().text(), text);
        for (text, lines) in [
            ("shared-runs\nleast 0\nfirst 1\nsecond 1\n", vec![2]),
            ("shared-runs\nleast 1\nfirst 3\nsecond 3\nrun 1 0 1\nrun 0 1 1\n", vec![6]),
            ("shared-runs\nleast 1\nfirst 3\nsecond 3\nrun 0 0 1\nrun 0 0 1\n", vec![6]),
            ("shared-runs\nleast 2\nfirst 3\nsecond 3\nrun 0 0 1\n", vec![5]),
            ("shared-runs\nleast 1\nfirst 3\nsecond 3\nrun 2 0 2\n", vec![5]),
            ("shared-runs\nleast 1\nfirst 18446744073709551615\nsecond 1\nrun 18446744073709551615 0 1\n", vec![5]),
            ("shared-runs\nleast 01\nfirst 1\nsecond 1\n", vec![2]),
            ("shared-runs\nleast +1\nfirst 1\nsecond 1\n", vec![2]),
            ("shared-runs\nleast 1\nfirst -1\nsecond 1\n", vec![3]),
            ("shared-runs\nleast 1\nfirst 1\nsecond 18446744073709551616\n", vec![4]),
            ("shared-runs\nleast 1\nfirst 1\nsecond 1", vec![4]),
            ("shared-runs\nleast 1\nfirst 1\nsecond 1\n\n", vec![5]),
            ("shared-runs\nleast 1\nfirst 1\nsecond 1\nrun 0 0 1 \n", vec![5]),
            ("shared-runs\nleast 1\nfirst 1\nsecond 1\nrun 0  0 1\n", vec![5]),
            ("shared-runs\nleast 1\nfirst 1\nsecond 1\nrun 0 0\n", vec![5]),
            ("shared-runs\nleast 1\nfirst 1\nsecond 1\nRun 0 0 1\n", vec![5]),
            ("shared-runs\r\nleast 1\r\nfirst 1\r\nsecond 1\r\n", vec![1, 2, 3, 4]),
            ("Shared-runs\nleast 1\nfirst 1\nsecond 1\n", vec![1]),
            ("shared-runs\nfirst 1\nsecond 1\n", vec![2, 3, 4]),
            ("", vec![1, 1, 2, 3, 4]),
        ] {
            assert_eq!(grammar(SharedRuns::read(text)), lines, "{text:?}");
        }
    }

    #[test]
    fn a_forged_run_is_refused_and_a_true_one_taken_out_passes() {
        // R8, membership first.
        let reason = outside(
            SharedRuns::new(1, 2, 2, &[])
                .unwrap()
                .check(&["a"], &["a", "b"]),
            OP_RUNS,
        );
        assert_eq!(
            reason,
            "the runs are of sequences of 2 and 2 tokens, and the sequences have 1 and 2"
        );
        let reason = outside(
            SharedRuns::new(1, 1, 1, &[(0, 0, 1)])
                .unwrap()
                .check(&["a"], &["b"]),
            OP_RUNS,
        );
        assert_eq!(reason, "run 1, at 0 of the first sequence and 0 of the second, holds two unequal tokens, at 0 and 0");
        let ab = ["a", "b"];
        let reason = outside(
            SharedRuns::new(1, 2, 2, &[(1, 1, 1)])
                .unwrap()
                .check(&ab, &ab),
            OP_RUNS,
        );
        assert_eq!(
            reason,
            "run 1, at 1 of the first sequence and 1 of the second, can be extended on the left"
        );
        let reason = outside(
            SharedRuns::new(1, 2, 2, &[(0, 0, 1)])
                .unwrap()
                .check(&ab, &ab),
            OP_RUNS,
        );
        assert_eq!(
            reason,
            "run 1, at 0 of the first sequence and 0 of the second, can be extended on the right"
        );
        // Every forgery of item by item on example 1 at least 1: lengthened, shortened on either
        // side, moved, a length changed; each refused by the constructor or the check. Taking a
        // true run out passes.
        let (a, b) = (chars("ABCABBA"), chars("CBABAC"));
        let truth = common_runs(&a, &b, 1, ROOM).unwrap();
        let (m, n) = (truth.first_len(), truth.second_len());
        let refused =
            |runs: &[(u64, u64, u64)], m: u64, n: u64| match SharedRuns::new(1, m, n, runs) {
                Err(_) => true,
                Ok(value) => value.check(&a, &b).is_err(),
            };
        for at in 0..truth.runs().len() {
            let (i, j, l) = truth.runs()[at];
            let mut forgeries: Vec<(u64, u64, u64)> =
                vec![(i, j, l + 1), (i + 1, j, l), (i, j + 1, l)];
            if l > 1 {
                forgeries.extend([(i, j, l - 1), (i + 1, j + 1, l - 1)]);
            }
            if i > 0 && j > 0 {
                forgeries.push((i - 1, j - 1, l + 1));
            }
            for forged in forgeries {
                let mut runs = truth.runs().to_vec();
                runs[at] = forged;
                runs.sort_unstable();
                assert!(refused(&runs, m, n), "{forged:?}");
            }
            let mut fewer = truth.runs().to_vec();
            fewer.remove(at);
            assert_eq!(
                SharedRuns::new(1, m, n, &fewer).unwrap().check(&a, &b),
                Ok(())
            );
        }
        assert!(refused(truth.runs(), m + 1, n));
        assert!(refused(truth.runs(), m, n + 1));
    }

    #[test]
    fn the_overlap_is_refused_in_order_and_in_its_words() {
        // R9.
        let reason = outside(overlap(&["a"], &["a"], 0, 9), OP_OVERLAP);
        assert_eq!(reason, "a window has at least 1 token, and the width is 0");
        assert!(overlap(&["a"], &["a"], 1, 2).is_ok());
        let reason = outside(overlap(&["a"], &["a"], 1, 1), OP_OVERLAP);
        assert_eq!(
            reason,
            "the count of windows, 2, times the width, 1, is 2, and the limit is 1"
        );
        // No window on either side passes at no cells; a width of u64::MAX has no window.
        assert_eq!(overlap::<&str>(&[], &[], 1, 0).unwrap().either(), 0);
        let none = overlap(&["a", "b"], &["a"], TOP, 0).unwrap();
        assert_eq!(
            (none.first_windows(), none.pairs(), none.width()),
            (0, 0, TOP)
        );
        assert_eq!(none.text(), "overlap\nwidth 18446744073709551615\nfirst 2\nsecond 1\nfirst-distinct 0\nsecond-distinct 0\nshared 0\npairs 0\n");
        // More windows than the ceiling, whatever the caller states, before any work.
        let (long, short) = (vec![0u8; 2_097_153], vec![0u8; 2_097_152]);
        let reason = outside(overlap(&long, &short, 1, ROOM), OP_OVERLAP);
        assert_eq!(reason, "the count of windows of width 1 in the two sequences, 4194305, passes 4194304, the most that is read");
        // One window fewer is read, and a width that widens the windows lowers their count under
        // the ceiling: release build only.
        if !cfg!(debug_assertions) {
            assert_eq!(
                overlap(&long, &short, 3, ROOM).unwrap().first_windows(),
                2_097_151
            );
            let all = overlap(&short, &short, 1, ROOM).unwrap();
            assert_eq!(
                (all.first_distinct(), all.shared(), all.pairs()),
                (1, 1, 1 << 42)
            );
            assert_eq!(all.first_windows() + all.second_windows(), MAX_WINDOWS);
        }
    }

    #[test]
    fn an_overlap_is_held_to_its_form() {
        // R10.
        let reason = outside(Overlap::new(0, 1, 1, 0, 0, 0, 0), OP_OVERLAP);
        assert_eq!(reason, "a window has at least 1 token, and the width is 0");
        let reason = outside(Overlap::new(1, 2, 2, 3, 1, 1, 1), OP_OVERLAP);
        assert_eq!(
            reason,
            "the first sequence's count of different windows, 3, passes its count of windows, 2"
        );
        let reason = outside(Overlap::new(1, 2, 2, 1, 1, 1, 0), OP_OVERLAP);
        assert_eq!(
            reason,
            "the count of shared windows, 1, passes the count of window pairs, 0"
        );
        let reason = outside(Overlap::new(1, 2, 2, 0, 1, 0, 0), OP_OVERLAP);
        assert_eq!(reason, "the first sequence's count of different windows is 0 and its count of windows 2: one is 0 exactly when the other is");
        outside(Overlap::new(1, 2, 0, 1, 1, 0, 0), OP_OVERLAP);
        let reason = outside(Overlap::new(1, 2, 2, 2, 1, 2, 2), OP_OVERLAP);
        assert_eq!(
            reason,
            "the count of shared windows, 2, passes a count of different windows, 2 or 1"
        );
        let reason = outside(Overlap::new(1, 2, 2, 1, 1, 0, 1), OP_OVERLAP);
        assert_eq!(
            reason,
            "no window is shared, and the count of window pairs is 1, where it is then 0"
        );
        let reason = outside(Overlap::new(1, 2, 2, 1, 1, 1, 5), OP_OVERLAP);
        assert_eq!(
            reason,
            "the count of window pairs, 5, passes the product of the two counts of windows, 4"
        );
        assert_eq!(
            Overlap::new(1, TOP, TOP, TOP, TOP, 0, 0),
            Err(Error::Overflow {
                operation: OP_COUNTS
            })
        );
        let top = Overlap::new(1, TOP, TOP, TOP, TOP, TOP, TOP).unwrap();
        assert_eq!((top.either(), top.first_windows()), (TOP, TOP));
        assert_eq!(top.resemblance(), Ok(Rational::new(1, 1).unwrap()));
        assert_eq!(top.first_contained(), Ok(Rational::new(1, 1).unwrap()));
        assert_eq!(Overlap::read(&top.text()).unwrap(), top);
        let half = Overlap::new(TOP, TOP, TOP, 1, 1, 1, 1).unwrap();
        assert_eq!((half.first_windows(), half.second_windows()), (1, 1));
        // R11.
        let empty = overlap::<&str>(&[], &[], 1, 0).unwrap();
        let reason = outside(empty.resemblance(), OP_OVERLAP);
        assert_eq!(
            reason,
            "neither sequence has a window, so the resemblance has no denominator"
        );
        outside(empty.first_contained(), OP_OVERLAP);
        outside(empty.second_contained(), OP_OVERLAP);
        let reason = outside(
            overlap(&["a"], &["a"], 2, 0).unwrap().first_contained(),
            OP_OVERLAP,
        );
        assert_eq!(
            reason,
            "the first sequence has no window, so its containment has no denominator"
        );
        let one_side = overlap::<&str>(&[], &["a", "b", "c"], 1, 3).unwrap();
        assert_eq!(one_side.resemblance(), Ok(Rational::new(0, 1).unwrap()));
        assert_eq!(
            one_side.second_contained(),
            Ok(Rational::new(0, 1).unwrap())
        );
        let reason = outside(one_side.first_contained(), OP_OVERLAP);
        assert!(
            reason.starts_with("the first sequence has no window"),
            "{reason}"
        );
    }

    #[test]
    fn only_the_canonical_text_of_an_overlap_is_read() {
        let text = "overlap\nwidth 2\nfirst 7\nsecond 6\nfirst-distinct 5\nsecond-distinct 4\nshared 2\npairs 4\n";
        assert_eq!(Overlap::read(text).unwrap().text(), text);
        for (text, lines) in [
            (text.replace("width 2", "width 02"), vec![2]),
            (text.replace("width 2", "width 0"), vec![8]),
            (text.replace("pairs 4", "pairs 0"), vec![8]),
            (
                text.replace("shared 2\npairs 4", "shared 1\npairs 0"),
                vec![8],
            ),
            (text.replace("first 7", "first +7"), vec![3]),
            (
                text.replace("second 6", "second 18446744073709551616"),
                vec![4],
            ),
            (text.replace("overlap\n", "Overlap\n"), vec![1]),
            (text.replace("first-distinct", "first_distinct"), vec![5]),
            (text.replace("pairs 4\n", "pairs 4"), vec![8]),
            (text.replace("pairs 4\n", "pairs 4\n\n"), vec![9]),
            (text.replace("pairs 4\n", "pairs 4\nrun 0 0 1\n"), vec![9]),
            (text.replace("shared 2\n", ""), vec![7, 8]),
            (text.replace('\n', "\r\n"), vec![1, 2, 3, 4, 5, 6, 7, 8]),
            (text.replace("width 2", "width  2"), vec![2]),
            (String::new(), vec![1, 1, 2, 3, 4, 5, 6, 7, 8]),
        ] {
            assert_eq!(grammar(Overlap::read(&text)), lines, "{text:?}");
        }
    }

    #[test]
    fn the_two_checkers_of_an_overlap_refuse_a_forged_count() {
        let (a, b) = (chars("ABCABBA"), chars("CBABAC"));
        let value = overlap(&a, &b, 2, ROOM).unwrap();
        // R12: the lengths first, then the work, then each count.
        let (k, s) = (chars("kitten"), chars("sitting"));
        let reason = outside(value.check(&k, &s, 0), OP_OVERLAP);
        assert_eq!(
            reason,
            "the overlap is of sequences of 7 and 6 tokens, and the sequences have 6 and 7"
        );
        let reason = outside(value.check(&a, &b, 241), OP_OVERLAP);
        assert_eq!(reason, "the count of windows, 11, squared and times the width, 2, is 242, and the limit is 241");
        assert_eq!(value.check(&a, &b, 242), Ok(()));
        let forged = Overlap::new(2, 7, 6, 5, 4, 1, 4).unwrap();
        let reason = outside(forged.check(&a, &b, ROOM), OP_OVERLAP);
        assert_eq!(
            reason,
            "the overlap's shared is 1, and a direct count gives 2"
        );
        assert_eq!(
            overlap::<&str>(&[], &[], 1, 0)
                .unwrap()
                .check::<&str>(&[], &[], 0),
            Ok(())
        );
        // Each count raised by one, and lowered by one where it is not 0, on every example and
        // width: refused by the constructor or by the check. A width changed where the counts
        // differ: refused; where they are the same it is the true value and passes.
        for (a, b, _, widths) in examples() {
            for (width, ..) in widths {
                let o = overlap(&a, &b, width, ROOM).unwrap();
                let c = [
                    o.first_distinct(),
                    o.second_distinct(),
                    o.shared(),
                    o.pairs(),
                ];
                for at in 0..4 {
                    for delta in [1i64, -1] {
                        if c[at] == 0 && delta < 0 {
                            continue;
                        }
                        let mut d = c;
                        d[at] = (c[at] as i64 + delta) as u64;
                        let refused = match Overlap::new(
                            width,
                            o.first_len(),
                            o.second_len(),
                            d[0],
                            d[1],
                            d[2],
                            d[3],
                        ) {
                            Err(_) => true,
                            Ok(f) => f.check(&a, &b, ROOM).is_err(),
                        };
                        assert!(refused, "{a:?} {b:?} {width} {at} {delta}");
                    }
                }
                let widened = Overlap::new(
                    width + 1,
                    o.first_len(),
                    o.second_len(),
                    c[0],
                    c[1],
                    c[2],
                    c[3],
                );
                let truth = overlap(&a, &b, width + 1, ROOM).unwrap();
                match widened {
                    Ok(f) if f == truth => assert_eq!(f.check(&a, &b, ROOM), Ok(())),
                    Ok(f) => assert!(f.check(&a, &b, ROOM).is_err()),
                    Err(_) => {}
                }
            }
        }
        // abcabc against xyzxyz: widths 1 and 2 give the same four counts.
        let (x, y) = (chars("abcabc"), chars("xyzxyz"));
        let one = overlap(&x, &y, 1, ROOM).unwrap();
        let moved = Overlap::new(
            2,
            6,
            6,
            one.first_distinct(),
            one.second_distinct(),
            one.shared(),
            one.pairs(),
        )
        .unwrap();
        assert_eq!(moved.check(&x, &y, ROOM), Ok(()));
        // R13: the lengths, then the least length, then the count.
        let runs = |a: &[String], b: &[String], least| common_runs(a, b, least, ROOM).unwrap();
        let reason = outside(value.check_runs(&runs(&k, &s, 1)), OP_OVERLAP);
        assert_eq!(
            reason,
            "the runs are of sequences of 6 and 7 tokens, and the overlap of 7 and 6"
        );
        let reason = outside(value.check_runs(&runs(&a, &b, 3)), OP_OVERLAP);
        assert_eq!(reason, "the runs are those of a length of at least 3, so they do not count the windows of width 2");
        let pairs3 = Overlap::new(2, 7, 6, 5, 4, 2, 3).unwrap();
        let reason = outside(pairs3.check_runs(&runs(&a, &b, 2)), OP_OVERLAP);
        assert_eq!(
            reason,
            "the overlap's count of window pairs is 3, and the runs give 4"
        );
        // A refusal of the runs' count is returned as it is.
        let wide = SharedRuns::new(1, TOP, TOP, &[(0, 0, TOP), (0, 1, TOP - 1)]).unwrap();
        let big = Overlap::new(1, TOP, TOP, 1, 1, 1, TOP).unwrap();
        assert_eq!(
            big.check_runs(&wide),
            Err(Error::Overflow {
                operation: OP_WINDOW_PAIRS
            })
        );
    }

    #[test]
    fn a_recount_past_128_bits_of_work_is_refused_and_never_wraps() {
        // Tokens of no size can be as many as a word counts: on a 64-bit target the windows of
        // both sequences then pass 2^64, and their square passes 2^128 before the width is taken.
        let none = [(); usize::MAX];
        let top = usize::MAX as u64;
        let value = Overlap::new(1, top, top, 1, 1, 1, 1).unwrap();
        let reason = outside(value.check(&none, &none, ROOM), OP_OVERLAP);
        let total = 2 * u128::from(top);
        let work = total
            .checked_mul(total)
            .map_or("more than 2^128 - 1".to_string(), |w| w.to_string());
        assert_eq!(
            reason,
            format!(
                "the count of windows, {total}, squared and times the width, 1, is {work}, and \
                 the limit is {ROOM}"
            )
        );
        let wide = Overlap::new(1 << 63, top, top, 1, 1, 1, 1).unwrap();
        assert!(outside(wide.check(&none, &none, ROOM), OP_OVERLAP).contains("more than"));
    }

    /// The text of the function or method whose signature starts with `start`, from the first
    /// match after `after`, to the first line that closes it at its own indent.
    fn body<'a>(source: &'a str, after: &str, start: &str) -> &'a str {
        let from = source.find(after).expect("the impl") + after.len();
        let at = from + source[from..].find(start).expect("the signature");
        let indent = source[..at].rsplit('\n').next().unwrap_or("");
        let close = format!("\n{indent}}}");
        let end = at + source[at..].find(&close).expect("its end");
        &source[at..end]
    }

    #[test]
    fn the_checkers_call_nothing_of_what_they_check() {
        let source = include_str!("align.rs");
        for text in [
            source.to_string(),
            source.replace("\r\n", "\n").replace('\n', "\r\n"),
        ] {
            let checkers = [
                body(&text, "impl SharedRuns {", "pub fn check<"),
                body(&text, "impl Overlap {", "pub fn check<"),
                body(&text, "impl Overlap {", "pub fn check_runs("),
            ];
            for checker in checkers {
                assert!(checker.len() > 200, "{checker}");
                for name in [
                    "common_runs(",
                    "overlap(",
                    "diagonals(",
                    "admit(",
                    "refuse(",
                    "sort",
                    "Vec",
                    "push(",
                    "collect",
                    "cmp(",
                ] {
                    assert!(!checker.contains(name), "{name} in {checker}");
                }
            }
            let lines = |checker: &str| checker.lines().count();
            // The budgets: 40, 50 and 25 lines, the signature and the closing line counted.
            assert!(lines(checkers[0]) < 40, "{}", lines(checkers[0]));
            assert!(lines(checkers[1]) < 50, "{}", lines(checkers[1]));
            assert!(lines(checkers[2]) < 25, "{}", lines(checkers[2]));
        }
    }
}
