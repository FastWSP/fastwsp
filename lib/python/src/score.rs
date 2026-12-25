//! The binding of `fastwsp::measure::score`.

use super::{fraction, locked, refused, Count, Exact};
use fastwsp::ground::num::Rational;
use fastwsp::measure::score;
use pyo3::prelude::*;
use pyo3::types::PyBytes;
use std::sync::Mutex;

/// Classes given as a list of whole numbers of at least 0.
fn score_labels(labels: Vec<Count<usize>>) -> Vec<usize> {
    labels.into_iter().map(|c| c.0).collect()
}

/// The three counts of one class, or of any two sets (SCORE-CONFUSION): how many are in both,
/// how many only in the given set and how many only in the true set. `precision`, `recall` and
/// `f1` are each one division of them, an exact `Fraction`, and None where the denominator is 0.
/// Refused with `Overflow` where the three counts do not sum within 64 bits.
#[pyclass(frozen, eq, module = "fastwsp.measure.score", name = "ClassCounts")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyScoreClassCounts(score::ClassCounts);

#[pymethods]
impl PyScoreClassCounts {
    #[new]
    fn new(both: Count<u64>, given_only: Count<u64>, true_only: Count<u64>) -> PyResult<Self> {
        score::ClassCounts::new(both.0, given_only.0, true_only.0)
            .map(Self)
            .map_err(refused)
    }

    /// How many are in both the true set and the given set.
    #[getter]
    fn both(&self) -> u64 {
        self.0.both()
    }

    /// How many are in the given set and not in the true set.
    #[getter]
    fn given_only(&self) -> u64 {
        self.0.given_only()
    }

    /// How many are in the true set and not in the given set.
    #[getter]
    fn true_only(&self) -> u64 {
        self.0.true_only()
    }

    /// Precision, `both / (both + given_only)`, or None where nothing was given.
    #[getter]
    fn precision<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.precision().map(|r| fraction(py, &r)).transpose()
    }

    /// Recall, `both / (both + true_only)`, or None where the true set is empty.
    #[getter]
    fn recall<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.recall().map(|r| fraction(py, &r)).transpose()
    }

    /// F1, `2 both / (2 both + given_only + true_only)`, or None where the three counts are 0.
    #[getter]
    fn f1<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.f1().map(|r| fraction(py, &r)).transpose()
    }

    fn __repr__(&self) -> String {
        format!(
            "ClassCounts(both={}, given_only={}, true_only={})",
            self.0.both(),
            self.0.given_only(),
            self.0.true_only()
        )
    }
}

/// One share (precision, recall or F1) over the classes of a table (SCORE-CONFUSION): its sum
/// over the classes where it is defined, how many classes that is, how many classes there are,
/// and the mean both ways, over the defined classes (None where there is none) and over all with
/// an undefined share counted as 0.
#[pyclass(frozen, eq, module = "fastwsp.measure.score", name = "ClassMean")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyScoreClassMean(score::ClassMean);

#[pymethods]
impl PyScoreClassMean {
    /// The sum of the share over the classes where it is defined.
    #[getter]
    fn sum<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.sum())
    }

    /// How many classes have the share defined.
    #[getter]
    fn defined(&self) -> u64 {
        self.0.defined()
    }

    /// How many classes the table has.
    #[getter]
    fn classes(&self) -> u64 {
        self.0.classes()
    }

    /// The mean over the classes where the share is defined, or None where there is none.
    #[getter]
    fn over_defined<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.over_defined().map(|r| fraction(py, &r)).transpose()
    }

    /// The mean over all classes: a share that is not defined counts as 0.
    #[getter]
    fn over_all<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.over_all())
    }

    fn __repr__(&self) -> String {
        format!(
            "ClassMean(sum={}, defined={}, classes={})",
            self.0.sum(),
            self.0.defined(),
            self.0.classes()
        )
    }
}

/// The table of true against given classes (SCORE-CONFUSION): the cell `(truth, given)` counts
/// the items whose true class is `truth` and whose given class is `given`, classes numbered from
/// 0. `add` takes one item, `add_count` a cell's count, `add_all` two lists of classes, `merge`
/// another table of the same classes; any cut and any order of the items gives the same table,
/// the same bytes and the same digest. Its memory is in its classes, never in its items. Refused
/// with `OutsideDomain` for no class or more than 1,024.
#[pyclass(frozen, module = "fastwsp.measure.score", name = "Confusion")]
pub struct PyScoreConfusion(Mutex<score::Confusion>);

impl PyScoreConfusion {
    /// The class of a table of the crate.
    fn of(table: score::Confusion) -> Self {
        Self(Mutex::new(table))
    }
}

