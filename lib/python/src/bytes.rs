//! The binding of the bytes of three values that fold: the two Punkt folds of
//! `fastwsp::ground::lex`, the collection of `fastwsp::measure::rank` and the rows of
//! `fastwsp::ground::graph`. Each is written as ledger fields, named by a digest and read back.

use super::{locked, refused, PyCollection, PyPunktContextFold, PyPunktFold, PyRows};
use fastwsp::ground::{graph, lex};
use fastwsp::measure::rank;
use pyo3::prelude::*;
use pyo3::types::PyBytes;

/// A Punkt fold as ledger fields: what `punkt_fold_read` reads back.
#[pyfunction]
fn lex_punkt_fold_bytes<'py>(py: Python<'py>, fold: &PyPunktFold) -> Bound<'py, PyBytes> {
    PyBytes::new(py, &lex::punkt_fold_bytes(&locked(&fold.0)))
}

/// The SHA-256 of a Punkt fold's bytes, in lowercase hex.
#[pyfunction]
fn lex_punkt_fold_digest(fold: &PyPunktFold) -> String {
    lex::punkt_fold_digest(&locked(&fold.0))
}

/// A Punkt fold read back from its bytes, or the refusal that names the first field that does
/// not read.
#[pyfunction]
fn lex_punkt_fold_read(data: &[u8]) -> PyResult<PyPunktFold> {
    lex::punkt_fold_read(data)
        .map(|fold| PyPunktFold(std::sync::Mutex::new(fold)))
        .map_err(refused)
}

/// A Punkt context fold as ledger fields: what `punkt_context_fold_read` reads back.
#[pyfunction]
fn lex_punkt_context_fold_bytes<'py>(
    py: Python<'py>,
    fold: &PyPunktContextFold,
) -> Bound<'py, PyBytes> {
    PyBytes::new(py, &lex::punkt_context_fold_bytes(&locked(&fold.0)))
}

/// The SHA-256 of a Punkt context fold's bytes, in lowercase hex.
#[pyfunction]
fn lex_punkt_context_fold_digest(fold: &PyPunktContextFold) -> String {
    lex::punkt_context_fold_digest(&locked(&fold.0))
}

/// A Punkt context fold read back from its bytes, or the refusal that names the first field
/// that does not read.
#[pyfunction]
fn lex_punkt_context_fold_read(data: &[u8]) -> PyResult<PyPunktContextFold> {
    lex::punkt_context_fold_read(data)
        .map(|fold| PyPunktContextFold(std::sync::Mutex::new(fold)))
        .map_err(refused)
}

/// A collection as ledger fields: what `collection_read` reads back.
#[pyfunction]
fn rank_collection_bytes<'py>(py: Python<'py>, collection: &PyCollection) -> Bound<'py, PyBytes> {
    PyBytes::new(py, &rank::collection_bytes(&locked(&collection.0)))
}

/// The SHA-256 of a collection's bytes, in lowercase hex.
#[pyfunction]
fn rank_collection_digest(collection: &PyCollection) -> String {
    rank::collection_digest(&locked(&collection.0))
}

/// A collection read back from its bytes, or the refusal that names the first field that does
/// not read.
#[pyfunction]
fn rank_collection_read(data: &[u8]) -> PyResult<PyCollection> {
    rank::collection_read(data)
        .map(|collection| PyCollection(std::sync::Mutex::new(collection)))
        .map_err(refused)
}

/// Rows as ledger fields: what `rows_read` reads back.
#[pyfunction]
fn graph_rows_record<'py>(py: Python<'py>, rows: &PyRows) -> Bound<'py, PyBytes> {
    PyBytes::new(py, &graph::rows_record(&rows.0))
}

/// The SHA-256 of the rows' record, in lowercase hex.
#[pyfunction]
fn graph_rows_digest(rows: &PyRows) -> String {
    graph::rows_digest(&rows.0)
}

/// Rows read back from their record, or the refusal that names the first field that does not
/// read.
#[pyfunction]
fn graph_rows_read(data: &[u8]) -> PyResult<PyRows> {
    graph::rows_read(data).map(PyRows).map_err(refused)
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(lex_punkt_fold_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(lex_punkt_fold_digest, m)?)?;
    m.add_function(wrap_pyfunction!(lex_punkt_fold_read, m)?)?;
    m.add_function(wrap_pyfunction!(lex_punkt_context_fold_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(lex_punkt_context_fold_digest, m)?)?;
    m.add_function(wrap_pyfunction!(lex_punkt_context_fold_read, m)?)?;
    m.add_function(wrap_pyfunction!(rank_collection_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(rank_collection_digest, m)?)?;
    m.add_function(wrap_pyfunction!(rank_collection_read, m)?)?;
    m.add_function(wrap_pyfunction!(graph_rows_record, m)?)?;
    m.add_function(wrap_pyfunction!(graph_rows_digest, m)?)?;
    m.add_function(wrap_pyfunction!(graph_rows_read, m)?)?;
    Ok(())
}
