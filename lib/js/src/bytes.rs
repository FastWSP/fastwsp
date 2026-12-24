//! The binding of the bytes of three values that fold: the two Punkt folds of
//! `fastwsp::ground::lex`, the collection of `fastwsp::measure::rank` and the rows of
//! `fastwsp::ground::graph`. Each is written as ledger fields, named by a digest and read back.

use super::{refused, JsCollection, JsPunktContextFold, JsPunktFold, JsRows, Out};
use fastwsp::ground::{graph, lex};
use fastwsp::measure::rank;
use wasm_bindgen::prelude::*;

/// A Punkt fold as ledger fields, a `Uint8Array`: what `punktFoldRead` reads back.
#[wasm_bindgen]
pub fn lex_punkt_fold_bytes(fold: &JsPunktFold) -> Vec<u8> {
    lex::punkt_fold_bytes(&fold.0)
}

/// The SHA-256 of a Punkt fold's bytes, in lowercase hex.
#[wasm_bindgen]
pub fn lex_punkt_fold_digest(fold: &JsPunktFold) -> String {
    lex::punkt_fold_digest(&fold.0)
}

/// A Punkt fold read back from its bytes, or the refusal that names the first field that does
/// not read.
#[wasm_bindgen]
pub fn lex_punkt_fold_read(data: &[u8]) -> Out<JsPunktFold> {
    lex::punkt_fold_read(data).map(JsPunktFold).map_err(refused)
}

/// A Punkt context fold as ledger fields, a `Uint8Array`: what `punktContextFoldRead` reads
/// back.
#[wasm_bindgen]
pub fn lex_punkt_context_fold_bytes(fold: &JsPunktContextFold) -> Vec<u8> {
    lex::punkt_context_fold_bytes(&fold.0)
}

/// The SHA-256 of a Punkt context fold's bytes, in lowercase hex.
#[wasm_bindgen]
pub fn lex_punkt_context_fold_digest(fold: &JsPunktContextFold) -> String {
    lex::punkt_context_fold_digest(&fold.0)
}

/// A Punkt context fold read back from its bytes, or the refusal that names the first field
/// that does not read.
#[wasm_bindgen]
pub fn lex_punkt_context_fold_read(data: &[u8]) -> Out<JsPunktContextFold> {
    lex::punkt_context_fold_read(data)
        .map(JsPunktContextFold)
        .map_err(refused)
}

/// A collection as ledger fields, a `Uint8Array`: what `collectionRead` reads back.
#[wasm_bindgen]
pub fn rank_collection_bytes(collection: &JsCollection) -> Vec<u8> {
    rank::collection_bytes(&collection.0)
}

/// The SHA-256 of a collection's bytes, in lowercase hex.
#[wasm_bindgen]
pub fn rank_collection_digest(collection: &JsCollection) -> String {
    rank::collection_digest(&collection.0)
}

/// A collection read back from its bytes, or the refusal that names the first field that does
/// not read.
#[wasm_bindgen]
pub fn rank_collection_read(data: &[u8]) -> Out<JsCollection> {
    rank::collection_read(data)
        .map(JsCollection)
        .map_err(refused)
}

/// Rows as ledger fields, a `Uint8Array`: what `rowsRead` reads back.
#[wasm_bindgen]
pub fn graph_rows_record(rows: &JsRows) -> Vec<u8> {
    graph::rows_record(&rows.0)
}

/// The SHA-256 of the rows' record, in lowercase hex.
#[wasm_bindgen]
pub fn graph_rows_digest(rows: &JsRows) -> String {
    graph::rows_digest(&rows.0)
}

/// Rows read back from their record, or the refusal that names the first field that does not
/// read.
#[wasm_bindgen]
pub fn graph_rows_read(data: &[u8]) -> Out<JsRows> {
    graph::rows_read(data).map(JsRows).map_err(refused)
}
