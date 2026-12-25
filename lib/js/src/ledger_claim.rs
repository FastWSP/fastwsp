//! The binding of the claim record of `fastwsp::measure::ledger`: a claim, its certificate and
//! its checker's verdict as one chained record, and its checker.

use super::{frozen, refused, s, strings, tally, Out};
use fastwsp::measure::ledger;
use wasm_bindgen::prelude::*;

/// The record's fields after `kind`, `prev` and `streams`, as a frozen array of `[name, value]`.
pub(crate) fn fields_out(record: &ledger::Record) -> JsValue {
    frozen(record.fields.iter().map(|(n, v)| frozen([s(n), s(v)])))
}

/// One check recorded (LEDGER-CLAIM): `new Claim(claim, certificate, checker, verdict, reasons)`,
/// the claim and the certificate as `Uint8Array`, the verdict one of the words `holds`,
/// `refused`, `nothing` and `unevaluated`, the reasons an array of texts. The record holds the
/// digests and lengths of the two byte strings; `ledger.append(c.kind, c.fields())` chains it.
#[wasm_bindgen(js_name = Claim)]
pub struct JsLedgerClaim(ledger::Claim);

#[wasm_bindgen(js_class = Claim)]
impl JsLedgerClaim {
    #[wasm_bindgen(constructor)]
    pub fn new(
        claim: &[u8],
        certificate: &[u8],
        checker: &str,
        verdict: &str,
        reasons: JsValue,
    ) -> Out<JsLedgerClaim> {
        let verdict = ledger::Verdict::read(verdict).map_err(refused)?;
        let reasons = strings(&reasons, "the reasons")?;
        ledger::Claim::new(claim, certificate, checker, verdict, reasons)
            .map(Self)
            .map_err(refused)
    }

    /// The SHA-256 of the claim's bytes, 64 lowercase hex digits.
    #[wasm_bindgen(getter)]
    pub fn claim(&self) -> String {
        self.0.claim().into()
    }

    /// The number of the claim's bytes.
    #[wasm_bindgen(getter, js_name = claimBytes)]
    pub fn claim_bytes(&self) -> JsValue {
        tally(self.0.claim_bytes())
    }

    /// The SHA-256 of the certificate's bytes.
    #[wasm_bindgen(getter)]
    pub fn certificate(&self) -> String {
        self.0.certificate().into()
    }

    /// The number of the certificate's bytes.
    #[wasm_bindgen(getter, js_name = certificateBytes)]
    pub fn certificate_bytes(&self) -> JsValue {
        tally(self.0.certificate_bytes())
    }

    /// The checker's name.
    #[wasm_bindgen(getter)]
    pub fn checker(&self) -> String {
        self.0.checker().into()
    }

    /// The verdict's word.
    #[wasm_bindgen(getter)]
    pub fn verdict(&self) -> String {
        self.0.verdict().as_str().into()
    }

    /// The reasons, a frozen array of texts.
    #[wasm_bindgen(getter)]
    pub fn reasons(&self) -> JsValue {
        frozen(self.0.reasons().iter().map(|r| s(r)))
    }

    /// The record's kind, `claim`.
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> String {
        "claim".into()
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

/// The reasons `record` is not the record of this check, an empty frozen array when it is; its
/// `prev` is not judged.
#[wasm_bindgen]
pub fn ledger_verify_claim(
    record: &[u8],
    claim: &[u8],
    certificate: &[u8],
    checker: &str,
    verdict: &str,
    reasons: JsValue,
) -> Out<JsValue> {
    let verdict = ledger::Verdict::read(verdict).map_err(refused)?;
    let reasons = strings(&reasons, "the reasons")?;
    ledger::verify_claim(record, claim, certificate, checker, verdict, &reasons)
        .map(|r| frozen(r.iter().map(|x| s(x))))
        .map_err(refused)
}
