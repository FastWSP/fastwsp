//! The binding of `fastwsp::measure::stat`'s agreement of many coders (STAT-FLEISS).

use super::{fraction, locked, refused, Count, Exact};
use fastwsp::measure::stat;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

fn whole(xs: Vec<Count<u64>>) -> Vec<u64> {
    xs.into_iter().map(|x| x.0).collect()
}

/// How far many coders agree beyond chance (STAT-FLEISS): multi-pi, with the counts it rests on.
/// `counts` is a tuple, the judgements in each category over all items; `agreeing` the ordered
/// pairs of judgements of one item that agree; `observed`, `expected` and `pi` are `Fraction`s.
/// Built from its parts, refused with `OutsideDomain` for fewer than two coders, no items, and
/// no counts or more than 2^20; whether it is true of a table is `verify_many_coders`'s to say.
#[pyclass(frozen, eq, module = "fastwsp.measure.stat", name = "ManyCoders")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyManyCoders(pub(crate) stat::ManyCoders);

#[pymethods]
impl PyManyCoders {
    #[new]
    #[allow(clippy::too_many_arguments)]
    fn new(
        coders: Count<u64>,
        items: Count<u64>,
        counts: Vec<Count<u64>>,
        agreeing: Count<u64>,
        observed: Exact,
        expected: Exact,
        pi: Exact,
    ) -> PyResult<Self> {
        let made = stat::ManyCoders::new(
            coders.0,
            items.0,
            whole(counts),
            agreeing.0,
            observed.0,
            expected.0,
            pi.0,
        );
        made.map(Self).map_err(refused)
    }

    #[getter]
    fn coders(&self) -> u64 {
        self.0.coders()
    }

    #[getter]
    fn items(&self) -> u64 {
        self.0.items()
    }

    #[getter]
    fn counts<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.counts())
    }

    #[getter]
    fn agreeing(&self) -> u64 {
        self.0.agreeing()
    }

    #[getter]
    fn observed<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.observed())
    }

    #[getter]
    fn expected<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.expected())
    }

    #[getter]
    fn pi<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.pi())
    }

    /// Its bytes, as ledger fields.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of `bytes()`, in hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    fn __repr__(&self) -> String {
        format!(
            "ManyCoders(coders={}, items={}, pi={})",
            self.0.coders(),
            self.0.items(),
            self.0.pi()
        )
    }
}

/// Many coders' judgements, folded an item at a time (STAT-FLEISS): `add` takes one item's row,
/// the coders who put it in each category; `add_count` that row for several items; `add_labels`
/// one label a coder; `merge` another fold of the same categories and coders; `result()` the
/// value. Its memory is in its categories, never in its items; a refused call adds nothing.
#[pyclass(frozen, module = "fastwsp.measure.stat", name = "ManyCodersFold")]
struct PyManyCodersFold(std::sync::Mutex<stat::ManyCodersFold>);

#[pymethods]
impl PyManyCodersFold {
    #[new]
    fn new(categories: Count<usize>, coders: Count<u64>) -> PyResult<Self> {
        stat::ManyCodersFold::new(categories.0, coders.0)
            .map(|f| Self(std::sync::Mutex::new(f)))
            .map_err(refused)
    }

    /// Adds one item: `row[k]` its judgements in category `k`.
    fn add(&self, row: Vec<Count<u64>>) -> PyResult<()> {
        let added = locked(&self.0).add(&whole(row));
        added.map_err(refused)
    }

    /// Adds `times` items, each with the judgements `row`.
    fn add_count(&self, row: Vec<Count<u64>>, times: Count<u64>) -> PyResult<()> {
        let added = locked(&self.0).add_count(&whole(row), times.0);
        added.map_err(refused)
    }

    /// Adds one item given as one label a coder.
    fn add_labels(&self, labels: Vec<Count<usize>>) -> PyResult<()> {
        let labels: Vec<usize> = labels.into_iter().map(|l| l.0).collect();
        let added = locked(&self.0).add_labels(&labels);
        added.map_err(refused)
    }

    /// Adds every item of `other`.
    fn merge(&self, other: &PyManyCodersFold) -> PyResult<()> {
        let theirs = locked(&other.0).clone();
        let merged = locked(&self.0).merge(&theirs);
        merged.map_err(refused)
    }

    /// The value: refused for no items, and where every judgement is in one category.
    fn result(&self) -> PyResult<PyManyCoders> {
        let got = locked(&self.0).result();
        got.map(PyManyCoders).map_err(refused)
    }

    #[getter]
    fn categories(&self) -> usize {
        locked(&self.0).categories()
    }

    #[getter]
    fn coders(&self) -> u64 {
        locked(&self.0).coders()
    }

    #[getter]
    fn items(&self) -> u64 {
        locked(&self.0).items()
    }

    #[getter]
    fn counts<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let counts = locked(&self.0).counts().to_vec();
        PyTuple::new(py, counts)
    }

    #[getter]
    fn agreeing(&self) -> u64 {
        locked(&self.0).agreeing()
    }

    fn __eq__(&self, other: &PyManyCodersFold) -> bool {
        let theirs = locked(&other.0).clone();
        *locked(&self.0) == theirs
    }

    fn __repr__(&self) -> String {
        let f = locked(&self.0);
        format!(
            "ManyCodersFold(items={}, coders={}, categories={})",
            f.items(),
            f.coders(),
            f.categories()
        )
    }
}

/// Multi-pi of a table, `table[i][k]` the coders who put item `i` in category `k`, every item
/// judged by `coders`.
#[pyfunction]
fn stat_many_coders(table: Vec<Vec<Count<u64>>>, coders: Count<u64>) -> PyResult<PyManyCoders> {
    let table: Vec<Vec<u64>> = table.into_iter().map(whole).collect();
    stat::many_coders(&table, coders.0)
        .map(PyManyCoders)
        .map_err(refused)
}

/// The reasons `value` is not `many_coders`'s value of `table`, empty when it is.
#[pyfunction]
fn stat_verify_many_coders(
    table: Vec<Vec<Count<u64>>>,
    coders: Count<u64>,
    value: &PyManyCoders,
) -> PyResult<Vec<String>> {
    let table: Vec<Vec<u64>> = table.into_iter().map(whole).collect();
    stat::verify_many_coders(&table, coders.0, &value.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("stat_ManyCoders", py.get_type::<PyManyCoders>())?;
    m.add("stat_ManyCodersFold", py.get_type::<PyManyCodersFold>())?;
    m.add_function(wrap_pyfunction!(stat_many_coders, m)?)?;
    m.add_function(wrap_pyfunction!(stat_verify_many_coders, m)?)?;
    Ok(())
}
