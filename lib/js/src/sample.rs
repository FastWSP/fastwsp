//! The binding of `fastwsp::measure::sample`.

use super::{count, exact, exacts, given, refused, Out};
use fastwsp::ground::wide;
use fastwsp::measure::sample;
use wasm_bindgen::prelude::*;

/// The grid given, or the default of 16 bits.
fn sample_bits(bits: &JsValue) -> Out<u32> {
    Ok(given(bits)
        .map(count::<u32>)
        .transpose()?
        .unwrap_or(sample::DEFAULT_BITS))
}

/// The budget given, or the default of 64 limbs.
fn sample_limbs(budget: &JsValue) -> Out<u32> {
    Ok(given(budget)
        .map(count::<u32>)
        .transpose()?
        .unwrap_or(wide::DEFAULT_LIMBS))
}

/// A sample quantile with what it was formed from (SAMPLE-QUANTILE): the rule, the two order
/// statistics and their places, the weight between them and the value, each fraction as exact
/// text. The constructor only places the fields; `checkQuantile` judges a claim.
#[wasm_bindgen(js_name = sample_Quantile)]
pub struct JsSampleQuantile(sample::Quantile);

#[wasm_bindgen(js_class = sample_Quantile)]
impl JsSampleQuantile {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rule: JsValue,
        p: JsValue,
        count_of: JsValue,
        lower_index: JsValue,
        upper_index: JsValue,
        weight: JsValue,
        lower: JsValue,
        upper: JsValue,
        value: JsValue,
    ) -> Out<JsSampleQuantile> {
        Ok(JsSampleQuantile(sample::Quantile::new(
            count(&rule)?,
            exact(&p)?,
            count(&count_of)?,
            count(&lower_index)?,
            count(&upper_index)?,
            exact(&weight)?,
            exact(&lower)?,
            exact(&upper)?,
            exact(&value)?,
        )))
    }

    /// The value whose canonical bytes these are.
    pub fn read(bytes: &[u8]) -> Out<JsSampleQuantile> {
        sample::Quantile::read(bytes)
            .map(JsSampleQuantile)
            .map_err(refused)
    }

    /// The canonical bytes, 208 of them.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The rule, 1 to 9.
    #[wasm_bindgen(getter)]
    pub fn rule(&self) -> u8 {
        self.0.rule
    }

    /// The share asked for.
    #[wasm_bindgen(getter)]
    pub fn p(&self) -> String {
        self.0.p.to_string()
    }

    /// The number of values in the sample.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> u64 {
        self.0.count
    }

    /// The place of the lower order statistic, counted from 1.
    #[wasm_bindgen(getter = lowerIndex)]
    pub fn lower_index(&self) -> u64 {
        self.0.lower_index
    }

    /// The place of the upper order statistic.
    #[wasm_bindgen(getter = upperIndex)]
    pub fn upper_index(&self) -> u64 {
        self.0.upper_index
    }

    /// The weight of the upper order statistic.
    #[wasm_bindgen(getter)]
    pub fn weight(&self) -> String {
        self.0.weight.to_string()
    }

    /// The order statistic at `lowerIndex`.
    #[wasm_bindgen(getter)]
    pub fn lower(&self) -> String {
        self.0.lower.to_string()
    }

    /// The order statistic at `upperIndex`.
    #[wasm_bindgen(getter)]
    pub fn upper(&self) -> String {
        self.0.upper.to_string()
    }

    /// The quantile.
    #[wasm_bindgen(getter)]
    pub fn value(&self) -> String {
        self.0.value.to_string()
    }

    pub fn equals(&self, o: &JsSampleQuantile) -> bool {
        self.0 == o.0
    }
}

/// The quantile of a sample at `p` by the rule of that number, 1 to 9 (SAMPLE-QUANTILE). `sorted`
/// is the sample in non-decreasing order; no rule is a default.
#[wasm_bindgen]
pub fn sample_quantile(sorted: JsValue, p: JsValue, rule: JsValue) -> Out<JsSampleQuantile> {
    sample::quantile(&exacts(&sorted)?, &exact(&p)?, count(&rule)?)
        .map(JsSampleQuantile)
        .map_err(refused)
}

