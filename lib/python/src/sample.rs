//! The binding of `fastwsp::measure::sample`.

use super::{fraction, refused, values, Count, Exact};
use fastwsp::measure::sample;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// A sample quantile with what it was formed from (SAMPLE-QUANTILE): the rule, the two order
/// statistics and their places, the weight between them and the value, each fraction a
/// `Fraction`. The constructor only places the fields; `check_quantile` judges a claim.
#[pyclass(frozen, module = "fastwsp.measure.sample", name = "Quantile")]
struct PySampleQuantile(sample::Quantile);

#[pymethods]
impl PySampleQuantile {
    #[new]
    #[allow(clippy::too_many_arguments)]
    fn new(
        rule: Count<u8>,
        p: Exact,
        count: Count<u64>,
        lower_index: Count<u64>,
        upper_index: Count<u64>,
        weight: Exact,
        lower: Exact,
        upper: Exact,
        value: Exact,
    ) -> Self {
        Self(sample::Quantile::new(
            rule.0,
            p.0,
            count.0,
            lower_index.0,
            upper_index.0,
            weight.0,
            lower.0,
            upper.0,
            value.0,
        ))
    }

    /// The value whose canonical bytes these are.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        sample::Quantile::read(data).map(Self).map_err(refused)
    }

    /// The canonical bytes, 208 of them.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The rule, 1 to 9.
    #[getter]
    fn rule(&self) -> u8 {
        self.0.rule
    }

    /// The share asked for.
    #[getter]
    fn p<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.p)
    }

    /// The number of values in the sample.
    #[getter]
    fn count(&self) -> u64 {
        self.0.count
    }

    /// The place of the lower order statistic, counted from 1.
    #[getter]
    fn lower_index(&self) -> u64 {
        self.0.lower_index
    }

    /// The place of the upper order statistic.
    #[getter]
    fn upper_index(&self) -> u64 {
        self.0.upper_index
    }

    /// The weight of the upper order statistic.
    #[getter]
    fn weight<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.weight)
    }

    /// The order statistic at `lower_index`.
    #[getter]
    fn lower<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.lower)
    }

    /// The order statistic at `upper_index`.
    #[getter]
    fn upper<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.upper)
    }

    /// The quantile.
    #[getter]
    fn value<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.value)
    }

    fn __eq__(&self, other: &PySampleQuantile) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        let q = &self.0;
        format!(
            "Quantile(rule={}, p={}, count={}, lower_index={}, upper_index={}, weight={}, lower={}, upper={}, value={})",
            q.rule, q.p, q.count, q.lower_index, q.upper_index, q.weight, q.lower, q.upper, q.value
        )
    }
}

/// The quantile of a sample at `p` by the rule of that number, 1 to 9 (SAMPLE-QUANTILE). `sorted`
/// is the sample in non-decreasing order; no rule is a default.
#[pyfunction]
fn sample_quantile(sorted: Vec<Exact>, p: Exact, rule: Count<u8>) -> PyResult<PySampleQuantile> {
    sample::quantile(&values(sorted), &p.0, rule.0)
        .map(PySampleQuantile)
        .map_err(refused)
}

/// Whether `claimed` is the quantile of `sample` that it says it is: the sample is counted, in
/// any order, and `quantile` is not called.
#[pyfunction]
fn sample_check_quantile(sample: Vec<Exact>, claimed: &PySampleQuantile) -> PyResult<bool> {
    sample::check_quantile(&values(sample), &claimed.0).map_err(refused)
}

/// The limits for a share of an endless pool, each enclosed on the grid `2^-bits`
/// (SAMPLE-PROPORTION): `lower` is at or below the lower limit and less than one step from it,
/// `upper` at or above the upper limit, each a `Fraction`. The constructor only places the fields;
/// `check_proportion` judges a claim.
#[pyclass(frozen, module = "fastwsp.measure.sample", name = "Proportion")]
struct PySampleProportion(sample::Proportion);

