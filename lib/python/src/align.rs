//! The binding of `fastwsp::ground::align`.

use super::{fraction, refused, Count};
use fastwsp::ground::align;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// A word that is not one of the script's, refused as `OutsideDomain`.
fn unknown(word: &str, known: &str) -> PyErr {
    refused(fastwsp::Error::OutsideDomain {
        operation: "a script",
        reason: format!("{word:?} is not {known}"),
    })
}

/// A kind by its word.
fn kind_of(word: &str) -> PyResult<align::Kind> {
    [align::Kind::Edit, align::Kind::Diff]
        .into_iter()
        .find(|kind| kind.name() == word)
        .ok_or_else(|| unknown(word, "a kind: edit or diff"))
}

/// A step by its word.
fn step_of(word: &str) -> PyResult<align::Step> {
    [
        align::Step::Keep,
        align::Step::Substitute,
        align::Step::Delete,
        align::Step::Insert,
    ]
    .into_iter()
    .find(|step| step.name() == word)
    .ok_or_else(|| unknown(word, "a step: keep, substitute, delete or insert"))
}

/// The steps that turn a first token sequence into a second, as runs of one step (ALIGN-EDIT,
/// ALIGN-DIFF). `Script(kind, runs)` takes the kind, `"edit"` or `"diff"`, and a list of
/// `(step, count)`, the step one of `"keep"`, `"substitute"`, `"delete"` and `"insert"`;
/// neighbouring runs of one step are joined. Refused with `OutsideDomain`: an unknown word, a
/// count of 0, a substitution under `"diff"`; with `Overflow`: a joined run, a length or the cost
/// past 2^64 - 1. It holds no token: `check` reads it against the two sequences.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.align", name = "Script")]
#[derive(PartialEq, Eq, Hash)]
struct PyScript(align::Script);

#[pymethods]
impl PyScript {
    #[new]
    fn new(kind: &str, runs: Vec<(String, Count<u64>)>) -> PyResult<Self> {
        let kind = kind_of(kind)?;
        let runs = runs
            .iter()
            .map(|(word, count)| Ok((step_of(word)?, count.0)))
            .collect::<PyResult<Vec<_>>>()?;
        align::Script::new(kind, &runs).map(Self).map_err(refused)
    }

    /// The script this text writes. Only a script's canonical text is read: any other is refused
    /// with `GrammarError`, every wrong line named.
    #[staticmethod]
    fn read(text: &str) -> PyResult<Self> {
        align::Script::read(text).map(Self).map_err(refused)
    }

    /// Which steps it may hold: `"edit"`, all four, or `"diff"`, no substitution.
    #[getter]
    fn kind(&self) -> &'static str {
        self.0.kind().name()
    }

    /// The runs, in order, each `(step, count)`.
    #[getter]
    fn runs(&self) -> Vec<(&'static str, u64)> {
        self.0
            .runs()
            .iter()
            .map(|(step, count)| (step.name(), *count))
            .collect()
    }

    /// The tokens kept. Under `"diff"` they are a common subsequence of the two sequences.
    #[getter]
    fn kept(&self) -> u64 {
        self.0.kept()
    }

    /// The tokens substituted.
    #[getter]
    fn substituted(&self) -> u64 {
        self.0.substituted()
    }

    /// The tokens deleted from the first sequence.
    #[getter]
    fn deleted(&self) -> u64 {
        self.0.deleted()
    }

    /// The tokens inserted from the second sequence.
    #[getter]
    fn inserted(&self) -> u64 {
        self.0.inserted()
    }

    /// The cost: the substitutions, deletions and insertions together.
    #[getter]
    fn cost(&self) -> u64 {
        self.0.cost()
    }

    /// The length of the first sequence it reads.
    #[getter]
    fn first_len(&self) -> u64 {
        self.0.first_len()
    }

    /// The length of the second sequence it writes.
    #[getter]
    fn second_len(&self) -> u64 {
        self.0.second_len()
    }

    /// Its text, in the one canonical form.
    fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// Check the script against two token sequences, in one pass: `None` where it turns `first`
    /// into `second`, which proves that its cost is reached, not that none is less. Refused with
    /// `OutsideDomain`: a length that is not the sequence's, a kept token over two unequal
    /// tokens, a substitution over two equal ones.
    fn check(&self, first: Vec<String>, second: Vec<String>) -> PyResult<()> {
        self.0.check(&first, &second).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Script(kind={:?}, cost={}, runs={})",
            self.0.kind().name(),
            self.0.cost(),
            self.0.runs().len()
        )
    }
}

