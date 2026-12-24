//! The binding of `fastwsp::ground::pattern`.

use super::{count, frozen, list, n, outside, pair, refused, s, show, Out};
use fastwsp::ground::pattern;
use js_sys::{Reflect, Uint32Array, Uint8Array};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// A text of symbols going in: a `Uint8Array`, each byte its own symbol, or a `Uint32Array`, each
/// copied once into the module's memory, or an array of whole numbers from 0 to 2^32 − 1. A
/// string is not a text: its characters are handed in as their numbers.
enum PatternText {
    Bytes(Vec<u8>),
    Numbers(Vec<u32>),
}

/// The text `v`, or the refusal of what is not one.
fn pattern_text(v: &JsValue) -> Out<PatternText> {
    if let Some(t) = v.dyn_ref::<Uint8Array>() {
        return Ok(PatternText::Bytes(t.to_vec()));
    }
    if let Some(t) = v.dyn_ref::<Uint32Array>() {
        return Ok(PatternText::Numbers(t.to_vec()));
    }
    if v.is_string() {
        return Err(outside(
            "a text",
            "a string is not a text of symbols: give a Uint8Array, a Uint32Array or an array of \
             whole numbers"
                .into(),
        ));
    }
    let numbers = list(v, "a text")?
        .iter()
        .map(count)
        .collect::<Out<Vec<u32>>>()?;
    Ok(PatternText::Numbers(numbers))
}

impl PatternText {
    /// The answer of `bytes` or of `numbers` for the symbols of the text, as they arrived.
    fn on_symbols<R>(
        &self,
        bytes: impl FnOnce(&[u8]) -> R,
        numbers: impl FnOnce(&[u32]) -> R,
    ) -> R {
        match self {
            Self::Bytes(text) => bytes(text),
            Self::Numbers(text) => numbers(text),
        }
    }
}

