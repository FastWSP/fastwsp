//! The binding of `fastwsp::ground::num`'s shown numbers (NUM-SHOWN).

use super::{fraction, refused, Count, Exact};
use fastwsp::ground::num;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// A decimal as it was shown, with its two ends (NUM-SHOWN): `value` and the ends `lo` and `hi`
/// as `Fraction`s, half a unit of the last place either side, and `digits`, the places after
/// the point. `Shown(value, digits)` takes a value already rounded to that many places;
/// `Shown.read(decimal)` reads a decimal text.
#[pyclass(frozen, eq, module = "fastwsp.ground.num", name = "Shown")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyShown(pub(crate) num::Shown);

#[pymethods]
impl PyShown {
    #[new]
    fn new(value: Exact, digits: Count<u32>) -> PyResult<Self> {
        num::Shown::new(value.0, digits.0)
            .map(Self)
            .map_err(refused)
    }

    /// The decimal text `-?[0-9]+(.[0-9]+)?` read as shown, at most 36 digits.
    #[staticmethod]
    fn read(decimal: &str) -> PyResult<Self> {
        num::Shown::read(decimal).map(Self).map_err(refused)
    }

    #[getter]
    fn value<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.value())
    }

    #[getter]
    fn digits(&self) -> u32 {
        self.0.digits()
    }

    #[getter]
    fn lo<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.lo())
    }

    #[getter]
    fn hi<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.hi())
    }

    /// The one decimal text of this value with this many places.
    fn decimal(&self) -> String {
        self.0.decimal()
    }

    /// Where `q` lies against every value that rounds to the text: `below`, `at-or-above` or
    /// `cannot-tell`.
    fn against(&self, q: Exact) -> &'static str {
        self.0.against(&q.0).as_str()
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
        format!("Shown.read({:?})", self.0.decimal())
    }
}

/// The reasons `lo`, `hi` and `side` (`below`, `at-or-above` or `cannot-tell`) are not the
/// reading of `decimal` against `q`, empty when they are.
#[pyfunction]
fn num_verify_reading(
    decimal: &str,
    q: Exact,
    lo: Exact,
    hi: Exact,
    side: &str,
) -> PyResult<Vec<String>> {
    let side = num::Side::read(side).map_err(refused)?;
    num::verify_reading(decimal, &q.0, &lo.0, &hi.0, side).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("num_Shown", py.get_type::<PyShown>())?;
    m.add_function(wrap_pyfunction!(num_verify_reading, m)?)?;
    Ok(())
}
