//! The binding of the best match of `fastwsp::measure::rank`: a match that can say nothing, or
//! these tie, with the sum each term carried and its checker.

use super::pick::{PyPickDecision, PyPickRule};
use super::{locked, refused, Count, Exact, PyCollection, Signed};
use fastwsp::measure::rank;
use pyo3::prelude::*;
use pyo3::types::{PyBytes, PyTuple};

/// The best match of a query among documents (RANK-MATCH), and its own certificate: how far a
/// computed score may lie below the real one (`slack`), the decision under the caller's rule
/// with its margin widened by that slack, and for each tied document the sum each query term
/// carried. Built as a certificate to be checked by `verify_match`; refused with `OutsideDomain`
/// where its parts cannot stand together and with `Overflow` where a list's sum does not fit.
#[pyclass(frozen, eq, module = "fastwsp.measure.rank", name = "Match")]
#[derive(Clone, PartialEq, Eq)]
pub struct PyRankMatch(pub(crate) rank::Match);

#[pymethods]
impl PyRankMatch {
    #[new]
    fn new(
        slack: Count<u64>,
        decision: &PyPickDecision,
        carried: Vec<Vec<(Count<usize>, Signed)>>,
    ) -> PyResult<Self> {
        let carried = carried
            .into_iter()
            .map(|list| list.into_iter().map(|(t, s)| (t.0, s.0)).collect())
            .collect();
        rank::Match::new(slack.0, decision.0.clone(), carried)
            .map(Self)
            .map_err(refused)
    }

    /// How far below the real score a computed one may lie.
    #[getter]
    fn slack(&self) -> u64 {
        self.0.slack()
    }

    /// The decision over the documents' scores, under the rule with its margin widened.
    #[getter]
    fn decision(&self) -> PyPickDecision {
        PyPickDecision::of(self.0.decision().clone())
    }

    /// For each tied document, in the order of the decision's `tied`, its `(term, sum)` pairs in
    /// ascending term, as a tuple of tuples.
    #[getter]
    fn carried<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        let lists = self
            .0
            .carried()
            .iter()
            .map(|list| PyTuple::new(py, list.iter().copied()))
            .collect::<PyResult<Vec<_>>>()?;
        PyTuple::new(py, lists)
    }

    /// The tied documents' scores, each the sum of its list, as a tuple.
    #[getter]
    fn scores<'py>(&self, py: Python<'py>) -> PyResult<Bound<'py, PyTuple>> {
        PyTuple::new(py, self.0.scores())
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
        format!("Match(digest={:?})", self.0.digest())
    }
}

/// The sums each query term carries for one document (RANK-MATCH): `(term, sum)` in ascending
/// term, only sums above 0, each the BM25 part of the term floored at 0 and counted once for
/// each time the query asks for it. Refused as `Collection.bm25` refuses, and with
/// `OutsideDomain` for a query of more than 2¹⁶ terms.
#[pyfunction]
fn rank_match_terms(
    collection: &PyCollection,
    query: Vec<Count<usize>>,
    document: Vec<Count<usize>>,
    k1: Exact,
    b: Exact,
    frac_bits: Count<u32>,
) -> PyResult<Vec<(usize, i128)>> {
    let query: Vec<usize> = query.into_iter().map(|t| t.0).collect();
    let document: Vec<usize> = document.into_iter().map(|t| t.0).collect();
    let carried = rank::match_terms(
        &locked(&collection.0),
        &query,
        &document,
        k1.0,
        b.0,
        frac_bits.0,
    );
    carried.map_err(refused)
}

/// How far below the real score a computed one may lie (RANK-MATCH): 3 for every place of the
/// query whose term is found in fewer than half the documents. Refused with `OutsideDomain` for
/// a query of more than 2¹⁶ terms.
#[pyfunction]
fn rank_match_slack(collection: &PyCollection, query: Vec<Count<usize>>) -> PyResult<u64> {
    let query: Vec<usize> = query.into_iter().map(|t| t.0).collect();
    let slack = rank::match_slack(&locked(&collection.0), &query);
    slack.map_err(refused)
}

/// The best match of `query` among `documents` (RANK-MATCH): one tie group, or nothing. Every
/// document is scored at `2^frac_bits` with each term's part floored at 0, and the decision is
/// made under `rule` with its margin widened by the slack, so a document outside the tie group
/// is proved below the best by more than the rule's margin. Refused as `Collection.bm25`
/// refuses, with `OutsideDomain` for more than 2¹⁶ query terms or documents or more than 2¹⁸
/// carried pairs, and with `Overflow` where the widened margin or a lead does not fit.
#[pyfunction]
fn rank_best_match(
    collection: &PyCollection,
    query: Vec<Count<usize>>,
    documents: Vec<Vec<Count<usize>>>,
    k1: Exact,
    b: Exact,
    frac_bits: Count<u32>,
    rule: &PyPickRule,
) -> PyResult<PyRankMatch> {
    let query: Vec<usize> = query.into_iter().map(|t| t.0).collect();
    let documents: Vec<Vec<usize>> = documents
        .into_iter()
        .map(|d| d.into_iter().map(|t| t.0).collect())
        .collect();
    let found = rank::best_match(
        &locked(&collection.0),
        &query,
        &documents,
        k1.0,
        b.0,
        frac_bits.0,
        &rule.0,
    );
    found.map(PyRankMatch).map_err(refused)
}

/// The reasons `found` is not the match of these inputs, computed again from the collection's
/// counts alone; empty when it is. Refused as `best_match` refuses the inputs.
#[pyfunction]
#[allow(clippy::too_many_arguments)]
fn rank_verify_match(
    collection: &PyCollection,
    query: Vec<Count<usize>>,
    documents: Vec<Vec<Count<usize>>>,
    k1: Exact,
    b: Exact,
    frac_bits: Count<u32>,
    rule: &PyPickRule,
    found: &PyRankMatch,
) -> PyResult<Vec<String>> {
    let query: Vec<usize> = query.into_iter().map(|t| t.0).collect();
    let documents: Vec<Vec<usize>> = documents
        .into_iter()
        .map(|d| d.into_iter().map(|t| t.0).collect())
        .collect();
    let reasons = rank::verify_match(
        &locked(&collection.0),
        &query,
        &documents,
        k1.0,
        b.0,
        frac_bits.0,
        &rule.0,
        &found.0,
    );
    reasons.map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    let py = m.py();
    m.add("rank_Match", py.get_type::<PyRankMatch>())?;
    m.add_function(wrap_pyfunction!(rank_match_terms, m)?)?;
    m.add_function(wrap_pyfunction!(rank_match_slack, m)?)?;
    m.add_function(wrap_pyfunction!(rank_best_match, m)?)?;
    m.add_function(wrap_pyfunction!(rank_verify_match, m)?)?;
    Ok(())
}
