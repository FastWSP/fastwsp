//! The binding of `fastwsp::ground::num`'s exponential in fixed point (NUM-EXP-FIXED).

use super::wide::{int, integer};
use super::{fraction, refused, Count, Exact};
use fastwsp::ground::num;
use fastwsp::ground::wide::MAX_LIMBS;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// Two whole numbers that hold `exp(x)` at `places` binary places, `lo / 2**places <= exp(x) <=
/// hi / 2**places`, and how they were shown: `halvings`, `guard` and `terms` (NUM-EXP-FIXED).
/// `x` is a `Fraction`, `lo` and `hi` an `int` of any size. `ExpFixed(x, places, lo, hi,
/// halvings, guard, terms)` takes a claimed enclosure, which `verify_exp_fixed` checks.
#[pyclass(frozen, eq, module = "fastwsp.ground.num", name = "ExpFixed")]
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PyExpFixed(pub(crate) num::ExpFixed);

#[pymethods]
impl PyExpFixed {
    #[new]
    #[allow(clippy::too_many_arguments)]
    fn new(
        x: Exact,
        places: Count<u32>,
        lo: &Bound<'_, PyAny>,
        hi: &Bound<'_, PyAny>,
        halvings: Count<u32>,
        guard: Count<u32>,
        terms: Count<u32>,
    ) -> PyResult<Self> {
        let (lo, hi) = (integer(lo, MAX_LIMBS)?, integer(hi, MAX_LIMBS)?);
        num::ExpFixed::new(x.0, places.0, lo, hi, halvings.0, guard.0, terms.0)
            .map(Self)
            .map_err(refused)
    }

    #[getter]
    fn x<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.x())
    }

    #[getter]
    fn places(&self) -> u32 {
        self.0.places()
    }

    #[getter]
    fn lo<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        int(py, self.0.lo())
    }

    #[getter]
    fn hi<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        int(py, self.0.hi())
    }

    #[getter]
    fn halvings(&self) -> u32 {
        self.0.halvings()
    }

    #[getter]
    fn guard(&self) -> u32 {
        self.0.guard()
    }

    #[getter]
    fn terms(&self) -> u32 {
        self.0.terms()
    }

    /// Its canonical text.
    fn text(&self) -> String {
        self.0.text()
    }

    /// Its canonical text as UTF-8 bytes.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in lower-case hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    fn __repr__(&self) -> String {
        format!(
            "ExpFixed(x={}, places={}, halvings={}, guard={}, terms={})",
            self.0.x(),
            self.0.places(),
            self.0.halvings(),
            self.0.guard(),
            self.0.terms()
        )
    }
}

/// Whether `exp(x) < q`, and the enclosure that shows it (NUM-EXP-FIXED): `verdict`, one of
/// `"below"`, `"at_least"` and `"undecided"`, the `evaluations` made, and the `enclosure` of the
/// last, an `ExpFixed` or `None`. `ExpBelow(x, q, verdict, evaluations, enclosure)` takes a
/// claimed decision, which `verify_exp_below` checks.
#[pyclass(frozen, eq, module = "fastwsp.ground.num", name = "ExpBelow")]
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PyExpBelow(pub(crate) num::ExpBelow);

/// A verdict from its name.
fn verdict_of(word: &str) -> PyResult<num::ExpVerdict> {
    match word {
        "below" => Ok(num::ExpVerdict::Below),
        "at_least" => Ok(num::ExpVerdict::AtLeast),
        "undecided" => Ok(num::ExpVerdict::Undecided),
        _ => Err(refused(fastwsp::Error::OutsideDomain {
            operation: "a verdict on an exponential",
            reason: format!("{word:?} is not \"below\", \"at_least\" or \"undecided\""),
        })),
    }
}

