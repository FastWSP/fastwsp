//! The binding of `fastwsp::ground::seed`'s rounding onto a grid and weighted draw (SEED-ROUND,
//! SEED-CHOICE). A stream is given as a seed, a whole number, and a name.

use super::{fraction, refused, Count, Exact};
use fastwsp::ground::{num, seed};
use pyo3::prelude::*;
use pyo3::types::PyBytes;

fn stream_of(seed: Count<u64>, name: &str) -> seed::Stream {
    seed::Seed(seed.0).stream(name)
}

fn weights_of(xs: Vec<Exact>) -> Vec<num::Rational> {
    xs.into_iter().map(|x| x.0).collect()
}

/// A fraction rounded onto a grid by chance (SEED-ROUND): `x`, `grid`, the grid points `low`
/// and `high` either side, the `chance` of going up, all `Fraction`s, and the words read from
/// position `at`, `used` of them, and whether it went `up`. Built from its parts and refused only
/// where they cannot stand; whether it is the true outcome is `verify_rounded`'s to say.
#[pyclass(frozen, eq, module = "fastwsp.ground.seed", name = "Rounded")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyRounded(pub(crate) seed::Rounded);

#[pymethods]
impl PyRounded {
    #[new]
    #[allow(clippy::too_many_arguments)]
    fn new(
        x: Exact,
        grid: Exact,
        low: Exact,
        high: Exact,
        chance: Exact,
        at: Count<u64>,
        used: Count<u64>,
        up: bool,
    ) -> PyResult<Self> {
        seed::Rounded::new(x.0, grid.0, low.0, high.0, chance.0, at.0, used.0, up)
            .map(Self)
            .map_err(refused)
    }

    #[getter]
    fn x<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.x())
    }

    #[getter]
    fn grid<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.grid())
    }

    #[getter]
    fn low<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.low())
    }

    #[getter]
    fn high<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.high())
    }

    #[getter]
    fn chance<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.chance())
    }

    #[getter]
    fn at(&self) -> u64 {
        self.0.at()
    }

    #[getter]
    fn used(&self) -> u64 {
        self.0.used()
    }

    #[getter]
    fn up(&self) -> bool {
        self.0.up()
    }

    #[getter]
    fn result<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.result())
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
            "Rounded(x={}, grid={}, result={}, at={}, used={})",
            self.0.x(),
            self.0.grid(),
            self.0.result(),
            self.0.at(),
            self.0.used()
        )
    }
}

/// `x` rounded onto the whole multiples of `grid`, up with the chance of its remainder, by one
/// uniform draw on the stream `name` of `seed` from position `at`.
#[pyfunction]
fn seed_round_onto(
    x: Exact,
    grid: Exact,
    seed: Count<u64>,
    name: &str,
    at: Count<u64>,
) -> PyResult<PyRounded> {
    seed::round_onto(&x.0, &grid.0, &stream_of(seed, name), at.0)
        .map(PyRounded)
        .map_err(refused)
}

/// The reasons `rounded` is not the true rounding of its own `x` onto its own grid from its own
/// position on the stream `name` of `seed`, empty when it is.
#[pyfunction]
fn seed_verify_rounded(seed: Count<u64>, name: &str, rounded: &PyRounded) -> PyResult<Vec<String>> {
    seed::verify_rounded(&stream_of(seed, name), &rounded.0).map_err(refused)
}

/// One weighted draw (SEED-CHOICE): its `scale` (`plain` or `exp`), the number of `options`,
/// the option drawn, `index`, and what it read from position `at`: `used` words in `draws`
/// uniform draws, `refused` of its rounds not accepting the option they picked. Built from its
/// parts and refused only where they cannot stand; whether it is the true draw is
/// `verify_choice`'s to say.
#[pyclass(frozen, eq, module = "fastwsp.ground.seed", name = "Choice")]
#[derive(Clone, PartialEq, Eq)]
pub struct PySeedChoice(pub(crate) seed::Choice);

#[pymethods]
impl PySeedChoice {
    #[new]
    fn new(
        scale: &str,
        options: Count<usize>,
        index: Count<usize>,
        at: Count<u64>,
        used: Count<u64>,
        draws: Count<u32>,
        refused: Count<u32>,
    ) -> PyResult<Self> {
        let scale = seed::Scale::read(scale).map_err(self::refused)?;
        seed::Choice::new(scale, options.0, index.0, at.0, used.0, draws.0, refused.0)
            .map(Self)
            .map_err(self::refused)
    }

    #[getter]
    fn scale(&self) -> &'static str {
        self.0.scale().as_str()
    }

    #[getter]
    fn options(&self) -> usize {
        self.0.options()
    }

    #[getter]
    fn index(&self) -> usize {
        self.0.index()
    }

    #[getter]
    fn at(&self) -> u64 {
        self.0.at()
    }

    #[getter]
    fn used(&self) -> u64 {
        self.0.used()
    }

    #[getter]
    fn draws(&self) -> u32 {
        self.0.draws()
    }

    #[getter]
    fn refused(&self) -> u32 {
        self.0.refused()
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
            "Choice(scale={}, options={}, index={}, at={}, used={}, draws={}, refused={})",
            self.0.scale().as_str(),
            self.0.options(),
            self.0.index(),
            self.0.at(),
            self.0.used(),
            self.0.draws(),
            self.0.refused()
        )
    }
}

/// One option of `weights` drawn in proportion to its weight (`scale` `plain`) or to exp of it
/// (`exp`), with no float, on the stream `name` of `seed` from position `at`, in at most
/// `budget` uniform draws.
#[pyfunction]
fn seed_choose(
    weights: Vec<Exact>,
    scale: &str,
    seed: Count<u64>,
    name: &str,
    at: Count<u64>,
    budget: Count<u32>,
) -> PyResult<PySeedChoice> {
    let scale = seed::Scale::read(scale).map_err(refused)?;
    let weights = weights_of(weights);
    seed::choose(&weights, scale, &stream_of(seed, name), at.0, budget.0)
        .map(PySeedChoice)
        .map_err(refused)
}

/// The reasons `choice` is not the true draw from `weights` on its own scale from its own
/// position on the stream `name` of `seed`, empty when it is.
#[pyfunction]
fn seed_verify_choice(
    weights: Vec<Exact>,
    seed: Count<u64>,
    name: &str,
    choice: &PySeedChoice,
) -> PyResult<Vec<String>> {
    let weights = weights_of(weights);
    seed::verify_choice(&weights, &stream_of(seed, name), &choice.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("seed_Rounded", py.get_type::<PyRounded>())?;
    m.add("seed_Choice", py.get_type::<PySeedChoice>())?;
    m.add_function(wrap_pyfunction!(seed_round_onto, m)?)?;
    m.add_function(wrap_pyfunction!(seed_verify_rounded, m)?)?;
    m.add_function(wrap_pyfunction!(seed_choose, m)?)?;
    m.add_function(wrap_pyfunction!(seed_verify_choice, m)?)?;
    Ok(())
}
