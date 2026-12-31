//! The binding of `fastwsp::ground::num`'s exponential in fixed point (NUM-EXP-FIXED).

use super::wide::{big_int, integer};
use super::{count, exact, frozen, given, outside, refused, s, show, Out};
use fastwsp::ground::num;
use fastwsp::ground::wide::MAX_LIMBS;
use js_sys::{BigInt, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// Two whole numbers that hold `exp(x)` at `places` binary places, `lo / 2**places <= exp(x) <=
/// hi / 2**places`, and how they were shown: `halvings`, `guard` and `terms` (NUM-EXP-FIXED).
/// `x` is its exact text, `lo` and `hi` a `BigInt` of any size. `new ExpFixed(x, places, lo, hi,
/// halvings, guard, terms)` takes a claimed enclosure, `lo` and `hi` each a `BigInt`, decimal
/// text or a safe integer, which `verifyExpFixed` checks. `free()` it when done.
#[wasm_bindgen(js_name = num_ExpFixed)]
pub struct JsExpFixed(pub(crate) num::ExpFixed);

#[wasm_bindgen(js_class = num_ExpFixed)]
impl JsExpFixed {
    #[wasm_bindgen(constructor)]
    pub fn new(
        x: JsValue,
        places: JsValue,
        lo: JsValue,
        hi: JsValue,
        halvings: JsValue,
        guard: JsValue,
        terms: JsValue,
    ) -> Out<JsExpFixed> {
        let (x, places) = (exact(&x)?, count(&places)?);
        let (lo, hi) = (integer(&lo, MAX_LIMBS)?, integer(&hi, MAX_LIMBS)?);
        let (halvings, guard, terms) = (count(&halvings)?, count(&guard)?, count(&terms)?);
        num::ExpFixed::new(x, places, lo, hi, halvings, guard, terms)
            .map(JsExpFixed)
            .map_err(refused)
    }

    /// The argument, as exact text.
    #[wasm_bindgen(getter)]
    pub fn x(&self) -> String {
        self.0.x().to_string()
    }

    /// The binary places of the ends.
    #[wasm_bindgen(getter)]
    pub fn places(&self) -> u32 {
        self.0.places()
    }

    /// The lower end, `2**places` times a value at or below `exp(x)`.
    #[wasm_bindgen(getter)]
    pub fn lo(&self) -> Out<BigInt> {
        big_int(self.0.lo())
    }

    /// The upper end, `2**places` times a value at or above `exp(x)`.
    #[wasm_bindgen(getter)]
    pub fn hi(&self) -> Out<BigInt> {
        big_int(self.0.hi())
    }

    /// The times the argument was halved.
    #[wasm_bindgen(getter)]
    pub fn halvings(&self) -> u32 {
        self.0.halvings()
    }

    /// The places of work beyond `places`.
    #[wasm_bindgen(getter)]
    pub fn guard(&self) -> u32 {
        self.0.guard()
    }

    /// The terms of the series summed before the remainder.
    #[wasm_bindgen(getter)]
    pub fn terms(&self) -> u32 {
        self.0.terms()
    }

    /// Its canonical text.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// Its canonical text as UTF-8 bytes.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in lower-case hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// Another object of the same enclosure. A decision built from it reads it by this, so that
    /// the caller keeps its enclosure.
    pub fn copy(&self) -> JsExpFixed {
        JsExpFixed(self.0.clone())
    }

    pub fn equals(&self, other: &JsExpFixed) -> bool {
        self.0 == other.0
    }
}

/// An enclosure taken as a copy of its own, `undefined` and `null` none: wasm-bindgen gives Rust
/// an object only by taking it from JavaScript, and the caller keeps its enclosure.
fn enclosure_of(v: &JsValue) -> Out<Option<num::ExpFixed>> {
    const WHAT: &str = "an enclosure";
    let Some(v) = given(v) else {
        return Ok(None);
    };
    let wrong = || outside(WHAT, format!("{} is not an ExpFixed", show(v)));
    if !v.is_object() {
        return Err(wrong());
    }
    let copy = Reflect::get(v, &s("copy"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| wrong())?
        .call0(v)?;
    <JsExpFixed as wasm_bindgen::convert::TryFromJsValue>::try_from_js_value(copy)
        .map(|e| Some(e.0))
        .map_err(|_| wrong())
}

/// Whether `exp(x) < q`, and the enclosure that shows it (NUM-EXP-FIXED): `verdict`, one of
/// `"below"`, `"at_least"` and `"undecided"`, the `evaluations` made, and the `enclosure` of the
/// last, an `ExpFixed` or `undefined`. `new ExpBelow(x, q, verdict, evaluations, enclosure)`
/// takes a claimed decision, which `verifyExpBelow` checks. `free()` it when done.
#[wasm_bindgen(js_name = num_ExpBelow)]
pub struct JsExpBelow(pub(crate) num::ExpBelow);

/// A verdict from its name.
fn verdict_in(v: &JsValue) -> Out<num::ExpVerdict> {
    match v.as_string().as_deref() {
        Some("below") => Ok(num::ExpVerdict::Below),
        Some("at_least") => Ok(num::ExpVerdict::AtLeast),
        Some("undecided") => Ok(num::ExpVerdict::Undecided),
        _ => Err(outside(
            "a verdict on an exponential",
            format!(
                "{} is not \"below\", \"at_least\" or \"undecided\"",
                show(v)
            ),
        )),
    }
}

/// What a decision does past its budget, from its word, `"refuse"` when none is given.
fn end_in(v: &JsValue) -> Out<num::BudgetEnd> {
    let Some(v) = given(v) else {
        return Ok(num::BudgetEnd::Refuse);
    };
    match v.as_string().as_deref() {
        Some("refuse") => Ok(num::BudgetEnd::Refuse),
        Some("undecided") => Ok(num::BudgetEnd::Undecided),
        _ => Err(outside(
            "the end of a budget",
            format!("{} is not \"refuse\" or \"undecided\"", show(v)),
        )),
    }
}

#[wasm_bindgen(js_class = num_ExpBelow)]
impl JsExpBelow {
    #[wasm_bindgen(constructor)]
    pub fn new(
        x: JsValue,
        q: JsValue,
        verdict: JsValue,
        evaluations: JsValue,
        #[wasm_bindgen(unchecked_param_type = "num_ExpFixed | undefined | null")]
        enclosure: JsValue,
    ) -> Out<JsExpBelow> {
        let (x, q) = (exact(&x)?, exact(&q)?);
        let (verdict, evaluations) = (verdict_in(&verdict)?, count(&evaluations)?);
        num::ExpBelow::new(x, q, verdict, evaluations, enclosure_of(&enclosure)?)
            .map(JsExpBelow)
            .map_err(refused)
    }

    /// The argument, as exact text.
    #[wasm_bindgen(getter)]
    pub fn x(&self) -> String {
        self.0.x().to_string()
    }

    /// The bound, as exact text.
    #[wasm_bindgen(getter)]
    pub fn q(&self) -> String {
        self.0.q().to_string()
    }

    /// What is shown of `exp(x) < q`: `"below"`, `"at_least"` or `"undecided"`.
    #[wasm_bindgen(getter)]
    pub fn verdict(&self) -> String {
        self.0.verdict().name().to_string()
    }

    /// The evaluations made: 0 where the answer is exact, and then there is no enclosure.
    #[wasm_bindgen(getter)]
    pub fn evaluations(&self) -> u32 {
        self.0.evaluations()
    }

    /// The enclosure of the last evaluation, or `undefined`.
    #[wasm_bindgen(getter)]
    pub fn enclosure(&self) -> Option<JsExpFixed> {
        self.0.enclosure().cloned().map(JsExpFixed)
    }

    /// Its canonical text.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// Its canonical text as UTF-8 bytes.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in lower-case hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    pub fn equals(&self, other: &JsExpBelow) -> bool {
        self.0 == other.0
    }
}

/// Two whole numbers that hold `exp(x)` at `places` binary places, from at most 4,096 in
/// magnitude and at most 65,536 places, every step rounded outward.
#[wasm_bindgen]
pub fn num_exp_fixed(x: JsValue, places: JsValue) -> Out<JsExpFixed> {
    num::exp_fixed(&exact(&x)?, count(&places)?)
        .map(JsExpFixed)
        .map_err(refused)
}

/// The reasons `enclosure` is not a proved enclosure of `exp(x)`: a frozen array of texts, empty
/// when it is.
#[wasm_bindgen]
pub fn num_verify_exp_fixed(x: JsValue, enclosure: &JsExpFixed) -> Out<JsValue> {
    num::verify_exp_fixed(&exact(&x)?, &enclosure.0)
        .map(|reasons| frozen(reasons.iter().map(|r| s(r))))
        .map_err(refused)
}

/// Whether `exp(x) < q`, decided by an enclosure that clears `q`, at 64, 128, … places up to
/// `budget` evaluations; past the budget `end` is `"refuse"` (the default, also for `undefined`
/// and `null`) or `"undecided"`.
#[wasm_bindgen]
pub fn num_exp_below(x: JsValue, q: JsValue, budget: JsValue, end: JsValue) -> Out<JsExpBelow> {
    let (x, q, budget) = (exact(&x)?, exact(&q)?, count(&budget)?);
    num::exp_below(&x, &q, budget, end_in(&end)?)
        .map(JsExpBelow)
        .map_err(refused)
}

/// The reasons `decision` is not a proved answer to `exp(x) < q`: a frozen array of texts, empty
/// when it is.
#[wasm_bindgen]
pub fn num_verify_exp_below(x: JsValue, q: JsValue, decision: &JsExpBelow) -> Out<JsValue> {
    num::verify_exp_below(&exact(&x)?, &exact(&q)?, &decision.0)
        .map(|reasons| frozen(reasons.iter().map(|r| s(r))))
        .map_err(refused)
}
