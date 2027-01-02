//! The binding of `fastwsp::ground::pick`.

use super::{chosen, count, exact, frozen, given, list, n, outside, refused, show, Out, Rational};
use fastwsp::ground::pick;
use js_sys::Array;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// Counts or indices given as an array.
fn counts<T: TryFrom<u128>>(v: &JsValue, what: &'static str) -> Out<Vec<T>> {
    list(v, what)?.iter().map(count).collect()
}

/// Exact numbers given as an array, read one by one into a list of their own size: no second
/// list stands beside it. The size set aside at once is at most one past `most`, the most the
/// call reads. A longer array is still read to its end, its list growing as it is read, before
/// the crate refuses it by its length.
fn fractions(v: &JsValue, what: &'static str, most: usize) -> Out<Vec<Rational>> {
    if !Array::is_array(v) {
        return Err(outside(what, format!("{} is not an array", show(v))));
    }
    let items: &Array = v.unchecked_ref();
    let mut out = Vec::with_capacity((items.length() as usize).min(most + 1));
    for i in 0..items.length() {
        out.push(exact(&items.get(i))?);
    }
    Ok(out)
}

/// Seats as a frozen array of numbers: a count of seats is at most 2²⁰.
fn seats_out(seats: &[u64]) -> JsValue {
    frozen(seats.iter().map(|a| JsValue::from_f64(*a as f64)))
}

/// The rule of a decision (PICK-DECIDE): the margin within which options tie, and a floor the
/// best score must pass, more than `above` and at least `atLeast`, each where given. A margin
/// not given is 0. Refused with `OutsideDomain` for a negative margin.
#[wasm_bindgen(js_name = pick_Rule)]
pub struct JsPickRule(pub(crate) pick::Rule);

impl JsPickRule {
    /// The class of a rule of the crate.
    pub(crate) fn of(rule: pick::Rule) -> Self {
        Self(rule)
    }
}

#[wasm_bindgen(js_class = pick_Rule)]
impl JsPickRule {
    #[wasm_bindgen(constructor)]
    pub fn new(margin: JsValue, above: JsValue, at_least: JsValue) -> Out<JsPickRule> {
        let margin = given(&margin).map(exact).transpose()?;
        let above = given(&above).map(exact).transpose()?;
        let at_least = given(&at_least).map(exact).transpose()?;
        pick::Rule::new(above, at_least, margin.unwrap_or(Rational::ZERO))
            .map(JsPickRule::of)
            .map_err(refused)
    }

    /// The score the best must be more than, as exact text, where one is set.
    #[wasm_bindgen(getter)]
    pub fn above(&self) -> Option<String> {
        self.0.above().map(Rational::to_string)
    }

    /// The score the best must reach, as exact text, where one is set.
    #[wasm_bindgen(getter, js_name = atLeast)]
    pub fn at_least(&self) -> Option<String> {
        self.0.at_least().map(Rational::to_string)
    }

    /// The margin, as exact text: an option ties when the best leads it by no more than this.
    #[wasm_bindgen(getter)]
    pub fn margin(&self) -> String {
        self.0.margin().to_string()
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }
}

/// A decision over scored options (PICK-DECIDE), and its own certificate: the rule, how many
/// options there were, the best score, the options that tie for it, and the gap to the best of
/// the rest. Built as a certificate to be checked by `verifyDecision`; refused with
/// `OutsideDomain` where its parts cannot stand together.
#[wasm_bindgen(js_name = pick_Decision)]
pub struct JsPickDecision(pub(crate) pick::Decision);

impl JsPickDecision {
    /// The class of a decision of the crate.
    pub(crate) fn of(decision: pick::Decision) -> Self {
        Self(decision)
    }
}