/// Whether `claimed` is the quantile of `sample` that it says it is: the sample is counted, in
/// any order, and `quantile` is not called.
#[wasm_bindgen]
pub fn sample_check_quantile(sample: JsValue, claimed: &JsSampleQuantile) -> Out<bool> {
    sample::check_quantile(&exacts(&sample)?, &claimed.0).map_err(refused)
}

/// The limits for a share of an endless pool, each enclosed on the grid `2^-bits`
/// (SAMPLE-PROPORTION): `lower` is at or below the lower limit and less than one step from it,
/// `upper` at or above the upper limit, each as exact text. The constructor only places the
/// fields; `checkProportion` judges a claim.
#[wasm_bindgen(js_name = sample_Proportion)]
pub struct JsSampleProportion(sample::Proportion);

#[wasm_bindgen(js_class = sample_Proportion)]
impl JsSampleProportion {
    #[wasm_bindgen(constructor)]
    pub fn new(
        successes: JsValue,
        trials: JsValue,
        alpha: JsValue,
        bits: JsValue,
        lower: JsValue,
        upper: JsValue,
    ) -> Out<JsSampleProportion> {
        Ok(JsSampleProportion(sample::Proportion::new(
            count(&successes)?,
            count(&trials)?,
            exact(&alpha)?,
            count(&bits)?,
            exact(&lower)?,
            exact(&upper)?,
        )))
    }

    /// The value whose canonical bytes these are.
    pub fn read(bytes: &[u8]) -> Out<JsSampleProportion> {
        sample::Proportion::read(bytes)
            .map(JsSampleProportion)
            .map_err(refused)
    }

    /// The canonical bytes, 136 of them.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The successes counted.
    #[wasm_bindgen(getter)]
    pub fn successes(&self) -> u64 {
        self.0.successes
    }

    /// The trials made.
    #[wasm_bindgen(getter)]
    pub fn trials(&self) -> u64 {
        self.0.trials
    }

    /// The chance left outside the limits, half of it to each side.
    #[wasm_bindgen(getter)]
    pub fn alpha(&self) -> String {
        self.0.alpha.to_string()
    }

    /// The grid reached: both ends are multiples of `2^-bits`.
    #[wasm_bindgen(getter)]
    pub fn bits(&self) -> u32 {
        self.0.bits
    }

    /// The grid point at or below the lower limit.
    #[wasm_bindgen(getter)]
    pub fn lower(&self) -> String {
        self.0.lower.to_string()
    }

    /// The grid point at or above the upper limit.
    #[wasm_bindgen(getter)]
    pub fn upper(&self) -> String {
        self.0.upper.to_string()
    }

    pub fn equals(&self, o: &JsSampleProportion) -> bool {
        self.0 == o.0
    }
}

/// The limits for the share of an endless pool from `successes` in `trials`, each enclosed on the
/// grid `2^-bits` (16 where none is given) under `budget` limbs (64 where none is given). Where
/// the budget ends first, the value's `bits` is lower than asked.
#[wasm_bindgen]
pub fn sample_proportion(
    successes: JsValue,
    trials: JsValue,
    alpha: JsValue,
    bits: JsValue,
    budget: JsValue,
) -> Out<JsSampleProportion> {
    sample::proportion(
        count(&successes)?,
        count(&trials)?,
        &exact(&alpha)?,
        sample_bits(&bits)?,
        sample_limbs(&budget)?,
    )
    .map(JsSampleProportion)
    .map_err(refused)
}

/// Whether `share` is at or below the lower limit for `successes` in `trials` at `alpha`: an
/// exact decision.
#[wasm_bindgen]
pub fn sample_proportion_at_least(
    successes: JsValue,
    trials: JsValue,
    alpha: JsValue,
    share: JsValue,
    budget: JsValue,
) -> Out<bool> {
    sample::proportion_at_least(
        count(&successes)?,
        count(&trials)?,
        &exact(&alpha)?,
        &exact(&share)?,
        sample_limbs(&budget)?,
    )
    .map_err(refused)
}

/// Whether `claimed` is the enclosure of the limits that it says it is, by the other side of the
/// sum; `proportion` is not called.
#[wasm_bindgen]
pub fn sample_check_proportion(claimed: &JsSampleProportion, budget: JsValue) -> Out<bool> {
    sample::check_proportion(&claimed.0, sample_limbs(&budget)?).map_err(refused)
}
