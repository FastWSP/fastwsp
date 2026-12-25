//! The binding of the exposure of `fastwsp::measure::ledger`: the share of calls that fall where
//! two routes can differ, or that the set is blind there, and its checker.

use super::ledger_claim::fields_out;
use super::{count, exact_out, frozen, list, n, outside, refused, s, show, tally, Out};
use fastwsp::measure::ledger;
use js_sys::Uint8Array;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// How often a set of calls fell where two routes can differ (LEDGER-EXPOSURE): `new
/// Exposure(calls, callsDigest, differDigest, counts)`, one count a differing argument, each a
/// safe integer or a `BigInt`. A count going out is a number while it is a safe integer and a
/// `BigInt` past it; `share` is exact text, or `undefined` with no calls.
#[wasm_bindgen(js_name = Exposure)]
pub struct JsLedgerExposure(ledger::Exposure);

#[wasm_bindgen(js_class = Exposure)]
impl JsLedgerExposure {
    #[wasm_bindgen(constructor)]
    pub fn new(
        calls: JsValue,
        calls_digest: &str,
        differ_digest: &str,
        counts: JsValue,
    ) -> Out<JsLedgerExposure> {
        let calls = count(&calls)?;
        let counts = list(&counts, "the counts")?
            .iter()
            .map(count::<u64>)
            .collect::<Out<Vec<u64>>>()?;
        ledger::Exposure::new(calls, calls_digest, differ_digest, counts)
            .map(Self)
            .map_err(refused)
    }

    /// The number of calls.
    #[wasm_bindgen(getter)]
    pub fn calls(&self) -> JsValue {
        tally(self.0.calls())
    }

    /// The digest of the calls as given.
    #[wasm_bindgen(getter, js_name = callsDigest)]
    pub fn calls_digest(&self) -> String {
        self.0.calls_digest().into()
    }

    /// The digest of the differing arguments as given.
    #[wasm_bindgen(getter, js_name = differDigest)]
    pub fn differ_digest(&self) -> String {
        self.0.differ_digest().into()
    }

    /// One count a differing argument, a frozen array.
    #[wasm_bindgen(getter)]
    pub fn counts(&self) -> JsValue {
        frozen(self.0.counts().iter().map(|&c| tally(c)))
    }

    /// The sum of the counts.
    #[wasm_bindgen(getter)]
    pub fn exposed(&self) -> JsValue {
        tally(self.0.exposed())
    }

    /// The differing arguments met at least once.
    #[wasm_bindgen(getter)]
    pub fn met(&self) -> JsValue {
        n(self.0.met())
    }

    /// The sight's word.
    #[wasm_bindgen(getter)]
    pub fn sight(&self) -> String {
        self.0.sight().as_str().into()
    }

    /// The share exposed over calls as exact text, or `undefined` with no calls.
    #[wasm_bindgen(getter)]
    pub fn share(&self) -> JsValue {
        self.0.share().map_or(JsValue::UNDEFINED, |r| exact_out(&r))
    }

    /// The record's kind, `exposure`.
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> String {
        "exposure".into()
    }

    /// The record's fields after `kind`, `prev` and `streams`, as `[name, value]` pairs.
    pub fn fields(&self) -> JsValue {
        fields_out(&self.0.record())
    }

    /// The record's bytes after 64 zeros.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()` in lowercase hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }
}

/// Arguments given as an array of `Uint8Array`.
fn arguments(v: &JsValue, what: &'static str) -> Out<Vec<Vec<u8>>> {
    list(v, what)?
        .iter()
        .map(|a| {
            a.dyn_ref::<Uint8Array>()
                .map(Uint8Array::to_vec)
                .ok_or_else(|| outside("an argument", format!("{} is not a Uint8Array", show(a))))
        })
        .collect()
}

/// How often `calls` fell on each of `differ`, both arrays of `Uint8Array`.
#[wasm_bindgen]
pub fn ledger_exposure(calls: JsValue, differ: JsValue) -> Out<JsLedgerExposure> {
    ledger::exposure(
        &arguments(&calls, "the calls")?,
        &arguments(&differ, "the differing arguments")?,
    )
    .map(JsLedgerExposure)
    .map_err(refused)
}

/// The reasons `exposure` is not what `exposure(calls, differ)` gives, an empty frozen array when
/// it is, counted by the plain method.
#[wasm_bindgen]
pub fn ledger_verify_exposure(
    calls: JsValue,
    differ: JsValue,
    exposure: &JsLedgerExposure,
) -> Out<JsValue> {
    let (calls, differ) = (
        arguments(&calls, "the calls")?,
        arguments(&differ, "the differing arguments")?,
    );
    ledger::verify_exposure(&calls, &differ, &exposure.0)
        .map(|r| frozen(r.iter().map(|x| s(x))))
        .map_err(refused)
}