/// The fewest substitutions, deletions and insertions that turn `first` into `second`
/// (ALIGN-EDIT), tokens compared whole. Refused with `OutsideDomain`, before any work, where
/// `(len(first) + 1) * (len(second) + 1)` is more than `cells`.
#[pyfunction]
fn align_edit_distance(
    first: Vec<String>,
    second: Vec<String>,
    cells: Count<u64>,
) -> PyResult<u64> {
    align::edit_distance(&first, &second, cells.0).map_err(refused)
}

/// The least script of substitutions, deletions and insertions that turns `first` into `second`
/// (ALIGN-EDIT): of several, the one read back from the end of the table, a kept token before a
/// substitution before a deletion before an insertion. Refused with `OutsideDomain`, before any
/// work, where the table has more than `cells` cells, or more than 67,108,864.
#[pyfunction]
fn align_edit_script(
    first: Vec<String>,
    second: Vec<String>,
    cells: Count<u64>,
) -> PyResult<PyScript> {
    align::edit_script(&first, &second, cells.0)
        .map(PyScript)
        .map_err(refused)
}

/// The edit distance of a hypothesis from a reference, over the reference's length (ALIGN-EDIT),
/// as an exact `Fraction`: what is called the word error rate when the tokens are words. It can
/// pass 1. Refused with `OutsideDomain`: more than `cells` cells, or an empty reference.
#[pyfunction]
fn align_error_rate<'py>(
    py: Python<'py>,
    reference: Vec<String>,
    hypothesis: Vec<String>,
    cells: Count<u64>,
) -> PyResult<Bound<'py, PyAny>> {
    fraction(
        py,
        &align::error_rate(&reference, &hypothesis, cells.0).map_err(refused)?,
    )
}

/// The length of the longest common subsequence of two token sequences (ALIGN-DIFF). Refused with
/// `OutsideDomain`, before any work, where the table has more than `cells` cells.
#[pyfunction]
fn align_common_length(
    first: Vec<String>,
    second: Vec<String>,
    cells: Count<u64>,
) -> PyResult<u64> {
    align::common_length(&first, &second, cells.0).map_err(refused)
}

/// A shortest script of deletions and insertions only that turns `first` into `second`
/// (ALIGN-DIFF): its kept tokens are a longest common subsequence. Refused with `OutsideDomain`,
/// before any work, where the table has more than `cells` cells, or more than 67,108,864.
#[pyfunction]
fn align_diff_script(
    first: Vec<String>,
    second: Vec<String>,
    cells: Count<u64>,
) -> PyResult<PyScript> {
    align::diff_script(&first, &second, cells.0)
        .map(PyScript)
        .map_err(refused)
}

/// Every maximal shared run of at least a least length between two token sequences
/// (ALIGN-COMMON-RUN), with the two lengths. `SharedRuns(least, first_len, second_len, runs)`
/// takes a list of `(i, j, l)`: the tokens `first[i:i + l]` equal `second[j:j + l]` one by one.
/// Refused with `OutsideDomain`: a least length of 0, more than 1,048,576 runs, a run shorter
/// than the least length or ending past its sequence, runs not strictly increasing by `(i, j)`;
/// with `Overflow`: a run's end past 2^64 - 1. It holds no token: `check` reads it against the
/// two sequences.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.align", name = "SharedRuns")]
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct PySharedRuns(pub(crate) align::SharedRuns);

/// The class of a value of shared runs.
pub(crate) fn shared_runs(value: align::SharedRuns) -> PySharedRuns {
    PySharedRuns(value)
}

#[pymethods]
impl PySharedRuns {
    #[new]
    fn new(
        least: Count<u64>,
        first_len: Count<u64>,
        second_len: Count<u64>,
        runs: Vec<(Count<u64>, Count<u64>, Count<u64>)>,
    ) -> PyResult<Self> {
        let runs: Vec<(u64, u64, u64)> =
            runs.into_iter().map(|(i, j, l)| (i.0, j.0, l.0)).collect();
        align::SharedRuns::new(least.0, first_len.0, second_len.0, &runs)
            .map(shared_runs)
            .map_err(refused)
    }

    /// The shared runs this text writes. Only the canonical text is read: any other is refused
    /// with `GrammarError`, every wrong line named.
    #[staticmethod]
    fn read(text: &str) -> PyResult<Self> {
        align::SharedRuns::read(text)
            .map(shared_runs)
            .map_err(refused)
    }