#[pymethods]
impl PyScoreConfusion {
    #[new]
    fn new(classes: Count<usize>) -> PyResult<Self> {
        score::Confusion::new(classes.0)
            .map(Self::of)
            .map_err(refused)
    }

    /// Adds one item of true class `truth` given class `given`; a refused item adds nothing.
    fn add(&self, truth: Count<usize>, given: Count<usize>) -> PyResult<()> {
        let added = locked(&self.0).add(truth.0, given.0);
        added.map_err(refused)
    }

    /// Adds `count` items of true class `truth` given class `given`: what `add` gives called
    /// that many times. A count of 0 changes nothing.
    fn add_count(
        &self,
        truth: Count<usize>,
        given: Count<usize>,
        count: Count<u64>,
    ) -> PyResult<()> {
        let added = locked(&self.0).add_count(truth.0, given.0, count.0);
        added.map_err(refused)
    }

    /// Adds the items of two lists, the true class and the given class of each; a refused call
    /// adds nothing.
    fn add_all(&self, truth: Vec<Count<usize>>, given: Vec<Count<usize>>) -> PyResult<()> {
        let (truth, given) = (score_labels(truth), score_labels(given));
        let added = locked(&self.0).add_all(&truth, &given);
        added.map_err(refused)
    }

    /// Adds every item of `other`, a table of the same classes; a refused call adds nothing.
    fn merge(&self, other: &PyScoreConfusion) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The number of classes.
    #[getter]
    fn classes(&self) -> usize {
        locked(&self.0).classes()
    }

    /// The number of items: the sum of every cell.
    #[getter]
    fn items(&self) -> u64 {
        locked(&self.0).items()
    }

    /// The number of items given their true class.
    #[getter]
    fn agreed(&self) -> u64 {
        locked(&self.0).agreed()
    }

    /// Every cell, row by row: the cell `(truth, given)` is at `truth * classes + given`.
    #[getter]
    fn counts(&self) -> Vec<u64> {
        locked(&self.0).counts().to_vec()
    }

    /// The count of one cell.
    fn count(&self, truth: Count<usize>, given: Count<usize>) -> PyResult<u64> {
        let got = locked(&self.0).count(truth.0, given.0);
        got.map_err(refused)
    }

    /// The three counts of one class: `both` its cell `(c, c)`, `true_only` the rest of its row
    /// and `given_only` the rest of its column.
    fn class_(&self, class_: Count<usize>) -> PyResult<PyScoreClassCounts> {
        let got = locked(&self.0).class(class_.0);
        got.map(PyScoreClassCounts).map_err(refused)
    }

    /// The share of the items given their true class, `agreed / items`, or None for no items.
    #[getter]
    fn pooled<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        let got = locked(&self.0).pooled();
        got.map(|r| fraction(py, &r)).transpose()
    }

    /// Precision over the classes, the shares summed in the order of the classes, each step over
    /// the least common multiple of the two denominators before it is reduced. Refused with
    /// `Overflow` where that multiple or the numerator over it passes 127 bits, or either mean
    /// does not fit an exact fraction: a step can fail where its reduced value, or the whole sum,
    /// would fit, so renaming the classes can turn a mean into a refusal or a refusal into a
    /// mean, and never gives another value.
    fn mean_precision(&self) -> PyResult<PyScoreClassMean> {
        let got = locked(&self.0).mean_precision();
        got.map(PyScoreClassMean).map_err(refused)
    }

    /// Recall over the classes. Refused as `mean_precision` is.
    fn mean_recall(&self) -> PyResult<PyScoreClassMean> {
        let got = locked(&self.0).mean_recall();
        got.map(PyScoreClassMean).map_err(refused)
    }

    /// F1 over the classes: the mean of the per-class F1, not the F1 of the mean precision and
    /// the mean recall. Refused as `mean_precision` is.
    fn mean_f1(&self) -> PyResult<PyScoreClassMean> {
        let got = locked(&self.0).mean_f1();
        got.map(PyScoreClassMean).map_err(refused)
    }

    /// The table as ledger fields: `record`, `classes`, `items`, and one `cell` for each count
    /// above 0, row by row. Equal tables have equal bytes.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        let bytes = locked(&self.0).bytes();
        PyBytes::new(py, &bytes)
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        locked(&self.0).digest()
    }

    /// A table read back from `bytes()`. Refused with `OutsideDomain`, naming what does not read.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        score::Confusion::read(data).map(Self::of).map_err(refused)
    }

    fn __eq__(&self, other: &PyScoreConfusion) -> bool {
        let theirs = locked(&other.0).clone();
        *locked(&self.0) == theirs
    }

    fn __repr__(&self) -> String {
        let t = locked(&self.0);
        format!(
            "Confusion(classes={}, items={}, agreed={})",
            t.classes(),
            t.items(),
            t.agreed()
        )
    }
}

