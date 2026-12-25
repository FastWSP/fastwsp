//! The binding of `fastwsp::ground::num`'s shown numbers (NUM-SHOWN).

use super::{count, exact, frozen, refused, s, Out};
use fastwsp::ground::num;
use wasm_bindgen::prelude::*;

/// A decimal as it was shown, with its two ends (NUM-SHOWN): `value` and the ends `lo` and `hi`
/// as exact texts, half a unit of the last place either side, and `digits`, the places after
/// the point. `new Shown(value, digits)` takes a value already rounded to that many places;
/// `Shown.read(decimal)` reads a decimal text. `free()` it when done.
#[wasm_bindgen(js_name = num_Shown)]
pub struct JsShown(num::Shown);

#[wasm_bindgen(js_class = num_Shown)]
impl JsShown {
    #[wasm_bindgen(constructor)]
    pub fn new(value: JsValue, digits: JsValue) -> Out<JsShown> {
        num::Shown::new(exact(&value)?, count(&digits)?)
            .map(JsShown)
            .map_err(refused)
    }

    /// The decimal text `-?[0-9]+(.[0-9]+)?` read as shown, at most 36 digits.
    pub fn read(decimal: &str) -> Out<JsShown> {
        num::Shown::read(decimal).map(JsShown).map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn value(&self) -> String {
        self.0.value().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn digits(&self) -> u32 {
        self.0.digits()
    }

    #[wasm_bindgen(getter)]
    pub fn lo(&self) -> String {
        self.0.lo().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn hi(&self) -> String {
        self.0.hi().to_string()
    }

    /// The one decimal text of this value with this many places.
    pub fn decimal(&self) -> String {
        self.0.decimal()
    }

    /// Where `q` lies against every value that rounds to the text: `below`, `at-or-above` or
    /// `cannot-tell`.
    pub fn against(&self, q: JsValue) -> Out<String> {
        Ok(self.0.against(&exact(&q)?).as_str().to_string())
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

    pub fn equals(&self, other: &JsShown) -> bool {
        self.0 == other.0
    }
}

/// The reasons `lo`, `hi` and `side` (`below`, `at-or-above` or `cannot-tell`) are not the
/// reading of `decimal` against `q`: a frozen array of texts, empty when they are.
#[wasm_bindgen]
pub fn num_verify_reading(
    decimal: &str,
    q: JsValue,
    lo: JsValue,
    hi: JsValue,
    side: &str,
) -> Out<JsValue> {
    let side = num::Side::read(side).map_err(refused)?;
    num::verify_reading(decimal, &exact(&q)?, &exact(&lo)?, &exact(&hi)?, side)
        .map(|reasons| frozen(reasons.iter().map(|r| s(r))))
        .map_err(refused)
}