    /// The least length of a run listed.
    #[getter]
    fn least(&self) -> u64 {
        self.0.least()
    }

    /// The length of the first sequence.
    #[getter]
    fn first_len(&self) -> u64 {
        self.0.first_len()
    }

    /// The length of the second sequence.
    #[getter]
    fn second_len(&self) -> u64 {
        self.0.second_len()
    }

    /// The runs, each `(i, j, l)`, strictly increasing by `(i, j)`.
    #[getter]
    fn runs(&self) -> Vec<(u64, u64, u64)> {
        self.0.runs().to_vec()
    }

    /// The number of runs.
    #[getter]
    fn count(&self) -> u64 {
        self.0.count()
    }

    /// The greatest length of a run, 0 where there is none.
    #[getter]
    fn longest(&self) -> u64 {
        self.0.longest()
    }

    /// The sum of `l - width + 1` over the runs of at least `width` tokens: for `width` at least
    /// the least length, the number of position pairs that hold the same window of `width`
    /// tokens. Refused with `OutsideDomain`: a width of 0 or below the least length; with
    /// `Overflow`: a sum past 2^64 - 1.
    fn window_pairs(&self, width: Count<u64>) -> PyResult<u64> {
        self.0.window_pairs(width.0).map_err(refused)
    }

    /// Its text, in the one canonical form.
    fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// Check the runs against two token sequences, by comparison: `None` where every run listed
    /// is a shared run of the two that cannot be extended on either side. It proves each run
    /// listed, not that none is missing. Refused with `OutsideDomain`: a length that is not the
    /// sequence's, an unequal pair inside a run, a run that can be extended on either side.
    fn check(&self, first: Vec<String>, second: Vec<String>) -> PyResult<()> {
        self.0.check(&first, &second).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "SharedRuns(least={}, first_len={}, second_len={}, count={})",
            self.0.least(),
            self.0.first_len(),
            self.0.second_len(),
            self.0.count()
        )
    }
}

/// The exact overlap of two token sequences' sets of windows of one width (ALIGN-RESEMBLANCE):
/// `Overlap(width, first_len, second_len, first_distinct, second_distinct, shared, pairs)`, the
/// different windows of each sequence, those in both and the position pairs that hold equal
/// windows. Refused with `OutsideDomain`: counts outside the one canonical form; with `Overflow`:
/// the windows of either sequence past 2^64 - 1.
#[pyclass(frozen, eq, hash, module = "fastwsp.ground.align", name = "Overlap")]
#[derive(PartialEq, Eq, Hash)]
pub(crate) struct PyOverlap(pub(crate) align::Overlap);

/// The class of an overlap.
pub(crate) fn overlap_of(value: align::Overlap) -> PyOverlap {
    PyOverlap(value)
}

#[pymethods]
impl PyOverlap {
    #[new]
    fn new(
        width: Count<u64>,
        first_len: Count<u64>,
        second_len: Count<u64>,
        first_distinct: Count<u64>,
        second_distinct: Count<u64>,
        shared: Count<u64>,
        pairs: Count<u64>,
    ) -> PyResult<Self> {
        align::Overlap::new(
            width.0,
            first_len.0,
            second_len.0,
            first_distinct.0,
            second_distinct.0,
            shared.0,
            pairs.0,
        )
        .map(overlap_of)
        .map_err(refused)
    }

    /// The overlap this text writes. Only the canonical text is read: any other is refused with
    /// `GrammarError`, every wrong line named.
    #[staticmethod]
    fn read(text: &str) -> PyResult<Self> {
        align::Overlap::read(text).map(overlap_of).map_err(refused)
    }

    /// The width of a window.
    #[getter]
    fn width(&self) -> u64 {
        self.0.width()
    }

    /// The length of the first sequence.
    #[getter]
    fn first_len(&self) -> u64 {
        self.0.first_len()
    }

    /// The length of the second sequence.
    #[getter]
    fn second_len(&self) -> u64 {
        self.0.second_len()
    }

    /// The first sequence's windows, 0 where it is shorter than the width.
    #[getter]
    fn first_windows(&self) -> u64 {
        self.0.first_windows()
    }

    /// The second sequence's windows, 0 where it is shorter than the width.
    #[getter]
    fn second_windows(&self) -> u64 {
        self.0.second_windows()
    }

    /// The number of different windows of the first sequence.
    #[getter]
    fn first_distinct(&self) -> u64 {
        self.0.first_distinct()
    }