/// A pattern of an array, taken as a copy of its own: wasm-bindgen gives Rust an object only by
/// taking it from JavaScript, and the caller keeps its patterns.
fn pattern_of(v: &JsValue) -> Out<pattern::Pattern> {
    const WHAT: &str = "a part";
    let wrong = || outside(WHAT, format!("{} is not a Pattern", show(v)));
    if !v.is_object() {
        return Err(wrong());
    }
    let copy = Reflect::get(v, &s("copy"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| wrong())?
        .call0(v)?;
    <JsPattern as wasm_bindgen::convert::TryFromJsValue>::try_from_js_value(copy)
        .map(|p| p.0)
        .map_err(|_| wrong())
}

/// The patterns of an array of `Pattern`, read, not taken.
fn pattern_parts(v: &JsValue) -> Out<Vec<pattern::Pattern>> {
    list(v, "the parts")?.iter().map(pattern_of).collect()
}

/// A regular pattern over symbols, with intersection and complement (PATTERN-DERIVATIVE), always
/// in one normal form, so that equal patterns have equal bytes. Made by `Pattern.nothing()`,
/// `Pattern.empty()`, `Pattern.symbols(ranges)` (one symbol in one of the inclusive ranges, each
/// `[lo, hi]`), `Pattern.seq(parts)`, `Pattern.alt(parts)`, `Pattern.both(parts)`,
/// `complement()` and `star()`, or `Pattern.read(text)`; at most 256 nodes. `kind`, `parts`,
/// `ranges`, `nodes` and `nullable` read it; `derivative(symbol)` is the pattern of what may
/// follow the symbol; `text()`, `bytes()` and `digest()` write it; `copy()` is another object of
/// the same pattern.
#[wasm_bindgen(js_name = pattern_Pattern)]
pub(crate) struct JsPattern(pub(crate) pattern::Pattern);

/// The class of a Rust pattern, so another binding takes a pattern without a class of its own.
pub(crate) fn pattern_class(value: pattern::Pattern) -> JsPattern {
    JsPattern(value)
}

#[wasm_bindgen(js_class = pattern_Pattern)]
impl JsPattern {
    /// The pattern that matches no sequence: `none`.
    pub fn nothing() -> JsPattern {
        pattern_class(pattern::Pattern::nothing())
    }

    /// The pattern that matches the empty sequence and no other: `empty`.
    pub fn empty() -> JsPattern {
        pattern_class(pattern::Pattern::empty())
    }

    /// One symbol that lies in one of the inclusive `ranges`, each `[lo, hi]`, in any order:
    /// sorted and merged; none gives `none`. Refused with `OutsideDomain`: more than 512 ranges,
    /// then a range with `lo > hi`.
    pub fn symbols(
        #[wasm_bindgen(unchecked_param_type = "readonly (readonly [number, number])[]")]
        ranges: JsValue,
    ) -> Out<JsPattern> {
        let ranges: Vec<(u32, u32)> = list(&ranges, "the ranges")?
            .iter()
            .map(|range| {
                let items = list(range, "a range")?;
                let [lo, hi] = items.as_slice() else {
                    return Err(outside("a range", "it is not two numbers [lo, hi]".into()));
                };
                Ok((count(lo)?, count(hi)?))
            })
            .collect::<Out<_>>()?;
        pattern::Pattern::symbols(&ranges)
            .map(pattern_class)
            .map_err(refused)
    }

    /// Each part in turn; no part gives `empty`. Refused with `OutsideDomain` past 256 nodes.
    pub fn seq(
        #[wasm_bindgen(unchecked_param_type = "readonly pattern_Pattern[]")] parts: JsValue,
    ) -> Out<JsPattern> {
        pattern::Pattern::seq(&pattern_parts(&parts)?)
            .map(pattern_class)
            .map_err(refused)
    }

    /// At least one part ("or"); no part gives `none`. Refused with `OutsideDomain` past 256
    /// nodes.
    pub fn alt(
        #[wasm_bindgen(unchecked_param_type = "readonly pattern_Pattern[]")] parts: JsValue,
    ) -> Out<JsPattern> {
        pattern::Pattern::alt(&pattern_parts(&parts)?)
            .map(pattern_class)
            .map_err(refused)
    }

    /// Every part ("and"); no part gives every sequence. Refused with `OutsideDomain` past 256
    /// nodes.
    pub fn both(
        #[wasm_bindgen(unchecked_param_type = "readonly pattern_Pattern[]")] parts: JsValue,
    ) -> Out<JsPattern> {
        pattern::Pattern::both(&pattern_parts(&parts)?)
            .map(pattern_class)
            .map_err(refused)
    }

    /// Every sequence it does not match ("not"). Refused with `OutsideDomain` past 256 nodes.
    pub fn complement(&self) -> Out<JsPattern> {
        self.0.complement().map(pattern_class).map_err(refused)
    }

    /// Zero or more times. Refused with `OutsideDomain` past 256 nodes.
    pub fn star(&self) -> Out<JsPattern> {
        self.0.star().map(pattern_class).map_err(refused)
    }

    /// The word of its top node: `none`, `empty`, `class`, `seq`, `alt`, `both`, `not` or `star`.
    #[wasm_bindgen(
        getter,
        unchecked_return_type = "\"none\" | \"empty\" | \"class\" | \"seq\" | \"alt\" | \"both\" | \"not\" | \"star\""
    )]
    pub fn kind(&self) -> JsValue {
        s(self.0.kind().as_str())
    }

    /// The members of a `seq`, an `alt` or a `both`, the operand of a `not` or a `star`, as a
    /// frozen array; empty for the others.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly pattern_Pattern[]")]
    pub fn parts(&self) -> JsValue {
        frozen(
            self.0
                .parts()
                .iter()
                .map(|p| JsValue::from(pattern_class(p.clone()))),
        )
    }

    /// The ranges of a class, increasing and merged, each a frozen `[lo, hi]`; empty for the
    /// others.
    #[wasm_bindgen(
        getter,
        unchecked_return_type = "readonly (readonly [number, number])[]"
    )]
    pub fn ranges(&self) -> JsValue {
        frozen(self.0.ranges().iter().map(|&(lo, hi)| {
            frozen([
                JsValue::from_f64(f64::from(lo)),
                JsValue::from_f64(f64::from(hi)),
            ])
        }))
    }

    /// How many nodes it has.
    #[wasm_bindgen(getter)]
    pub fn nodes(&self) -> usize {
        self.0.nodes()
    }

    /// Whether it matches the empty sequence.
    #[wasm_bindgen(getter)]
    pub fn nullable(&self) -> bool {
        self.0.nullable()
    }

    /// The pattern that matches `w` exactly when this one matches `symbol` followed by `w`.
    /// Refused with `OutsideDomain` past 256 nodes.
    pub fn derivative(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] symbol: JsValue,
    ) -> Out<JsPattern> {
        self.0
            .derivative(count(&symbol)?)
            .map(pattern_class)
            .map_err(refused)
    }

    /// Its text: the line `pattern`, then one line a node, the parts before the node that joins
    /// them.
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

    /// Another object of the same pattern, which shares its ranges. An array of parts is read by
    /// it, so that the caller keeps its parts.
    pub fn copy(&self) -> JsPattern {
        pattern_class(self.0.clone())
    }

    /// The pattern whose canonical text this is. Refused with `OutsideDomain` past 256 node lines
    /// or a class line of more than 512 ranges, and with `GrammarError`, its lines named, for any
    /// other text.
    pub fn read(text: &str) -> Out<JsPattern> {
        pattern::Pattern::read(text)
            .map(pattern_class)
            .map_err(refused)
    }
}

