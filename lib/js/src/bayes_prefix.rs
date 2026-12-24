//! The binding of the naive Bayes prefix of `fastwsp::make::data`: the fewest words that prove
//! the leading class past given odds, or that none do, and its checker.

use super::{
    count, exact, exact_out, frozen, given, indices, outside, overflow, refused, s, show, signed,
    JsNaiveBayesFold, Out,
};
use fastwsp::make::data;
use wasm_bindgen::prelude::*;

/// A score or the bar going in: its decimal text, as it comes out, or a safe integer or a
/// `BigInt`. A text that is not an optional minus and decimal digits is `OutsideDomain`, and one
/// past 128 bits `Overflow`.
fn units_of(v: &JsValue) -> Out<i128> {
    let Some(t) = v.as_string() else {
        return signed(v);
    };
    let digits = t.strip_prefix('-').unwrap_or(&t);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return Err(outside(
            "a score in units",
            format!("{} is not a whole number", show(v)),
        ));
    }
    t.parse().map_err(|_| overflow("a score in units"))
}

/// The least prefix of a document that proves naive Bayes's leading class past given odds, or
/// that no prefix does (DATA-BAYES-PREFIX). `new BayesPrefix(odds, fracBits, bar, total, words,
/// known, leader, runnerUp, leaderScore, runnerUpScore)`, `words` absent (`undefined` or
/// `null`) where no prefix clears, the bar and the scores as decimal text; refused with
/// `OutsideDomain` where its fields cannot stand together. Each score is the lower end of an
/// enclosure `[score, score + width)`, so `provedLead >= bar` shows the clearing. The odds come
/// out as exact text, the bar, the scores, the width and the lead as decimal text.
#[wasm_bindgen(js_name = BayesPrefix)]
pub struct JsBayesPrefix(pub(crate) data::BayesPrefix);

impl JsBayesPrefix {
    /// The class of a prefix from its Rust value, for a later binding file of this crate.
    #[allow(dead_code)]
    pub(crate) fn of(value: data::BayesPrefix) -> Self {
        Self(value)
    }
}

#[wasm_bindgen(js_class = BayesPrefix)]
impl JsBayesPrefix {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        odds: JsValue,
        frac_bits: JsValue,
        bar: JsValue,
        total: JsValue,
        words: JsValue,
        known: JsValue,
        leader: JsValue,
        runner_up: JsValue,
        leader_score: JsValue,
        runner_up_score: JsValue,
    ) -> Out<JsBayesPrefix> {
        let words = match given(&words) {
            Some(w) => Some(count(w)?),
            None => None,
        };
        data::BayesPrefix::new(
            exact(&odds)?,
            count(&frac_bits)?,
            units_of(&bar)?,
            count(&total)?,
            words,
            count(&known)?,
            count(&leader)?,
            count(&runner_up)?,
            units_of(&leader_score)?,
            units_of(&runner_up_score)?,
        )
        .map(JsBayesPrefix)
        .map_err(refused)
    }

    /// The odds asked for, at least 1, as exact text: `p`, or `p/q` in lowest terms.
    #[wasm_bindgen(getter)]
    pub fn odds(&self) -> JsValue {
        exact_out(self.0.odds())
    }

    /// `f`: a unit is `2^-f` of a bit.
    #[wasm_bindgen(getter, js_name = fracBits)]
    pub fn frac_bits(&self) -> u32 {
        self.0.frac_bits()
    }

    /// The odds as a lead in units, as decimal text.
    #[wasm_bindgen(getter)]
    pub fn bar(&self) -> String {
        self.0.bar().to_string()
    }

    /// The words of the document: all of them were read.
    #[wasm_bindgen(getter)]
    pub fn total(&self) -> f64 {
        self.0.total() as f64
    }

    /// The least prefix that clears, or `undefined` where no prefix does.
    #[wasm_bindgen(getter)]
    pub fn words(&self) -> Option<usize> {
        self.0.words()
    }

    /// The tokens inside the vocabulary among the first `at` words.
    #[wasm_bindgen(getter)]
    pub fn known(&self) -> f64 {
        self.0.known() as f64
    }

    /// The leading class after `at` words.
    #[wasm_bindgen(getter)]
    pub fn leader(&self) -> f64 {
        self.0.leader() as f64
    }

    /// The best of the other classes there.
    #[wasm_bindgen(getter, js_name = runnerUp)]
    pub fn runner_up(&self) -> f64 {
        self.0.runner_up() as f64
    }

    /// The lower end of the leader's enclosure, in units, as decimal text.
    #[wasm_bindgen(getter, js_name = leaderScore)]
    pub fn leader_score(&self) -> String {
        self.0.leader_score().to_string()
    }

    /// The lower end of the runner-up's enclosure, in units, as decimal text.
    #[wasm_bindgen(getter, js_name = runnerUpScore)]
    pub fn runner_up_score(&self) -> String {
        self.0.runner_up_score().to_string()
    }

    /// `words` where it is given, else `total`.
    #[wasm_bindgen(getter)]
    pub fn at(&self) -> f64 {
        self.0.at() as f64
    }

    /// `2(1 + known)`, as decimal text: each enclosure is `[score, score + width)`.
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> String {
        self.0.width().to_string()
    }

    /// `leaderScore - runnerUpScore - width`, as decimal text.
    #[wasm_bindgen(getter, js_name = provedLead)]
    pub fn proved_lead(&self) -> String {
        self.0.proved_lead().to_string()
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

/// The least prefix of `document`, its term indices, that proves naive Bayes's leading class in
/// `fold` past `odds` (a whole number, a `BigInt` or exact text, at least 1), the scores at
/// `2^fracBits`; or that none does. Refused with `OutsideDomain` where `fracBits` passes 48, the
/// odds are below 1, the fold has one class or more than 2¹⁶, the words times the classes pass
/// 2²⁴, or the fold holds no documents or a class holds none; a number that is not a safe
/// integer is `InexactRefused`.
#[wasm_bindgen]
pub fn data_bayes_prefix(
    fold: &JsNaiveBayesFold,
    document: JsValue,
    odds: JsValue,
    frac_bits: JsValue,
) -> Out<JsBayesPrefix> {
    data::bayes_prefix(
        &fold.0,
        &indices(&document, "a document")?,
        &exact(&odds)?,
        count(&frac_bits)?,
    )
    .map(JsBayesPrefix)
    .map_err(refused)
}

/// The reasons `prefix` is not the answer of `fold` and `document` at its own odds and places,
/// from the fold's counts alone: a frozen array of texts, empty when it is. Refused as
/// `bayesPrefix` refuses the fold and the document.
#[wasm_bindgen]
pub fn data_verify_bayes_prefix(
    fold: &JsNaiveBayesFold,
    document: JsValue,
    prefix: &JsBayesPrefix,
) -> Out<JsValue> {
    data::verify_bayes_prefix(&fold.0, &indices(&document, "a document")?, &prefix.0)
        .map(|reasons| frozen(reasons.iter().map(|r| s(r))))
        .map_err(refused)
}
