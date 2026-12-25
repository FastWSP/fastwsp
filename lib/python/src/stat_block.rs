//! The binding of `fastwsp::measure::stat`'s block test (STAT-PERMUTATION-BLOCK).

use super::{fraction, refused, Count, Exact};
use fastwsp::ground::{num, seed};
use fastwsp::measure::stat;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

fn exact(xs: Vec<Exact>) -> Vec<num::Rational> {
    xs.into_iter().map(|x| x.0).collect()
}

fn sizes(xs: Vec<Count<usize>>) -> Vec<usize> {
    xs.into_iter().map(|x| x.0).collect()
}

/// A block test's answer, and its own certificate (STAT-PERMUTATION-BLOCK): its key (`blocks` a
/// tuple, `tail` the word `upper`, `lower` or `both`, `draws`, `seed`, the stream's `name`), the
/// SHA-256 of the data it judged (`data`), the statistic `observed`, the arrangements judged and
/// those in the tail, whether every one was judged, and `p = (extreme + 1)/(arrangements + 1)`,
/// each number exact. Built from its parts and refused only where they cannot stand; whether
/// it is true of its data is `verify_block_test`'s to say.
#[pyclass(frozen, eq, module = "fastwsp.measure.stat", name = "BlockTest")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyBlockTest(pub(crate) stat::BlockTest);

#[pymethods]
impl PyBlockTest {
    #[new]
    #[allow(clippy::too_many_arguments)]
    fn new(
        blocks: Vec<Count<usize>>,
        tail: &str,
        draws: Count<usize>,
        seed: Count<u64>,
        name: &str,
        data: &str,
        observed: Exact,
        extreme: Count<usize>,
        arrangements: Count<usize>,
        exact: bool,
        p: Exact,
    ) -> PyResult<Self> {
        let tail: stat::Tail = tail.parse().map_err(refused)?;
        let made = stat::BlockTest::new(
            sizes(blocks),
            tail,
            draws.0,
            seed::Seed(seed.0),
            name,
            data,
            observed.0,
            extreme.0,
            arrangements.0,
            exact,
            p.0,
        );
        made.map(Self).map_err(refused)
    }

    #[getter]
    fn blocks<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.blocks())
    }

    #[getter]
    fn units(&self) -> usize {
        self.0.units()
    }

    #[getter]
    fn tail(&self) -> &'static str {
        self.0.tail().name()
    }

    #[getter]
    fn draws(&self) -> usize {
        self.0.draws()
    }

    #[getter]
    fn seed(&self) -> u64 {
        self.0.seed().0
    }

    #[getter]
    fn name(&self) -> String {
        self.0.name().to_string()
    }

    #[getter]
    fn data(&self) -> String {
        self.0.data().to_string()
    }

    #[getter]
    fn observed<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.observed())
    }

    #[getter]
    fn extreme(&self) -> usize {
        self.0.extreme()
    }

    #[getter]
    fn arrangements(&self) -> usize {
        self.0.arrangements()
    }

    #[getter]
    fn exact(&self) -> bool {
        self.0.exact()
    }

    #[getter]
    fn p<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.p())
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
            "BlockTest(tail={}, extreme={}, arrangements={}, p={})",
            self.0.tail().name(),
            self.0.extreme(),
            self.0.arrangements(),
            self.0.p()
        )
    }
}

/// A weighted sum, each place's weight times the value of the unit put there, judged against
/// its arrangements within `blocks` under `tail` (`upper`, `lower` or `both`): every one where
/// they number at most `draws`, else `draws` dealt from `seed` on the stream `name`.
#[pyfunction]
fn stat_block_test(
    values: Vec<Exact>,
    weights: Vec<Exact>,
    blocks: Vec<Count<usize>>,
    tail: &str,
    draws: Count<usize>,
    seed: Count<u64>,
    name: &str,
) -> PyResult<PyBlockTest> {
    let tail: stat::Tail = tail.parse().map_err(refused)?;
    let (values, weights, blocks) = (exact(values), exact(weights), sizes(blocks));
    stat::block_test(
        &values,
        &weights,
        &blocks,
        tail,
        draws.0,
        seed::Seed(seed.0),
        name,
    )
    .map(PyBlockTest)
    .map_err(refused)
}

/// The reasons `test` is not `block_test`'s answer for `values` and `weights` under its own key,
/// empty when it is.
#[pyfunction]
fn stat_verify_block_test(
    values: Vec<Exact>,
    weights: Vec<Exact>,
    test: &PyBlockTest,
) -> PyResult<Vec<String>> {
    stat::verify_block_test(&exact(values), &exact(weights), &test.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("stat_BlockTest", py.get_type::<PyBlockTest>())?;
    m.add_function(wrap_pyfunction!(stat_block_test, m)?)?;
    m.add_function(wrap_pyfunction!(stat_verify_block_test, m)?)?;
    Ok(())
}
