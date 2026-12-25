//! The binding of `fastwsp::measure::stat`'s agreement of many coders (STAT-FLEISS).

use super::{count, exact, frozen, indices, list, refused, s, tally, Out};
use fastwsp::measure::stat;
use wasm_bindgen::prelude::*;

/// Whole counts of an array, each a safe integer or a `BigInt`.
fn counts(v: &JsValue, what: &'static str) -> Out<Vec<u64>> {
    list(v, what)?.iter().map(count).collect()
}

/// A table: an array of rows, `table[i][k]` the coders who put item `i` in category `k`.
fn table_of(v: &JsValue) -> Out<Vec<Vec<u64>>> {
    list(v, "a table")?
        .iter()
        .map(|row| counts(row, "a row"))
        .collect()
}

/// How far many coders agree beyond chance (STAT-FLEISS): multi-pi, with the counts it rests on.
/// `counts` is a frozen array, the judgements in each category over all items; `agreeing` the
/// ordered pairs of judgements of one item that agree; `observed`, `expected` and `pi` exact
/// texts. Every count is a number while it is safe, a `BigInt` past it. `new ManyCoders(coders,
/// items, counts, agreeing, observed, expected, pi)` builds one to be checked by
/// `verifyManyCoders`.
#[wasm_bindgen(js_name = ManyCoders)]
pub struct JsManyCoders(stat::ManyCoders);

#[wasm_bindgen(js_class = ManyCoders)]
impl JsManyCoders {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        coders: JsValue,
        items: JsValue,
        counts: JsValue,
        agreeing: JsValue,
        observed: JsValue,
        expected: JsValue,
        pi: JsValue,
    ) -> Out<JsManyCoders> {
        stat::ManyCoders::new(
            count(&coders)?,
            count(&items)?,
            self::counts(&counts, "the counts")?,
            count(&agreeing)?,
            exact(&observed)?,
            exact(&expected)?,
            exact(&pi)?,
        )
        .map(JsManyCoders)
        .map_err(refused)
    }

    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn coders(&self) -> JsValue {
        tally(self.0.coders())
    }

    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn items(&self) -> JsValue {
        tally(self.0.items())
    }

    #[wasm_bindgen(getter, unchecked_return_type = "readonly (number | bigint)[]")]
    pub fn counts(&self) -> JsValue {
        frozen(self.0.counts().iter().map(|c| tally(*c)))
    }

    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn agreeing(&self) -> JsValue {
        tally(self.0.agreeing())
    }

    #[wasm_bindgen(getter)]
    pub fn observed(&self) -> String {
        self.0.observed().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn expected(&self) -> String {
        self.0.expected().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn pi(&self) -> String {
        self.0.pi().to_string()
    }

    /// Its bytes, as ledger fields.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    pub fn equals(&self, other: &JsManyCoders) -> bool {
        self.0 == other.0
    }
}

/// Many coders' judgements, folded an item at a time (STAT-FLEISS): `add(row)` one item's row,
/// `addCount(row, times)` that row for several items, `addLabels(labels)` one label a coder,
/// `merge(other)` a fold of the same categories and coders, `result()` the value. Its memory is
/// in its categories, never in its items; a refused call adds nothing.
#[wasm_bindgen(js_name = ManyCodersFold)]
pub struct JsManyCodersFold(stat::ManyCodersFold);

#[wasm_bindgen(js_class = ManyCodersFold)]
impl JsManyCodersFold {
    #[wasm_bindgen(constructor)]
    pub fn new(categories: JsValue, coders: JsValue) -> Out<JsManyCodersFold> {
        stat::ManyCodersFold::new(count(&categories)?, count(&coders)?)
            .map(JsManyCodersFold)
            .map_err(refused)
    }

    pub fn add(&mut self, row: JsValue) -> Out<()> {
        self.0.add(&counts(&row, "a row")?).map_err(refused)
    }

    #[wasm_bindgen(js_name = addCount)]
    pub fn add_count(&mut self, row: JsValue, times: JsValue) -> Out<()> {
        let row = counts(&row, "a row")?;
        self.0.add_count(&row, count(&times)?).map_err(refused)
    }

    #[wasm_bindgen(js_name = addLabels)]
    pub fn add_labels(&mut self, labels: JsValue) -> Out<()> {
        let labels = indices(&labels, "labels")?;
        self.0.add_labels(&labels).map_err(refused)
    }

    pub fn merge(&mut self, other: &JsManyCodersFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    pub fn result(&self) -> Out<JsManyCoders> {
        self.0.result().map(JsManyCoders).map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn categories(&self) -> usize {
        self.0.categories()
    }

    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn coders(&self) -> JsValue {
        tally(self.0.coders())
    }

    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn items(&self) -> JsValue {
        tally(self.0.items())
    }

    #[wasm_bindgen(getter, unchecked_return_type = "readonly (number | bigint)[]")]
    pub fn counts(&self) -> JsValue {
        frozen(self.0.counts().iter().map(|c| tally(*c)))
    }

    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn agreeing(&self) -> JsValue {
        tally(self.0.agreeing())
    }

    pub fn equals(&self, other: &JsManyCodersFold) -> bool {
        self.0 == other.0
    }
}

/// Multi-pi of a table, `table[i][k]` the coders who put item `i` in category `k`, every item
/// judged by `coders`.
#[wasm_bindgen]
pub fn stat_many_coders(table: JsValue, coders: JsValue) -> Out<JsManyCoders> {
    stat::many_coders(&table_of(&table)?, count(&coders)?)
        .map(JsManyCoders)
        .map_err(refused)
}

/// The reasons `value` is not `manyCoders`'s value of `table`: a frozen array of texts, empty
/// when it is.
#[wasm_bindgen]
pub fn stat_verify_many_coders(
    table: JsValue,
    coders: JsValue,
    value: &JsManyCoders,
) -> Out<JsValue> {
    stat::verify_many_coders(&table_of(&table)?, count(&coders)?, &value.0)
        .map(|reasons| frozen(reasons.iter().map(|r| s(r))))
        .map_err(refused)
}