/// The derivatives of one pattern as a table (PATTERN-DERIVATIVE): `Automaton.compile(pattern,
/// budget)` makes it. `pattern`, `states` and `cuts` (the least symbol of each letter) read it; `letter`,
/// `next`, `accepts` and `alive` read its table; `matches(text)`, `deadAt(text)`,
/// `longest(text, start)` and `spans(text, budget)` run it on a text; `text()`, `bytes()` and
/// `digest()` write it.
#[wasm_bindgen(js_name = pattern_Automaton)]
pub(crate) struct JsAutomaton(pub(crate) pattern::Automaton);

/// The class of a Rust automaton, so another binding takes an automaton without a class of its
/// own.
pub(crate) fn automaton_class(value: pattern::Automaton) -> JsAutomaton {
    JsAutomaton(value)
}

#[wasm_bindgen(js_class = pattern_Automaton)]
impl JsAutomaton {
    /// The automaton of `pattern`, under a budget of `budget` states. Refused with
    /// `OutsideDomain`: a budget above 4,096, then more than 1,024 letters; with `BudgetSpent`: a
    /// budget of 0, or more states than the budget; with `OutsideDomain` where a state's pattern
    /// passes 256 nodes.
    pub fn compile(
        pattern: &JsPattern,
        #[wasm_bindgen(unchecked_param_type = "number")] budget: JsValue,
    ) -> Out<JsAutomaton> {
        pattern::Automaton::compile(&pattern.0, count(&budget)?)
            .map(automaton_class)
            .map_err(refused)
    }

    /// The pattern it was made from, its state 0.
    #[wasm_bindgen(getter)]
    pub fn pattern(&self) -> JsPattern {
        pattern_class(self.0.pattern().clone())
    }

    /// How many states it has.
    #[wasm_bindgen(getter)]
    pub fn states(&self) -> u32 {
        self.0.states()
    }

    /// The least symbol of each letter, increasing, the first 0, as a frozen array.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[]")]
    pub fn cuts(&self) -> JsValue {
        frozen(
            self.0
                .cuts()
                .iter()
                .map(|&cut| JsValue::from_f64(f64::from(cut))),
        )
    }