/// The table of two lists, the true class and the given class of each item, over `classes`
/// classes (SCORE-CONFUSION). Refused with `OutsideDomain` for no class or more than 1,024, for
/// lists of different lengths and for a class that is not below `classes`.
#[pyfunction]
fn score_confusion(
    truth: Vec<Count<usize>>,
    given: Vec<Count<usize>>,
    classes: Count<usize>,
) -> PyResult<PyScoreConfusion> {
    score::confusion(&score_labels(truth), &score_labels(given), classes.0)
        .map(PyScoreConfusion::of)
        .map_err(refused)
}

/// Whether `claim` is the table of the two lists, decided without building one: every item is
/// taken out of a copy of the claim's cells. A table of more classes with the same cells holds
/// too. Refused with `OutsideDomain` for lists of different lengths.
#[pyfunction]
fn score_check_confusion(
    truth: Vec<Count<usize>>,
    given: Vec<Count<usize>>,
    claim: &PyScoreConfusion,
) -> PyResult<bool> {
    let (truth, given) = (score_labels(truth), score_labels(given));
    let checked = score::check_confusion(&truth, &given, &locked(&claim.0));
    checked.map_err(refused)
}

/// Exact scores given as a list of ints or Fractions.
fn score_exacts(scores: Vec<Exact>) -> Vec<Rational> {
    scores.into_iter().map(|e| e.0).collect()
}

/// The pairs of one high item and one low item, counted by how the score puts them
/// (SCORE-PAIRS-IN-ORDER): `greater` where the high item scores above the low one, `tied` where
/// the two score the same, `less` where it scores below, and the sides `high` and `low`. `twice`
/// is `2 greater + tied`, and `share` its share of twice the pairs, an exact `Fraction` with a
/// tied pair counted one half, or None where there is no pair. Refused with `Overflow` where
/// `high * low` reaches 2^126, and with `OutsideDomain` where the three counts do not sum to it.
#[pyclass(frozen, eq, module = "fastwsp.measure.score", name = "PairsInOrder")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyScorePairsInOrder(score::PairsInOrder);

#[pymethods]
impl PyScorePairsInOrder {
    #[new]
    fn new(
        greater: Count<u128>,
        tied: Count<u128>,
        less: Count<u128>,
        high: Count<u64>,
        low: Count<u64>,
    ) -> PyResult<Self> {
        score::PairsInOrder::new(greater.0, tied.0, less.0, high.0, low.0)
            .map(Self)
            .map_err(refused)
    }

    /// The pairs whose high item scores above the low one.
    #[getter]
    fn greater(&self) -> u128 {
        self.0.greater()
    }

    /// The pairs whose two items score the same.
    #[getter]
    fn tied(&self) -> u128 {
        self.0.tied()
    }

    /// The pairs whose high item scores below the low one.
    #[getter]
    fn less(&self) -> u128 {
        self.0.less()
    }

    /// The items of the high side.
    #[getter]
    fn high(&self) -> u64 {
        self.0.high()
    }

    /// The items of the low side.
    #[getter]
    fn low(&self) -> u64 {
        self.0.low()
    }

    /// `2 greater + tied`: the pairs in order counted in halves.
    #[getter]
    fn twice(&self) -> u128 {
        self.0.twice()
    }

    /// The share of the pairs in order, a tied pair one half, or None where there is no pair.
    #[getter]
    fn share<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.share().map(|r| fraction(py, &r)).transpose()
    }

    /// The counts as ledger fields: `record`, `high`, `low`, `greater`, `tied` and `less`.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// Counts read back from `bytes()`. Refused with `OutsideDomain`, naming what does not read.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        score::PairsInOrder::read(data).map(Self).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "PairsInOrder(greater={}, tied={}, less={}, high={}, low={})",
            self.0.greater(),
            self.0.tied(),
            self.0.less(),
            self.0.high(),
            self.0.low()
        )
    }
}

/// The pairs of a high side and a low side folded by their scores (SCORE-PAIRS-IN-ORDER): for
/// each distinct score, how many items of each side have it. `add_high` and `add_low` take one
/// item, `add_high_count` and `add_low_count` a number of them, `merge` another fold; any cut and
/// any order of the items gives the same fold, and `result()` counts the pairs. A score is an int
/// or a Fraction, a float refused. Its memory is in its distinct scores, at most 65,536, never in
/// its items.
#[pyclass(frozen, module = "fastwsp.measure.score", name = "PairsFold")]
pub struct PyScorePairsFold(Mutex<score::PairsFold>);

