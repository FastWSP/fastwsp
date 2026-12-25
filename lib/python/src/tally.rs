//! The binding of `fastwsp::ground::tally`.

use super::{fraction, locked, refused, Count, Exact, PyLogLikelihood, Signed};
use fastwsp::ground::tally;
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use std::sync::Mutex;

/// The ordered pairs of tokens within a reach (TALLY-PAIRS), as a fold that can be cut anywhere
/// and merged. `PairFold(reach, budget)` is the empty fold: a reach from 1 to 1024, and a budget
/// of entries, an entry being a distinct token or a distinct pair. `push(tokens)` takes a list of
/// `str`, each of at most 65,535 bytes of UTF-8, whole or not at all; `cut()` marks a place no
/// pair crosses; `merge(other)` adds the fold of what follows and counts the pairs across the
/// join. A call that would pass the budget raises `BudgetSpent` and the fold is as it was.
/// `pair(first, second)` is how often `second` followed `first` within the reach. `bytes()` is
/// the fold's one byte form, `digest()` its SHA-256, and `PairFold.read(data, budget)` reads it
/// back: a check of form, not of truth, which is `check_pairs`'s.
#[pyclass(frozen, module = "fastwsp.ground.tally", name = "PairFold")]
struct PyPairFold(Mutex<tally::PairFold>);

#[pymethods]
impl PyPairFold {
    #[new]
    fn new(reach: Count<u32>, budget: Count<u32>) -> PyResult<Self> {
        tally::PairFold::new(reach.0, budget.0)
            .map(|f| Self(Mutex::new(f)))
            .map_err(refused)
    }

    /// Takes a list of tokens, in order, whole or not at all.
    fn push(&self, tokens: Vec<String>) -> PyResult<()> {
        let pushed = locked(&self.0).push(&tokens);
        pushed.map_err(refused)
    }

    /// Marks a cut: a place no pair crosses.
    fn cut(&self) -> PyResult<()> {
        let cut = locked(&self.0).cut();
        cut.map_err(refused)
    }

    /// Merges the fold of what follows, a fold of the same reach, into this one.
    fn merge(&self, other: &PyPairFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The reach.
    fn reach(&self) -> u32 {
        locked(&self.0).reach()
    }

    /// The budget of entries.
    fn budget(&self) -> u32 {
        locked(&self.0).budget()
    }

    /// The tokens taken.
    fn tokens(&self) -> u64 {
        locked(&self.0).tokens()
    }

    /// The cuts marked.
    fn cuts(&self) -> u64 {
        locked(&self.0).cuts()
    }

    /// The entries held: distinct tokens and distinct pairs.
    fn entries(&self) -> u32 {
        locked(&self.0).entries()
    }

    /// How many times a token was taken; 0 when it never was.
    fn count(&self, token: &str) -> u64 {
        locked(&self.0).count(token)
    }

    /// How many times `second` followed `first` within the reach; 0 when it never did.
    fn pair(&self, first: &str, second: &str) -> u64 {
        locked(&self.0).pair(first, second)
    }

    /// The first tokens of the first stretch, at most `reach` of them.
    fn head(&self) -> Vec<String> {
        locked(&self.0).head()
    }

    /// The last tokens of the last stretch, at most `reach` of them.
    fn tail(&self) -> Vec<String> {
        locked(&self.0).tail()
    }

    /// Every token with its count, ascending by the token's bytes.
    fn ones(&self) -> Vec<(String, u64)> {
        locked(&self.0).ones()
    }

    /// Every pair with its count, ascending by the bytes of the first token, then the second.
    fn pairs(&self) -> Vec<(String, String, u64)> {
        locked(&self.0).pairs()
    }

    /// The fold's one byte form. The budget is not written.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &locked(&self.0).bytes())
    }

    /// The SHA-256 of `bytes()`, in lower-case hex.
    fn digest(&self) -> String {
        locked(&self.0).digest()
    }

    /// The fold these bytes write, held under a budget. Refused with `OutsideDomain` where they
    /// are not a fold's bytes, and with `BudgetSpent` where it holds more entries than `budget`.
    #[staticmethod]
    fn read(data: &[u8], budget: Count<u32>) -> PyResult<Self> {
        tally::PairFold::read(data, budget.0)
            .map(|f| Self(Mutex::new(f)))
            .map_err(refused)
    }

    fn __eq__(&self, other: &PyPairFold) -> bool {
        let theirs = locked(&other.0).clone();
        *locked(&self.0) == theirs
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!(
            "PairFold(reach={}, budget={}, tokens={}, cuts={}, entries={})",
            f.reach(),
            f.budget(),
            f.tokens(),
            f.cuts(),
            f.entries()
        )
    }
}

/// Whether a `PairFold` is the fold of these marks at this reach (TALLY-PAIRS): `marks` is a list
/// of `str`, with `None` for a cut. Counted again from the marks; it answers on any input.
#[pyfunction]
fn tally_check_pairs(marks: Vec<Option<String>>, reach: Count<u32>, fold: &PyPairFold) -> bool {
    tally::check_pairs(&marks, reach.0, &locked(&fold.0))
}