#[wasm_bindgen(js_class = pick_Decision)]
impl JsPickDecision {
    #[wasm_bindgen(constructor)]
    pub fn new(
        rule: &JsPickRule,
        #[wasm_bindgen(js_name = options)] number: JsValue,
        best: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] tied: JsValue,
        gap: JsValue,
    ) -> Out<JsPickDecision> {
        let best = given(&best).map(exact).transpose()?;
        let gap = given(&gap).map(exact).transpose()?;
        let tied = counts(&tied, "the tied options")?;
        pick::Decision::new(rule.0.clone(), count(&number)?, best, tied, gap)
            .map(JsPickDecision::of)
            .map_err(refused)
    }

    /// The rule it was made under.
    #[wasm_bindgen(getter)]
    pub fn rule(&self) -> JsPickRule {
        JsPickRule::of(self.0.rule().clone())
    }

    /// How many options were scored.
    #[wasm_bindgen(getter)]
    pub fn options(&self) -> usize {
        self.0.options()
    }

    /// The largest score, as exact text; absent where there was no option.
    #[wasm_bindgen(getter)]
    pub fn best(&self) -> Option<String> {
        self.0.best().map(Rational::to_string)
    }

    /// The options within the margin of the best, in increasing order.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[]")]
    pub fn tied(&self) -> JsValue {
        frozen(self.0.tied().iter().map(|i| n(*i)))
    }

    /// The best score less the largest score outside the tied options, as exact text, or absent.
    #[wasm_bindgen(getter)]
    pub fn gap(&self) -> Option<String> {
        self.0.gap().map(Rational::to_string)
    }

    /// `"nothing"`, `"chosen"` or `"tied"`.
    #[wasm_bindgen(getter)]
    pub fn verdict(&self) -> String {
        self.0.verdict().as_str().into()
    }

    /// The one option, exactly when one alone is tied; otherwise absent.
    #[wasm_bindgen(getter)]
    pub fn choice(&self) -> Option<usize> {
        self.0.choice()
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }
}

/// The fair answers of an apportionment (PICK-APPORTION), as one value: the seats every fair
/// answer gives each claim (`sure`), the claims that tie (`tied`), and how many seats are left
/// open among them (`open`). `method` is `"hamilton"`, `"jefferson"`, `"webster"`, `"adams"`,
/// `"dean"` or `"huntington"`. Built as a certificate to be checked by `verifyShares`; refused
/// with `OutsideDomain` where its parts cannot stand together.
#[wasm_bindgen(js_name = pick_Shares)]
pub struct JsPickShares(pick::Shares);

#[wasm_bindgen(js_class = pick_Shares)]
impl JsPickShares {
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(
            unchecked_param_type = "\"hamilton\" | \"jefferson\" | \"webster\" | \"adams\" | \"dean\" | \"huntington\""
        )]
        method: &str,
        seats: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] sure: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] tied: JsValue,
        open: JsValue,
    ) -> Out<JsPickShares> {
        let method = chosen::<pick::Method>(method)?;
        let sure = counts(&sure, "the sure seats")?;
        let tied = counts(&tied, "the tied claims")?;
        pick::Shares::new(method, count(&seats)?, sure, tied, count(&open)?)
            .map(JsPickShares)
            .map_err(refused)
    }

    /// The method the seats were shared by, as its word.
    #[wasm_bindgen(getter)]
    pub fn method(&self) -> String {
        self.0.method().as_str().into()
    }

    /// The seats shared out.
    #[wasm_bindgen(getter)]
    pub fn seats(&self) -> f64 {
        self.0.seats() as f64
    }

    /// The seats every fair answer gives each claim.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[]")]
    pub fn sure(&self) -> JsValue {
        seats_out(self.0.sure())
    }

    /// The claims that tie for the open seats, in increasing order.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[]")]
    pub fn tied(&self) -> JsValue {
        frozen(self.0.tied().iter().map(|i| n(*i)))
    }

    /// The seats left open among the tied claims: 0 where nothing ties.
    #[wasm_bindgen(getter)]
    pub fn open(&self) -> f64 {
        self.0.open() as f64
    }

    /// The one fair answer, where nothing ties; otherwise absent.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[] | undefined")]
    pub fn only(&self) -> JsValue {
        self.0.only().map_or(JsValue::UNDEFINED, seats_out)
    }

    /// The fair answer that gives the open seats to the tied claims `chosen`. Refused with
    /// `OutsideDomain` unless `chosen` rises strictly, names tied claims only and is as long as
    /// the seats left open.
    #[wasm_bindgen(unchecked_return_type = "readonly number[]")]
    pub fn answer(
        &self,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] chosen: JsValue,
    ) -> Out<JsValue> {
        let chosen: Vec<usize> = counts(&chosen, "the chosen claims")?;
        self.0
            .answer(&chosen)
            .map(|a| seats_out(&a))
            .map_err(refused)
    }

    /// Whether `answer` is one of the fair answers. A vector of another length is not.
    pub fn contains(
        &self,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] answer: JsValue,
    ) -> Out<bool> {
        let answer: Vec<u64> = counts(&answer, "an answer")?;
        Ok(self.0.contains(&answer))
    }

    /// Its text, in the one canonical form.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// Its bytes: its text, UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }
}

