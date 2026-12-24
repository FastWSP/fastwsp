//! The binding of the naive Bayes prefix of `fastwsp::make::data`: the fewest words that prove
//! the leading class past given odds, or that none do, and its checker.

use super::{fraction, locked, refused, Count, Exact, PyNaiveBayesFold, Signed};
use fastwsp::make::data;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// The least prefix of a document that proves naive Bayes's leading class past given odds, or
/// that no prefix does (DATA-BAYES-PREFIX). `BayesPrefix(odds, frac_bits, bar, total, words,
/// known, leader, runner_up, leader_score, runner_up_score)`, `words` a whole number or `None`;
/// refused with `OutsideDomain` where its fields cannot stand together. Each score is the lower
/// end of an enclosure `[score, score + width)`, so `proved_lead >= bar` shows the clearing.
#[pyclass(frozen, eq, module = "fastwsp.make.data", name = "BayesPrefix")]
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct PyBayesPrefix(pub(crate) data::BayesPrefix);

/// The class of a prefix from its Rust value, for a later binding file of this crate.
#[allow(dead_code)]
pub(crate) fn bayes_prefix_of(value: data::BayesPrefix) -> PyBayesPrefix {
    PyBayesPrefix(value)
}

#[pymethods]
impl PyBayesPrefix {
    #[new]
    #[allow(clippy::too_many_arguments)]
    #[pyo3(signature = (odds, frac_bits, bar, total, words, known, leader, runner_up, leader_score, runner_up_score))]
    fn new(
        odds: Exact,
        frac_bits: Count<u32>,
        bar: Signed,
        total: Count<usize>,
        words: Option<Count<usize>>,
        known: Count<usize>,
        leader: Count<usize>,
        runner_up: Count<usize>,
        leader_score: Signed,
        runner_up_score: Signed,
    ) -> PyResult<Self> {
        data::BayesPrefix::new(
            odds.0,
            frac_bits.0,
            bar.0,
            total.0,
            words.map(|w| w.0),
            known.0,
            leader.0,
            runner_up.0,
            leader_score.0,
            runner_up_score.0,
        )
        .map(Self)
        .map_err(refused)
    }

    /// The odds asked for, at least 1, as a `Fraction`.
    #[getter]
    fn odds<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.odds())
    }

    /// `f`: a unit is `2^-f` of a bit.
    #[getter]
    fn frac_bits(&self) -> u32 {
        self.0.frac_bits()
    }

    /// The odds as a lead in units.
    #[getter]
    fn bar(&self) -> i128 {
        self.0.bar()
    }

    /// The words of the document: all of them were read.
    #[getter]
    fn total(&self) -> usize {
        self.0.total()
    }

    /// The least prefix that clears, or `None` where no prefix does.
    #[getter]
    fn words(&self) -> Option<usize> {
        self.0.words()
    }

    /// The tokens inside the vocabulary among the first `at` words.
    #[getter]
    fn known(&self) -> usize {
        self.0.known()
    }

    /// The leading class after `at` words.
    #[getter]
    fn leader(&self) -> usize {
        self.0.leader()
    }

    /// The best of the other classes there.
    #[getter]
    fn runner_up(&self) -> usize {
        self.0.runner_up()
    }

    /// The lower end of the leader's enclosure, in units.
    #[getter]
    fn leader_score(&self) -> i128 {
        self.0.leader_score()
    }

    /// The lower end of the runner-up's enclosure, in units.
    #[getter]
    fn runner_up_score(&self) -> i128 {
        self.0.runner_up_score()
    }

    /// `words` where it is given, else `total`.
    #[getter]
    fn at(&self) -> usize {
        self.0.at()
    }

    /// `2(1 + known)`: each enclosure is `[score, score + width)`.
    #[getter]
    fn width(&self) -> i128 {
        self.0.width()
    }

    /// `leader_score - runner_up_score - width`.
    #[getter]
    fn proved_lead(&self) -> i128 {
        self.0.proved_lead()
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

    fn __repr__(&self) -> String {
        format!("BayesPrefix(digest={:?})", self.0.digest())
    }
}

/// The least prefix of `document`, its term indices, that proves naive Bayes's leading class in
/// `fold` past `odds` (an int or a `Fraction`, at least 1), the scores at `2^frac_bits`; or that
/// none does. Refused with `OutsideDomain` where `frac_bits` passes 48, the odds are below 1, the
/// fold has one class or more than 2¹⁶, the words times the classes pass 2²⁴, or the fold holds
/// no documents or a class holds none; a float is `InexactRefused`.
#[pyfunction]
fn data_bayes_prefix(
    fold: &PyNaiveBayesFold,
    document: Vec<Count<usize>>,
    odds: Exact,
    frac_bits: Count<u32>,
) -> PyResult<PyBayesPrefix> {
    let document: Vec<usize> = document.into_iter().map(|t| t.0).collect();
    let found = data::bayes_prefix(&locked(&fold.0), &document, &odds.0, frac_bits.0);
    found.map(PyBayesPrefix).map_err(refused)
}

/// The reasons `prefix` is not the answer of `fold` and `document` at its own odds and places,
/// from the fold's counts alone; empty when it is. Refused as `bayes_prefix` refuses the fold and
/// the document.
#[pyfunction]
fn data_verify_bayes_prefix(
    fold: &PyNaiveBayesFold,
    document: Vec<Count<usize>>,
    prefix: &PyBayesPrefix,
) -> PyResult<Vec<String>> {
    let document: Vec<usize> = document.into_iter().map(|t| t.0).collect();
    let reasons = data::verify_bayes_prefix(&locked(&fold.0), &document, &prefix.0);
    reasons.map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("data_BayesPrefix", py.get_type::<PyBayesPrefix>())?;
    m.add_function(wrap_pyfunction!(data_bayes_prefix, m)?)?;
    m.add_function(wrap_pyfunction!(data_verify_bayes_prefix, m)?)?;
    Ok(())
}