/// The frequent tokens under a fixed number of counters (TALLY-HEAVY), each count with its bound:
/// the summary of Misra and Gries, merged as Agarwal and others merge it. `HeavyFold(counters)`
/// is the empty fold, with 1 to 1,048,576 counters. `push(tokens)` takes a list of `str`, each of
/// at most 65,535 bytes of UTF-8, whole or not at all; `merge(other)` adds another fold of the
/// same number of counters, and is commutative but not associative. For every token of the input
/// `floor(token)` is never above its true count and `ceiling(token)`, which is `floor` and
/// `slack()` together, never below it. `bytes()` is the fold's one byte form, `digest()` its
/// SHA-256, and `HeavyFold.read(data)` reads it back: a check of form, not of truth, which is
/// `check_heavy`'s.
#[pyclass(frozen, module = "fastwsp.ground.tally", name = "HeavyFold")]
struct PyHeavyFold(Mutex<tally::HeavyFold>);

#[pymethods]
impl PyHeavyFold {
    #[new]
    fn new(counters: Count<u32>) -> PyResult<Self> {
        tally::HeavyFold::new(counters.0)
            .map(|f| Self(Mutex::new(f)))
            .map_err(refused)
    }

    /// Takes a list of tokens, one after another, whole or not at all.
    fn push(&self, tokens: Vec<String>) -> PyResult<()> {
        let pushed = locked(&self.0).push(&tokens);
        pushed.map_err(refused)
    }

    /// Merges another fold of the same number of counters into this one.
    fn merge(&self, other: &PyHeavyFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The number of counters.
    fn counters(&self) -> u32 {
        locked(&self.0).counters()
    }

    /// The tokens taken, over every fold merged in.
    fn seen(&self) -> u64 {
        locked(&self.0).seen()
    }

    /// The sum of the counters.
    fn kept(&self) -> u64 {
        locked(&self.0).kept()
    }

    /// How far below its true count a count may be: `(seen − kept) // (counters + 1)`.
    fn slack(&self) -> u64 {
        locked(&self.0).slack()
    }

    /// A token's counter, 0 when it holds none: never above its true count.
    fn floor(&self, token: &str) -> u64 {
        locked(&self.0).floor(token)
    }

    /// `floor(token) + slack()`: never below the token's true count.
    fn ceiling(&self, token: &str) -> u64 {
        locked(&self.0).ceiling(token)
    }

    /// The tokens holding a counter, each with it: the greatest count first, then by bytes.
    fn items(&self) -> Vec<(String, u64)> {
        locked(&self.0).items()
    }

    /// The fold's one byte form.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &locked(&self.0).bytes())
    }

    /// The SHA-256 of `bytes()`, in lower-case hex.
    fn digest(&self) -> String {
        locked(&self.0).digest()
    }

    /// The fold these bytes write. Refused with `OutsideDomain` where they are not a fold's
    /// bytes.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        tally::HeavyFold::read(data)
            .map(|f| Self(Mutex::new(f)))
            .map_err(refused)
    }

    fn __eq__(&self, other: &PyHeavyFold) -> bool {
        let theirs = locked(&other.0).clone();
        *locked(&self.0) == theirs
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!(
            "HeavyFold(counters={}, seen={}, kept={})",
            f.counters(),
            f.seen(),
            f.kept()
        )
    }
}

/// Whether a `HeavyFold` holds its bound on these tokens (TALLY-HEAVY): counted again from the
/// tokens. A fold made by pushes and one made by merging parts are accepted alike; it answers on
/// any input.
#[pyfunction]
fn tally_check_heavy(tokens: Vec<String>, fold: &PyHeavyFold) -> bool {
    tally::check_heavy(&tokens, &locked(&fold.0))
}

/// The association ratio of two words from their counts (TALLY-ASSOCIATION; Church & Hanks 1990):
/// `Association(pair, first, second, tokens, reach)` holds how often the second word followed the
/// first within the reach, how often each occurs, how many tokens were counted, and the reach, a
/// window of w words being a reach of w − 1. The ratio, `pair·tokens / (first·second)`, is exact;
/// `information()` is two `Fraction`s, multiples of 2^-48 at most 2^-44 apart, with log₂ of the
/// ratio between them, and `adjusted()` two at most 20·2^-48 apart with log₂ of the ratio over the
/// reach. `exceeds(bits)` and `order` are decided exactly, with no logarithm. `OutsideDomain`
/// where the reach is outside 1 to 1024, a word never occurs, a word is counted more often than
/// there are tokens, or the pair more often than the reach allows.
#[pyclass(frozen, module = "fastwsp.ground.tally", name = "Association")]
struct PyAssociation(tally::Association);

#[pymethods]
impl PyAssociation {
    #[new]
    fn new(
        pair: Count<u64>,
        first: Count<u64>,
        second: Count<u64>,
        tokens: Count<u64>,
        reach: Count<u32>,
    ) -> PyResult<Self> {
        tally::Association::new(pair.0, first.0, second.0, tokens.0, reach.0)
            .map(Self)
            .map_err(refused)
    }