/// What a decision does past its budget, from its word.
fn end_of(word: &str) -> PyResult<num::BudgetEnd> {
    match word {
        "refuse" => Ok(num::BudgetEnd::Refuse),
        "undecided" => Ok(num::BudgetEnd::Undecided),
        _ => Err(refused(fastwsp::Error::OutsideDomain {
            operation: "the end of a budget",
            reason: format!("{word:?} is not \"refuse\" or \"undecided\""),
        })),
    }
}

#[pymethods]
impl PyExpBelow {
    #[new]
    #[pyo3(signature = (x, q, verdict, evaluations, enclosure = None))]
    fn new(
        x: Exact,
        q: Exact,
        verdict: &str,
        evaluations: Count<u32>,
        enclosure: Option<PyRef<'_, PyExpFixed>>,
    ) -> PyResult<Self> {
        let verdict = verdict_of(verdict)?;
        let enclosure = enclosure.map(|e| e.0.clone());
        num::ExpBelow::new(x.0, q.0, verdict, evaluations.0, enclosure)
            .map(Self)
            .map_err(refused)
    }

    #[getter]
    fn x<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.x())
    }

    #[getter]
    fn q<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.q())
    }

    #[getter]
    fn verdict(&self) -> &'static str {
        self.0.verdict().name()
    }

    #[getter]
    fn evaluations(&self) -> u32 {
        self.0.evaluations()
    }

    #[getter]
    fn enclosure(&self) -> Option<PyExpFixed> {
        self.0.enclosure().cloned().map(PyExpFixed)
    }

    /// Its canonical text.
    fn text(&self) -> String {
        self.0.text()
    }

    /// Its canonical text as UTF-8 bytes.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in lower-case hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    fn __repr__(&self) -> String {
        format!(
            "ExpBelow(x={}, q={}, verdict={:?}, evaluations={})",
            self.0.x(),
            self.0.q(),
            self.0.verdict().name(),
            self.0.evaluations()
        )
    }
}

/// Two whole numbers that hold `exp(x)` at `places` binary places, from at most 4,096 in
/// magnitude and at most 65,536 places, every step rounded outward.
#[pyfunction]
fn num_exp_fixed(x: Exact, places: Count<u32>) -> PyResult<PyExpFixed> {
    num::exp_fixed(&x.0, places.0)
        .map(PyExpFixed)
        .map_err(refused)
}

/// The reasons `enclosure` is not a proved enclosure of `exp(x)`, empty when it is.
#[pyfunction]
fn num_verify_exp_fixed(x: Exact, enclosure: &PyExpFixed) -> PyResult<Vec<String>> {
    num::verify_exp_fixed(&x.0, &enclosure.0).map_err(refused)
}

/// Whether `exp(x) < q`, decided by an enclosure that clears `q`, at 64, 128, … places up to
/// `budget` evaluations; past the budget `end` is `"refuse"` (the default) or `"undecided"`.
#[pyfunction]
#[pyo3(signature = (x, q, budget, end = "refuse"))]
fn num_exp_below(x: Exact, q: Exact, budget: Count<u32>, end: &str) -> PyResult<PyExpBelow> {
    let end = end_of(end)?;
    num::exp_below(&x.0, &q.0, budget.0, end)
        .map(PyExpBelow)
        .map_err(refused)
}

/// The reasons `decision` is not a proved answer to `exp(x) < q`, empty when it is.
#[pyfunction]
fn num_verify_exp_below(x: Exact, q: Exact, decision: &PyExpBelow) -> PyResult<Vec<String>> {
    num::verify_exp_below(&x.0, &q.0, &decision.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("num_ExpFixed", py.get_type::<PyExpFixed>())?;
    m.add("num_ExpBelow", py.get_type::<PyExpBelow>())?;
    m.add_function(wrap_pyfunction!(num_exp_fixed, m)?)?;
    m.add_function(wrap_pyfunction!(num_verify_exp_fixed, m)?)?;
    m.add_function(wrap_pyfunction!(num_exp_below, m)?)?;
    m.add_function(wrap_pyfunction!(num_verify_exp_below, m)?)?;
    Ok(())
}
