//! The binding of the rulings of `fastwsp::measure::ledger`: the ruling in force for a key, or
//! that its chain forks, and its checker.

use super::refused;
use fastwsp::measure::ledger;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

/// A ruling (LEDGER-SUPERSEDE): `Ruling(key, replaces, body)`, `replaces` the id of the ruling it
/// replaces or 64 zeros for a first one. Its bytes hold `replaces` as their `prev`, and its `id`
/// is their SHA-256; `Ruling.read(bytes)` reads it back. Refused with `OutsideDomain`: an empty
/// key, a `replaces` that is not 64 lowercase hex digits, and bytes that are no ruling's.
#[pyclass(frozen, eq, module = "fastwsp.measure.ledger", name = "Ruling")]
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PyRuling(pub(crate) ledger::Ruling);

#[pymethods]
impl PyRuling {
    #[new]
    fn new(key: &str, replaces: &str, body: &str) -> PyResult<Self> {
        ledger::Ruling::new(key, replaces, body)
            .map(Self)
            .map_err(refused)
    }

    /// The ruling whose `bytes()` these are.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        ledger::Ruling::read(data).map(Self).map_err(refused)
    }

    /// The key.
    #[getter]
    fn key(&self) -> &str {
        self.0.key()
    }

    /// The id of the ruling it replaces, or 64 zeros.
    #[getter]
    fn replaces(&self) -> &str {
        self.0.replaces()
    }

    /// The body.
    #[getter]
    fn body(&self) -> &str {
        self.0.body()
    }

    /// The SHA-256 of `bytes()` in lowercase hex.
    #[getter]
    fn id(&self) -> String {
        self.0.id()
    }

    /// The ruling's bytes, chained after the one it replaces.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    fn __repr__(&self) -> String {
        format!("Ruling({:?}, {})", self.0.key(), self.0.id())
    }
}

/// How a key stands in a list of rulings: `Succession(key, standing, replaces, ids)`, the
/// standing one of the words `absent`, `chain`, `fork` and `missing`, `replaces` an id or
/// `None`. A chain lists every ruling of the key first to last, its last `in_force`; a fork the
/// id two or more replace and those rulings, ascending; a missing link its one ruling and the id
/// that is not there. Refused with `OutsideDomain` where the fields do not have a standing's
/// shape.
#[pyclass(frozen, eq, module = "fastwsp.measure.ledger", name = "Succession")]
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PySuccession(pub(crate) ledger::Succession);

#[pymethods]
impl PySuccession {
    #[new]
    fn new(key: &str, standing: &str, replaces: Option<&str>, ids: Vec<String>) -> PyResult<Self> {
        let standing = ledger::Standing::read(standing).map_err(refused)?;
        ledger::Succession::new(key, standing, replaces, ids)
            .map(Self)
            .map_err(refused)
    }

    /// The key.
    #[getter]
    fn key(&self) -> &str {
        self.0.key()
    }

    /// The standing's word.
    #[getter]
    fn standing(&self) -> &'static str {
        self.0.standing().as_str()
    }

    /// For a fork the id both replace, for a missing link the id that is not there, else `None`.
    #[getter]
    fn replaces(&self) -> Option<&str> {
        self.0.replaces()
    }

    /// The ids, a tuple of str.
    #[getter]
    fn ids<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.ids())
    }

    /// The ruling in force: a chain's last, else `None`.
    #[getter]
    fn in_force(&self) -> Option<&str> {
        self.0.in_force()
    }

    /// The record's kind, `succession`.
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
            "Succession({:?}, {}, ids={})",
            self.0.key(),
            self.0.standing().as_str(),
            self.0.ids().len()
        )
    }
}

fn rulings_of(rulings: &[Bound<'_, PyRuling>]) -> Vec<ledger::Ruling> {
    rulings.iter().map(|r| r.get().0.clone()).collect()
}

/// How `key` stands in `rulings`, a list of `Ruling`, a ruling given twice counted once: absent,
/// a fork, a missing link or a chain, the first that applies. Refused with `OutsideDomain`: an
/// empty key, then more than 2¹⁶ rulings carrying it, counted with repeats.
#[pyfunction]
fn ledger_in_force(rulings: Vec<Bound<'_, PyRuling>>, key: &str) -> PyResult<PySuccession> {
    ledger::in_force(&rulings_of(&rulings), key)
        .map(PySuccession)
        .map_err(refused)
}

/// The reasons `succession` is not a true statement of how `key` stands in `rulings`, empty
/// when it is. Refused as `in_force` refuses.
#[pyfunction]
fn ledger_verify_in_force(
    rulings: Vec<Bound<'_, PyRuling>>,
    key: &str,
    succession: &PySuccession,
) -> PyResult<Vec<String>> {
    ledger::verify_in_force(&rulings_of(&rulings), key, &succession.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("ledger_Ruling", py.get_type::<PyRuling>())?;
    m.add("ledger_Succession", py.get_type::<PySuccession>())?;
    m.add_function(wrap_pyfunction!(ledger_in_force, m)?)?;
    m.add_function(wrap_pyfunction!(ledger_verify_in_force, m)?)?;
    Ok(())
}