    /// The association of two tokens as a `PairFold` counted them, at its reach.
    #[staticmethod]
    fn of(fold: &PyPairFold, first: &str, second: &str) -> PyResult<Self> {
        let made = tally::Association::of(&locked(&fold.0), first, second);
        made.map(Self).map_err(refused)
    }

    /// How often the second word followed the first within the reach.
    fn pair(&self) -> u64 {
        self.0.pair()
    }

    /// How often the first word occurs.
    fn first(&self) -> u64 {
        self.0.first()
    }

    /// How often the second word occurs.
    fn second(&self) -> u64 {
        self.0.second()
    }

    /// How many tokens were counted.
    fn tokens(&self) -> u64 {
        self.0.tokens()
    }

    /// The reach, from 1 to 1024.
    fn reach(&self) -> u32 {
        self.0.reach()
    }

    /// The ratio `pair·tokens / (first·second)` as a `Fraction` in lowest terms.
    fn ratio<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.ratio().map_err(refused)?)
    }

    /// Whether the ratio is above `2**bits`, exactly.
    fn exceeds(&self, bits: Signed) -> PyResult<bool> {
        let bits = i32::try_from(bits.0).map_err(|_| {
            refused(fastwsp::Error::Overflow {
                operation: "the association",
            })
        })?;
        Ok(self.0.exceeds(bits))
    }

    /// Two `Fraction`s with log₂ of the ratio between them.
    fn information<'py>(
        &self,
        py: Python<'py>,
    ) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
        let (lower, upper) = self.0.information().map_err(refused)?;
        Ok((fraction(py, &lower)?, fraction(py, &upper)?))
    }

    /// Two `Fraction`s with log₂ of the ratio over the reach between them.
    fn adjusted<'py>(&self, py: Python<'py>) -> PyResult<(Bound<'py, PyAny>, Bound<'py, PyAny>)> {
        let (lower, upper) = self.0.adjusted().map_err(refused)?;
        Ok((fraction(py, &lower)?, fraction(py, &upper)?))
    }

    /// Dunning's log-likelihood ratio of the same counts, at reach 1 only.
    fn likelihood(&self) -> PyResult<PyLogLikelihood> {
        self.0.likelihood().map(PyLogLikelihood).map_err(refused)
    }

    /// The association's one byte form.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in lower-case hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The association these bytes write. Refused with `OutsideDomain` where they are not an
    /// association's bytes or hold counts `Association` refuses.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        tally::Association::read(data).map(Self).map_err(refused)
    }

    fn __eq__(&self, other: &PyAssociation) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        let a = &self.0;
        format!(
            "Association(pair={}, first={}, second={}, tokens={}, reach={})",
            a.pair(),
            a.first(),
            a.second(),
            a.tokens(),
            a.reach()
        )
    }
}

/// -1, 0 or 1 as the ratio over the reach of `left` is below, equal to or above that of `right`,
/// exactly (TALLY-ASSOCIATION).
#[pyfunction]
fn tally_order(left: &PyAssociation, right: &PyAssociation) -> i8 {
    match tally::order(&left.0, &right.0) {
        std::cmp::Ordering::Less => -1,
        std::cmp::Ordering::Equal => 0,
        std::cmp::Ordering::Greater => 1,
    }
}

/// Whether an `Association` holds the counts of these marks for these two words at its reach
/// (TALLY-ASSOCIATION): `marks` is a list of `str`, with `None` for a cut. Counted again from the
/// marks; it answers on any input.
#[pyfunction]
fn tally_check_association(
    marks: Vec<Option<String>>,
    first: &str,
    second: &str,
    association: &PyAssociation,
) -> bool {
    tally::check_association(&marks, first, second, &association.0)
}

/// Whether `lower` and `upper`, whole multiples of 2^-48 with `lower <= upper`, hold log₂ of the
/// ratio between them, or of the ratio over the reach where `adjusted` (TALLY-ASSOCIATION). The
/// pair must be at least 1. Decided again from the counts: `True` is a proof, `False` means not
/// confirmed. It answers on any exact numbers.
#[pyfunction]
fn tally_check_enclosure(
    association: &PyAssociation,
    adjusted: bool,
    lower: Exact,
    upper: Exact,
) -> bool {
    tally::check_enclosure(&association.0, adjusted, &lower.0, &upper.0)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("tally_PairFold", py.get_type::<PyPairFold>())?;
    m.add_function(wrap_pyfunction!(tally_check_pairs, m)?)?;
    m.add("tally_HeavyFold", py.get_type::<PyHeavyFold>())?;
    m.add_function(wrap_pyfunction!(tally_check_heavy, m)?)?;
    m.add("tally_Association", py.get_type::<PyAssociation>())?;
    m.add_function(wrap_pyfunction!(tally_order, m)?)?;
    m.add_function(wrap_pyfunction!(tally_check_association, m)?)?;
    m.add_function(wrap_pyfunction!(tally_check_enclosure, m)?)?;
    Ok(())
}
