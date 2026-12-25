//! The binding of the exposure of `fastwsp::measure::ledger`: the share of calls that fall where
//! two routes can differ, or that the set is blind there, and its checker.

use super::{fraction, refused, Count};
use fastwsp::measure::ledger;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

/// How often a set of calls fell where two routes can differ (LEDGER-EXPOSURE):
/// `Exposure(calls, calls_digest, differ_digest, counts)`, one count a differing argument.
/// `exposed` is their sum, `met` the arguments met, `sight` one of the words `exposed`, `blind`
/// and `nothing`, and `share` the `Fraction` exposed over calls, or `None` with no calls. Refused
/// with `OutsideDomain` for a digest that is not 64 lowercase hex digits, more than 2¹⁵ counts or
/// a sum above `calls`, and with `Overflow` for a sum past 2⁶⁴ − 1.
#[pyclass(frozen, eq, module = "fastwsp.measure.ledger", name = "Exposure")]
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PyExposure(pub(crate) ledger::Exposure);

#[pymethods]
impl PyExposure {
    #[new]
    fn new(
        calls: Count<u64>,
        calls_digest: &str,
        differ_digest: &str,
        counts: Vec<Count<u64>>,
    ) -> PyResult<Self> {
        let counts = counts.into_iter().map(|c| c.0).collect();
        ledger::Exposure::new(calls.0, calls_digest, differ_digest, counts)
            .map(Self)
            .map_err(refused)
    }

    /// The number of calls.
    #[getter]
    fn calls(&self) -> u64 {
        self.0.calls()
    }

    /// The digest of the calls as given.
    #[getter]
    fn calls_digest(&self) -> &str {
        self.0.calls_digest()
    }

    /// The digest of the differing arguments as given.
    #[getter]
    fn differ_digest(&self) -> &str {
        self.0.differ_digest()
    }

    /// One count a differing argument, a tuple of int.
    #[getter]
    fn counts<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.counts())
    }

    /// The sum of the counts.
    #[getter]
    fn exposed(&self) -> u64 {
        self.0.exposed()
    }

    /// The differing arguments met at least once.
    #[getter]
    fn met(&self) -> usize {
        self.0.met()
    }

    /// The sight's word.
    #[getter]
    fn sight(&self) -> &'static str {
        self.0.sight().as_str()
    }

    /// The share exposed over calls as a `Fraction`, or `None` with no calls.
    #[getter]
    fn share<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.share().map(|s| fraction(py, &s)).transpose()
    }

    /// The record's kind, `exposure`.
    #[getter]
    fn kind(&self) -> String {
        self.0.record().kind
    }

    /// The record's fields after `kind`, `prev` and `streams`, as `(name, value)` pairs.
    fn fields(&self) -> Vec<(String, String)> {
        self.0.record().fields
    }

    /// The record's bytes after 64 zeros.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()` in lowercase hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    fn __repr__(&self) -> String {
        format!(
            "Exposure({}, calls={}, exposed={})",
            self.0.sight().as_str(),
            self.0.calls(),
            self.0.exposed()
        )
    }
}

/// How often `calls`, a list of bytes, fell on each of `differ`, the arguments where two routes
/// can differ. Refused with `OutsideDomain`: more than 2¹⁵ differing arguments, calls times
/// differing arguments past 2³⁰, then a differing argument given twice.
#[pyfunction]
fn ledger_exposure(calls: Vec<Vec<u8>>, differ: Vec<Vec<u8>>) -> PyResult<PyExposure> {
    ledger::exposure(&calls, &differ)
        .map(PyExposure)
        .map_err(refused)
}

/// The reasons `exposure` is not what `exposure(calls, differ)` gives, empty when it is, counted
/// by the plain method. Refused as `exposure` refuses.
#[pyfunction]
fn ledger_verify_exposure(
    calls: Vec<Vec<u8>>,
    differ: Vec<Vec<u8>>,
    exposure: &PyExposure,
) -> PyResult<Vec<String>> {
    ledger::verify_exposure(&calls, &differ, &exposure.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("ledger_Exposure", py.get_type::<PyExposure>())?;
    m.add_function(wrap_pyfunction!(ledger_exposure, m)?)?;
    m.add_function(wrap_pyfunction!(ledger_verify_exposure, m)?)?;
    Ok(())
}