#[pymethods]
impl PyScorePairsFold {
    #[new]
    fn new() -> Self {
        Self(Mutex::new(score::PairsFold::new()))
    }

    /// Adds one item of the high side with this score; a refused item adds nothing.
    fn add_high(&self, score: Exact) -> PyResult<()> {
        let added = locked(&self.0).add_high(&score.0);
        added.map_err(refused)
    }

    /// Adds one item of the low side with this score; a refused item adds nothing.
    fn add_low(&self, score: Exact) -> PyResult<()> {
        let added = locked(&self.0).add_low(&score.0);
        added.map_err(refused)
    }

    /// Adds `count` items of the high side with this score: what `add_high` gives called that
    /// many times. A count of 0 changes nothing and adds no score.
    fn add_high_count(&self, score: Exact, count: Count<u64>) -> PyResult<()> {
        let added = locked(&self.0).add_high_count(&score.0, count.0);
        added.map_err(refused)
    }

    /// Adds `count` items of the low side with this score, as `add_high_count`.
    fn add_low_count(&self, score: Exact, count: Count<u64>) -> PyResult<()> {
        let added = locked(&self.0).add_low_count(&score.0, count.0);
        added.map_err(refused)
    }

    /// Adds every item of `other`; a refused call adds nothing.
    fn merge(&self, other: &PyScorePairsFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The items of the high side.
    #[getter]
    fn high(&self) -> u64 {
        locked(&self.0).high()
    }

    /// The items of the low side.
    #[getter]
    fn low(&self) -> u64 {
        locked(&self.0).low()
    }

    /// How many distinct scores the fold holds, the two sides together.
    #[getter]
    fn scores(&self) -> usize {
        locked(&self.0).scores()
    }

    /// The pairs counted, as `PairsInOrder`. Refused with `Overflow` where `high * low` reaches
    /// 2^126.
    fn result(&self) -> PyResult<PyScorePairsInOrder> {
        let counted = locked(&self.0).result();
        counted.map(PyScorePairsInOrder).map_err(refused)
    }

    fn __eq__(&self, other: &PyScorePairsFold) -> bool {
        let theirs = locked(&other.0).clone();
        *locked(&self.0) == theirs
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!(
            "PairsFold(high={}, low={}, scores={})",
            f.high(),
            f.low(),
            f.scores()
        )
    }
}

/// The pairs of two lists of scores, one item of `high` with one of `low`, counted by how the
/// scores put them (SCORE-PAIRS-IN-ORDER). A score is an int or a Fraction, a float refused with
/// `InexactRefused`. Refused with `OutsideDomain` where the two lists hold more than 65,536
/// distinct scores together.
#[pyfunction]
fn score_pairs_in_order(high: Vec<Exact>, low: Vec<Exact>) -> PyResult<PyScorePairsInOrder> {
    score::pairs_in_order(&score_exacts(high), &score_exacts(low))
        .map(PyScorePairsInOrder)
        .map_err(refused)
}

/// Whether `claim` is the pairs of the two lists, decided without a fold: every pair compared
/// once. Refused with `BudgetSpent`, before any pair is compared, where `len(high) * len(low)`
/// is more than `budget`.
#[pyfunction]
fn score_check_pairs(
    high: Vec<Exact>,
    low: Vec<Exact>,
    claim: &PyScorePairsInOrder,
    budget: Count<u32>,
) -> PyResult<bool> {
    score::check_pairs(&score_exacts(high), &score_exacts(low), &claim.0, budget.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("score_ClassCounts", py.get_type::<PyScoreClassCounts>())?;
    m.add("score_ClassMean", py.get_type::<PyScoreClassMean>())?;
    m.add("score_Confusion", py.get_type::<PyScoreConfusion>())?;
    m.add_function(wrap_pyfunction!(score_confusion, m)?)?;
    m.add_function(wrap_pyfunction!(score_check_confusion, m)?)?;
    m.add("score_PairsFold", py.get_type::<PyScorePairsFold>())?;
    m.add("score_PairsInOrder", py.get_type::<PyScorePairsInOrder>())?;
    m.add_function(wrap_pyfunction!(score_pairs_in_order, m)?)?;
    m.add_function(wrap_pyfunction!(score_check_pairs, m)?)?;
    Ok(())
}
