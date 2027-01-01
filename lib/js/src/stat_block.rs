//! The binding of `fastwsp::measure::stat`'s block test (STAT-PERMUTATION-BLOCK).

use super::{chosen, count, exact, exacts, frozen, list, n, refused, s, Out};
use fastwsp::ground::seed;
use fastwsp::measure::stat;
use wasm_bindgen::prelude::*;

fn blocks_of(v: &JsValue) -> Out<Vec<usize>> {
    list(v, "the blocks")?.iter().map(count).collect()
}

/// A block test's answer, and its own certificate (STAT-PERMUTATION-BLOCK): its key (`blocks` a
/// frozen array, `tail` the word `upper`, `lower` or `both`, `draws`, `seed` a `BigInt`, the
/// stream's `name`), the SHA-256 of the data it judged (`data`), the statistic `observed` as
/// exact text, the arrangements judged and those in the tail, whether every one was judged, and
/// `p = (extreme + 1)/(arrangements + 1)` as exact text. `new BlockTest(blocks, tail, draws,
/// seed, name, data, observed, extreme, arrangements, exact, p)` builds one to be checked by
/// `verifyBlockTest`.
#[wasm_bindgen(js_name = BlockTest)]
pub struct JsBlockTest(stat::BlockTest);

#[wasm_bindgen(js_class = BlockTest)]
impl JsBlockTest {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        blocks: JsValue,
        #[wasm_bindgen(unchecked_param_type = "\"upper\" | \"lower\" | \"both\"")] tail: &str,
        draws: JsValue,
        seed: JsValue,
        name: &str,
        data: &str,
        observed: JsValue,
        extreme: JsValue,
        arrangements: JsValue,
        exact: bool,
        p: JsValue,
    ) -> Out<JsBlockTest> {
        stat::BlockTest::new(
            blocks_of(&blocks)?,
            chosen::<stat::Tail>(tail)?,
            count(&draws)?,
            seed::Seed(count(&seed)?),
            name,
            data,
            self::exact(&observed)?,
            count(&extreme)?,
            count(&arrangements)?,
            exact,
            self::exact(&p)?,
        )
        .map(JsBlockTest)
        .map_err(refused)
    }

    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[]")]
    pub fn blocks(&self) -> JsValue {
        frozen(self.0.blocks().iter().map(|b| n(*b)))
    }

    #[wasm_bindgen(getter)]
    pub fn units(&self) -> usize {
        self.0.units()
    }

    #[wasm_bindgen(getter)]
    pub fn tail(&self) -> String {
        self.0.tail().name().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn draws(&self) -> usize {
        self.0.draws()
    }

    #[wasm_bindgen(getter)]
    pub fn seed(&self) -> u64 {
        self.0.seed().0
    }

    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.0.name().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn data(&self) -> String {
        self.0.data().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn observed(&self) -> String {
        self.0.observed().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn extreme(&self) -> usize {
        self.0.extreme()
    }

    #[wasm_bindgen(getter)]
    pub fn arrangements(&self) -> usize {
        self.0.arrangements()
    }

    #[wasm_bindgen(getter)]
    pub fn exact(&self) -> bool {
        self.0.exact()
    }

    #[wasm_bindgen(getter)]
    pub fn p(&self) -> String {
        self.0.p().to_string()
    }

    /// Its bytes, as ledger fields.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    pub fn equals(&self, other: &JsBlockTest) -> bool {
        self.0 == other.0
    }
}

/// A weighted sum, each place's weight times the value of the unit put there, judged against
/// its arrangements within `blocks` under `tail` (`upper`, `lower` or `both`): every one where
/// they number at most `draws`, else `draws` dealt from `seed` on the stream `name`.
#[wasm_bindgen]
#[allow(clippy::too_many_arguments)]
pub fn stat_block_test(
    values: JsValue,
    weights: JsValue,
    blocks: JsValue,
    #[wasm_bindgen(unchecked_param_type = "\"upper\" | \"lower\" | \"both\"")] tail: &str,
    draws: JsValue,
    seed: JsValue,
    name: &str,
) -> Out<JsBlockTest> {
    let (values, weights) = (exacts(&values)?, exacts(&weights)?);
    let (blocks, tail) = (blocks_of(&blocks)?, chosen::<stat::Tail>(tail)?);
    let (draws, seed) = (count(&draws)?, seed::Seed(count(&seed)?));
    stat::block_test(&values, &weights, &blocks, tail, draws, seed, name)
        .map(JsBlockTest)
        .map_err(refused)
}

/// The reasons `test` is not `blockTest`'s answer for `values` and `weights` under its own key:
/// a frozen array of texts, empty when it is.
#[wasm_bindgen]
pub fn stat_verify_block_test(
    values: JsValue,
    weights: JsValue,
    test: &JsBlockTest,
) -> Out<JsValue> {
    stat::verify_block_test(&exacts(&values)?, &exacts(&weights)?, &test.0)
        .map(|reasons| frozen(reasons.iter().map(|r| s(r))))
        .map_err(refused)
}
