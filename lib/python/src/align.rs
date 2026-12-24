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

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add("align_Script", m.py().get_type::<PyScript>())?;
    m.add_function(wrap_pyfunction!(align_edit_distance, m)?)?;
    m.add_function(wrap_pyfunction!(align_edit_script, m)?)?;
    m.add_function(wrap_pyfunction!(align_error_rate, m)?)?;
    m.add_function(wrap_pyfunction!(align_common_length, m)?)?;
    m.add_function(wrap_pyfunction!(align_diff_script, m)?)?;
    Ok(())
}
