//! The binding of the rulings of `fastwsp::measure::ledger`: the ruling in force for a key, or
//! that its chain forks, and its checker.

use super::ledger_claim::fields_out;
use super::{frozen, given, list, outside, refused, s, show, strings, Out};
use fastwsp::measure::ledger;
use js_sys::{Function, Reflect, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// A ruling (LEDGER-SUPERSEDE): `new Ruling(key, replaces, body)`, `replaces` the id of the
/// ruling it replaces, or 64 zeros for a first one. Its bytes hold `replaces` as their `prev`,
/// and its `id` is their SHA-256; `Ruling.read(bytes)` reads it back.
#[wasm_bindgen(js_name = Ruling)]
pub struct JsLedgerRuling(ledger::Ruling);

#[wasm_bindgen(js_class = Ruling)]
impl JsLedgerRuling {
    #[wasm_bindgen(constructor)]
    pub fn new(key: &str, replaces: &str, body: &str) -> Out<JsLedgerRuling> {
        ledger::Ruling::new(key, replaces, body)
            .map(Self)
            .map_err(refused)
    }

    /// The ruling whose `bytes()` these are.
    pub fn read(bytes: &[u8]) -> Out<JsLedgerRuling> {
        ledger::Ruling::read(bytes).map(Self).map_err(refused)
    }

    /// The key.
    #[wasm_bindgen(getter)]
    pub fn key(&self) -> String {
        self.0.key().into()
    }

    /// The id of the ruling it replaces, or 64 zeros.
    #[wasm_bindgen(getter)]
    pub fn replaces(&self) -> String {
        self.0.replaces().into()
    }

    /// The body.
    #[wasm_bindgen(getter)]
    pub fn body(&self) -> String {
        self.0.body().into()
    }

    /// The SHA-256 of `bytes()` in lowercase hex.
    #[wasm_bindgen(getter)]
    pub fn id(&self) -> String {
        self.0.id()
    }

    /// The ruling's bytes, chained after the one it replaces.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }
}

/// How a key stands in a list of rulings: `new Succession(key, standing, replaces, ids)`, the
/// standing one of the words `absent`, `chain`, `fork` and `missing`, `replaces` an id or absent
/// (`undefined` or `null`), the ids an array of texts.
#[wasm_bindgen(js_name = Succession)]
pub struct JsLedgerSuccession(ledger::Succession);

#[wasm_bindgen(js_class = Succession)]
impl JsLedgerSuccession {
    #[wasm_bindgen(constructor)]
    pub fn new(
        key: &str,
        standing: &str,
        replaces: JsValue,
        ids: JsValue,
    ) -> Out<JsLedgerSuccession> {
        let standing = ledger::Standing::read(standing).map_err(refused)?;
        let replaces = match given(&replaces) {
            None => None,
            Some(r) => Some(
                r.as_string()
                    .ok_or_else(|| outside("rulings", format!("{} is not a text", show(r))))?,
            ),
        };
        let ids = strings(&ids, "the ids")?;
        ledger::Succession::new(key, standing, replaces.as_deref(), ids)
            .map(Self)
            .map_err(refused)
    }

    /// The key.
    #[wasm_bindgen(getter)]
    pub fn key(&self) -> String {
        self.0.key().into()
    }

    /// The standing's word.
    #[wasm_bindgen(getter)]
    pub fn standing(&self) -> String {
        self.0.standing().as_str().into()
    }

    /// For a fork the id both replace, for a missing link the id that is not there, else
    /// `undefined`.
    #[wasm_bindgen(getter)]
    pub fn replaces(&self) -> Option<String> {
        self.0.replaces().map(str::to_string)
    }

    /// The ids, a frozen array of texts.
    #[wasm_bindgen(getter)]
    pub fn ids(&self) -> JsValue {
        frozen(self.0.ids().iter().map(|i| s(i)))
    }

    /// The ruling in force: a chain's last, else `undefined`.
    #[wasm_bindgen(getter, js_name = inForce)]
    pub fn in_force(&self) -> Option<String> {
        self.0.in_force().map(str::to_string)
    }

    /// The record's kind, `succession`.
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> String {
        "succession".into()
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

/// Rulings given as an array of `Ruling`, each read back from its own `bytes()`.
fn rulings_in(v: &JsValue) -> Out<Vec<ledger::Ruling>> {
    list(v, "the rulings")?
        .iter()
        .map(|r| {
            let not = || outside("a ruling", format!("{} is not a Ruling", show(r)));
            let bytes = Reflect::get(r, &s("bytes"))
                .ok()
                .and_then(|f| f.dyn_into::<Function>().ok())
                .and_then(|f| f.call0(r).ok())
                .and_then(|b| b.dyn_into::<Uint8Array>().ok())
                .ok_or_else(not)?;
            ledger::Ruling::read(&bytes.to_vec()).map_err(refused)
        })
        .collect()
}

/// How `key` stands in `rulings`, an array of `Ruling`, a ruling given twice counted once.
#[wasm_bindgen]
pub fn ledger_in_force(rulings: JsValue, key: &str) -> Out<JsLedgerSuccession> {
    ledger::in_force(&rulings_in(&rulings)?, key)
        .map(JsLedgerSuccession)
        .map_err(refused)
}

/// The reasons `succession` is not a true statement of how `key` stands in `rulings`, an empty
/// frozen array when it is.
#[wasm_bindgen]
pub fn ledger_verify_in_force(
    rulings: JsValue,
    key: &str,
    succession: &JsLedgerSuccession,
) -> Out<JsValue> {
    ledger::verify_in_force(&rulings_in(&rulings)?, key, &succession.0)
        .map(|r| frozen(r.iter().map(|x| s(x))))
        .map_err(refused)
}