#[pymethods]
impl PySampleProportion {
    #[new]
    fn new(
        successes: Count<u64>,
        trials: Count<u64>,
        alpha: Exact,
        bits: Count<u32>,
        lower: Exact,
        upper: Exact,
    ) -> Self {
        Self(sample::Proportion::new(
            successes.0,
            trials.0,
            alpha.0,
            bits.0,
            lower.0,
            upper.0,
        ))
    }

    /// The value whose canonical bytes these are.
    #[staticmethod]
    fn read(data: &[u8]) -> PyResult<Self> {
        sample::Proportion::read(data).map(Self).map_err(refused)
    }

    /// The canonical bytes, 136 of them.
    fn bytes<'py>(&self, py: Python<'py>) -> Bound<'py, PyBytes> {
        PyBytes::new(py, &self.0.bytes())
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    fn digest(&self) -> String {
        self.0.digest()
    }

    /// The successes counted.
    #[getter]
    fn successes(&self) -> u64 {
        self.0.successes
    }

    /// The trials made.
    #[getter]
    fn trials(&self) -> u64 {
        self.0.trials
    }

    /// The chance left outside the limits, half of it to each side.
    #[getter]
    fn alpha<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.alpha)
    }

    /// The grid reached: both ends are multiples of `2^-bits`.
    #[getter]
    fn bits(&self) -> u32 {
        self.0.bits
    }

    /// The grid point at or below the lower limit.
    #[getter]
    fn lower<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.lower)
    }

    /// The grid point at or above the upper limit.
    #[getter]
    fn upper<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, &self.0.upper)
    }

    fn __eq__(&self, other: &PySampleProportion) -> bool {
        self.0 == other.0
    }

    fn __repr__(&self) -> String {
        let c = &self.0;
        format!(
            "Proportion(successes={}, trials={}, alpha={}, bits={}, lower={}, upper={})",
            c.successes, c.trials, c.alpha, c.bits, c.lower, c.upper
        )
    }
}

/// The limits for the share of an endless pool from `successes` in `trials`, each enclosed on the
/// grid `2^-bits` under `budget` limbs (SAMPLE-PROPORTION). Where the budget ends first, the
/// value's `bits` is lower than asked.
#[pyfunction]
#[pyo3(signature = (successes, trials, alpha, bits = Count(16), budget = Count(64)))]
fn sample_proportion(
    successes: Count<u64>,
    trials: Count<u64>,
    alpha: Exact,
    bits: Count<u32>,
    budget: Count<u32>,
) -> PyResult<PySampleProportion> {
    sample::proportion(successes.0, trials.0, &alpha.0, bits.0, budget.0)
        .map(PySampleProportion)
        .map_err(refused)
}

/// Whether `share` is at or below the lower limit for `successes` in `trials` at `alpha`: an
/// exact decision.
#[pyfunction]
#[pyo3(signature = (successes, trials, alpha, share, budget = Count(64)))]
fn sample_proportion_at_least(
    successes: Count<u64>,
    trials: Count<u64>,
    alpha: Exact,
    share: Exact,
    budget: Count<u32>,
) -> PyResult<bool> {
    sample::proportion_at_least(successes.0, trials.0, &alpha.0, &share.0, budget.0)
        .map_err(refused)
}

/// Whether `claimed` is the enclosure of the limits that it says it is, by the other side of the
/// sum; `proportion` is not called.
#[pyfunction]
#[pyo3(signature = (claimed, budget = Count(64)))]
fn sample_check_proportion(claimed: &PySampleProportion, budget: Count<u32>) -> PyResult<bool> {
    sample::check_proportion(&claimed.0, budget.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("sample_Quantile", py.get_type::<PySampleQuantile>())?;
    m.add("sample_Proportion", py.get_type::<PySampleProportion>())?;
    m.add_function(wrap_pyfunction!(sample_quantile, m)?)?;
    m.add_function(wrap_pyfunction!(sample_check_quantile, m)?)?;
    m.add_function(wrap_pyfunction!(sample_proportion, m)?)?;
    m.add_function(wrap_pyfunction!(sample_proportion_at_least, m)?)?;
    m.add_function(wrap_pyfunction!(sample_check_proportion, m)?)?;
    Ok(())
}