/// The decision over `scores` under `rule` (PICK-DECIDE): nothing, one option, or the options
/// that tie within the margin of the best. It never picks among the tied. Refused with
/// `OutsideDomain` for more than 2²⁰ scores and with `Overflow` where a lead does not fit.
#[wasm_bindgen]
pub fn pick_decide(scores: JsValue, rule: &JsPickRule) -> Out<JsPickDecision> {
    pick::decide(&fractions(&scores, "scores", pick::MAX_OPTIONS)?, &rule.0)
        .map(JsPickDecision::of)
        .map_err(refused)
}

/// The reasons `decision` is not the decision over `scores` under the rule it carries, checked
/// against the scores alone; empty when it is.
#[wasm_bindgen]
pub fn pick_verify_decision(scores: JsValue, decision: &JsPickDecision) -> Out<Vec<String>> {
    pick::verify_decision(
        &fractions(&scores, "scores", pick::MAX_OPTIONS)?,
        &decision.0,
    )
    .map_err(refused)
}

/// `seats` whole seats shared out by `claims` (PICK-APPORTION), as the set of every fair answer.
/// `method` is `"hamilton"` (largest remainders), or a divisor method: `"jefferson"` (rounding
/// down), `"webster"` (at one half), `"adams"` (up, so that no claim holds two seats while a claim
/// above 0 holds none), `"dean"` (at the harmonic mean) or `"huntington"` (equal proportions, at
/// the geometric mean, compared by squares). A tie is never broken. Refused with
/// `OutsideDomain` for more than 2¹⁶ claims, more than 2²⁰ seats, a negative claim, a word that
/// is no method, or seats to share and no claim above 0; and with `Overflow` where the claims'
/// least common denominator or their scaled sum passes 2¹⁰⁰.
#[wasm_bindgen]
pub fn pick_apportion(
    claims: JsValue,
    seats: JsValue,
    #[wasm_bindgen(
        unchecked_param_type = "\"hamilton\" | \"jefferson\" | \"webster\" | \"adams\" | \"dean\" | \"huntington\""
    )]
    method: &str,
) -> Out<JsPickShares> {
    let method = chosen::<pick::Method>(method)?;
    let claims = fractions(&claims, "claims", pick::MAX_CLAIMS)?;
    pick::apportion(&claims, count(&seats)?, method)
        .map(JsPickShares)
        .map_err(refused)
}

/// The reasons `shares` is not the set of fair answers for `claims`, by its own method and
/// seats, checked against the claims alone; empty when it is. Refused as `apportion` refuses the
/// claims.
#[wasm_bindgen]
pub fn pick_verify_shares(claims: JsValue, shares: &JsPickShares) -> Out<Vec<String>> {
    pick::verify_shares(&fractions(&claims, "claims", pick::MAX_CLAIMS)?, &shares.0)
        .map_err(refused)
}
