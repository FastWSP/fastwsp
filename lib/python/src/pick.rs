//! The binding of `fastwsp::ground::pick`.

use super::{chosen, fraction, refused, values, Count, Exact};
use fastwsp::ground::{num, pick};
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

/// The rule of a decision (PICK-DECIDE): the margin within which options tie, and a floor the
/// best score must pass, more than `above` and at least `at_least`, each where given. A margin
/// not given is 0. Refused with `OutsideDomain` for a negative margin.
#[pyclass(frozen, eq, module = "fastwsp.ground.pick", name = "Rule")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyPickRule(pub(crate) pick::Rule);

impl PyPickRule {
    /// The class of a rule of the crate.
    pub(crate) fn of(rule: pick::Rule) -> Self {
        Self(rule)
    }
}

#[pymethods]
impl PyPickRule {
    #[new]
    #[pyo3(signature = (margin = None, above = None, at_least = None))]
    fn new(margin: Option<Exact>, above: Option<Exact>, at_least: Option<Exact>) -> PyResult<Self> {
        let margin = margin.map_or(num::Rational::ZERO, |m| m.0);
        pick::Rule::new(above.map(|a| a.0), at_least.map(|a| a.0), margin)
            .map(Self::of)
            .map_err(refused)
    }

    /// The score the best must be more than, or None.
    #[getter]
    fn above<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.above().map(|a| fraction(py, a)).transpose()
    }

    /// The score the best must reach, or None.
    #[getter]
    fn at_least<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.at_least().map(|a| fraction(py, a)).transpose()
    }

    /// The margin: an option ties when the best leads it by no more than this.
    #[getter]
    fn margin<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyAny>> {
        fraction(py, self.0.margin())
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
        format!("Rule(digest={:?})", self.0.digest())
    }
}

/// A decision over scored options (PICK-DECIDE), and its own certificate: the rule, how many
/// options there were, the best score, the options that tie for it, and the gap to the best of
/// the rest. Built as a certificate to be checked by `verify_decision`; refused with
/// `OutsideDomain` where its parts cannot stand together.
#[pyclass(frozen, eq, module = "fastwsp.ground.pick", name = "Decision")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyPickDecision(pub(crate) pick::Decision);

impl PyPickDecision {
    /// The class of a decision of the crate.
    pub(crate) fn of(decision: pick::Decision) -> Self {
        Self(decision)
    }
}

#[pymethods]
impl PyPickDecision {
    #[new]
    #[pyo3(signature = (rule, options, best, tied, gap))]
    fn new(
        rule: &PyPickRule,
        options: Count<usize>,
        best: Option<Exact>,
        tied: Vec<Count<usize>>,
        gap: Option<Exact>,
    ) -> PyResult<Self> {
        let tied = tied.into_iter().map(|i| i.0).collect();
        let (best, gap) = (best.map(|b| b.0), gap.map(|g| g.0));
        pick::Decision::new(rule.0.clone(), options.0, best, tied, gap)
            .map(Self::of)
            .map_err(refused)
    }

    /// The rule it was made under.
    #[getter]
    fn rule(&self) -> PyPickRule {
        PyPickRule::of(self.0.rule().clone())
    }

    /// How many options were scored.
    #[getter]
    fn options(&self) -> usize {
        self.0.options()
    }

    /// The largest score, or None where there was no option.
    #[getter]
    fn best<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.best().map(|b| fraction(py, b)).transpose()
    }

    /// The options within the margin of the best, in increasing order, as a tuple.
    #[getter]
    fn tied<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.tied())
    }

    /// The best score less the largest score outside the tied options, or None.
    #[getter]
    fn gap<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyAny>>> {
        self.0.gap().map(|g| fraction(py, g)).transpose()
    }

    /// `"nothing"`, `"chosen"` or `"tied"`.
    #[getter]
    fn verdict(&self) -> &'static str {
        self.0.verdict().as_str()
    }

    /// The one option, exactly when one alone is tied; otherwise None.
    #[getter]
    fn choice(&self) -> Option<usize> {
        self.0.choice()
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
        format!("Decision(digest={:?})", self.0.digest())
    }
}

/// The fair answers of an apportionment (PICK-APPORTION), as one value: the seats every fair
/// answer gives each claim (`sure`), the claims that tie (`tied`), and how many seats are left
/// open among them (`open`). `method` is `"hamilton"`, `"jefferson"`, `"webster"`, `"adams"`,
/// `"dean"` or `"huntington"`. Built as a certificate to be checked by `verify_shares`; refused
/// with `OutsideDomain` where its parts cannot stand together.
#[pyclass(frozen, eq, module = "fastwsp.ground.pick", name = "Shares")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyPickShares(pub(crate) pick::Shares);

#[pymethods]
impl PyPickShares {
    #[new]
    fn new(
        method: &str,
        seats: Count<u64>,
        sure: Vec<Count<u64>>,
        tied: Vec<Count<usize>>,
        open: Count<u64>,
    ) -> PyResult<Self> {
        let method = chosen::<pick::Method>(method)?;
        let sure = sure.into_iter().map(|a| a.0).collect();
        let tied = tied.into_iter().map(|i| i.0).collect();
        pick::Shares::new(method, seats.0, sure, tied, open.0)
            .map(Self)
            .map_err(refused)
    }

