//! The binding of the best match of `fastwsp::measure::rank`: a match that can say nothing, or
//! these tie, with the sum each term carried and its checker.

use super::pick::{JsPickDecision, JsPickRule};
use super::{
    count, exact, frozen, indices, list, n, outside, overflow, refused, s, show, signed,
    JsCollection, Out,
};
use fastwsp::measure::rank;
use js_sys::{Array, BigInt};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// A count that may pass 2⁵³: a number while it is a safe integer, otherwise a `BigInt`.
fn wide_out(v: u64) -> JsValue {
    if v < (1 << 53) {
        JsValue::from_f64(v as f64)
    } else {
        BigInt::from(v).into()
    }
}

/// A sum going in: its decimal text, as it comes out, or a safe integer or a `BigInt`. A text
/// that is not an optional minus and decimal digits is `OutsideDomain`, and one past 128 bits
/// `Overflow`.
fn sum_of(v: &JsValue) -> Out<i128> {
    let Some(t) = v.as_string() else {
        return signed(v);
    };
    let digits = t.strip_prefix('-').unwrap_or(&t);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(outside(
            "a sum",
            format!("{} is not a whole number", show(v)),
        ));
    }
    t.parse().map_err(|_| overflow("a sum"))
}

/// The `(term, sum)` pairs going out: frozen `[term, sum]`, the sum as decimal text.
fn pairs_out(pairs: &[(usize, i128)]) -> JsValue {
    frozen(
        pairs
            .iter()
            .map(|(t, sum)| frozen([n(*t), s(&sum.to_string())])),
    )
}

/// Documents given as an array of arrays of term indices.
fn documents_of(v: &JsValue) -> Out<Vec<Vec<usize>>> {
    if !Array::is_array(v) {
        return Err(outside("documents", format!("{} is not an array", show(v))));
    }
    let array = v.unchecked_ref::<Array>();
    (0..array.length())
        .map(|i| indices(&array.get(i), "a document"))
        .collect()
}

/// The best match of a query among documents (RANK-MATCH), and its own certificate: `slack`, how
/// far a computed score may lie below the real one; `decision`, a `pick.Decision` under the
/// caller's rule with its margin widened by that slack; `carried`, for each tied document in the
/// order of the decision's `tied`, its frozen `[term, sum]` pairs in ascending term, each sum as
/// decimal text; `scores`, the tied documents' scores as decimal text. `new Match(slack,
/// decision, carried)` builds one to be checked by `verifyMatch`; a sum goes in as decimal text,
/// a safe integer or a `BigInt`.
#[wasm_bindgen(js_name = Match)]
pub struct JsRankMatch(rank::Match);

#[wasm_bindgen(js_class = Match)]
impl JsRankMatch {
    #[wasm_bindgen(constructor)]
    pub fn new(slack: JsValue, decision: &JsPickDecision, carried: JsValue) -> Out<JsRankMatch> {
        let carried = list(&carried, "the carried lists")?
            .iter()
            .map(|one| {
                list(one, "a carried list")?
                    .iter()
                    .map(|pair| {
                        let both = list(pair, "a carried pair")?;
                        if both.len() != 2 {
                            return Err(outside(
                                "a carried pair",
                                format!("{} is not [term, sum]", show(pair)),
                            ));
                        }
                        Ok((count(&both[0])?, sum_of(&both[1])?))
                    })
                    .collect::<Out<Vec<(usize, i128)>>>()
            })
            .collect::<Out<Vec<_>>>()?;
        rank::Match::new(count(&slack)?, decision.0.clone(), carried)
            .map(JsRankMatch)
            .map_err(refused)
    }

    /// How far below the real score a computed one may lie: a number, or a `BigInt` past 2⁵³.
    #[wasm_bindgen(getter)]
    pub fn slack(&self) -> JsValue {
        wide_out(self.0.slack())
    }

    /// The decision over the documents' scores, under the rule with its margin widened.
    #[wasm_bindgen(getter)]
    pub fn decision(&self) -> JsPickDecision {
        JsPickDecision::of(self.0.decision().clone())
    }

    /// For each tied document, its frozen `[term, sum]` pairs in ascending term.
    #[wasm_bindgen(getter)]
    pub fn carried(&self) -> JsValue {
        frozen(self.0.carried().iter().map(|list| pairs_out(list)))
    }

    /// The tied documents' scores, each the sum of its list, as decimal text.
    #[wasm_bindgen(getter)]
    pub fn scores(&self) -> JsValue {
        frozen(self.0.scores().iter().map(|v| s(&v.to_string())))
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in lower-case hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }
}

/// The sums each query term carries for one document (RANK-MATCH): frozen `[term, sum]` in
/// ascending term, only sums above 0, each sum as decimal text. Refused as `Collection.bm25`
/// refuses, and for a query of more than 2¹⁶ terms.
#[wasm_bindgen]
pub fn rank_match_terms(
    collection: &JsCollection,
    query: JsValue,
    document: JsValue,
    k1: JsValue,
    b: JsValue,
    frac_bits: JsValue,
) -> Out<JsValue> {
    rank::match_terms(
        &collection.0,
        &indices(&query, "a query")?,
        &indices(&document, "a document")?,
        exact(&k1)?,
        exact(&b)?,
        count(&frac_bits)?,
    )
    .map(|pairs| pairs_out(&pairs))
    .map_err(refused)
}

/// How far below the real score a computed one may lie (RANK-MATCH): 3 for every place of the
/// query whose term is found in fewer than half the documents.
#[wasm_bindgen]
pub fn rank_match_slack(collection: &JsCollection, query: JsValue) -> Out<JsValue> {
    rank::match_slack(&collection.0, &indices(&query, "a query")?)
        .map(wide_out)
        .map_err(refused)
}

/// The best match of `query` among `documents` (RANK-MATCH): one tie group, or nothing, under
/// `rule` with its margin widened by the slack.
#[wasm_bindgen]
pub fn rank_best_match(
    collection: &JsCollection,
    query: JsValue,
    documents: JsValue,
    k1: JsValue,
    b: JsValue,
    frac_bits: JsValue,
    rule: &JsPickRule,
) -> Out<JsRankMatch> {
    let query = indices(&query, "a query")?;
    let documents = documents_of(&documents)?;
    rank::best_match(
        &collection.0,
        &query,
        &documents,
        exact(&k1)?,
        exact(&b)?,
        count(&frac_bits)?,
        &rule.0,
    )
    .map(JsRankMatch)
    .map_err(refused)
}

/// The reasons `found` is not the match of these inputs, computed again from the collection's
/// counts alone: a frozen array of texts, empty when it is.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn rank_verify_match(
    collection: &JsCollection,
    query: JsValue,
    documents: JsValue,
    k1: JsValue,
    b: JsValue,
    frac_bits: JsValue,
    rule: &JsPickRule,
    found: &JsRankMatch,
) -> Out<JsValue> {
    let query = indices(&query, "a query")?;
    let documents = documents_of(&documents)?;
    rank::verify_match(
        &collection.0,
        &query,
        &documents,
        exact(&k1)?,
        exact(&b)?,
        count(&frac_bits)?,
        &rule.0,
        &found.0,
    )
    .map(|reasons| frozen(reasons.iter().map(|r| s(r))))
    .map_err(refused)
}