    /// The number of different windows of the second sequence.
    #[getter]
    fn second_distinct(&self) -> u64 {
        self.0.second_distinct()
    }

    /// The number of different windows found in both sequences.
    #[getter]
    fn shared(&self) -> u64 {
        self.0.shared()
    }

    /// The number of different windows of either sequence.
    #[getter]
    fn either(&self) -> u64 {
        self.0.either()
    }

    /// The number of position pairs at which the two sequences hold the same window.
    #[getter]
    fn pairs(&self) -> u64 {
        self.0.pairs()
    }

    /// The resemblance, the shared windows over the windows of either sequence, as an exact
    /// `Fraction`. Refused with `OutsideDomain` where neither sequence has a window.
    fn resemblance<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.resemblance().map_err(refused)?)
    }

    /// The containment of the first sequence in the second, the shared windows over the first's
    /// different windows, as an exact `Fraction`. Refused with `OutsideDomain` where the first
    /// has no window.
    fn first_contained<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.first_contained().map_err(refused)?)
    }

    /// The containment of the second sequence in the first, as an exact `Fraction`. Refused with
    /// `OutsideDomain` where the second has no window.
    fn second_contained<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.second_contained().map_err(refused)?)
    }

    /// Its text, in the one canonical form.
    fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// Check the overlap against two token sequences by a direct count by equality alone: `None`
    /// where all four counts are the ones found. Refused with `OutsideDomain`: a length that is
    /// not the sequence's; `(first_windows + second_windows)^2 * width` more than `cells`; a
    /// count that differs.
    fn check(&self, first: Vec<String>, second: Vec<String>, cells: Count<u64>) -> PyResult<()> {
        self.0.check(&first, &second, cells.0).map_err(refused)
    }

    /// Check `pairs` against shared runs of the same two sequences, reading no token: `None`
    /// where it is their `window_pairs` at this width. Refused with `OutsideDomain`: lengths that
    /// differ, a least length past the width, or `pairs` that is not the runs' count.
    fn check_runs(&self, runs: PyRef<'_, PySharedRuns>) -> PyResult<()> {
        self.0.check_runs(&runs.0).map_err(refused)
    }

    fn __repr__(&self) -> String {
        format!(
            "Overlap(width={}, first_distinct={}, second_distinct={}, shared={}, pairs={})",
            self.0.width(),
            self.0.first_distinct(),
            self.0.second_distinct(),
            self.0.shared(),
            self.0.pairs()
        )
    }
}

/// Every maximal shared run of at least `least` tokens between `first` and `second`
/// (ALIGN-COMMON-RUN), in order of the two positions, tokens compared whole. Refused with
/// `OutsideDomain`: a least length of 0; then, before any work, where
/// `(len(first) + 1) * (len(second) + 1)` is more than `cells`; more than 1,048,576 runs.
#[pyfunction]
fn align_common_runs(
    first: Vec<String>,
    second: Vec<String>,
    least: Count<u64>,
    cells: Count<u64>,
) -> PyResult<PySharedRuns> {
    align::common_runs(&first, &second, least.0, cells.0)
        .map(shared_runs)
        .map_err(refused)
}

/// The exact overlap of the two sequences' sets of windows of `width` tokens
/// (ALIGN-RESEMBLANCE), counted from the whole of both. Refused with `OutsideDomain`: a width of
/// 0; then, before any work, the windows of both sequences times the width more than `cells`, or
/// more than 4,194,304 windows.
#[pyfunction]
fn align_overlap(
    first: Vec<String>,
    second: Vec<String>,
    width: Count<u64>,
    cells: Count<u64>,
) -> PyResult<PyOverlap> {
    align::overlap(&first, &second, width.0, cells.0)
        .map(overlap_of)
        .map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("align_Script", m.py().get_type::<PyScript>())?;
    m.add_function(wrap_pyfunction!(align_edit_distance, m)?)?;
    m.add_function(wrap_pyfunction!(align_edit_script, m)?)?;
    m.add_function(wrap_pyfunction!(align_error_rate, m)?)?;
    m.add_function(wrap_pyfunction!(align_common_length, m)?)?;
    m.add_function(wrap_pyfunction!(align_diff_script, m)?)?;
    m.add("align_SharedRuns", m.py().get_type::<PySharedRuns>())?;
    m.add("align_Overlap", m.py().get_type::<PyOverlap>())?;
    m.add_function(wrap_pyfunction!(align_common_runs, m)?)?;
    m.add_function(wrap_pyfunction!(align_overlap, m)?)?;
    Ok(())
}