    /// The letter of `symbol`: the index of the largest cut at or below it.
    pub fn letter(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] symbol: JsValue,
    ) -> Out<u32> {
        Ok(self.0.letter(count(&symbol)?))
    }

    /// The state `state` goes to by `letter`. Refused with `OutsideDomain`: a state it does not
    /// have, then a letter it does not have.
    pub fn next(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] state: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] letter: JsValue,
    ) -> Out<u32> {
        self.0
            .next(count(&state)?, count(&letter)?)
            .map_err(refused)
    }

    /// Whether `state`'s pattern matches the empty sequence. Refused with `OutsideDomain` for a
    /// state it does not have.
    pub fn accepts(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] state: JsValue,
    ) -> Out<bool> {
        self.0.accepts(count(&state)?).map_err(refused)
    }

    /// Whether an accepting state is reached from `state`. Refused with `OutsideDomain` for a
    /// state it does not have.
    pub fn alive(
        &self,
        #[wasm_bindgen(unchecked_param_type = "number")] state: JsValue,
    ) -> Out<bool> {
        self.0.alive(count(&state)?).map_err(refused)
    }

    /// Whether the pattern matches the whole `text`.
    pub fn matches(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Uint8Array | Uint32Array | readonly number[]")]
        text: JsValue,
    ) -> Out<bool> {
        Ok(pattern_text(&text)?.on_symbols(|t| self.0.matches(t), |t| self.0.matches(t)))
    }

    /// The fewest symbols of `text` after which no match can be completed, or `undefined` where
    /// every beginning of it, the whole text included, can still be completed.
    #[wasm_bindgen(js_name = deadAt)]
    pub fn dead_at(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Uint8Array | Uint32Array | readonly number[]")]
        text: JsValue,
    ) -> Out<Option<usize>> {
        Ok(pattern_text(&text)?.on_symbols(|t| self.0.dead_at(t), |t| self.0.dead_at(t)))
    }

    /// The end of the longest match that begins at `start`, the empty piece counted, or
    /// `undefined`. Refused with `OutsideDomain` where `start` is past the end of the text.
    pub fn longest(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Uint8Array | Uint32Array | readonly number[]")]
        text: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] start: JsValue,
    ) -> Out<Option<usize>> {
        let text = pattern_text(&text)?;
        let start: usize = count(&start)?;
        text.on_symbols(|t| self.0.longest(t, start), |t| self.0.longest(t, start))
            .map_err(refused)
    }

    /// The leftmost-longest non-empty matches of `text`, each a frozen `[start, end]`, in order.
    /// Refused with `BudgetSpent` where its walks would read more than `budget` symbols.
    #[wasm_bindgen(unchecked_return_type = "readonly (readonly [number, number])[]")]
    pub fn spans(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Uint8Array | Uint32Array | readonly number[]")]
        text: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number")] budget: JsValue,
    ) -> Out<JsValue> {
        let text = pattern_text(&text)?;
        let budget: u32 = count(&budget)?;
        let spans = text
            .on_symbols(|t| self.0.spans(t, budget), |t| self.0.spans(t, budget))
            .map_err(refused)?;
        Ok(frozen(
            spans.iter().map(|&(start, end)| frozen([n(start), n(end)])),
        ))
    }

    /// Its text: `pattern-automaton`, the pattern's digest, the states, the cuts, then a line for
    /// each state.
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

/// Whether `pattern` matches the whole `text`, by the second matcher, which takes no derivative.
/// Refused with `OutsideDomain` where `nodes · (n + 1)²` passes 4,194,304.
#[wasm_bindgen]
pub fn pattern_simulate(
    pattern: &JsPattern,
    #[wasm_bindgen(unchecked_param_type = "Uint8Array | Uint32Array | readonly number[]")]
    text: JsValue,
) -> Out<bool> {
    pattern_text(&text)?
        .on_symbols(
            |t| pattern::simulate(&pattern.0, t),
            |t| pattern::simulate(&pattern.0, t),
        )
        .map_err(refused)
}

/// The reasons `spans`, each `[start, end]`, is not the list of leftmost-longest non-empty
/// matches of `pattern` in `text`; empty when it is. Refused as `simulate` is.
#[wasm_bindgen]
pub fn pattern_check_spans(
    pattern: &JsPattern,
    #[wasm_bindgen(unchecked_param_type = "Uint8Array | Uint32Array | readonly number[]")]
    text: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly (readonly [number, number])[]")] spans: JsValue,
) -> Out<Vec<String>> {
    let text = pattern_text(&text)?;
    let spans: Vec<(usize, usize)> = list(&spans, "the spans")?
        .iter()
        .map(|span| pair(span, "a span"))
        .collect::<Out<_>>()?;
    text.on_symbols(
        |t| pattern::check_spans(&pattern.0, t, &spans),
        |t| pattern::check_spans(&pattern.0, t, &spans),
    )
    .map_err(refused)
}