    /// The method the seats were shared by, as its word.
    #[getter]
    fn method(&self) -> &'static str {
        self.0.method().as_str()
    }

    /// The seats shared out.
    #[getter]
    fn seats(&self) -> u64 {
        self.0.seats()
    }

    /// The seats every fair answer gives each claim, as a tuple.
    #[getter]
    fn sure<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.sure())
    }

    /// The claims that tie for the open seats, in increasing order, as a tuple.
    #[getter]
    fn tied<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.tied())
    }

    /// The seats left open among the tied claims: 0 where nothing ties.
    #[getter]
    fn open(&self) -> u64 {
        self.0.open()
    }

    /// The one fair answer, as a tuple, where nothing ties; otherwise None.
    #[getter]
    fn only<'py>(&self, py: Python<'py>) -> PyResult<Option<Bound<'py, PyTuple>>> {
        self.0.only().map(|a| PyTuple::new(py, a)).transpose()
    }

    /// The fair answer that gives the open seats to the tied claims `chosen`, as a tuple. Refused
    /// with `OutsideDomain` unless `chosen` rises strictly, names tied claims only and is as long
    /// as the seats left open.
    fn answer<'py>(
        &self,
        py: Python<'py>,
        chosen: Vec<Count<usize>>,
    ) -> PyResult<Bound<'py, PyTuple>> {
        let chosen: Vec<usize> = chosen.into_iter().map(|i| i.0).collect();
        PyTuple::new(py, self.0.answer(&chosen).map_err(refused)?)
    }

    /// Whether `answer` is one of the fair answers. A vector of another length is not.
    fn contains(&self, answer: Vec<Count<u64>>) -> bool {
        let answer: Vec<u64> = answer.into_iter().map(|a| a.0).collect();
        self.0.contains(&answer)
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
        format!("Shares(digest={:?})", self.0.digest())
    }
}

/// The decision over `scores` under `rule` (PICK-DECIDE): nothing, one option, or the options
/// that tie within the margin of the best. It never picks among the tied. Refused with
/// `OutsideDomain` for more than 2²⁰ scores and with `Overflow` where a lead does not fit.
#[pyfunction]
fn pick_decide(scores: Vec<Exact>, rule: &PyPickRule) -> PyResult<PyPickDecision> {
    pick::decide(&values(scores), &rule.0)
        .map(PyPickDecision::of)
        .map_err(refused)
}

/// The reasons `decision` is not the decision over `scores` under the rule it carries, checked
/// against the scores alone; empty when it is.
#[pyfunction]
fn pick_verify_decision(scores: Vec<Exact>, decision: &PyPickDecision) -> PyResult<Vec<String>> {
    pick::verify_decision(&values(scores), &decision.0).map_err(refused)
}

/// `seats` whole seats shared out by `claims` (PICK-APPORTION), as the set of every fair answer.
/// `method` is `"hamilton"` (largest remainders), or a divisor method: `"jefferson"` (rounding
/// down), `"webster"` (at one half), `"adams"` (up, so that no claim holds two seats while a claim
/// above 0 holds none), `"dean"` (at the harmonic mean) or `"huntington"` (equal proportions, at
/// the geometric mean, compared by squares). A tie is never broken. Refused with
/// `OutsideDomain` for more than 2¹⁶ claims, more than 2²⁰ seats, a negative claim, a word that
/// is no method, or seats to share and no claim above 0; and with `Overflow` where the claims'
/// least common denominator or their scaled sum passes 2¹⁰⁰.
#[pyfunction]
fn pick_apportion(claims: Vec<Exact>, seats: Count<u64>, method: &str) -> PyResult<PyPickShares> {
    let method = chosen::<pick::Method>(method)?;
    pick::apportion(&values(claims), seats.0, method)
        .map(PyPickShares)
        .map_err(refused)
}

/// The reasons `shares` is not the set of fair answers for `claims`, by its own method and
/// seats, checked against the claims alone; empty when it is. Refused as `apportion` refuses the
/// claims.
#[pyfunction]
fn pick_verify_shares(claims: Vec<Exact>, shares: &PyPickShares) -> PyResult<Vec<String>> {
    pick::verify_shares(&values(claims), &shares.0).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("pick_Rule", py.get_type::<PyPickRule>())?;
    m.add("pick_Decision", py.get_type::<PyPickDecision>())?;
    m.add("pick_Shares", py.get_type::<PyPickShares>())?;
    m.add_function(wrap_pyfunction!(pick_decide, m)?)?;
    m.add_function(wrap_pyfunction!(pick_verify_decision, m)?)?;
    m.add_function(wrap_pyfunction!(pick_apportion, m)?)?;
    m.add_function(wrap_pyfunction!(pick_verify_shares, m)?)?;
    Ok(())
}
