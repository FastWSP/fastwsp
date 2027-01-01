//! The WebAssembly module of the npm package `@fastwsp/fastwsp`: it carries calls into the
//! `fastwsp` crate and does no work of its own.
//!
//! The carrier contract, the same as the Python package's:
//! - an exported function body is one call to one `fastwsp::` path, plus conversions;
//! - a flat name is `<module>_<name>`, and `js/api.js` places it as `<stratum>.<module>.<name>`,
//!   the name in camelCase;
//! - every `fastwsp::Error` is thrown as an `Error` whose `name` is the variant's name, with the
//!   fields Python gives its exception.
//!
//! Exact numbers cross as text in the one grammar, `"3/4"` or `"-2"`. Going in, a safe integer,
//! a `BigInt`, such a text or an object whose text it is, a `Rational`, is read exactly; any
//! other JavaScript number is refused with `InexactRefused`, never approximated. A `u64` crosses
//! as a `BigInt`, a `u128` or an `i128` as its decimal text, which a `u128` going in may also be;
//! counts and indices as numbers.

mod align;
mod assign;
mod bayes_prefix;
mod bytes;
mod concept;
mod fact;
mod graph_parts;
mod infer;
mod ledger_claim;
mod ledger_exposure;
mod ledger_supersede;
mod logic;
mod lp_strict;
mod num_exp;
mod num_shown;
mod pattern;
mod pick;
mod sample;
mod scan;
mod score;
mod seed_draw;
mod span;
mod stat_block;
mod stat_coders;
mod tally;
mod token;
mod vec_int16;
mod vec_space;
mod wide;

mod rank_match;

use fastwsp::ground::{bits, block, edit, gate, graph, lex, lp, net, num, seed, text, vec};
use fastwsp::host::{protocol, socket, task};
use fastwsp::know::{bound, read, shrink};
use fastwsp::law::{count, sym, table};
use fastwsp::make::{build, data, fault, grow};
use fastwsp::measure::{ledger, oracle, rank, stat};
use fastwsp::registry;
use fastwsp::search::{arm, choose, repair};
use fastwsp::Choice;
use js_sys::{Array, BigInt, Object, Reflect, Uint8Array};
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

type Out<T> = Result<T, JsValue>;
type Rational = num::Rational;

/// The largest integer a JavaScript number holds exactly, `2^53 - 1`.
const MAX_SAFE: f64 = 9_007_199_254_740_991.0;

/// What a JavaScript number that is not a safe integer is refused as, where an exact number is
/// expected.
const INEXACT: &str = "a JavaScript number that is not a safe integer, where an exact number is \
                       expected (give a safe integer, a BigInt or a text such as \"3/4\")";

/// A `fastwsp::Error` as a JavaScript `Error`: `name` is the variant's name, `message` its text.
/// `GrammarError` has `errors`, a list of `[line, reason]`; `OutsideDomain` has `operation` and
/// `reason`; `Overflow` and `InexactRefused` have `operation`.
fn refused(e: fastwsp::Error) -> JsValue {
    let err = js_sys::Error::new(&e.to_string());
    err.set_name(e.name());
    let fields: Vec<(&str, JsValue)> = match &e {
        fastwsp::Error::GrammarError { errors } => {
            let errors: Array = errors
                .iter()
                .map(|(line, reason)| tuple(&[n(*line), s(reason)]))
                .collect();
            vec![("errors", errors.into())]
        }
        fastwsp::Error::OutsideDomain { operation, reason } => {
            vec![("operation", s(operation)), ("reason", s(reason))]
        }
        fastwsp::Error::Overflow { operation } | fastwsp::Error::InexactRefused { operation } => {
            vec![("operation", s(operation))]
        }
        fastwsp::Error::BudgetSpent { budget } => vec![("budget", JsValue::from(*budget))],
        _ => vec![],
    };
    for (key, value) in fields {
        let _ = Reflect::set(&err, &s(key), &value);
    }
    err.into()
}

fn outside(operation: &'static str, reason: String) -> JsValue {
    refused(fastwsp::Error::OutsideDomain { operation, reason })
}

/// A choice from its word, or its default where the value is `undefined` or `null`; a word
/// that is not one of the choice's is refused as the core's `Choice::read` refuses it.
fn choice_in<T: Choice + Default>(v: &JsValue) -> Out<T> {
    given(v).map_or(Ok(T::default()), chosen_in)
}

/// A choice from its word, which must be given: `undefined`, `null` and any other value that is
/// not text are refused as a word that is not one of the choice's, the value shown in its place.
fn chosen_in<T: Choice>(v: &JsValue) -> Out<T> {
    if let Some(word) = v.as_string() {
        return chosen(&word);
    }
    // The core's refusal names the word first, as `{word:?}`: that of the empty word, which no
    // choice has, with the value shown in its place.
    Err(match T::read("") {
        Err(fastwsp::Error::OutsideDomain { operation, reason }) => {
            match reason.strip_prefix("\"\"") {
                Some(rest) => outside(operation, format!("{}{rest}", show(v))),
                None => outside(operation, format!("{} is not a word", show(v))),
            }
        }
        _ => outside(T::OPERATION, format!("{} is not a word", show(v))),
    })
}

/// A choice from its word, given as text.
fn chosen<T: Choice>(word: &str) -> Out<T> {
    T::read(word).map_err(refused)
}

/// A choice from its word, or its default where none is given.
fn choice<T: Choice + Default>(word: Option<String>) -> Out<T> {
    word.map_or(Ok(T::default()), |w| chosen(&w))
}

fn overflow(operation: &'static str) -> JsValue {
    refused(fastwsp::Error::Overflow { operation })
}

fn n(v: usize) -> JsValue {
    JsValue::from_f64(v as f64)
}

fn s(v: &str) -> JsValue {
    JsValue::from_str(v)
}

/// A JavaScript array of these values.
fn tuple(items: &[JsValue]) -> JsValue {
    items.iter().collect::<Array>().into()
}

/// An exact number as its text: `p` for a whole number, otherwise `p/q`.
fn exact_out(r: &Rational) -> JsValue {
    s(&r.to_string())
}

fn exacts_out(rs: &[Rational]) -> JsValue {
    rs.iter().map(exact_out).collect::<Array>().into()
}

fn indices_out(v: &[usize]) -> JsValue {
    v.iter().map(|i| n(*i)).collect::<Array>().into()
}

/// A value as a message names it.
fn show(v: &JsValue) -> String {
    if let Some(t) = v.as_string() {
        return format!("{t:?}");
    }
    if let Some(x) = v.as_f64() {
        return match x {
            f64::INFINITY => "Infinity".into(),
            f64::NEG_INFINITY => "-Infinity".into(),
            _ => format!("{x}"),
        };
    }
    if let Some(b) = v.dyn_ref::<BigInt>() {
        return format!("{}n", digits(b));
    }
    if let Some(b) = v.as_bool() {
        return b.to_string();
    }
    if v.is_null() {
        return "null".into();
    }
    if v.is_undefined() {
        return "undefined".into();
    }
    if Array::is_array(v) {
        return "an array".into();
    }
    "an object".into()
}

fn digits(b: &BigInt) -> String {
    b.to_string(10).map(String::from).unwrap_or_default()
}

/// The integer a JavaScript number holds, when it is a safe integer.
fn safe_integer(x: f64) -> Option<i128> {
    (x.fract() == 0.0 && x.abs() <= MAX_SAFE).then_some(x as i128)
}

/// A value that was given: neither `undefined` nor `null`.
fn given(v: &JsValue) -> Option<&JsValue> {
    (!v.is_undefined() && !v.is_null()).then_some(v)
}

/// A JavaScript number, `BigInt` or text read as an exact rational, or an object read by its
/// text, as a `Rational` is.
fn exact(v: &JsValue) -> Out<Rational> {
    if let Some(t) = v.as_string() {
        return t.parse().map_err(refused);
    }
    if let Some(b) = v.dyn_ref::<BigInt>() {
        return digits(b).parse().map_err(refused);
    }
    if let Some(x) = v.as_f64() {
        let Some(i) = safe_integer(x) else {
            return Err(refused(fastwsp::Error::InexactRefused {
                operation: INEXACT,
            }));
        };
        return Rational::new(i, 1).map_err(refused);
    }
    if v.is_object() && !Array::is_array(v) {
        let text: String = v.unchecked_ref::<Object>().to_string().into();
        if let Ok(r) = text.parse() {
            return Ok(r);
        }
    }
    Err(outside(
        "an exact number",
        format!("{} is not a number, a BigInt or a text", show(v)),
    ))
}

/// The items of an array.
fn list(v: &JsValue, what: &'static str) -> Out<Vec<JsValue>> {
    if !Array::is_array(v) {
        return Err(outside(what, format!("{} is not an array", show(v))));
    }
    Ok(v.unchecked_ref::<Array>().iter().collect())
}

fn exacts(v: &JsValue) -> Out<Vec<Rational>> {
    list(v, "a list of exact numbers")?
        .iter()
        .map(exact)
        .collect()
}

/// A domain: for each input, a list of exact values.
fn domain(v: &JsValue) -> Out<Vec<Vec<Rational>>> {
    list(v, "a domain")?.iter().map(exacts).collect()
}

fn strings(v: &JsValue, what: &'static str) -> Out<Vec<String>> {
    list(v, what)?
        .iter()
        .map(|t| {
            t.as_string()
                .ok_or_else(|| outside(what, format!("{} is not a text", show(t))))
        })
        .collect()
}

/// A whole number of at least `least`, for the quantity `what`: a safe integer or a `BigInt`, up
/// to 2¹²⁸ − 1. Anything else, or a smaller number, is refused as `OutsideDomain`, and one too
/// large as `Overflow`.
fn whole(v: &JsValue, least: u8, what: &'static str) -> Out<u128> {
    let not_whole = || outside(what, format!("{} is not a whole number", show(v)));
    let below = || outside(what, format!("{} is below {least}", show(v)));
    let n: u128 = if let Some(b) = v.dyn_ref::<BigInt>() {
        let d = digits(b);
        if d.starts_with('-') {
            return Err(below());
        }
        d.parse().map_err(|_| overflow(what))?
    } else if let Some(x) = v.as_f64() {
        u128::try_from(safe_integer(x).ok_or_else(not_whole)?).map_err(|_| below())?
    } else {
        return Err(not_whole());
    };
    if n < u128::from(least) {
        return Err(below());
    }
    Ok(n)
}

/// A count or an index: a whole number of at least 0.
fn count<T: TryFrom<u128>>(v: &JsValue) -> Out<T> {
    T::try_from(whole(v, 0, "a count")?).map_err(|_| overflow("a count"))
}

/// A `u128` going in, such as the size gate's limit or a parameter count: its decimal text, as it
/// comes out, or a count. A text that is not decimal digits is `OutsideDomain`, and one past
/// 128 bits `Overflow`.
fn wide_count(v: &JsValue, what: &'static str) -> Out<u128> {
    let Some(t) = v.as_string() else {
        return whole(v, 0, what);
    };
    if t.is_empty() || !t.bytes().all(|b| b.is_ascii_digit()) {
        return Err(outside(what, format!("{} is not a whole number", show(v))));
    }
    t.parse().map_err(|_| overflow(what))
}

/// A signed integer: a safe integer or a `BigInt` that fits in 128 bits.
fn signed(v: &JsValue) -> Out<i128> {
    if let Some(b) = v.dyn_ref::<BigInt>() {
        return digits(b).parse().map_err(|_| overflow("an integer"));
    }
    v.as_f64()
        .and_then(safe_integer)
        .ok_or_else(|| outside("an integer", format!("{} is not a whole number", show(v))))
}

/// Two counts given as `[i, j]`.
fn pair(v: &JsValue, what: &'static str) -> Out<(usize, usize)> {
    let items = list(v, what)?;
    let [i, j] = items.as_slice() else {
        return Err(outside(what, "it is not two numbers [i, j]".into()));
    };
    Ok((count(i)?, count(j)?))
}

/// The text of a value given as a text, or as one of this package's objects, which print as
/// their exact text.
fn text_of(v: &JsValue, what: &'static str) -> Out<String> {
    if let Some(t) = v.as_string() {
        return Ok(t);
    }
    if v.is_object() && !Array::is_array(v) {
        return Ok(v.unchecked_ref::<Object>().to_string().into());
    }
    Err(outside(
        what,
        format!("{} is neither a text nor {what}", show(v)),
    ))
}

/// A network given as a `Network` or as its text.
fn network_of(v: &JsValue) -> Out<net::Network<Rational>> {
    text::parse(&text_of(v, "a network")?).map_err(refused)
}

/// The version of the `fastwsp` crate this module was built from.
#[wasm_bindgen]
pub fn version() -> String {
    fastwsp::VERSION.into()
}

/// The name of every error fastwsp throws, one for each `fastwsp::Error` variant.
#[wasm_bindgen]
pub fn error_names() -> Vec<String> {
    fastwsp::Error::NAMES
        .iter()
        .map(|e| e.to_string())
        .collect()
}

// registry

#[wasm_bindgen(typescript_custom_section)]
const REGISTRY: &str = r#"
/** One capability of fastwsp, as the crate's registry holds it: its code, name, stratum and module;
 * its entry, the paths of the public items that implement it; its anchor in the notebook and its
 * credit; the published method it computes, with `relation` `as published`, `extended` or `own`
 * and the departure when extended; its guarantee's letter, the four parts of its Core Determinism
 * Score and the score, its band, its status, and whether it extends the notebook; and, each as codes
 * in index order, the capabilities whose laws its own law cites (`restsOn`), those whose values it
 * holds or passes on without relying on their laws (`carries`), and those a second party runs to
 * confirm one of its outputs (`checkedBy`). A record, as Rust's `Capability` is a struct. */
export type Capability = {
  code: string; name: string; stratum: string; module: string; entry: readonly string[]; anchor: string;
  credit: string; method: string; relation: string; departure: string; guarantee: string;
  g: number; k: number; c: number; s: number; cds: number; band: string; status: string; extension: boolean;
  restsOn: readonly string[]; carries: readonly string[]; checkedBy: readonly string[];
};
/** One stratum: its name, its rank in dependency order, the question it answers and its modules. */
export type Stratum = { name: string; rank: number; question: string; modules: readonly string[] };
/** One band of the Core Determinism Score and the lowest score in it. */
export type Band = { name: string; low: number };
/** One group of the notebook's checks: its chapter, name and Rust test file, its checks by section
 * and their total. */
export type CheckGroup = { chapter: number; name: string; file: string; checks: readonly number[]; total: number };
"#;

/// A frozen plain object of `fields`, a record as Rust's struct is.
fn record(fields: &[(&str, JsValue)]) -> Out<JsValue> {
    let o = Object::new();
    for (key, value) in fields {
        Reflect::set(&o, &s(key), value)?;
    }
    Ok(Object::freeze(&o).into())
}

/// A frozen array of `items`.
fn frozen(items: impl IntoIterator<Item = JsValue>) -> JsValue {
    Object::freeze(&items.into_iter().collect::<Array>()).into()
}

/// Every capability, in index order.
#[wasm_bindgen(unchecked_return_type = "readonly Capability[]")]
pub fn registry_capabilities() -> Out<JsValue> {
    let caps: Vec<JsValue> = registry::CAPABILITIES
        .iter()
        .map(|c| {
            let points = |p: u8| n(p.into());
            record(&[
                ("code", s(c.code)),
                ("name", s(c.name)),
                ("stratum", s(c.stratum.name())),
                ("module", s(c.module())),
                ("entry", frozen(c.entry.iter().map(|p| s(p)))),
                ("anchor", s(c.anchor)),
                ("credit", s(c.credit)),
                ("method", s(c.method)),
                ("relation", s(c.relation.word())),
                ("departure", s(c.relation.departure())),
                ("guarantee", s(c.guarantee.letter())),
                ("g", points(c.guarantee.points())),
                ("k", points(c.check.points())),
                ("c", points(c.cost.points())),
                ("s", points(c.scope.points())),
                ("cds", points(c.cds())),
                ("band", s(c.band().name())),
                ("status", s(c.status.word())),
                ("extension", JsValue::from_bool(c.is_extension())),
                ("restsOn", frozen(c.rests_on.iter().map(|b| s(b)))),
                ("carries", frozen(c.carries.iter().map(|b| s(b)))),
                ("checkedBy", frozen(c.checked_by.iter().map(|b| s(b)))),
            ])
        })
        .collect::<Out<_>>()?;
    Ok(frozen(caps))
}

/// The seven strata, in dependency order.
#[wasm_bindgen(unchecked_return_type = "readonly Stratum[]")]
pub fn registry_strata() -> Out<JsValue> {
    let strata: Vec<JsValue> = registry::Stratum::ALL
        .into_iter()
        .map(|st| {
            record(&[
                ("name", s(st.name())),
                ("rank", n(st.rank().into())),
                ("question", s(st.question())),
                ("modules", frozen(st.modules().iter().map(|m| s(m)))),
            ])
        })
        .collect::<Out<_>>()?;
    Ok(frozen(strata))
}

/// The five bands of the Core Determinism Score, from most determined to most open.
#[wasm_bindgen(unchecked_return_type = "readonly Band[]")]
pub fn registry_bands() -> Out<JsValue> {
    let bands: Vec<JsValue> = registry::Band::ALL
        .into_iter()
        .map(|b| record(&[("name", s(b.name())), ("low", n(b.low().into()))]))
        .collect::<Out<_>>()?;
    Ok(frozen(bands))
}

/// The notebook's checks, one group per chapter.
#[wasm_bindgen(unchecked_return_type = "readonly CheckGroup[]")]
pub fn registry_conformance() -> Out<JsValue> {
    let groups: Vec<JsValue> = registry::CONFORMANCE
        .iter()
        .map(|g| {
            record(&[
                ("chapter", n(g.chapter.into())),
                ("name", s(g.name)),
                ("file", s(&g.file())),
                ("checks", frozen(g.checks.iter().map(|&c| n(c.into())))),
                ("total", n(g.total().into())),
            ])
        })
        .collect::<Out<_>>()?;
    Ok(frozen(groups))
}

// ground.net

/// A feed-forward network with exact weights. Built by `text.parse`, changed by `edit.apply`.
/// `String(net)` is its dense, exact text.
#[wasm_bindgen(js_name = Network)]
pub struct JsNetwork(net::Network<Rational>);

#[wasm_bindgen(js_class = Network)]
impl JsNetwork {
    /// The all-zero network with the architecture and layer names of `net`.
    #[wasm_bindgen(js_name = zerosLike)]
    pub fn zeros_like(net: &JsNetwork) -> JsNetwork {
        JsNetwork(net.0.zeros_like())
    }

    /// A random rational network drawn from the stream `net.random` of `seed`. Each weight is
    /// `n/d` with `n` from `numerators` and `d` from `denominators` (defaults ±1..±4 and 1, 2, 4);
    /// the units of each layer are pairwise distinct. `acts` defaults to relu, then linear last.
    pub fn random(
        widths: JsValue,
        seed: JsValue,
        numerators: JsValue,
        denominators: JsValue,
        acts: JsValue,
    ) -> Out<JsNetwork> {
        let widths: Vec<usize> = list(&widths, "the widths")?
            .iter()
            .map(count)
            .collect::<Out<_>>()?;
        let ints = |v: &JsValue| -> Out<Vec<i128>> {
            list(v, "a list of integers")?.iter().map(signed).collect()
        };
        let nums = given(&numerators).map(ints).transpose()?;
        let dens = given(&denominators).map(ints).transpose()?;
        let acts = given(&acts)
            .map(|a| {
                strings(a, "the activations")?
                    .iter()
                    .map(|t| t.parse::<net::Act>().map_err(refused))
                    .collect::<Out<Vec<_>>>()
            })
            .transpose()?;
        net::Network::random(
            &widths,
            seed::Seed(count(&seed)?),
            nums.as_deref(),
            dens.as_deref(),
            acts.as_deref(),
        )
        .map(JsNetwork)
        .map_err(refused)
    }

    /// The widths, input first: `[n_0, n_1, …, n_L]`.
    #[wasm_bindgen(getter)]
    pub fn widths(&self) -> Array {
        self.0.widths().into_iter().map(n).collect()
    }

    /// The layers' names, in order: `L1 … Lk`, unless growth inserted a layer.
    #[wasm_bindgen(getter)]
    pub fn names(&self) -> Vec<String> {
        self.0.names()
    }

    /// The activations, layer by layer: `relu`, `tanh` or `linear`.
    #[wasm_bindgen(getter)]
    pub fn acts(&self) -> Vec<String> {
        self.0.acts().into_iter().map(|a| a.name().into()).collect()
    }

    /// The weights as exact texts, in the one order: layer by layer, `W` row by row, then `b`.
    /// With a layer name, that layer's only.
    pub fn weights(&self, layer: Option<String>) -> Out<JsValue> {
        Ok(exacts_out(
            &self.0.weights_of(layer.as_deref()).map_err(refused)?,
        ))
    }

    /// The layers as plain arrays: `[W, b, activation]` for each, `W` an array of rows, every
    /// weight an exact text.
    pub fn layers(&self) -> Array {
        self.0
            .layers()
            .iter()
            .map(|l| {
                let w: Array = (0..l.rows())
                    .map(|r| -> JsValue {
                        (0..l.cols())
                            .map(|c| exact_out(l.w(r, c)))
                            .collect::<Array>()
                            .into()
                    })
                    .collect();
                tuple(&[w.into(), exacts_out(l.b_all()), s(l.act().name())])
            })
            .collect()
    }

    /// The weight at an address, as an exact text.
    pub fn get(&self, address: &JsAddress) -> Out<String> {
        Ok(self.0.get(&address.0).map_err(refused)?.to_string())
    }

    /// True when the two networks are equal: the same architecture, names and weights.
    pub fn equals(&self, other: &JsNetwork) -> bool {
        self.0 == other.0
    }

    /// The network's dense, exact text.
    #[wasm_bindgen(js_name = toString)]
    pub fn text(&self) -> String {
        text::render(&self.0, text::Layout::Dense, text::Digits::Exact)
    }
}

/// Where one weight lives: `new Address("L1", row, col)` is `L1.W[row, col]`, and
/// `new Address("L1", row)` is `L1.b[row]`.
#[wasm_bindgen(js_name = Address)]
pub struct JsAddress(net::Address);

#[wasm_bindgen(js_class = Address)]
impl JsAddress {
    #[wasm_bindgen(constructor)]
    pub fn new(layer: String, row: JsValue, col: JsValue) -> Out<JsAddress> {
        let row = count(&row)?;
        let place = match given(&col) {
            Some(c) => net::Place::W {
                row,
                col: count(c)?,
            },
            None => net::Place::B { row },
        };
        Ok(JsAddress(net::Address { layer, place }))
    }

    #[wasm_bindgen(getter)]
    pub fn layer(&self) -> String {
        self.0.layer.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn row(&self) -> usize {
        match self.0.place {
            net::Place::W { row, .. } | net::Place::B { row } => row,
        }
    }

    /// The column, or `undefined` for a bias.
    #[wasm_bindgen(getter)]
    pub fn col(&self) -> Option<usize> {
        match self.0.place {
            net::Place::W { col, .. } => Some(col),
            net::Place::B { .. } => None,
        }
    }

    #[wasm_bindgen(js_name = toString)]
    pub fn text(&self) -> String {
        self.0.to_string()
    }
}

/// The outputs of `net` at input `x`: exact texts in mode `"exact"`, numbers in mode `"float"`,
/// and `{lo, hi}` intervals of numbers in mode `"interval"`, where every weight is first widened
/// by `radius` (0 when none is given). Exact mode refuses a tanh layer with `InexactRefused`;
/// interval mode refuses tanh with `OutsideDomain`.
#[wasm_bindgen]
pub fn net_forward(
    net: &JsNetwork,
    x: JsValue,
    mode: Option<String>,
    radius: JsValue,
) -> Out<JsValue> {
    let x = exacts(&x)?;
    let radius = given(&radius).map(exact).transpose()?;
    let mode = net::Mode::named(mode.as_deref().unwrap_or("exact"), radius).map_err(refused)?;
    Ok(match net::evaluate(&net.0, &x, mode).map_err(refused)? {
        net::Outputs::Exact(out) => exacts_out(&out),
        net::Outputs::Float(out) => out
            .into_iter()
            .map(JsValue::from_f64)
            .collect::<Array>()
            .into(),
        net::Outputs::Interval(out) => {
            let mut items = Vec::with_capacity(out.len());
            for v in out {
                let o = Object::new();
                Reflect::set(&o, &s("lo"), &JsValue::from_f64(v.lo()))?;
                Reflect::set(&o, &s("hi"), &JsValue::from_f64(v.hi()))?;
                items.push(JsValue::from(o));
            }
            tuple(&items)
        }
    })
}

/// The decision at input `x`: the index of the largest exact output, a tie going to the lowest.
#[wasm_bindgen]
pub fn net_decide(net: &JsNetwork, x: JsValue) -> Out<usize> {
    net::decide(&net.0, &exacts(&x)?).map_err(refused)
}

/// The decision at input `x`, or `null`: the index of the largest output when it leads every
/// other output by more than `margin`, so a tie always abstains. `mode` is `exact` (the default)
/// or `float`.
#[wasm_bindgen]
pub fn net_decide_or_abstain(
    net: &JsNetwork,
    x: JsValue,
    margin: JsValue,
    mode: Option<String>,
) -> Out<JsValue> {
    let mode = net::Mode::named(mode.as_deref().unwrap_or("exact"), None).map_err(refused)?;
    let answer =
        net::decide_or_abstain(&net.0, &exacts(&x)?, &exact(&margin)?, mode).map_err(refused)?;
    Ok(answer.map_or(JsValue::NULL, n))
}

/// The decision at input `x` among the outputs `legal`, an array of output indices, or `null`.
/// With none legal it abstains, with one it gives that one, and with more it gives the largest
/// legal output when it leads every other legal one by more than `margin`, so a tie among them
/// abstains. With every output legal it is `decideOrAbstain`. `mode` is `exact` (the default)
/// or `float`.
#[wasm_bindgen]
pub fn net_decide_or_abstain_among(
    net: &JsNetwork,
    x: JsValue,
    legal: JsValue,
    margin: JsValue,
    mode: Option<String>,
) -> Out<JsValue> {
    let mode = net::Mode::named(mode.as_deref().unwrap_or("exact"), None).map_err(refused)?;
    let legal = indices(&legal, "the legal outputs")?;
    let answer = net::decide_or_abstain_among(&net.0, &exacts(&x)?, &legal, &exact(&margin)?, mode)
        .map_err(refused)?;
    Ok(answer.map_or(JsValue::NULL, n))
}

/// `net` scaled to whole weights over `domain`, one array of exact values per input: exact
/// fractions at integer speed. A tanh layer and a domain that does not give each input a
/// non-empty array are refused with `OutsideDomain`, and a scale past 127 bits with `Overflow`.
#[wasm_bindgen]
pub fn net_scaled(net: &JsNetwork, domain: JsValue) -> Out<JsScaled> {
    net::scaled(&net.0, &self::domain(&domain)?)
        .map(JsScaled)
        .map_err(refused)
}

/// A network scaled to whole weights: `network` has whole weights and gives `scale` times the
/// outputs at `x` times `inputScale`; `bound` is the largest magnitude any weight, input, product
/// or partial sum reaches over the domain's box, as decimal text, and `exact` says it is below
/// 2^53, so that `forward` computes the outputs exactly in floats.
#[wasm_bindgen(js_name = Scaled)]
pub struct JsScaled(net::Scaled);

#[wasm_bindgen(js_class = Scaled)]
impl JsScaled {
    /// The network with whole weights.
    #[wasm_bindgen(getter)]
    pub fn network(&self) -> JsNetwork {
        JsNetwork(self.0.network().clone())
    }

    /// The outputs' scale, C, as exact text.
    #[wasm_bindgen(getter)]
    pub fn scale(&self) -> JsValue {
        exact_out(&self.0.scale())
    }

    /// The inputs' scale, D, as exact text: the lcm of the domain's denominators.
    #[wasm_bindgen(getter, js_name = inputScale)]
    pub fn input_scale(&self) -> JsValue {
        exact_out(&self.0.input_scale())
    }

    /// The largest magnitude reached over the domain's box, in whole units, as decimal text.
    #[wasm_bindgen(getter)]
    pub fn bound(&self) -> JsValue {
        wide(self.0.bound())
    }

    /// Whether the bound is below 2^53.
    #[wasm_bindgen(getter)]
    pub fn exact(&self) -> bool {
        self.0.exact()
    }

    /// The given network's outputs at `x`, exactly, as texts, computed in floats on the whole
    /// network. Refused with `InexactRefused` when the bound reaches 2^53, and with
    /// `OutsideDomain` for a point of another length or off the domain's box.
    pub fn forward(&self, x: JsValue) -> Out<JsValue> {
        Ok(exacts_out(&self.0.forward(&exacts(&x)?).map_err(refused)?))
    }

    /// True when the two are the same scaling of the same network over the same box.
    pub fn equals(&self, other: &JsScaled) -> bool {
        self.0 == other.0
    }
}

// ground.num

/// A bound on how far float mode's outputs can lie from the exact ones, over every point of
/// `domain` (one array of exact values per input). It is 0 where every value is exactly a
/// double. A tanh layer is refused with `OutsideDomain`.
#[wasm_bindgen]
pub fn num_float_error(net: &JsNetwork, domain: JsValue) -> Out<f64> {
    num::float_error(&net.0, &self::domain(&domain)?).map_err(refused)
}

/// The binary logarithm of a positive exact number in fixed point, by integers alone
/// (NUM-LOG2-FIXED): the whole number `r`, as its decimal text, with
/// `r ≤ ⌊log₂(x)·2^fracBits⌋ ≤ r + 1`, exact at a power of two. `x ≤ 0`, or `fracBits` above 48,
/// is refused with `OutsideDomain`.
#[wasm_bindgen]
pub fn num_log2_fixed(x: JsValue, frac_bits: JsValue) -> Out<String> {
    num::log2_fixed(&exact(&x)?, count(&frac_bits)?)
        .map(|r| r.to_string())
        .map_err(refused)
}

/// The cosine of two vectors in fixed point, from their dot product and squared norms (whole
/// numbers: safe integers or `BigInt`s), by integers alone (NUM-COS-FIXED): exactly
/// `sign(dot)·⌊|dot|·2^fracBits / √(norm2A·norm2B)⌋`, as its decimal text. A squared norm that is
/// not positive, `dot² > norm2A·norm2B` or `fracBits` above 62 is refused with `OutsideDomain`,
/// and a product past 128 bits with `Overflow`.
#[wasm_bindgen]
pub fn num_cos_fixed(
    dot: JsValue,
    norm2_a: JsValue,
    norm2_b: JsValue,
    frac_bits: JsValue,
) -> Out<String> {
    num::cos_fixed(
        signed(&dot)?,
        signed(&norm2_a)?,
        signed(&norm2_b)?,
        count(&frac_bits)?,
    )
    .map(|c| c.to_string())
    .map_err(refused)
}

/// An exact rational, `new Rational(numerator, denominator)` from whole numbers, the denominator
/// 1 when not given: a numerator and a positive denominator, always reduced. JavaScript has no
/// operators to give it, so its arithmetic is by method, exact; overflow and division by zero
/// are refused, never approximated. Every call that takes an exact number takes a `Rational`.
#[wasm_bindgen(js_name = Rational)]
pub struct JsRational(Rational);

#[wasm_bindgen(js_class = Rational)]
impl JsRational {
    #[wasm_bindgen(constructor)]
    pub fn new(numerator: JsValue, denominator: JsValue) -> Out<JsRational> {
        let d = given(&denominator).map(signed).transpose()?.unwrap_or(1);
        Rational::new(signed(&numerator)?, d)
            .map(JsRational)
            .map_err(refused)
    }

    /// Reads `p`, `p/q` or a decimal such as `-2.5`, exactly.
    pub fn parse(text: &str) -> Out<JsRational> {
        text.parse().map(JsRational).map_err(refused)
    }

    /// The numerator, as its decimal text.
    #[wasm_bindgen(getter)]
    pub fn numerator(&self) -> String {
        self.0.numerator().to_string()
    }

    /// The denominator, at least 1, as its decimal text.
    #[wasm_bindgen(getter)]
    pub fn denominator(&self) -> String {
        self.0.denominator().to_string()
    }

    pub fn add(&self, o: JsValue) -> Out<JsRational> {
        self.0
            .checked_add(&exact(&o)?)
            .map(JsRational)
            .map_err(refused)
    }

    pub fn sub(&self, o: JsValue) -> Out<JsRational> {
        self.0
            .checked_sub(&exact(&o)?)
            .map(JsRational)
            .map_err(refused)
    }

    pub fn mul(&self, o: JsValue) -> Out<JsRational> {
        self.0
            .checked_mul(&exact(&o)?)
            .map(JsRational)
            .map_err(refused)
    }

    pub fn div(&self, o: JsValue) -> Out<JsRational> {
        self.0
            .checked_div(&exact(&o)?)
            .map(JsRational)
            .map_err(refused)
    }

    pub fn neg(&self) -> Out<JsRational> {
        self.0.checked_neg().map(JsRational).map_err(refused)
    }

    pub fn abs(&self) -> Out<JsRational> {
        self.0.checked_abs().map(JsRational).map_err(refused)
    }

    /// With no `ndigits`, the nearest whole number as its decimal text, a tie going to the even
    /// one, as Python's `round(r)` gives an `int`. With `ndigits`, a `Rational` with that many
    /// decimal places; a negative `ndigits` rounds to tens, hundreds and so on.
    pub fn round(&self, ndigits: JsValue) -> Out<JsValue> {
        let Some(nd) = given(&ndigits) else {
            let r = self.0.round(0).map_err(refused)?;
            return Ok(s(&r.numerator().to_string()));
        };
        let digits = i32::try_from(signed(nd)?).map_err(|_| overflow("rational rounding"))?;
        let r = self.0.round(digits).map_err(refused)?;
        Ok(JsRational(r).into())
    }

    /// -1, 0 or 1, as this number is below, equal to or above the exact number `o`.
    pub fn compare(&self, o: JsValue) -> Out<i32> {
        Ok(match self.0.cmp(&exact(&o)?) {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        })
    }

    /// True when this number equals the exact number `o`.
    pub fn equals(&self, o: JsValue) -> Out<bool> {
        Ok(self.0 == exact(&o)?)
    }

    /// A double near the value, by `Rational::to_f64`: within three units in the last place, and
    /// the nearest double where the numerator and the denominator are both below 2^53.
    /// `ground.wide.nearestF64Of` gives the nearest double, and `ground.wide.f64Of` the double of a
    /// chosen direction.
    #[wasm_bindgen(js_name = toNumber)]
    pub fn to_number(&self) -> f64 {
        self.0.to_f64()
    }

    /// `p` for a whole number, otherwise `p/q`.
    #[wasm_bindgen(js_name = toString)]
    pub fn text(&self) -> String {
        self.0.to_string()
    }
}

/// An interval `[lo, hi]` of doubles holding a true value, `new Interval(lo, hi)` with finite ends
/// and `lo <= hi`. Interval mode rounds every `+` and `×` outward by one unit in the last place, so
/// the exact output stays inside; `net.forward` gives its intervals as `{lo, hi}`.
#[wasm_bindgen(js_name = Interval)]
pub struct JsInterval(num::Interval);

#[wasm_bindgen(js_class = Interval)]
impl JsInterval {
    #[wasm_bindgen(constructor)]
    pub fn new(lo: f64, hi: f64) -> Out<JsInterval> {
        num::Interval::new(lo, hi).map(JsInterval).map_err(refused)
    }

    /// The tightest interval of doubles around an exact value.
    pub fn of(x: JsValue) -> Out<JsInterval> {
        Ok(JsInterval(num::Interval::of(&exact(&x)?)))
    }

    /// An interval holding every value within `radius` of `x`.
    pub fn around(x: JsValue, radius: JsValue) -> Out<JsInterval> {
        num::Interval::around(&exact(&x)?, &exact(&radius)?)
            .map(JsInterval)
            .map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn lo(&self) -> f64 {
        self.0.lo()
    }

    #[wasm_bindgen(getter)]
    pub fn hi(&self) -> f64 {
        self.0.hi()
    }

    /// True when the exact value `x` lies inside, ends included.
    pub fn contains(&self, x: JsValue) -> Out<bool> {
        Ok(self.0.contains(&exact(&x)?))
    }

    /// True when the two intervals have the same ends.
    pub fn equals(&self, other: &JsInterval) -> bool {
        self.0 == other.0
    }

    /// The ends in scientific notation, `[1e0, 2e0]`.
    #[wasm_bindgen(js_name = toString)]
    pub fn text(&self) -> String {
        self.0.to_string()
    }
}

// ground.text

/// Reads a network from its text. A `GrammarError`'s `errors` lists every unreadable line.
#[wasm_bindgen]
pub fn text_parse(text: &str) -> Out<JsNetwork> {
    text::parse(text).map(JsNetwork).map_err(refused)
}

fn decimals(decimals: &JsValue) -> Out<Option<u32>> {
    given(decimals).map(count::<u32>).transpose()
}

/// Writes a network as text: layout `"dense"` (the default) or `"sparse"`; `decimals` rounds
/// to that many digits.
#[wasm_bindgen]
pub fn text_render(
    net: &JsNetwork,
    #[wasm_bindgen(unchecked_param_type = "\"dense\" | \"sparse\" | undefined | null")]
    layout: Option<String>,
    decimals: JsValue,
) -> Out<String> {
    let (layout, decimals) = (choice::<text::Layout>(layout)?, self::decimals(&decimals)?);
    Ok(text::render(&net.0, layout, decimals.into()))
}

/// The length of a network's text, in characters.
#[wasm_bindgen]
pub fn text_length(
    net: &JsNetwork,
    #[wasm_bindgen(unchecked_param_type = "\"dense\" | \"sparse\" | undefined | null")]
    layout: Option<String>,
    decimals: JsValue,
) -> Out<usize> {
    let (layout, decimals) = (choice::<text::Layout>(layout)?, self::decimals(&decimals)?);
    Ok(text::length(&net.0, layout, decimals.into()))
}

// ground.seed

/// The one seed of a run. `new Seed(s).draw(name, k)` is draw k of the stream `name`: a 64-bit
/// integer, as a `BigInt`, fixed by the seed, the name and k alone.
#[wasm_bindgen(js_name = Seed)]
pub struct JsSeed(seed::Seed);

#[wasm_bindgen(js_class = Seed)]
impl JsSeed {
    #[wasm_bindgen(constructor)]
    pub fn new(value: JsValue) -> Out<JsSeed> {
        Ok(JsSeed(seed::Seed(count(&value)?)))
    }

    #[wasm_bindgen(getter)]
    pub fn value(&self) -> u64 {
        self.0 .0
    }

    pub fn draw(&self, name: &str, k: JsValue) -> Out<u64> {
        Ok(self.0.draw(name, count(&k)?))
    }
}

// ground.block

/// A block's shape: an array of counts.
fn shape_of(v: &JsValue) -> Out<Vec<usize>> {
    list(v, "a block's shape")?.iter().map(count).collect()
}

/// A block's denominator: a safe integer or a `BigInt`, 1 when none is given.
fn denominator_of(v: &JsValue) -> Out<i64> {
    match given(v) {
        None => Ok(1),
        Some(d) => i64::try_from(signed(d)?).map_err(|_| overflow("a block")),
    }
}

/// Numerators given as a typed array of their kind, copied once into the module's memory, or as
/// an array of safe integers or `BigInt`s, each in the kind's range.
fn numerators_of<T: TryFrom<i128>>(v: &JsValue, typed: Option<Vec<T>>) -> Out<Vec<T>> {
    if let Some(copied) = typed {
        return Ok(copied);
    }
    list(v, "a block's numerators")?
        .iter()
        .map(|x| T::try_from(signed(x)?).map_err(|_| overflow("a block")))
        .collect()
}

/// Exact numbers stacked in one array (BLOCK-VALUE): a shape, row-major, and a whole numerator
/// for each place over one positive denominator, always in its canonical form, the least
/// denominator and the narrowest `kind`, `"i32"` or `"i64"`, so equal values give equal bytes.
/// `Block.fromI32(shape, numerators, denominator)` takes an `Int32Array` or an array of whole
/// numbers, and `Block.fromI64` a `BigInt64Array` or one, copied once into the module's memory;
/// the denominator is 1 when none is given. `Block.fromRationals(shape, values)` takes exact
/// numbers. `asI32()` and `asI64()` copy the numerators out, one copy, as a typed array the
/// caller owns. `bytes()`, `digest()` and `Block.read(data)` write it, name it and read it back.
#[wasm_bindgen(js_name = Block)]
pub struct JsBlock(block::Block);

#[wasm_bindgen(js_class = Block)]
impl JsBlock {
    /// `i32` numerators over `denominator`, row-major in `shape`, reduced to the canonical form.
    /// Refused with `OutsideDomain`: a shape with no dimension or whose places are not the
    /// numerators, and a denominator that is not positive.
    #[wasm_bindgen(js_name = fromI32)]
    pub fn from_i32(shape: JsValue, numerators: JsValue, denominator: JsValue) -> Out<JsBlock> {
        let typed = numerators
            .dyn_ref::<js_sys::Int32Array>()
            .map(js_sys::Int32Array::to_vec);
        block::Block::from_i32(
            &shape_of(&shape)?,
            numerators_of(&numerators, typed)?,
            denominator_of(&denominator)?,
        )
        .map(JsBlock)
        .map_err(refused)
    }

    /// `i64` numerators over `denominator`, row-major in `shape`; held as `i32` when every reduced
    /// numerator fits. Refused as `fromI32` refuses.
    #[wasm_bindgen(js_name = fromI64)]
    pub fn from_i64(shape: JsValue, numerators: JsValue, denominator: JsValue) -> Out<JsBlock> {
        let typed = numerators
            .dyn_ref::<js_sys::BigInt64Array>()
            .map(js_sys::BigInt64Array::to_vec);
        block::Block::from_i64(
            &shape_of(&shape)?,
            numerators_of(&numerators, typed)?,
            denominator_of(&denominator)?,
        )
        .map(JsBlock)
        .map_err(refused)
    }

    /// The exact numbers `values`, row-major in `shape`, over their least common denominator.
    /// Refused with `Overflow` when that denominator or a numerator over it leaves `i64`.
    #[wasm_bindgen(js_name = fromRationals)]
    pub fn from_rationals(shape: JsValue, values: JsValue) -> Out<JsBlock> {
        block::Block::from_rationals(&shape_of(&shape)?, &exacts(&values)?)
            .map(JsBlock)
            .map_err(refused)
    }

    /// The shape, row-major: the first dimension varies slowest.
    #[wasm_bindgen(getter)]
    pub fn shape(&self) -> JsValue {
        indices_out(self.0.shape())
    }

    /// The numerators' kind: `"i32"` or `"i64"`.
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> String {
        self.0.kind().name().into()
    }

    /// The one denominator, at least 1, a `BigInt`.
    #[wasm_bindgen(getter)]
    pub fn denominator(&self) -> i64 {
        self.0.denominator()
    }

    /// The number of places.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.len()
    }

    /// The number at place `i`, counted row-major, as exact text.
    pub fn value(&self, i: JsValue) -> Out<JsValue> {
        let i: usize = count(&i)?;
        if i >= self.0.len() {
            return Err(outside(
                "a block",
                format!("place {i} of a block of {}", self.0.len()),
            ));
        }
        Ok(exact_out(&self.0.value(i)))
    }

    /// Every number, row-major, as exact text.
    pub fn values(&self) -> JsValue {
        exacts_out(&self.0.values())
    }

    /// The rows: the first dimension's entries, each the numbers of the other dimensions, as
    /// exact text.
    pub fn rows(&self) -> JsValue {
        self.0
            .rows()
            .map(|r| exacts_out(&r))
            .collect::<Array>()
            .into()
    }

    /// The numerators copied out, an `Int32Array`, when they are `i32`; otherwise `undefined`.
    #[wasm_bindgen(js_name = asI32)]
    pub fn as_i32(&self) -> Option<js_sys::Int32Array> {
        self.0.as_i32().map(js_sys::Int32Array::from)
    }

    /// The numerators copied out, a `BigInt64Array`, when they are `i64`; otherwise `undefined`.
    #[wasm_bindgen(js_name = asI64)]
    pub fn as_i64(&self) -> Option<js_sys::BigInt64Array> {
        self.0.as_i64().map(js_sys::BigInt64Array::from)
    }

    /// The bytes: a line `block <kind> <shape> <denominator>`, padded with spaces to a multiple of
    /// 8 bytes, then the numerators, little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The block whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write, a block out of its canonical form among them.
    pub fn read(data: &[u8]) -> Out<JsBlock> {
        block::Block::read(data).map(JsBlock).map_err(refused)
    }
}

// ground.lex

/// How a text is cut into paragraphs, sentences and words (LEX-SPLIT): fixed rules over the lists
/// this value holds, read with `Splitter.read(text)`. Nothing about a language is built in.
#[wasm_bindgen(js_name = Splitter)]
pub struct JsSplitter(lex::Splitter);

#[wasm_bindgen(js_class = Splitter)]
impl JsSplitter {
    /// The splitter this text writes. Refused with `GrammarError`, every wrong line named.
    pub fn read(text: &str) -> Out<JsSplitter> {
        lex::Splitter::read(text).map(JsSplitter).map_err(refused)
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

    /// A text cut into paragraphs of sentences.
    pub fn split(&self, text: &str) -> JsPieces {
        JsPieces(self.0.split(text))
    }

    /// The words of a text, in order, lower-cased.
    pub fn words(&self, text: &str) -> Vec<String> {
        self.0.words(text)
    }

    /// This splitter with more abbreviations: its own list, then each of `more` it does not hold
    /// yet, in the order given, as a `PunktTypes`' `abbreviations` gives a learnt list. Each is
    /// lower-cased and without its final full stop, or refused with `GrammarError`; one that is
    /// empty or holds a space is refused with `OutsideDomain`.
    #[wasm_bindgen(js_name = withAbbreviations)]
    pub fn with_abbreviations(
        &self,
        #[wasm_bindgen(unchecked_param_type = "readonly string[]")] more: JsValue,
    ) -> Out<JsSplitter> {
        self.0
            .with_abbreviations(&strings(&more, "the abbreviations")?)
            .map(JsSplitter)
            .map_err(refused)
    }
}

#[wasm_bindgen(typescript_custom_section)]
const PUNKT: &str = r#"
/** One candidate of Punkt's type stage (LEX-PUNKT), a type that occurs with a final full stop:
 * `word`, the type, lower-cased and without that full stop; `withPeriod` and `withoutPeriod`, its
 * tokens ending in one full stop and in none, each a number, or a `BigInt` past 2⁵³ − 1; `length`,
 * its characters less its `internal` full stops; `logLambda` and `score`, the two ends of intervals
 * of doubles that hold the revised log-likelihood ratio and the ratio times its three factors; and
 * `verdict`, `undecided` where the score's interval holds the threshold. A record, as Rust's
 * `PunktType` is a struct. */
export type PunktType = {
  word: string; withPeriod: number | bigint; withoutPeriod: number | bigint; length: number; internal: number;
  logLambda: readonly [number, number]; score: readonly [number, number];
  verdict: "abbreviation" | "ordinary" | "undecided";
};
/** What Punkt's type stage found (LEX-PUNKT): `tokens` and `periods`, the tokens counted and those
 * ending in one full stop; `alternative` and `threshold`, the two values the fold was made with,
 * as exact texts; `types`, every candidate in the order of the types' code points;
 * `abbreviations`, the learnt list, as a `Splitter` lists abbreviations; and `undecided`, how many
 * candidates neither verdict is proved for. A record: it holds no memory of the module's. */
export type PunktTypes = {
  tokens: number | bigint; periods: number | bigint; alternative: string; threshold: string;
  types: readonly PunktType[]; abbreviations: readonly string[]; undecided: number;
};
"#;

/// A `PunktTypes` record of what the type stage found.
fn punkt_out(found: &lex::PunktTypes) -> Out<JsValue> {
    let ends = |i: num::Interval| frozen([JsValue::from_f64(i.lo()), JsValue::from_f64(i.hi())]);
    let types = found
        .types()
        .iter()
        .map(|t| {
            record(&[
                ("word", s(t.word())),
                ("withPeriod", tally(t.with_period())),
                ("withoutPeriod", tally(t.without_period())),
                ("length", JsValue::from_f64(t.length() as f64)),
                ("internal", JsValue::from_f64(t.internal() as f64)),
                ("logLambda", ends(t.log_lambda())),
                ("score", ends(t.score())),
                ("verdict", s(t.verdict().name())),
            ])
        })
        .collect::<Out<Vec<JsValue>>>()?;
    record(&[
        ("tokens", tally(found.tokens())),
        ("periods", tally(found.periods())),
        ("alternative", exact_out(&found.alternative())),
        ("threshold", exact_out(&found.threshold())),
        ("types", frozen(types)),
        (
            "abbreviations",
            frozen(found.abbreviations().iter().map(|w| s(w))),
        ),
        ("undecided", n(found.undecided())),
    ])
}

/// Punkt's type stage (LEX-PUNKT; Kiss & Strunk 2006, §2.1 and §3), a fold: which word types of
/// the texts counted are abbreviations, from the texts' own counts. `new PunktFold(splitter)`
/// takes the splitter's first terminator as the full stop and the paper's values, 99/100 and
/// 3/10; `alternative` and `threshold`, exact values, give others. `add(text)` counts a text: a
/// token's core runs from its first alphanumeric character to its last, with the full stops
/// directly after; one full stop makes it a candidate of its lower-cased type, none a token of
/// that type without one, and two or more an ellipsis. `addCounts(word, withPeriod, withoutPeriod)` and
/// `addTokens(tokens)` take the counts of a caller's own tokens, each a safe integer or a
/// `BigInt`. `merge(other)` adds another fold's counts. `result()` gives the `PunktTypes`. The
/// fold holds two counts for every type it has seen: `free()` it when done.
#[wasm_bindgen(js_name = PunktFold)]
pub struct JsPunktFold(lex::PunktFold);

#[wasm_bindgen(js_class = PunktFold)]
impl JsPunktFold {
    #[wasm_bindgen(constructor)]
    pub fn new(
        splitter: &JsSplitter,
        #[wasm_bindgen(unchecked_param_type = "number | bigint | string | undefined")]
        alternative: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint | string | undefined")]
        threshold: JsValue,
    ) -> Out<JsPunktFold> {
        let paper = lex::PunktFold::new(&splitter.0);
        if given(&alternative).is_none() && given(&threshold).is_none() {
            return Ok(JsPunktFold(paper));
        }
        let or = |v: &JsValue, paper: Rational| given(v).map_or(Ok(paper), exact);
        lex::PunktFold::with(
            &splitter.0,
            or(&alternative, paper.alternative())?,
            or(&threshold, paper.threshold())?,
        )
        .map(JsPunktFold)
        .map_err(refused)
    }

    /// Counts a text's tokens.
    pub fn add(&mut self, text: &str) -> Out<()> {
        self.0.add(text).map_err(refused)
    }

    /// Counts a type by the numbers a caller's own tokens gave.
    #[wasm_bindgen(js_name = addCounts)]
    pub fn add_counts(
        &mut self,
        word: &str,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] with_period: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] without_period: JsValue,
    ) -> Out<()> {
        self.0
            .add_counts(word, count(&with_period)?, count(&without_period)?)
            .map_err(refused)
    }

    /// Counts tokens that are no type's, such as ellipses.
    #[wasm_bindgen(js_name = addTokens)]
    pub fn add_tokens(
        &mut self,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] tokens: JsValue,
    ) -> Out<()> {
        self.0.add_tokens(count(&tokens)?).map_err(refused)
    }

    /// Adds every count of `other`, a fold of the same full stop, alternative and threshold.
    pub fn merge(&mut self, other: &JsPunktFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// The tokens counted so far.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn tokens(&self) -> JsValue {
        tally(self.0.tokens())
    }

    /// The distinct types held so far: what the fold's memory grows with.
    #[wasm_bindgen(getter)]
    pub fn distinct(&self) -> usize {
        self.0.distinct()
    }

    /// Every candidate with its score and verdict.
    #[wasm_bindgen(unchecked_return_type = "PunktTypes")]
    pub fn result(&self) -> Out<JsValue> {
        punkt_out(&self.0.result().map_err(refused)?)
    }

    pub fn equals(&self, other: &JsPunktFold) -> bool {
        self.0 == other.0
    }
}

/// Punkt's type stage over one text (LEX-PUNKT): `new PunktFold(splitter)`, `add(text)` and
/// `result()` in one call, with nothing left to free.
#[wasm_bindgen(unchecked_return_type = "PunktTypes")]
pub fn lex_punkt_types(splitter: &JsSplitter, text: &str) -> Out<JsValue> {
    punkt_out(&lex::punkt_types(&splitter.0, text).map_err(refused)?)
}

/// Dunning's log-likelihood ratio of two binomials (LEX-DUNNING), as `logLikelihood` and
/// `pairLikelihood` give it. `counts` is the two binomials, `[k1, n1, k2, n2]`, each a number,
/// or a `BigInt` past 2⁵³ − 1. `ratio` is an interval of doubles that holds `−2 log λ`, its low
/// end never below 0, and `[0, 0]` exactly where the two proportions are equal. `ordering` is
/// -1, 0 or 1 as the first proportion is below, equal to or above the second, exactly.
/// `reaches(threshold)`, the threshold an exact value, is `true` or `false` where the interval's
/// ends prove it, and `null` where the interval holds the threshold.
#[wasm_bindgen(js_name = LogLikelihood)]
pub struct JsLogLikelihood(lex::LogLikelihood);

#[wasm_bindgen(js_class = LogLikelihood)]
impl JsLogLikelihood {
    #[wasm_bindgen(
        getter,
        unchecked_return_type = "readonly [number | bigint, number | bigint, number | bigint, number | bigint]"
    )]
    pub fn counts(&self) -> JsValue {
        let (k1, n1, k2, n2) = self.0.counts();
        frozen([tally(k1), tally(n1), tally(k2), tally(n2)])
    }

    #[wasm_bindgen(getter)]
    pub fn ratio(&self) -> JsInterval {
        JsInterval(self.0.ratio())
    }

    #[wasm_bindgen(getter)]
    pub fn ordering(&self) -> i8 {
        match self.0.ordering() {
            std::cmp::Ordering::Less => -1,
            std::cmp::Ordering::Equal => 0,
            std::cmp::Ordering::Greater => 1,
        }
    }

    #[wasm_bindgen(unchecked_return_type = "boolean | null")]
    pub fn reaches(&self, threshold: JsValue) -> Out<JsValue> {
        let reached = self.0.reaches(&exact(&threshold)?);
        Ok(reached.map_or(JsValue::NULL, JsValue::from_bool))
    }

    pub fn equals(&self, other: &JsLogLikelihood) -> bool {
        self.0 == other.0
    }
}

/// Dunning's log-likelihood ratio of two binomials (LEX-DUNNING; Dunning 1993, §5.3): `k1` of
/// `n1` against `k2` of `n2`, each a safe integer or a `BigInt`, as a `LogLikelihood`. The
/// proportions are exact, each logarithm is the crate's fixed-point one, and the ratio is the
/// same interval on every platform, about `(n1 + n2)·10^-14` wide. `OutsideDomain` where a total
/// is 0 or a count passes its total; `Overflow` where a quotient of two proportions leaves
/// `i128`, never below `2^63`. The result holds a little of the module's memory: `free()` it.
#[wasm_bindgen]
pub fn lex_log_likelihood(
    k1: JsValue,
    n1: JsValue,
    k2: JsValue,
    n2: JsValue,
) -> Out<JsLogLikelihood> {
    lex::log_likelihood(count(&k1)?, count(&n1)?, count(&k2)?, count(&n2)?)
        .map(JsLogLikelihood)
        .map_err(refused)
}

/// The log-likelihood ratio of a pair of words from its four counts (LEX-DUNNING): `pair`, how
/// often the second follows the first; `first` and `second`, how often each occurs; `tokens`,
/// the tokens counted. It compares the second word after the first, `pair` of `first`, with the
/// second word after any other token, `second − pair` of `tokens − first`. `ordering` is 1
/// exactly where `pair/first > second/tokens`.
#[wasm_bindgen]
pub fn lex_pair_likelihood(
    pair: JsValue,
    first: JsValue,
    second: JsValue,
    tokens: JsValue,
) -> Out<JsLogLikelihood> {
    lex::pair_likelihood(
        count(&pair)?,
        count(&first)?,
        count(&second)?,
        count(&tokens)?,
    )
    .map(JsLogLikelihood)
    .map_err(refused)
}

#[wasm_bindgen(typescript_custom_section)]
const PUNKT_TOKEN: &str = r#"
/** One token-final full stop as Punkt's two stages tag it (LEX-PUNKT-TOKEN): `stop`, the index of
 * the full stop in the text, the first of them where it is an ellipsis, and `end`, the index just
 * past its token, both in UTF-16 units as a string is indexed, so `text[stop]` is the full stop
 * and `text.slice(0, end)` ends with the token; `first`, the type stage's tag, and `tag`, the
 * final one, as the paper writes them; `reason`, which evidence gave the final tag; and
 * `endsSentence`, whether a sentence ends here. A record, as Rust's `PunktMark` is a struct. */
export type PunktMark = {
  stop: number; end: number; first: "A" | "E" | "S"; tag: "A" | "E" | "S" | "AS" | "ES";
  reason: "type" | "orthographic" | "starter" | "collocation" | "initial"; endsSentence: boolean;
};
"#;

/// A text's marks as `PunktMark` records, their offsets counted in UTF-16 units, as JavaScript
/// indexes a string. The marks come in order, each one's stop before its end and its end no
/// later than the next one's stop, so one pass over the text counts them all.
fn punkt_marks_out(text: &str, marks: &[lex::PunktMark]) -> Out<JsValue> {
    let (mut byte, mut units) = (0, 0);
    let mut at = |to: usize| {
        units += text[byte..to].chars().map(char::len_utf16).sum::<usize>();
        byte = to;
        n(units)
    };
    let records = marks
        .iter()
        .map(|mark| {
            record(&[
                ("stop", at(mark.stop())),
                ("end", at(mark.end())),
                ("first", s(mark.first().as_str())),
                ("tag", s(mark.tag().as_str())),
                ("reason", s(mark.reason().as_str())),
                ("endsSentence", JsValue::from_bool(mark.ends_sentence())),
            ])
        })
        .collect::<Out<Vec<JsValue>>>()?;
    Ok(frozen(records))
}

/// The four counts and the two ends of a ratio, as a starter's record and a collocation's hold
/// them.
fn punkt_ratio_out(found: &lex::LogLikelihood) -> [(&'static str, JsValue); 2] {
    let (k1, n1, k2, n2) = found.counts();
    let ratio = found.ratio();
    [
        (
            "counts",
            frozen([tally(k1), tally(n1), tally(k2), tally(n2)]),
        ),
        (
            "ratio",
            frozen([JsValue::from_f64(ratio.lo()), JsValue::from_f64(ratio.hi())]),
        ),
    ]
}

/// What a text's own counts say of its full stops (LEX-PUNKT-TOKEN): the result of a
/// `PunktContextFold`. `marks(text)` gives one `PunktMark` for every token-final full stop of a
/// text, in order. `starters` is the frequent sentence starters and `collocations` the pairs of
/// a single letter or `##number##` and the type after it, each with its ratio; `undecided` how
/// many ratios held their threshold inside their interval and were not taken. `written(word)`
/// gives the four facts the orthographic heuristic reads of a type, or `null` for a type never
/// counted; `isStarter(word)` whether it is a starter. `tokens` and `sure` are the tokens counted
/// and those directly after a sure sentence boundary, each a number, or a `BigInt` past 2⁵³ − 1;
/// `thresholds` the two values the fold was made with, as exact texts; `ordinals` whether a
/// number with a full stop is treated as a possible ordinal; `abbreviations` the list it was
/// given. It holds a fact for every type counted: `free()` it when done.
#[wasm_bindgen(js_name = PunktContext)]
pub struct JsPunktContext(lex::PunktContext);

#[wasm_bindgen(js_class = PunktContext)]
impl JsPunktContext {
    /// The tokens counted.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn tokens(&self) -> JsValue {
        tally(self.0.tokens())
    }

    /// The tokens counted directly after a sure sentence boundary.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn sure(&self) -> JsValue {
        tally(self.0.sure())
    }

    /// Whether a number with a full stop is treated as a possible ordinal.
    #[wasm_bindgen(getter)]
    pub fn ordinals(&self) -> bool {
        self.0.ordinals()
    }

    /// The thresholds of a collocation and of a frequent sentence starter, as exact texts.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly [string, string]")]
    pub fn thresholds(&self) -> JsValue {
        let (collocation, starter) = self.0.thresholds();
        frozen([exact_out(&collocation), exact_out(&starter)])
    }

    /// The frequent sentence starters, in order, each a record: `word`, the type, every number
    /// being `##number##`; `counts`, the two binomials of its ratio, `[k1, n1, k2, n2]`, the type
    /// after a sure sentence boundary against the type after any other token; and `ratio`, the
    /// two ends of an interval of doubles that holds `−2 log λ`. Rust's pairs of a word and its
    /// `LogLikelihood`, the ratio's fields written out.
    #[wasm_bindgen(
        getter,
        unchecked_return_type = "readonly { readonly word: string; readonly counts: readonly [number | bigint, number | bigint, number | bigint, number | bigint]; readonly ratio: readonly [number, number] }[]"
    )]
    pub fn starters(&self) -> Out<JsValue> {
        let starters = self.0.starters().iter().map(|(word, found)| {
            let [counts, ratio] = punkt_ratio_out(found);
            record(&[("word", s(word)), counts, ratio])
        });
        Ok(frozen(starters.collect::<Out<Vec<JsValue>>>()?))
    }

    /// The collocations, in order, each a record: `first`, a single letter or `##number##`;
    /// `second`, the type after it; `counts`, the two binomials of their ratio,
    /// `[k1, n1, k2, n2]`, the second after the first against the second after any other token;
    /// and `ratio`, the two ends of an interval of doubles that holds `−2 log λ`. Rust's triples
    /// of the two words and their `LogLikelihood`, the ratio's fields written out.
    #[wasm_bindgen(
        getter,
        unchecked_return_type = "readonly { readonly first: string; readonly second: string; readonly counts: readonly [number | bigint, number | bigint, number | bigint, number | bigint]; readonly ratio: readonly [number, number] }[]"
    )]
    pub fn collocations(&self) -> Out<JsValue> {
        let collocations = self.0.collocations().iter().map(|(first, second, found)| {
            let [counts, ratio] = punkt_ratio_out(found);
            record(&[("first", s(first)), ("second", s(second)), counts, ratio])
        });
        Ok(frozen(collocations.collect::<Out<Vec<JsValue>>>()?))
    }

    /// How many ratios held their threshold inside their interval and were not taken.
    #[wasm_bindgen(getter)]
    pub fn undecided(&self) -> usize {
        self.0.undecided()
    }

    /// The abbreviations it was given, in order.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly string[]")]
    pub fn abbreviations(&self) -> JsValue {
        frozen(self.0.abbreviations().iter().map(|w| s(w)))
    }

    /// Four facts of a type, or `null` for one never counted: written with an upper-case first
    /// letter somewhere; with a lower-case one somewhere; upper-case clearly inside a sentence;
    /// lower-case after a sure sentence boundary.
    #[wasm_bindgen(unchecked_return_type = "readonly [boolean, boolean, boolean, boolean] | null")]
    pub fn written(&self, word: &str) -> JsValue {
        self.0.written(word).map_or(JsValue::NULL, |facts| {
            frozen(facts.into_iter().map(JsValue::from_bool))
        })
    }

    /// Whether a type is a frequent sentence starter.
    #[wasm_bindgen(js_name = isStarter)]
    pub fn is_starter(&self, word: &str) -> bool {
        self.0.is_starter(word)
    }

    /// One `PunktMark` for every token-final full stop of a text, in order.
    #[wasm_bindgen(unchecked_return_type = "readonly PunktMark[]")]
    pub fn marks(&self, text: &str) -> Out<JsValue> {
        punkt_marks_out(text, &self.0.marks(text))
    }

    pub fn equals(&self, other: &JsPunktContext) -> bool {
        self.0 == other.0
    }
}

/// The counts of Punkt's token stage (LEX-PUNKT-TOKEN; Kiss & Strunk 2006, §2.2 and §4), a fold:
/// what the texts counted say of how their types are written, which of them start sentences, and
/// which follow a single letter or a number. `new PunktContextFold(splitter, abbreviations)`
/// takes the splitter's first terminator as the full stop, the list the type stage learnt (a
/// `PunktTypes`' `abbreviations`), one delivered, or both, and the paper's values, 7.88 and 30;
/// an abbreviation is written as the type stage writes a type, and every type it learns is
/// taken. `collocation` and `starter`, exact values, give other thresholds, and `ordinals` given
/// as `false` treats a number with a full stop as a word like any other in the marks; the counts
/// are the same either way. `add(text)` counts a text,
/// whose first token is in doubt: a caller who knows where a heading or a paragraph ends adds
/// each as a text of its own. `merge(other)` adds another fold's counts. `counts(word)` gives how
/// often a type was counted, and how often directly after a sure sentence boundary. `result()`
/// gives the `PunktContext`. The fold holds three counts for every type it has seen and one for
/// every pair: `free()` it when done.
#[wasm_bindgen(js_name = PunktContextFold)]
pub struct JsPunktContextFold(lex::PunktContextFold);

#[wasm_bindgen(js_class = PunktContextFold)]
impl JsPunktContextFold {
    #[wasm_bindgen(constructor)]
    pub fn new(
        splitter: &JsSplitter,
        #[wasm_bindgen(unchecked_param_type = "readonly string[]")] abbreviations: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint | string | undefined")]
        collocation: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint | string | undefined")]
        starter: JsValue,
        ordinals: Option<bool>,
    ) -> Out<JsPunktContextFold> {
        let abbreviations = strings(&abbreviations, "the abbreviations")?;
        let paper = lex::PunktContextFold::new(&splitter.0, &abbreviations).map_err(refused)?;
        let (collocation_paper, starter_paper) = paper.result().map_err(refused)?.thresholds();
        let or = |v: &JsValue, paper: Rational| given(v).map_or(Ok(paper), exact);
        lex::PunktContextFold::with(
            &splitter.0,
            &abbreviations,
            or(&collocation, collocation_paper)?,
            or(&starter, starter_paper)?,
            ordinals.unwrap_or(true),
        )
        .map(JsPunktContextFold)
        .map_err(refused)
    }

    /// Counts a text.
    pub fn add(&mut self, text: &str) -> Out<()> {
        self.0.add(text).map_err(refused)
    }

    /// Adds every count of `other`, a fold made with the same splitter, abbreviations,
    /// thresholds and treatment of numbers.
    pub fn merge(&mut self, other: &JsPunktContextFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// The tokens counted so far.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn tokens(&self) -> JsValue {
        tally(self.0.tokens())
    }

    /// The tokens counted directly after a sure sentence boundary.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn sure(&self) -> JsValue {
        tally(self.0.sure())
    }

    /// The distinct types held so far that are not numbers.
    #[wasm_bindgen(getter)]
    pub fn distinct(&self) -> usize {
        self.0.distinct()
    }

    /// The distinct pairs held so far, each a single letter or a number and a type after it.
    #[wasm_bindgen(getter)]
    pub fn pairs(&self) -> usize {
        self.0.pairs()
    }

    /// How often a type was counted, and how often directly after a sure sentence boundary.
    #[wasm_bindgen(unchecked_return_type = "readonly [number | bigint, number | bigint]")]
    pub fn counts(&self, word: &str) -> JsValue {
        let (count, after) = self.0.counts(word);
        frozen([tally(count), tally(after)])
    }

    /// The evidence decided: the `PunktContext`.
    pub fn result(&self) -> Out<JsPunktContext> {
        self.0.result().map(JsPunktContext).map_err(refused)
    }

    pub fn equals(&self, other: &JsPunktContextFold) -> bool {
        self.0 == other.0
    }
}

/// Punkt's two stages over one text (LEX-PUNKT-TOKEN): the abbreviations by `punktTypes`, the
/// evidence by a `PunktContextFold` with the paper's values, and one `PunktMark` for every
/// token-final full stop of the text, with nothing left to free. It gives the marks alone: how
/// many ties were left undecided is a `PunktContext`'s `undecided`, read from the fold built by
/// hand.
#[wasm_bindgen(unchecked_return_type = "readonly PunktMark[]")]
pub fn lex_punkt_marks(splitter: &JsSplitter, text: &str) -> Out<JsValue> {
    punkt_marks_out(text, &lex::punkt_marks(&splitter.0, text).map_err(refused)?)
}

/// A text already cut into paragraphs of sentences (LEX-SPLIT). `new Pieces(paragraphs)` takes an
/// array of paragraphs, each an array of sentences.
#[wasm_bindgen(js_name = Pieces)]
pub struct JsPieces(lex::Pieces);

#[wasm_bindgen(js_class = Pieces)]
impl JsPieces {
    /// Refused with `OutsideDomain`: an empty paragraph, or a sentence that is empty, has a line
    /// break or a space at either end.
    #[wasm_bindgen(constructor)]
    pub fn new(paragraphs: JsValue) -> Out<JsPieces> {
        let ps = list(&paragraphs, "pieces")?
            .iter()
            .map(|p| strings(p, "pieces"))
            .collect::<Out<Vec<_>>>()?;
        lex::Pieces::new(ps).map(JsPieces).map_err(refused)
    }

    /// The pieces this text writes. Refused with `GrammarError`, every wrong line named.
    pub fn read(text: &str) -> Out<JsPieces> {
        lex::Pieces::read(text).map(JsPieces).map_err(refused)
    }

    /// The paragraphs, each an array of its sentences.
    #[wasm_bindgen(unchecked_return_type = "readonly (readonly string[])[]")]
    pub fn paragraphs(&self) -> JsValue {
        frozen(
            self.0
                .paragraphs()
                .iter()
                .map(|p| frozen(p.iter().map(|t| s(t)))),
        )
    }

    /// Every sentence, in order.
    pub fn sentences(&self) -> Vec<String> {
        self.0.sentences().into_iter().map(str::to_string).collect()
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

/// Suffix rules in Porter's notation, and the alphabet they read (LEX-PORTER), read with
/// `SuffixRules.read(text)`. The rules, Porter's English table of 1980 among them, are the
/// caller's.
#[wasm_bindgen(js_name = SuffixRules)]
pub struct JsSuffixRules(lex::SuffixRules);

#[wasm_bindgen(js_class = SuffixRules)]
impl JsSuffixRules {
    /// The rules this text writes. Refused with `GrammarError`, every wrong line named.
    pub fn read(text: &str) -> Out<JsSuffixRules> {
        lex::SuffixRules::read(text)
            .map(JsSuffixRules)
            .map_err(refused)
    }

    /// The stem of a word: lower-cased, then every step that is not a follow-up, in order.
    pub fn stem(&self, word: &str) -> String {
        self.0.stem(word)
    }

    /// The measure m of a word, lower-cased: the number of changes from a vowel to a consonant.
    pub fn measure(&self, word: &str) -> usize {
        self.0.measure(word)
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

/// A finite map from term to term (LEX-PORTER), read with `TermMap.read(text)`.
#[wasm_bindgen(js_name = TermMap)]
pub struct JsTermMap(lex::TermMap);

#[wasm_bindgen(js_class = TermMap)]
impl JsTermMap {
    /// The map this text writes. Refused with `GrammarError`, every wrong line named.
    pub fn read(text: &str) -> Out<JsTermMap> {
        lex::TermMap::read(text).map(JsTermMap).map_err(refused)
    }

    /// The pairs, in the order the text lists them, each `[term, mapped]`.
    #[wasm_bindgen(unchecked_return_type = "readonly (readonly [string, string])[]")]
    pub fn pairs(&self) -> JsValue {
        frozen(self.0.pairs().iter().map(|(a, b)| frozen([s(a), s(b)])))
    }

    /// What a term maps to, or `undefined`.
    pub fn get(&self, term: &str) -> Option<String> {
        self.0.get(term).map(str::to_string)
    }

    /// `{ terms, outside }`: the terms mapped, in order, and how many were not in the map; those
    /// pass unchanged and are counted, never dropped.
    #[wasm_bindgen(
        unchecked_return_type = "{ readonly terms: readonly string[]; readonly outside: number }"
    )]
    pub fn map(&self, terms: JsValue) -> Out<JsValue> {
        let (out, outside) = self.0.map(&strings(&terms, "terms")?);
        record(&[
            ("terms", frozen(out.iter().map(|t| s(t)))),
            ("outside", n(outside)),
        ])
    }

    /// The number of terms it maps.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.pairs().len()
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

/// An ordered list of distinct terms (LEX-HASHING's other path): a term's index is its place.
/// `new Vocabulary(terms)` takes the array, `Vocabulary.read(text)` its text.
#[wasm_bindgen(js_name = Vocabulary)]
pub struct JsVocabulary(lex::Vocabulary);

#[wasm_bindgen(js_class = Vocabulary)]
impl JsVocabulary {
    /// Refused with `OutsideDomain`: no term, an empty term, a tab or a space at either end, or a
    /// term listed twice.
    #[wasm_bindgen(constructor)]
    pub fn new(terms: JsValue) -> Out<JsVocabulary> {
        lex::Vocabulary::new(strings(&terms, "a vocabulary")?)
            .map(JsVocabulary)
            .map_err(refused)
    }

    /// The vocabulary this text writes. Refused with `GrammarError`, every wrong line named.
    pub fn read(text: &str) -> Out<JsVocabulary> {
        lex::Vocabulary::read(text)
            .map(JsVocabulary)
            .map_err(refused)
    }

    /// The terms, in order.
    pub fn terms(&self) -> Vec<String> {
        self.0.terms().to_vec()
    }

    /// A term's place, or `undefined`.
    pub fn index(&self, term: &str) -> Option<usize> {
        self.0.index(term)
    }

    /// `{ counts, outside }`: how many times each term occurs among the tokens, in the
    /// vocabulary's order, and how many tokens are not in it; those are counted, never dropped.
    #[wasm_bindgen(
        unchecked_return_type = "{ readonly counts: readonly number[]; readonly outside: number }"
    )]
    pub fn counts(&self, tokens: JsValue) -> Out<JsValue> {
        let (counts, outside) = self.0.counts(&strings(&tokens, "tokens")?);
        record(&[
            (
                "counts",
                frozen(counts.iter().map(|c| JsValue::from_f64(*c as f64))),
            ),
            ("outside", JsValue::from_f64(outside as f64)),
        ])
    }

    /// The number of terms.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.len()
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

/// The hashing trick (LEX-HASHING): each token adds its sign to slot `h mod slots`, `h` the 64-bit
/// FNV-1a hash of its UTF-8 bytes, the sign −1 when `h`'s top bit is set (always +1 when `signed`
/// is `false`; `true` when not given). The slots that are not 0, in increasing order, each
/// `[slot, count]`; a slot is a number, or a `BigInt` when `slots` passes 2⁵³ − 1. Refused with
/// `OutsideDomain` when `slots` is 0.
#[wasm_bindgen(unchecked_return_type = "readonly (readonly [number | bigint, number])[]")]
pub fn lex_hashed_counts(tokens: JsValue, slots: JsValue, signed: Option<bool>) -> Out<JsValue> {
    let slots: u64 = count(&slots)?;
    let counts = lex::hashed_counts(&strings(&tokens, "tokens")?, slots, signed.unwrap_or(true))
        .map_err(refused)?;
    let big = slots > (1 << 53) - 1;
    Ok(frozen(counts.into_iter().map(|(slot, c)| {
        let slot = if big {
            BigInt::from(slot).into()
        } else {
            JsValue::from_f64(slot as f64)
        };
        frozen([slot, JsValue::from_f64(c as f64)])
    })))
}

/// The 64-bit FNV-1a hash of some bytes (Fowler, Noll and Vo), a `BigInt`.
#[wasm_bindgen]
pub fn lex_fnv1a64(data: &[u8]) -> u64 {
    lex::fnv1a64(data)
}

/// TextTiling's block comparison (LEX-TEXTTILING, Hearst 1997 §5.2.1): one score a gap between
/// token-sequences of `w` tokens, the cosine of the term counts of the `k` sequences before it and
/// the `k` after, as `⌊cos · 2^fracBits⌋`, its decimal text. Each token is its term's index, or
/// `null` for a token that counts towards its sequence's size and nothing else (a stop word). Gap
/// `i` lies after token `(i + 1) · w`. Refused with `OutsideDomain` when `w` or `k` is 0 or
/// `fracBits` passes 62.
#[wasm_bindgen(unchecked_return_type = "readonly string[]")]
pub fn lex_block_scores(
    tokens: JsValue,
    w: JsValue,
    k: JsValue,
    frac_bits: JsValue,
) -> Out<JsValue> {
    if !Array::is_array(&tokens) {
        return Err(outside(
            "tokens",
            format!("{} is not an array", show(&tokens)),
        ));
    }
    // Read in place into a list of the array's length: a text's tokens are many, and every byte
    // taken here stays with the page.
    let array = tokens.unchecked_ref::<Array>();
    let mut tokens: Vec<Option<usize>> = Vec::with_capacity(array.length() as usize);
    for i in 0..array.length() {
        let t = array.get(i);
        tokens.push(given(&t).map(count).transpose()?);
    }
    let scores =
        lex::block_scores(&tokens, count(&w)?, count(&k)?, count(&frac_bits)?).map_err(refused)?;
    Ok(frozen(scores.iter().map(|x| s(&x.to_string()))))
}

/// TextTiling's depth stage (LEX-TEXTTILING-DEPTH, Hearst 1997 §5.3–5.5) on any exact gap scores
/// (whole numbers, `BigInt`s or exact texts): the scores smoothed `rounds` times over `width`
/// (even) gaps, each gap's depth, and the gaps at a valley's floor (no neighbour below them) whose
/// positive depth exceeds the mean less the standard deviation (`cutoff` `"liberal"`), less half
/// of it (`"conservative"`) or a fixed exact depth (a whole number, a `BigInt` or an exact text,
/// for scores still arriving), taken deepest first, each at least `minApart` gaps from those
/// taken. Every step is exact. Refused with `OutsideDomain` when `width` is odd, `minApart` is 0
/// or `cutoff` is none of these, and with `Overflow` past 128 bits.
#[wasm_bindgen]
pub fn lex_tile(
    scores: JsValue,
    width: JsValue,
    rounds: JsValue,
    cutoff: JsValue,
    min_apart: JsValue,
) -> Out<JsTiling> {
    let cutoff = match cutoff.as_string().as_deref() {
        Some("liberal") => lex::Cutoff::Liberal,
        Some("conservative") => lex::Cutoff::Conservative,
        Some(text) => lex::Cutoff::Above(text.parse().map_err(|e| match e {
            fastwsp::Error::GrammarError { .. } => outside(
                "text tiling",
                format!("the cutoff `{text}` is `liberal`, `conservative` or an exact depth"),
            ),
            other => refused(other),
        })?),
        None => lex::Cutoff::Above(exact(&cutoff)?),
    };
    lex::tile(
        &exacts(&scores)?,
        count(&width)?,
        count(&rounds)?,
        cutoff,
        count(&min_apart)?,
    )
    .map(JsTiling)
    .map_err(refused)
}

/// What BM25 reads of a collection (RANK-BM25), a fold: `add(document)` counts a document given
/// as its term indices, `merge(other)` adds another collection's documents; `documents`, `length`
/// and `containing(term)` are `N`, the summed length `L` and `n`. `bm25(query, document, k1, b,
/// fracBits)` is the score of a document for a query, both term indices, at `2^fracBits`, as
/// decimal text: equation 3.15 of Robertson & Zaragoza (2009) with the weight's logarithm in base
/// 2, each term's weight floored, so it lies within 3 units a query term below the real score.
/// `k1` and `b` are exact values: whole numbers, `BigInt`s or exact texts.
#[wasm_bindgen(js_name = Collection)]
pub struct JsCollection(rank::Collection);

#[wasm_bindgen(js_class = Collection)]
impl JsCollection {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> JsCollection {
        JsCollection(rank::Collection::new())
    }

    /// Adds a document, given as its term indices.
    pub fn add(&mut self, document: JsValue) -> Out<()> {
        self.0
            .add(&indices(&document, "a document")?)
            .map_err(refused)
    }

    /// Adds every document of `other`.
    pub fn merge(&mut self, other: &JsCollection) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// The number of documents, `N`: a number, or a `BigInt` past 2⁵³ − 1.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn documents(&self) -> JsValue {
        tally(self.0.documents())
    }

    /// The documents' summed length, `L`: a number, or a `BigInt` past 2⁵³ − 1.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn length(&self) -> JsValue {
        tally(self.0.length())
    }

    /// The number of distinct terms: a number, or a `BigInt` past 2⁵³ − 1.
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn terms(&self) -> JsValue {
        tally(self.0.terms() as u64)
    }

    /// The number of documents that contain `term`, `n`: a number, or a `BigInt` past 2⁵³ − 1.
    #[wasm_bindgen(unchecked_return_type = "number | bigint")]
    pub fn containing(&self, term: JsValue) -> Out<JsValue> {
        Ok(tally(self.0.containing(count(&term)?)))
    }

    /// The BM25 score of `document` for `query`, at `2^fracBits`, as decimal text.
    pub fn bm25(
        &self,
        query: JsValue,
        document: JsValue,
        k1: JsValue,
        b: JsValue,
        frac_bits: JsValue,
    ) -> Out<String> {
        self.0
            .bm25(
                &indices(&query, "a query")?,
                &indices(&document, "a document")?,
                exact(&k1)?,
                exact(&b)?,
                count(&frac_bits)?,
            )
            .map(|s| s.to_string())
            .map_err(refused)
    }

    /// The `documents` ranked for `query` by their BM25 scores at `2^fracBits`: the `top` of
    /// highest score (all where `top` is not given), each a frozen `[index, score]`, the score
    /// as decimal text, the highest first and, among equal scores, the lowest index first.
    pub fn rank(
        &self,
        query: JsValue,
        documents: JsValue,
        k1: JsValue,
        b: JsValue,
        frac_bits: JsValue,
        top: JsValue,
    ) -> Out<JsValue> {
        if !Array::is_array(&documents) {
            return Err(outside(
                "documents",
                format!("{} is not an array", show(&documents)),
            ));
        }
        let query = indices(&query, "a query")?;
        let (k1, b, frac_bits) = (exact(&k1)?, exact(&b)?, count(&frac_bits)?);
        let top = given(&top).map(count).transpose()?.unwrap_or(usize::MAX);
        // Each document crosses as it is scored, so the module never holds them all at once; the
        // first that cannot be read ends the ranking with its refusal.
        let array = documents.unchecked_ref::<Array>();
        let mut unread = None;
        let each = (0..array.length()).map_while(|i| {
            indices(&array.get(i), "a document")
                .map_err(|e| unread = Some(e))
                .ok()
        });
        let ranked = self.0.rank(&query, each, k1, b, frac_bits, top);
        if let Some(e) = unread {
            return Err(e);
        }
        let ranked = ranked.map_err(refused)?;
        Ok(frozen(
            ranked
                .iter()
                .map(|(i, score)| frozen([n(*i), s(&score.to_string())])),
        ))
    }

    /// Whether `other` holds the same counts.
    pub fn equals(&self, other: &JsCollection) -> bool {
        self.0 == other.0
    }
}

/// Personalised PageRank's top `k` (RANK-PAGERANK): `groups`, the top `k` in order as groups,
/// every member of a group proved above every member of the groups after it; `decided`, true when
/// every group is one node; `radius`, proved around every estimate; `estimate(v)` and
/// `estimates`, a `Float64Array`, the iteration's doubles; `steps`, the steps it took.
#[wasm_bindgen(js_name = PageRank)]
pub struct JsPageRank(rank::PageRank);

#[wasm_bindgen(js_class = PageRank)]
impl JsPageRank {
    #[wasm_bindgen(getter, unchecked_return_type = "readonly (readonly number[])[]")]
    pub fn groups(&self) -> JsValue {
        groups_out(self.0.groups())
    }

    #[wasm_bindgen(getter)]
    pub fn decided(&self) -> bool {
        self.0.decided()
    }

    #[wasm_bindgen(getter)]
    pub fn radius(&self) -> f64 {
        self.0.radius()
    }

    pub fn estimate(&self, v: JsValue) -> Out<f64> {
        Ok(self.0.estimate(count(&v)?))
    }

    #[wasm_bindgen(getter)]
    pub fn estimates(&self) -> js_sys::Float64Array {
        js_sys::Float64Array::from(self.0.estimates())
    }

    #[wasm_bindgen(getter)]
    pub fn steps(&self) -> u32 {
        self.0.steps()
    }

    pub fn equals(&self, other: &JsPageRank) -> bool {
        self.0 == other.0
    }
}

/// The personalised PageRank of `restart` over `rows`, `x = d·x·P + (1 − d)·v`, its top `k`
/// proved in order or given as groups (RANK-PAGERANK): `restart` is `v`, an array of `[node,
/// weight]` pairs of exact non-negative weights summing to 1; `d` exact, in `(0, 1)`; at most
/// `maxSteps` steps.
#[wasm_bindgen]
pub fn rank_pagerank(
    rows: &JsRows,
    restart: JsValue,
    d: JsValue,
    k: JsValue,
    max_steps: JsValue,
) -> Out<JsPageRank> {
    rank::pagerank(
        &rows.0,
        &distribution_of(&restart, "a restart")?,
        &exact(&d)?,
        count(&k)?,
        count(&max_steps)?,
    )
    .map(JsPageRank)
    .map_err(refused)
}

/// The share of the first `k` places of a ranking that hold a relevant document, a gain above 0
/// (RANK-PRECISION-AT-K), as an exact text; places past the ranking hold none. `gains` one whole
/// number a document, in rank order: a `Uint32Array`, a `BigUint64Array` or an array.
#[wasm_bindgen]
pub fn rank_precision_at_k(gains: JsValue, k: JsValue) -> Out<String> {
    rank::precision_at_k(&weights_of(&gains)?, count(&k)?)
        .map(|p| p.to_string())
        .map_err(refused)
}

/// A ranking's average precision (RANK-AVERAGE-PRECISION): `exact`, its exact text, or `null`
/// where its sum passes 128 bits; `bounds`, an `Interval` that always holds it;
/// `relevantRetrieved`, the documents of a gain above 0; `over`, the denominator, the recall base
/// or else the relevant retrieved, a number, or a `BigInt` past 2⁵³ − 1.
#[wasm_bindgen(js_name = AveragePrecision)]
pub struct JsAveragePrecision(rank::AveragePrecision);

#[wasm_bindgen(js_class = AveragePrecision)]
impl JsAveragePrecision {
    #[wasm_bindgen(getter, unchecked_return_type = "string | null")]
    pub fn exact(&self) -> JsValue {
        optional_exact(&self.0.exact())
    }

    #[wasm_bindgen(getter)]
    pub fn bounds(&self) -> JsInterval {
        JsInterval(self.0.bounds())
    }

    #[wasm_bindgen(getter = relevantRetrieved, unchecked_return_type = "number | bigint")]
    pub fn relevant_retrieved(&self) -> JsValue {
        tally(self.0.relevant_retrieved())
    }

    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn over(&self) -> JsValue {
        tally(self.0.over())
    }

    pub fn equals(&self, other: &JsAveragePrecision) -> bool {
        self.0 == other.0
    }
}

/// The precision after each relevant document of a ranking, summed and divided by `recallBase`,
/// the topic's relevant documents, or when it is absent by the relevant retrieved.
#[wasm_bindgen]
pub fn rank_average_precision(gains: JsValue, recall_base: JsValue) -> Out<JsAveragePrecision> {
    let recall_base = given(&recall_base).map(count::<u64>).transpose()?;
    rank::average_precision(&weights_of(&gains)?, recall_base)
        .map(JsAveragePrecision)
        .map_err(refused)
}

/// The cumulated gain at every rank (RANK-DCG), a `BigUint64Array`.
#[wasm_bindgen]
pub fn rank_cumulated_gain(gains: JsValue) -> Out<js_sys::BigUint64Array> {
    rank::cumulated_gain(&weights_of(&gains)?)
        .map(|c| js_sys::BigUint64Array::from(&c[..]))
        .map_err(refused)
}

/// Intervals of doubles as `{lo, hi}`, two `Float64Array`s of one length: 16 bytes a value, and
/// nothing to free. Each end is copied out before the other is gathered, so the module holds one
/// end's doubles at a time beside the intervals.
fn ends_out(v: &[num::Interval]) -> Out<JsValue> {
    let o = Object::new();
    for (name, end) in [
        ("lo", num::Interval::lo as fn(&num::Interval) -> f64),
        ("hi", num::Interval::hi),
    ] {
        let ends: Vec<f64> = v.iter().map(end).collect();
        Reflect::set(&o, &s(name), &js_sys::Float64Array::from(&ends[..]))?;
    }
    Ok(Object::freeze(&o).into())
}

/// The discounted cumulated gain at every rank (RANK-DCG), each held between `lo[i]` and `hi[i]`:
/// ranks below `base` undiscounted, a gain at rank `i ≥ base` divided by `log_base(i)`.
#[wasm_bindgen(unchecked_return_type = "Readonly<{ lo: Float64Array; hi: Float64Array }>")]
pub fn rank_discounted_cumulated_gain(gains: JsValue, base: JsValue) -> Out<JsValue> {
    let dcg =
        rank::discounted_cumulated_gain(&weights_of(&gains)?, count(&base)?).map_err(refused)?;
    ends_out(&dcg)
}

/// The cumulated gain over the ideal's at every rank (RANK-NDCG), exact texts: the ideal is
/// `recallBase`'s gains, highest first, then zeros.
#[wasm_bindgen(unchecked_return_type = "string[]")]
pub fn rank_normalized_cumulated_gain(gains: JsValue, recall_base: JsValue) -> Out<JsValue> {
    rank::normalized_cumulated_gain(&weights_of(&gains)?, &weights_of(&recall_base)?)
        .map(|n| exacts_out(&n))
        .map_err(refused)
}

/// The discounted cumulated gain over the ideal's at every rank (RANK-NDCG), each held between
/// `lo[i]` and `hi[i]`.
#[wasm_bindgen(unchecked_return_type = "Readonly<{ lo: Float64Array; hi: Float64Array }>")]
pub fn rank_normalized_discounted_cumulated_gain(
    gains: JsValue,
    recall_base: JsValue,
    base: JsValue,
) -> Out<JsValue> {
    let n = rank::normalized_discounted_cumulated_gain(
        &weights_of(&gains)?,
        &weights_of(&recall_base)?,
        count(&base)?,
    )
    .map_err(refused)?;
    ends_out(&n)
}

/// TextTiling's boundaries from gap scores: `smoothed` and `depths` (exact texts, one a gap) and
/// `boundaries` (the gaps that are boundaries, in increasing order).
#[wasm_bindgen(js_name = Tiling)]
pub struct JsTiling(lex::Tiling);

#[wasm_bindgen(js_class = Tiling)]
impl JsTiling {
    /// The scores after smoothing.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly string[]")]
    pub fn smoothed(&self) -> JsValue {
        frozen(self.0.smoothed.iter().map(exact_out))
    }

    /// Each gap's depth.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly string[]")]
    pub fn depths(&self) -> JsValue {
        frozen(self.0.depths.iter().map(exact_out))
    }

    /// The gaps that are boundaries, in increasing order.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[]")]
    pub fn boundaries(&self) -> JsValue {
        frozen(self.0.boundaries.iter().map(|b| n(*b)))
    }
}

// ground.vec

/// Floats given as a `Float64Array` or a `Float32Array` (each value widened exactly), copied once
/// into the module's memory, or as an array of numbers.
fn floats_of(v: &JsValue) -> Out<Vec<f64>> {
    if let Some(t) = v.dyn_ref::<js_sys::Float64Array>() {
        return Ok(t.to_vec());
    }
    if let Some(t) = v.dyn_ref::<js_sys::Float32Array>() {
        return Ok(t.to_vec().into_iter().map(f64::from).collect());
    }
    list(v, "int8 vectors")?
        .iter()
        .map(|x| {
            x.as_f64()
                .ok_or_else(|| outside("int8 vectors", format!("{} is not a number", show(x))))
        })
        .collect()
}

/// Vectors of one dimension as int8 codes, each with one dyadic scale (VEC-INT8): the scale of a
/// vector is `m·2^e`, `m` a 24-bit whole number, the least with `127·m·2^e` at least the vector's
/// largest magnitude, and each value is coded as itself over the scale, rounded to nearest, ties
/// to even. `Int8Vectors.fromF64(dim, values)` reads floats exactly, as a `Float64Array`, a
/// `Float32Array` or an array of numbers; `Int8Vectors.fromI64(dim, values)` reads whole numbers
/// exactly, as a `BigInt64Array` or an array of safe integers or `BigInt`s. `codes()` copies the
/// codes out as an `Int8Array`. `bytes()`, `digest()` and `Int8Vectors.read(data)` write it, name
/// it and read it back.
#[wasm_bindgen(js_name = Int8Vectors)]
pub struct JsInt8Vectors(vec::Int8Vectors);

#[wasm_bindgen(js_class = Int8Vectors)]
impl JsInt8Vectors {
    /// The vectors `values` holds, `dim` floats each, row-major, each read exactly. Refused with
    /// `OutsideDomain`: `dim` 0, a number of values that is not a multiple of `dim`, and a value
    /// that is not finite.
    #[wasm_bindgen(js_name = fromF64)]
    pub fn from_f64(dim: JsValue, values: JsValue) -> Out<JsInt8Vectors> {
        vec::Int8Vectors::from_f64(count(&dim)?, &floats_of(&values)?)
            .map(JsInt8Vectors)
            .map_err(refused)
    }

    /// The vectors `values` holds, `dim` whole numbers each, row-major, read exactly: counts, as
    /// the hashing trick and a vocabulary give them. Refused with `OutsideDomain` as `fromF64` is,
    /// and with `Overflow` for a number outside a 64-bit integer.
    #[wasm_bindgen(js_name = fromI64)]
    pub fn from_i64(dim: JsValue, values: JsValue) -> Out<JsInt8Vectors> {
        let typed = values
            .dyn_ref::<js_sys::BigInt64Array>()
            .map(js_sys::BigInt64Array::to_vec);
        let values: Vec<i64> = match typed {
            Some(copied) => copied,
            None => list(&values, "int8 vectors")?
                .iter()
                .map(|x| i64::try_from(signed(x)?).map_err(|_| overflow("int8 vectors")))
                .collect::<Out<_>>()?,
        };
        vec::Int8Vectors::from_i64(count(&dim)?, &values)
            .map(JsInt8Vectors)
            .map_err(refused)
    }

    /// The vectors `rows` holds sparsely, one array a vector of `[index, value]` pairs, the
    /// indices increasing and below `dim` and every value not listed 0: the hashing trick's
    /// counts as `hashedCounts` gives them. They are the vectors `fromI64` gives for the same
    /// values written out, and only the pairs cross into the module. Refused with
    /// `OutsideDomain`: `dim` 0, a pair that is not two numbers, an index that is negative, at or
    /// past `dim`, or not past the one before it in its row; and with `Overflow` for a value
    /// outside a 64-bit integer or codes past what memory can hold.
    #[wasm_bindgen(js_name = fromSparse)]
    pub fn from_sparse(dim: JsValue, rows: JsValue) -> Out<JsInt8Vectors> {
        const WHAT: &str = "int8 vectors";
        let dim: usize = count(&dim)?;
        let rows = list(&rows, WHAT)?
            .iter()
            .enumerate()
            .map(|(r, row)| {
                list(row, WHAT)?
                    .iter()
                    .map(|pair| {
                        let items = list(pair, WHAT)?;
                        let [i, v] = &items[..] else {
                            return Err(outside(
                                WHAT,
                                format!("row {r}: {} is not an [index, value] pair", show(pair)),
                            ));
                        };
                        let i = signed(i)?;
                        let index = u64::try_from(i).map_err(|_| {
                            outside(
                                WHAT,
                                format!("row {r}: index {i} is not below the dimension {dim}"),
                            )
                        })?;
                        let value = i64::try_from(signed(v)?).map_err(|_| overflow(WHAT))?;
                        Ok((index, value))
                    })
                    .collect::<Out<Vec<_>>>()
            })
            .collect::<Out<Vec<_>>>()?;
        vec::Int8Vectors::from_sparse(dim, &rows)
            .map(JsInt8Vectors)
            .map_err(refused)
    }

    /// The dimension of every vector.
    #[wasm_bindgen(getter)]
    pub fn dim(&self) -> usize {
        self.0.dim()
    }

    /// The number of vectors.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.len()
    }

    /// Every code, `length · dim` of them, row-major, copied out as an `Int8Array`.
    pub fn codes(&self) -> js_sys::Int8Array {
        js_sys::Int8Array::from(self.0.codes())
    }

    /// The codes of vector `i`, an `Int8Array`. Refused with `OutsideDomain` when there is no
    /// vector `i`.
    pub fn row(&self, i: JsValue) -> Out<js_sys::Int8Array> {
        self.0
            .row(count(&i)?)
            .map(js_sys::Int8Array::from)
            .map_err(refused)
    }

    /// The scale of vector `i` as `[m, e]`, for `m·2^e`; `[0, 0]` for a vector of zeros.
    pub fn scale(&self, i: JsValue) -> Out<JsValue> {
        let (m, e) = self.0.scale(count(&i)?).map_err(refused)?;
        Ok(frozen([JsValue::from(m), JsValue::from(e)]))
    }

    /// The dot product of the codes of vector `i` and of `other`'s vector `j`, exact, a `BigInt`.
    /// Refused with `OutsideDomain`: dimensions that differ, and a vector that is not there.
    #[wasm_bindgen(js_name = codeDot)]
    pub fn code_dot(&self, i: JsValue, other: &JsInt8Vectors, j: JsValue) -> Out<i64> {
        self.0
            .code_dot(count(&i)?, &other.0, count(&j)?)
            .map_err(refused)
    }

    /// The cosine of the codes of vector `i` and of `other`'s vector `j` in fixed point with
    /// `fracBits` binary places, as decimal text: exactly `cosFixed` of their dot product and
    /// squared norms (the scales cancel). Refused as `codeDot` is, and for a vector of zeros.
    pub fn cosine(
        &self,
        i: JsValue,
        other: &JsInt8Vectors,
        j: JsValue,
        frac_bits: JsValue,
    ) -> Out<String> {
        self.0
            .cosine(count(&i)?, &other.0, count(&j)?, count(&frac_bits)?)
            .map(|c| c.to_string())
            .map_err(refused)
    }

    /// The cosine of vector `i`'s codes with each of `other`'s vectors, in order, each as
    /// `cosine` gives it, its decimal text, and `null` for a vector of zeros in `other`. Refused
    /// with `OutsideDomain`: dimensions that differ, no vector `i`, a vector `i` of zeros, and
    /// `fracBits` past 62.
    pub fn cosines(&self, i: JsValue, other: &JsInt8Vectors, frac_bits: JsValue) -> Out<JsValue> {
        let all = self
            .0
            .cosines(count(&i)?, &other.0, count(&frac_bits)?)
            .map_err(refused)?;
        Ok(frozen(all.iter().map(|c| match c {
            Some(c) => s(&c.to_string()),
            None => JsValue::NULL,
        })))
    }

    /// The dot product of the values the codes stand for, `s_i·s_j·(q_i · q_j)`, as exact text.
    /// Refused as `codeDot` is, and with `Overflow` when it is not a ratio of two 128-bit
    /// integers.
    pub fn similarity(&self, i: JsValue, other: &JsInt8Vectors, j: JsValue) -> Out<JsValue> {
        self.0
            .similarity(count(&i)?, &other.0, count(&j)?)
            .map(|r| exact_out(&r))
            .map_err(refused)
    }

    /// How far the similarity may lie from the dot product of the vectors that were read,
    /// `s_i·s_j·(2‖q_i‖₁ + 2‖q_j‖₁ + dim)/4`, as exact text. Refused as `similarity` is.
    pub fn bound(&self, i: JsValue, other: &JsInt8Vectors, j: JsValue) -> Out<JsValue> {
        self.0
            .bound(count(&i)?, &other.0, count(&j)?)
            .map(|r| exact_out(&r))
            .map_err(refused)
    }

    /// The bytes: a line `int8 <length> <dim>`, padded with spaces to a multiple of 8 bytes, then
    /// each scale (`m` a `u32`, `e` an `i32`, little-endian), then the codes, a byte each.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The vectors whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write, a vector out of its canonical form among them.
    pub fn read(data: &[u8]) -> Out<JsInt8Vectors> {
        vec::Int8Vectors::read(data)
            .map(JsInt8Vectors)
            .map_err(refused)
    }
}

// ground.lp

/// A linear program's rows, each `[a, beta]` for `a · x ≤ beta`: one exact coefficient a
/// variable, and an exact right side.
fn lp_rows(v: &JsValue) -> Out<Vec<lp::Row>> {
    list(v, "a linear program's rows")?
        .iter()
        .map(|r| match list(r, "a row")?.as_slice() {
            [a, b] => Ok((exacts(a)?, exact(b)?)),
            _ => Err(outside(
                "a row",
                format!("{} is not [coefficients, right side]", show(r)),
            )),
        })
        .collect()
}

/// The exact answer to `max g · x` subject to rows `a_r · x ≤ beta_r`, `x` free (LP-SIMPLEX:
/// the simplex method on the dual, Bland's rule, every step exact), with its certificate:
/// `["optimal", value, x, u]`, `x` meeting every row and `u ≥ 0` with `Σ u_r a_r = g` and
/// `g · x = Σ u_r beta_r = value`; `["unbounded", x, ray]`, `x` meeting every row,
/// `a_r · ray ≤ 0` for each row and `g · ray > 0`; or `["infeasible", y]`, `y ≥ 0` with
/// `Σ y_r a_r = 0` and `Σ y_r beta_r < 0`. Every number is exact text. A row whose width is not
/// `g`'s is refused with `OutsideDomain`, and a number past 128 bits with `Overflow`.
#[wasm_bindgen]
pub fn lp_maximize(rows: JsValue, g: JsValue) -> Out<JsValue> {
    Ok(
        match lp::maximize(&lp_rows(&rows)?, &exacts(&g)?).map_err(refused)? {
            lp::Solution::Optimal { value, x, u } => tuple(&[
                s("optimal"),
                exact_out(&value),
                exacts_out(&x),
                exacts_out(&u),
            ]),
            lp::Solution::Unbounded { x, ray } => {
                tuple(&[s("unbounded"), exacts_out(&x), exacts_out(&ray)])
            }
            lp::Solution::Infeasible { y } => tuple(&[s("infeasible"), exacts_out(&y)]),
            other => {
                return Err(outside(
                    "a linear program",
                    format!("this release does not know the answer {other:?}"),
                ))
            }
        },
    )
}

/// An answer of `lp_maximize` read back from its array; what does not read is a reason, not an
/// exception.
fn lp_solution_in(v: &JsValue) -> Result<lp::Solution, String> {
    if !Array::is_array(v) {
        return Err("the answer is not an array".into());
    }
    let parts: Vec<JsValue> = v.unchecked_ref::<Array>().iter().collect();
    let tag = parts
        .first()
        .ok_or("the answer is empty")?
        .as_string()
        .ok_or("the answer's tag is not text")?;
    let want = |n: usize| {
        if parts.len() == n {
            Ok(())
        } else {
            Err(format!(
                "an {tag} answer has {} parts, not {n}",
                parts.len()
            ))
        }
    };
    let exacts_at = |i: usize, what: &str| {
        exacts(&parts[i])
            .map_err(|_| format!("the {what} of an {tag} answer is not a list of exact numbers"))
    };
    match tag.as_str() {
        "optimal" => {
            want(4)?;
            let value = exact(&parts[1])
                .map_err(|_| "the value of an optimal answer is not an exact number")?;
            Ok(lp::Solution::Optimal {
                value,
                x: exacts_at(2, "point")?,
                u: exacts_at(3, "multipliers")?,
            })
        }
        "unbounded" => {
            want(3)?;
            Ok(lp::Solution::Unbounded {
                x: exacts_at(1, "point")?,
                ray: exacts_at(2, "ray")?,
            })
        }
        "infeasible" => {
            want(2)?;
            Ok(lp::Solution::Infeasible {
                y: exacts_at(1, "multipliers")?,
            })
        }
        other => Err(format!("an answer tagged {other:?}")),
    }
}

/// The reasons an answer of `maximize` does not hold for `max g · x` subject to `rows`, checked
/// exactly against the rows alone; empty when it holds. An answer that does not read, or a vector
/// of the wrong length, is a reason. Refused as `maximize` refuses the program.
#[wasm_bindgen]
pub fn lp_verify(rows: JsValue, g: JsValue, solution: JsValue) -> Out<Vec<String>> {
    let (rows, g) = (lp_rows(&rows)?, exacts(&g)?);
    let solution = match lp_solution_in(&solution) {
        Ok(s) => s,
        Err(reason) => return Ok(vec![format!("the answer does not read: {reason}")]),
    };
    lp::verify(&rows, &g, &solution).map_err(refused)
}

// ground.bits

/// A set of members below `n`, held as bitsets and counted exactly (BITS-SET): `new Bits(n,
/// members)`, the members a `Uint32Array` or an array of counts (none when left out);
/// `Bits.full(n)`; `Bits.fromWords(n, words)`, a `BigUint64Array` or an array of whole numbers,
/// member `m` the bit `m mod 64` of word `⌊m/64⌋`. `intersection`, `union` and `difference`
/// give new sets; `intersectWith`, `unionWith` and `differenceWith` change this one in place,
/// allocating nothing; `intersectionCount(other)` counts the members in both without building the
/// set; `members` is a `Uint32Array`, `words` a `BigUint64Array`. Sets of different `n` are
/// refused.
#[wasm_bindgen(js_name = Bits)]
pub struct JsBits(bits::Bits);

#[wasm_bindgen(js_class = Bits)]
impl JsBits {
    #[wasm_bindgen(constructor)]
    pub fn new(
        n: JsValue,
        #[wasm_bindgen(
            unchecked_param_type = "Uint32Array | readonly (number | bigint)[] | undefined"
        )]
        members: JsValue,
    ) -> Out<JsBits> {
        let members = if members.is_undefined() {
            Vec::new()
        } else {
            nodes_of(&members, "the members")?
        };
        bits::Bits::from_members(count(&n)?, &members)
            .map(JsBits)
            .map_err(refused)
    }

    /// Every member below `n`.
    pub fn full(n: JsValue) -> Out<JsBits> {
        bits::Bits::full(count(&n)?).map(JsBits).map_err(refused)
    }

    /// The set read from its words.
    #[wasm_bindgen(js_name = fromWords)]
    pub fn from_words(n: JsValue, words: JsValue) -> Out<JsBits> {
        bits::Bits::from_words(count(&n)?, &weights_of(&words)?)
            .map(JsBits)
            .map_err(refused)
    }

    /// `n`: every member is below it.
    #[wasm_bindgen(getter)]
    pub fn capacity(&self) -> usize {
        self.0.capacity()
    }

    /// Adds member `m`: true when it was not in the set.
    pub fn insert(&mut self, m: JsValue) -> Out<bool> {
        self.0.insert(count(&m)?).map_err(refused)
    }

    /// Takes member `m` out: true when it was in the set.
    pub fn remove(&mut self, m: JsValue) -> Out<bool> {
        Ok(self.0.remove(count(&m)?))
    }

    /// True when `m` is in the set.
    pub fn contains(&self, m: JsValue) -> Out<bool> {
        Ok(self.0.contains(count(&m)?))
    }

    /// The number of members.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.0.count()
    }

    /// True when the set has no member.
    #[wasm_bindgen(getter = isEmpty)]
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// The members in both, a new set.
    pub fn intersection(&self, other: &JsBits) -> Out<JsBits> {
        self.0.intersection(&other.0).map(JsBits).map_err(refused)
    }

    /// The members in either, a new set.
    pub fn union(&self, other: &JsBits) -> Out<JsBits> {
        self.0.union(&other.0).map(JsBits).map_err(refused)
    }

    /// The members in this set and not in `other`, a new set.
    pub fn difference(&self, other: &JsBits) -> Out<JsBits> {
        self.0.difference(&other.0).map(JsBits).map_err(refused)
    }

    /// Keeps only the members also in `other`, in place.
    #[wasm_bindgen(js_name = intersectWith)]
    pub fn intersect_with(&mut self, other: &JsBits) -> Out<()> {
        self.0.intersect_with(&other.0).map_err(refused)
    }

    /// Adds the members of `other`, in place.
    #[wasm_bindgen(js_name = unionWith)]
    pub fn union_with(&mut self, other: &JsBits) -> Out<()> {
        self.0.union_with(&other.0).map_err(refused)
    }

    /// Takes out the members of `other`, in place.
    #[wasm_bindgen(js_name = differenceWith)]
    pub fn difference_with(&mut self, other: &JsBits) -> Out<()> {
        self.0.difference_with(&other.0).map_err(refused)
    }

    /// The number of members in both, counted without building the set.
    #[wasm_bindgen(js_name = intersectionCount)]
    pub fn intersection_count(&self, other: &JsBits) -> Out<usize> {
        self.0.intersection_count(&other.0).map_err(refused)
    }

    /// The members, in increasing order.
    #[wasm_bindgen(getter)]
    pub fn members(&self) -> js_sys::Uint32Array {
        let members: Vec<u32> = self.0.members().map(|m| m as u32).collect();
        js_sys::Uint32Array::from(&members[..])
    }

    /// The words, member `m` the bit `m mod 64` of word `⌊m/64⌋`.
    #[wasm_bindgen(getter)]
    pub fn words(&self) -> js_sys::BigUint64Array {
        js_sys::BigUint64Array::from(self.0.words())
    }

    /// The bytes the set holds.
    #[wasm_bindgen(getter)]
    pub fn bytes(&self) -> usize {
        self.0.bytes()
    }

    /// A copy of the set.
    pub fn copy(&self) -> JsBits {
        JsBits(self.0.clone())
    }

    pub fn equals(&self, other: &JsBits) -> bool {
        self.0 == other.0
    }
}

// ground.graph

/// Node indices given as a `Uint32Array`, copied once into the module's memory, or as an array of
/// counts.
fn nodes_of(v: &JsValue, what: &'static str) -> Out<Vec<usize>> {
    if let Some(t) = v.dyn_ref::<js_sys::Uint32Array>() {
        return Ok(t.to_vec().into_iter().map(|x| x as usize).collect());
    }
    indices(v, what)
}

/// Whole weights given as a `Uint32Array` or a `BigUint64Array`, copied once into the module's
/// memory, or as an array of safe integers or `BigInt`s.
fn weights_of(v: &JsValue) -> Out<Vec<u64>> {
    if let Some(t) = v.dyn_ref::<js_sys::Uint32Array>() {
        return Ok(t.to_vec().into_iter().map(u64::from).collect());
    }
    if let Some(t) = v.dyn_ref::<js_sys::BigUint64Array>() {
        return Ok(t.to_vec());
    }
    list(v, "weights")?.iter().map(count).collect()
}

/// Edges given as three arrays of one length, each edge `(from[i], to[i], weight[i])`.
fn edges_of<W>(from: &JsValue, to: &JsValue, weights: Vec<W>) -> Out<Vec<(usize, usize, W)>> {
    let (from, to) = (
        nodes_of(from, "the edges' sources")?,
        nodes_of(to, "the edges' targets")?,
    );
    if from.len() != to.len() || from.len() != weights.len() {
        return Err(outside(
            "graph rows",
            format!(
                "{} sources, {} targets and {} weights; one each an edge",
                from.len(),
                to.len(),
                weights.len()
            ),
        ));
    }
    Ok(from
        .into_iter()
        .zip(to)
        .zip(weights)
        .map(|((a, b), w)| (a, b, w))
        .collect())
}

/// A distribution over nodes: an array of `[node, weight]` pairs, each weight exact.
fn distribution_of(v: &JsValue, what: &'static str) -> Out<Vec<(usize, Rational)>> {
    list(v, what)?
        .iter()
        .map(|p| {
            let items = list(p, what)?;
            let [node, weight] = items.as_slice() else {
                return Err(outside(what, "a pair is not [node, weight]".into()));
            };
            Ok((count(node)?, exact(weight)?))
        })
        .collect()
}

/// Weighted rows (GRAPH-ROWS): `new Rows(n, from, to, counts)` from three arrays of one length,
/// each edge `(from[i], to[i], counts[i])`, the nodes a `Uint32Array` or an array of counts and the
/// counts a `Uint32Array`, a `BigUint64Array` or an array of whole numbers; `Rows.fromWeights(n,
/// from, to, weights)` from exact non-negative weights, each row scaled by the least common
/// multiple of its denominators. Repeated edges add, a weight of 0 is dropped, an edge from a node
/// to itself is kept. `row(u)` is `[targets, weights]`, a `Uint32Array` and a `BigUint64Array`;
/// `total(u)` decimal text; `share(u, v)` exact text.
#[wasm_bindgen(js_name = Rows)]
pub struct JsRows(graph::Rows);

#[wasm_bindgen(js_class = Rows)]
impl JsRows {
    #[wasm_bindgen(constructor)]
    pub fn new(n: JsValue, from: JsValue, to: JsValue, counts: JsValue) -> Out<JsRows> {
        let edges = edges_of(&from, &to, weights_of(&counts)?)?;
        graph::Rows::from_counts(count(&n)?, &edges)
            .map(JsRows)
            .map_err(refused)
    }

    /// The rows from exact non-negative weights.
    #[wasm_bindgen(js_name = fromWeights)]
    pub fn from_weights(n: JsValue, from: JsValue, to: JsValue, weights: JsValue) -> Out<JsRows> {
        let edges = edges_of(&from, &to, exacts(&weights)?)?;
        graph::Rows::from_weights(count(&n)?, &edges)
            .map(JsRows)
            .map_err(refused)
    }

    /// The number of nodes.
    #[wasm_bindgen(getter)]
    pub fn nodes(&self) -> usize {
        self.0.nodes()
    }

    /// The number of edges, repeated ones counted once.
    #[wasm_bindgen(getter)]
    pub fn edges(&self) -> usize {
        self.0.edges()
    }

    /// Row `u`: `[targets, weights]`, the nodes it points to in increasing order.
    #[wasm_bindgen(unchecked_return_type = "readonly [Uint32Array, BigUint64Array]")]
    pub fn row(&self, u: JsValue) -> Out<JsValue> {
        let (targets, weights) = self.0.row(count(&u)?);
        Ok(frozen([
            js_sys::Uint32Array::from(targets).into(),
            js_sys::BigUint64Array::from(weights).into(),
        ]))
    }

    /// Row `u`'s total weight, as decimal text.
    pub fn total(&self, u: JsValue) -> Out<String> {
        Ok(self.0.total(count(&u)?).to_string())
    }

    /// The share of the edge from `u` to `v` in `u`'s row, as exact text: `"0"` where there is
    /// none.
    pub fn share(&self, u: JsValue, v: JsValue) -> Out<String> {
        self.0
            .share(count(&u)?, count(&v)?)
            .map(|r| r.to_string())
            .map_err(refused)
    }

    /// The bytes the rows hold.
    #[wasm_bindgen(getter)]
    pub fn bytes(&self) -> usize {
        self.0.bytes()
    }

    pub fn equals(&self, other: &JsRows) -> bool {
        self.0 == other.0
    }
}

/// The values of a fixed number of propagation steps (GRAPH-PROPAGATE): `lower(v)` and
/// `upper(v)` as exact texts, the true value between them; `slack`, the one width of every
/// interval; `scaled`, the lower ends in whole units of `2^-62` as a `BigUint64Array`, and
/// `scaledSlack` as decimal text; `top(k)`, the `k` highest as groups.
#[wasm_bindgen(js_name = Propagated)]
pub struct JsPropagated(graph::Propagated);

#[wasm_bindgen(js_class = Propagated)]
impl JsPropagated {
    pub fn lower(&self, v: JsValue) -> Out<String> {
        self.0
            .lower(count(&v)?)
            .map(|r| r.to_string())
            .map_err(refused)
    }

    pub fn upper(&self, v: JsValue) -> Out<String> {
        self.0
            .upper(count(&v)?)
            .map(|r| r.to_string())
            .map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn slack(&self) -> Out<String> {
        self.0.slack().map(|r| r.to_string()).map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn scaled(&self) -> js_sys::BigUint64Array {
        js_sys::BigUint64Array::from(self.0.scaled())
    }

    #[wasm_bindgen(getter = scaledSlack)]
    pub fn scaled_slack(&self) -> String {
        self.0.scaled_slack().to_string()
    }

    /// The `k` highest nodes, in order, as groups.
    #[wasm_bindgen(unchecked_return_type = "readonly (readonly number[])[]")]
    pub fn top(&self, k: JsValue) -> Out<JsValue> {
        Ok(groups_out(&self.0.top(count(&k)?)))
    }

    pub fn equals(&self, other: &JsPropagated) -> bool {
        self.0 == other.0
    }
}

fn groups_out(groups: &[Vec<usize>]) -> JsValue {
    frozen(groups.iter().map(|g| frozen(g.iter().map(|v| n(*v)))))
}

/// `steps` steps of `x = d·x·P + (1 − d)·v` from `x = v` (GRAPH-PROPAGATE), in integers at scale
/// `2^62`, every floor counted: `start` is `v`, an array of `[node, weight]` pairs of exact
/// non-negative weights summing to 1; `d` exact, in `[0, 1]`.
#[wasm_bindgen]
pub fn graph_propagate(
    rows: &JsRows,
    start: JsValue,
    d: JsValue,
    steps: JsValue,
) -> Out<JsPropagated> {
    graph::propagate(
        &rows.0,
        &distribution_of(&start, "a start")?,
        &exact(&d)?,
        count(&steps)?,
    )
    .map(JsPropagated)
    .map_err(refused)
}

// ground.gate

/// One value as the gates read it. A text in the one grammar or a safe integer is exact, so
/// the layers `Network.layers()` gives read back exactly; another number is a double.
fn gate_value(v: &JsValue) -> gate::Value {
    if let Some(t) = v.as_string() {
        return t.parse().map_or(gate::Value::Other, gate::Value::Exact);
    }
    if let Some(b) = v.dyn_ref::<BigInt>() {
        let d = digits(b);
        if let Ok(r) = d.parse() {
            return gate::Value::Exact(r);
        }
        let negative = d.starts_with('-');
        return gate::Value::Float(if negative { -f64::MAX } else { f64::MAX });
    }
    if let Some(x) = v.as_f64() {
        return match safe_integer(x).map(|i| Rational::new(i, 1)) {
            Some(Ok(r)) => gate::Value::Exact(r),
            _ => gate::Value::Float(x),
        };
    }
    gate::Value::Other
}

fn items(v: &JsValue) -> Option<Vec<JsValue>> {
    Array::is_array(v).then(|| v.unchecked_ref::<Array>().iter().collect())
}

fn written(layer: &JsValue) -> Option<gate::Written> {
    let parts = items(layer)?;
    let [w, b, act] = parts.as_slice() else {
        return None;
    };
    let w = items(w)?
        .iter()
        .map(|row| Some(items(row)?.iter().map(gate_value).collect()))
        .collect::<Option<Vec<_>>>()?;
    let b = items(b)?.iter().map(gate_value).collect();
    Some(gate::Written {
        w,
        b,
        act: act.as_string()?,
    })
}

/// Whatever the gates are handed: a `Network`, a text in the one grammar, or layers as plain
/// arrays. Reading it never fails; what does not read is unreadable, and fails the shape gate.
fn candidate(v: &JsValue) -> gate::Candidate {
    if Array::is_array(v) {
        let layers = items(v).and_then(|l| l.iter().map(written).collect::<Option<Vec<_>>>());
        return layers.map_or(gate::Candidate::Unreadable, gate::Candidate::Layers);
    }
    match text_of(v, "a candidate") {
        Ok(t) => gate::Candidate::read(&t),
        Err(_) => gate::Candidate::Unreadable,
    }
}

/// The validity gates a candidate fails, in the order `"shape"`, `"finite"`, `"bound"`, `"size"`;
/// an empty array when it passes them all. The candidate is a `Network`, a text, or plain arrays
/// `[[W, b, activation], ...]`, and whatever it is, the answer is an array, never an error.
#[wasm_bindgen]
pub fn gate_check(
    candidate: JsValue,
    inputs: JsValue,
    outputs: JsValue,
    max_params: JsValue,
) -> Out<Vec<String>> {
    Ok(gate::check(
        &self::candidate(&candidate),
        count(&inputs)?,
        count(&outputs)?,
        wide_count(&max_params, "the size gate's limit")?,
    )
    .into_iter()
    .map(|g| g.name().to_string())
    .collect())
}

/// What a case of the spot check states: a number is the decision, an array the exact outputs.
fn stated(v: &JsValue) -> Out<gate::Stated> {
    if v.as_f64().is_some() || v.is_bigint() {
        return Ok(gate::Stated::Decision(count(v)?));
    }
    Ok(gate::Stated::Outputs(exacts(v)?))
}

/// The spot check: `cases` is an array of `[x, stated]`, where `stated` is the intended decision
/// (a number) or the intended outputs (an array). The answer is the indices of the cases the
/// network gets wrong, empty when it gets them all right.
#[wasm_bindgen]
pub fn gate_spot_check(net: &JsNetwork, cases: JsValue) -> Out<JsValue> {
    let cases = list(&cases, "the cases")?
        .iter()
        .map(|case| {
            let parts = list(case, "a case")?;
            let [x, st] = parts.as_slice() else {
                return Err(outside("a case", "it is not [x, stated]".into()));
            };
            Ok((exacts(x)?, stated(st)?))
        })
        .collect::<Out<Vec<_>>>()?;
    Ok(indices_out(
        &gate::spot_check(&net.0, &cases).map_err(refused)?,
    ))
}

// ground.edit

/// An edit: statements of the one grammar, without an `arch` line. `length` is its number of
/// statements; `String(edit)` its text.
#[wasm_bindgen(js_name = Edit)]
pub struct JsEdit(edit::Edit);

#[wasm_bindgen(js_class = Edit)]
impl JsEdit {
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str) -> Out<JsEdit> {
        edit::Edit::parse(text).map(JsEdit).map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.len()
    }

    pub fn equals(&self, other: &JsEdit) -> bool {
        self.0 == other.0
    }

    #[wasm_bindgen(js_name = toString)]
    pub fn text(&self) -> String {
        self.0.to_string()
    }
}

/// The network after an edit, given as a text or an `Edit`. It applies whole or not at all.
#[wasm_bindgen]
pub fn edit_apply(net: &JsNetwork, edit: JsValue) -> Out<JsNetwork> {
    let t = text_of(&edit, "an edit")?;
    edit::apply(&net.0, edit::Source::Text(&t))
        .map(JsNetwork)
        .map_err(refused)
}

/// The difference from `a` to `b`: one statement for each weight that differs.
#[wasm_bindgen]
pub fn edit_diff(a: &JsNetwork, b: &JsNetwork) -> Out<JsEdit> {
    edit::diff(&a.0, &b.0).map(JsEdit).map_err(refused)
}

/// The edit that removes the direction `d` from the columns of a layer's `W`, exactly.
#[wasm_bindgen]
pub fn edit_project_out(net: &JsNetwork, layer: &str, d: JsValue, columns: JsValue) -> Out<JsEdit> {
    let columns: Vec<usize> = list(&columns, "the columns")?
        .iter()
        .map(count)
        .collect::<Out<_>>()?;
    edit::project_out(&net.0, layer, &exacts(&d)?, &columns)
        .map(JsEdit)
        .map_err(refused)
}

// law.count

/// A `u128` as its decimal text, as the size gate's limit crosses.
fn wide(v: u128) -> JsValue {
    s(&v.to_string())
}

/// A width: a whole number of at least 1.
fn width(v: &JsValue) -> Out<u64> {
    u64::try_from(whole(v, 1, "a width")?).map_err(|_| overflow("a width"))
}

/// The widths given as an array, input first, or those of a network.
fn widths_of(v: &JsValue) -> Out<Vec<u64>> {
    if !Array::is_array(v) {
        let net = network_of(v)?;
        return Ok(net.widths().into_iter().map(|w| w as u64).collect());
    }
    list(v, "the widths")?.iter().map(width).collect()
}

/// The number of weights and biases of a fully connected network with these widths, input
/// first, or of this network, as its decimal text.
#[wasm_bindgen]
pub fn count_params(widths: JsValue) -> Out<JsValue> {
    count::params(&widths_of(&widths)?)
        .map(wide)
        .map_err(refused)
}

/// The number of weights that differ between two networks of one architecture.
#[wasm_bindgen]
pub fn count_edit_size(a: &JsNetwork, b: &JsNetwork) -> Out<usize> {
    count::edit_size(&a.0, &b.0).map_err(refused)
}

/// The share `changed / total`, as exact text.
#[wasm_bindgen]
pub fn count_edit_share(changed: JsValue, total: JsValue) -> Out<JsValue> {
    count::edit_share(
        wide_count(&changed, "a count")?,
        wide_count(&total, "a count")?,
    )
    .map(|r| exact_out(&r))
    .map_err(refused)
}

/// The signature of a network: `[zeros, distinct]`, its share of zero weights as exact text and
/// its number of distinct values.
#[wasm_bindgen]
pub fn count_signature(net: &JsNetwork) -> Out<JsValue> {
    let (zeros, distinct) = count::signature(&net.0).map_err(refused)?;
    Ok(tuple(&[exact_out(&zeros), n(distinct)]))
}

/// The size of a compiled rule list, before compiling, as its decimal text: `layout` is `"weighted"`
/// when none is given, or `"layered"`.
#[wasm_bindgen]
pub fn count_compiled_size(
    d: JsValue,
    steps: JsValue,
    rules: JsValue,
    actions: JsValue,
    #[wasm_bindgen(unchecked_param_type = "\"weighted\" | \"layered\" | undefined | null")] layout: Option<String>,
) -> Out<JsValue> {
    let layout = choice::<count::Layout>(layout)?;
    count::compiled_size(
        width(&d)?,
        width(&steps)?,
        width(&rules)?,
        width(&actions)?,
        layout,
    )
    .map(wide)
    .map_err(refused)
}

/// How far rounding a unit's weights to `decimals` places can move it, at input `x`:
/// δ(‖x‖₁ + 1) with δ = 1/(2·10^decimals), as exact text.
#[wasm_bindgen]
pub fn count_rounding_shift(x: JsValue, decimals: JsValue) -> Out<JsValue> {
    count::rounding_shift(&exacts(&x)?, count(&decimals)?)
        .map(|r| exact_out(&r))
        .map_err(refused)
}

// law.sym

/// Indices given as an array of whole numbers of at least 0, read in place into a list of the
/// array's length.
fn indices(v: &JsValue, what: &'static str) -> Out<Vec<usize>> {
    if !Array::is_array(v) {
        return Err(outside(what, format!("{} is not an array", show(v))));
    }
    let array = v.unchecked_ref::<Array>();
    let mut out = Vec::with_capacity(array.length() as usize);
    for i in 0..array.length() {
        out.push(count(&array.get(i))?);
    }
    Ok(out)
}

/// A copy drawn from the network's symmetries, from the stream `sym.copy` of `seed`: each hidden
/// layer's units permuted, then each moved by a scale or a sign its activation admits. Other
/// weights, the same function.
#[wasm_bindgen]
pub fn sym_symmetric_copy(net: &JsNetwork, seed: JsValue) -> Out<JsNetwork> {
    sym::symmetric_copy(&net.0, seed::Seed(count(&seed)?))
        .map(JsNetwork)
        .map_err(refused)
}

/// Reorders the units of a hidden layer: new unit r is old unit `order[r]`.
#[wasm_bindgen]
pub fn sym_permute(net: &JsNetwork, layer: &str, order: JsValue) -> Out<JsNetwork> {
    sym::permute(&net.0, layer, &indices(&order, "the order")?)
        .map(JsNetwork)
        .map_err(refused)
}

/// Scales one unit in by `c` and out by `1/c`; refused where it is no symmetry.
#[wasm_bindgen]
pub fn sym_rescale(net: &JsNetwork, layer: &str, unit: JsValue, c: JsValue) -> Out<JsNetwork> {
    sym::rescale(&net.0, layer, count(&unit)?, &exact(&c)?)
        .map(JsNetwork)
        .map_err(refused)
}

/// Negates one unit in and out; refused on relu.
#[wasm_bindgen]
pub fn sym_flip(net: &JsNetwork, layer: &str, unit: JsValue) -> Out<JsNetwork> {
    sym::flip(&net.0, layer, count(&unit)?)
        .map(JsNetwork)
        .map_err(refused)
}

/// The canonical form under the symmetries each layer's activation admits.
/// A hidden unit whose incoming row is zero, or two units of a layer with one row once normalized,
/// is refused: neither has a canonical place.
#[wasm_bindgen]
pub fn sym_canonical(net: &JsNetwork) -> Out<JsNetwork> {
    sym::canonical(&net.0).map(JsNetwork).map_err(refused)
}

// law.table

/// Every point of the domain, first input slowest, with the network's exact outputs there: an
/// array of `[point, outputs]`, every number exact text.
#[wasm_bindgen]
pub fn table_tabulate(net: &JsNetwork, domain: JsValue) -> Out<JsValue> {
    let rows = table::tabulate(&net.0, &self::domain(&domain)?).map_err(refused)?;
    let rows: Array = rows
        .iter()
        .map(|(x, y)| tuple(&[exacts_out(x), exacts_out(y)]))
        .collect();
    Ok(rows.into())
}

/// The share of the points `[x, label]` the network gets right, as exact text. A label that is a
/// number or a `BigInt` is a class, and the share is of the points decided right; a label that
/// is a text is a value, as on the table of a curve, and the share is of the points where the one
/// output equals it exactly, in exact mode only. `mode` is `"exact"` when none is given, or
/// `"float"`.
#[wasm_bindgen]
pub fn table_agreement(net: &JsNetwork, points: JsValue, mode: Option<String>) -> Out<JsValue> {
    let mode: net::Mode = mode
        .as_deref()
        .unwrap_or("exact")
        .parse()
        .map_err(refused)?;
    let mut classes = Vec::new();
    let mut values = Vec::new();
    for item in list(&points, "the points")? {
        let pair = list(&item, "a point")?;
        match pair.as_slice() {
            [x, y] if Array::is_array(x) && y.is_string() => {
                values.push((exacts(x)?, vec![exact(y)?]))
            }
            [x, y] if Array::is_array(x) => classes.push((exacts(x)?, count(y)?)),
            _ => {
                return Err(outside(
                    "agreement",
                    format!("{} is not [x, label]", show(&item)),
                ))
            }
        }
    }
    let a = match (classes.is_empty(), values.is_empty()) {
        (false, false) => {
            return Err(outside(
                "agreement",
                "the points mix classes and values".into(),
            ))
        }
        (true, false) if !matches!(mode, net::Mode::Exact) => {
            return Err(outside(
                "agreement",
                "values are scored in exact mode only".into(),
            ))
        }
        (true, false) => table::score(&net.0, &values),
        _ => table::agreement(&net.0, &classes, mode),
    };
    a.map(|r| exact_out(&r)).map_err(refused)
}

/// The share of the commonest class among the points `[x, class]`, as exact text.
#[wasm_bindgen]
pub fn table_majority_floor(points: JsValue) -> Out<JsValue> {
    table::majority_floor(&labelled(&points, "the majority floor")?)
        .map(|r| exact_out(&r))
        .map_err(refused)
}

/// True when the two networks give exactly the same outputs at every point of the domain.
#[wasm_bindgen]
pub fn table_same_function(a: &JsNetwork, b: &JsNetwork, domain: JsValue) -> Out<bool> {
    table::same_function(&a.0, &b.0, &self::domain(&domain)?).map_err(refused)
}

/// The inputs of one part: each item is `[x, label]`, as a split's `aim`, `select` and `report`
/// give them. The label is not read.
fn part_inputs(v: &JsValue) -> Out<Vec<Vec<Rational>>> {
    list(v, "a part")?
        .iter()
        .map(|item| {
            let pair = list(item, "a point of a part")?;
            match pair.as_slice() {
                [x, _] if Array::is_array(x) => exacts(x),
                _ => Err(outside(
                    "a support",
                    format!("{} is not [x, label]", show(item)),
                )),
            }
        })
        .collect()
}

/// Where the points of each part lie on the domain: `[places, reached]`. Each part is an array of
/// `[x, label]`, as a split's `aim`, `select` and `report` give them, the part aimed at first; the
/// labels are not read. `places` holds every point of the domain, first input slowest, as
/// `[point, outputs, counts]` with one count per part, and `reached` is the share of the domain
/// the first part reaches, as exact text.
#[wasm_bindgen]
pub fn table_support(net: &JsNetwork, domain: JsValue, parts: JsValue) -> Out<JsValue> {
    let parts = list(&parts, "the parts")?
        .iter()
        .map(part_inputs)
        .collect::<Out<Vec<_>>>()?;
    table::support(&net.0, &self::domain(&domain)?, &parts)
        .map(|s| support_out(&s))
        .map_err(refused)
}

/// A support as `support` gives it: `[places, reached]`.
fn support_out(s: &table::Support) -> JsValue {
    let places: Vec<JsValue> = s
        .places
        .iter()
        .map(|p| {
            tuple(&[
                exacts_out(&p.point),
                exacts_out(&p.outputs),
                indices_out(&p.counts),
            ])
        })
        .collect();
    tuple(&[tuple(&places), exact_out(&s.reached)])
}

/// A fold's policy read from its text, `"all"` when none is given: `all`, `commonest k`,
/// `last w`, or `only` and a filter.
fn keep_of(keep: Option<String>) -> Out<table::Keep> {
    keep.as_deref().unwrap_or("all").parse().map_err(refused)
}

/// `agreement` as a fold the caller holds: `add(x, y)` and `addAll(points)` add labelled points,
/// `merge(other)` adds another fold's, and `result()` is the share decided right of the points
/// kept, as exact text, at any point. `mode` is `"exact"` when none is given, or `"float"`;
/// `keep` is `"all"` when none is given, or `only` with a filter on `outcome` (right or wrong) or
/// `class`. `seen` and `kept` count the points. `bytes()`, `digest()` and
/// `AgreementFold.read(data)` write it, name it and read it back.
#[wasm_bindgen(js_name = AgreementFold)]
pub struct JsAgreementFold(table::AgreementFold);

#[wasm_bindgen(js_class = AgreementFold)]
impl JsAgreementFold {
    #[wasm_bindgen(constructor)]
    pub fn new(
        net: &JsNetwork,
        mode: Option<String>,
        keep: Option<String>,
    ) -> Out<JsAgreementFold> {
        let mode: net::Mode = mode
            .as_deref()
            .unwrap_or("exact")
            .parse()
            .map_err(refused)?;
        table::AgreementFold::new(net.0.clone(), mode, keep_of(keep)?)
            .map(JsAgreementFold)
            .map_err(refused)
    }

    /// Adds one point: its input and its class.
    pub fn add(&mut self, x: JsValue, y: JsValue) -> Out<()> {
        self.0.add(&exacts(&x)?, count(&y)?).map_err(refused)
    }

    /// Adds every `[x, class]` of the array, in order; a point refused adds none.
    #[wasm_bindgen(js_name = addAll)]
    pub fn add_all(&mut self, points: JsValue) -> Out<()> {
        let points = labelled(&points, "an agreement fold")?;
        self.0.add_all(&points).map_err(refused)
    }

    /// Adds the rows of `x`, a `Block` of shape `[n, inputs]`, each with its class from `y`, a
    /// `Block` of shape `[n]`, in order; a point refused adds none.
    #[wasm_bindgen(js_name = addBlock)]
    pub fn add_block(&mut self, x: &JsBlock, y: &JsBlock) -> Out<()> {
        self.0.add_block(&x.0, &y.0).map_err(refused)
    }

    /// Adds every point of `other`, a fold of the same network, mode and policy.
    pub fn merge(&mut self, other: &JsAgreementFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// The share of the points kept that the network decides right, as exact text.
    pub fn result(&self) -> Out<JsValue> {
        self.0.result().map(|r| exact_out(&r)).map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn seen(&self) -> f64 {
        self.0.seen() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn kept(&self) -> f64 {
        self.0.kept() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn keep(&self) -> String {
        self.0.keep().to_string()
    }

    /// The fold as ledger fields: `record agreement-fold`, `keep`, `mode`, `network`, `right`,
    /// `kept` and `seen`. `AgreementFold.read` reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have: refused with `OutsideDomain`,
    /// naming the first field that does not read.
    pub fn read(data: &[u8]) -> Out<JsAgreementFold> {
        table::AgreementFold::read(data)
            .map(JsAgreementFold)
            .map_err(refused)
    }
}

/// `support` as a fold the caller holds: `add(x, part)` adds a point to a part, the part aimed at
/// being 0, and `addAll(points, part)` adds an array of `[x, label]`, as a split's parts give
/// them, whose labels are not read. `result()` is `[places, reached]`, as `support` gives it,
/// over the points kept. `keep` is `"all"` when none is given, or `last w`; `seen` and `kept`
/// count the points. `bytes()`, `digest()` and `SupportFold.read(data)` write it, name it and
/// read it back.
#[wasm_bindgen(js_name = SupportFold)]
pub struct JsSupportFold(table::SupportFold);

#[wasm_bindgen(js_class = SupportFold)]
impl JsSupportFold {
    #[wasm_bindgen(constructor)]
    pub fn new(
        net: &JsNetwork,
        domain: JsValue,
        parts: JsValue,
        keep: Option<String>,
    ) -> Out<JsSupportFold> {
        table::SupportFold::new(
            net.0.clone(),
            self::domain(&domain)?,
            count(&parts)?,
            keep_of(keep)?,
        )
        .map(JsSupportFold)
        .map_err(refused)
    }

    /// Adds one point to part `part`.
    pub fn add(&mut self, x: JsValue, part: JsValue) -> Out<()> {
        self.0.add(&exacts(&x)?, count(&part)?).map_err(refused)
    }

    /// Adds every `[x, label]` of the array to part `part`, in order; a point refused adds none.
    #[wasm_bindgen(js_name = addAll)]
    pub fn add_all(&mut self, points: JsValue, part: JsValue) -> Out<()> {
        let xs = part_inputs(&points)?;
        self.0.add_all(&xs, count(&part)?).map_err(refused)
    }

    /// Adds every point of `other`, a fold of the same network, domain, parts and policy.
    pub fn merge(&mut self, other: &JsSupportFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// Where the points kept lie: `[places, reached]`, as `support` gives it.
    pub fn result(&self) -> Out<JsValue> {
        self.0.result().map(|s| support_out(&s)).map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn seen(&self) -> f64 {
        self.0.seen() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn kept(&self) -> f64 {
        self.0.kept() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn keep(&self) -> String {
        self.0.keep().to_string()
    }

    /// The fold as ledger fields: `record support-fold`, `keep`, `network`, each input's
    /// `values`, `parts`, each `place` with points or each `item` kept, and `seen`.
    /// `SupportFold.read` reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have.
    pub fn read(data: &[u8]) -> Out<JsSupportFold> {
        table::SupportFold::read(data)
            .map(JsSupportFold)
            .map_err(refused)
    }
}

// make.grow

/// The network reads one more input, last, and every unit of the first layer gives it weight 0,
/// so on the old inputs the outputs do not change, whatever the new input holds.
#[wasm_bindgen]
pub fn grow_add_silent_input(net: &JsNetwork) -> Out<JsNetwork> {
    grow::add_silent_input(&net.0)
        .map(JsNetwork)
        .map_err(refused)
}

/// `layer` gains one unit, last, with these `incoming` weights and `bias`; the next layer gives
/// it weight 0, so the outputs do not change.
#[wasm_bindgen]
pub fn grow_add_silent_unit(
    net: &JsNetwork,
    layer: &str,
    incoming: JsValue,
    bias: JsValue,
) -> Out<JsNetwork> {
    grow::add_silent_unit(&net.0, layer, &exacts(&incoming)?, &exact(&bias)?)
        .map(JsNetwork)
        .map_err(refused)
}

/// `unit` of `layer` is copied, the copy last, and each copy sends half of its outgoing weights.
#[wasm_bindgen]
pub fn grow_split_unit(net: &JsNetwork, layer: &str, unit: JsValue) -> Out<JsNetwork> {
    grow::split_unit(&net.0, layer, count(&unit)?)
        .map(JsNetwork)
        .map_err(refused)
}

/// An identity layer after `after`: plain, a relu `W = I` refused unless `after` is relu; or
/// `paired`, `relu(x) − relu(−x)` at twice the width, exact after any layer. Inserted layers take
/// fresh names after `after`, and no layer is renamed. `paired` is false when not given.
#[wasm_bindgen]
pub fn grow_add_identity_layer(
    net: &JsNetwork,
    after: &str,
    paired: Option<bool>,
) -> Out<JsNetwork> {
    grow::add_identity_layer(&net.0, after, paired.unwrap_or(false))
        .map(JsNetwork)
        .map_err(refused)
}

/// A near-identity tanh layer `tanh(eps · h)` after `after`, with `1/eps` folded into the next
/// layer. Its miss is at most `eps² |h|³ / 3`; evaluate it in float mode.
#[wasm_bindgen]
pub fn grow_add_near_identity_layer(net: &JsNetwork, after: &str, eps: JsValue) -> Out<JsNetwork> {
    grow::add_near_identity_layer(&net.0, after, &exact(&eps)?)
        .map(JsNetwork)
        .map_err(refused)
}

// make.build

/// Two exact numbers given as `[a, b]`.
fn exact_pair(v: &JsValue, what: &'static str) -> Out<(Rational, Rational)> {
    let items = list(v, what)?;
    match items.as_slice() {
        [a, b] => Ok((exact(a)?, exact(b)?)),
        _ => Err(outside(what, format!("{} is not two numbers", show(v)))),
    }
}

/// The step `[a · x >= threshold]` on whole-number inputs: `relu(a·x − c + 1) − relu(a·x − c)`.
#[wasm_bindgen]
pub fn build_step(coefficients: JsValue, threshold: JsValue) -> Out<JsNetwork> {
    build::step(&exacts(&coefficients)?, &exact(&threshold)?)
        .map(JsNetwork)
        .map_err(refused)
}

/// AND of `m` bits: `relu(sum − (m − 1))`, widths `[m, 1, 1]`.
#[wasm_bindgen]
pub fn build_conj(m: JsValue) -> Out<JsNetwork> {
    build::conj(count(&m)?).map(JsNetwork).map_err(refused)
}

/// OR of `m` bits: `1 − relu(1 − sum)`, widths `[m, 1, 1]`.
#[wasm_bindgen]
pub fn build_disj(m: JsValue) -> Out<JsNetwork> {
    build::disj(count(&m)?).map(JsNetwork).map_err(refused)
}

/// NOT of one bit: `relu(1 − z)`, widths `[1, 1, 1]`.
#[wasm_bindgen]
pub fn build_neg() -> Out<JsNetwork> {
    build::neg().map(JsNetwork).map_err(refused)
}

/// XOR of two bits: `relu(a + b) − 2 relu(a + b − 1)`, widths `[2, 2, 1]`.
#[wasm_bindgen]
pub fn build_xor() -> Out<JsNetwork> {
    build::xor().map(JsNetwork).map_err(refused)
}

/// Parity of `n` bits with `n` hidden units, widths `[n, n, 1]`.
#[wasm_bindgen]
pub fn build_parity(n: JsValue) -> Out<JsNetwork> {
    build::parity(count(&n)?).map(JsNetwork).map_err(refused)
}

/// The priority weights of `r` rules, `[2^r, …, 4, 2]`, as decimal texts.
#[wasm_bindgen]
pub fn build_priority(r: JsValue) -> Out<Array> {
    let weights = build::priority(count(&r)?).map_err(refused)?;
    Ok(weights.into_iter().map(wide).collect())
}

/// The priority layer of `r` units: the one-hot of the first 1 among its inputs.
#[wasm_bindgen]
pub fn build_priority_layer(r: JsValue) -> Out<JsNetwork> {
    build::priority_layer(count(&r)?)
        .map(JsNetwork)
        .map_err(refused)
}

/// The piecewise-linear curve through `knots`, an array of `[x, y]` with `x` increasing: one
/// hidden unit for each segment, exact at every knot.
#[wasm_bindgen]
pub fn build_curve(knots: JsValue) -> Out<JsNetwork> {
    let knots = list(&knots, "the knots")?
        .iter()
        .map(|k| exact_pair(k, "a knot"))
        .collect::<Out<Vec<_>>>()?;
    build::curve(&knots).map(JsNetwork).map_err(refused)
}

/// The soft step `tanh(gain · (x − threshold))`, one tanh unit. Evaluate it in float mode.
#[wasm_bindgen]
pub fn build_soft_step(threshold: JsValue, gain: JsValue) -> Out<JsNetwork> {
    build::soft_step(&exact(&threshold)?, &exact(&gain)?)
        .map(JsNetwork)
        .map_err(refused)
}

/// The network of a symmetric function of `n` bits: `values[s]` is its whole-number value when
/// `s` bits are 1, for `s = 0 … n`. Widths `[n, n, 1]`.
#[wasm_bindgen]
pub fn build_compile_symmetric(values: JsValue) -> Out<JsNetwork> {
    build::compile_symmetric(&exacts(&values)?)
        .map(JsNetwork)
        .map_err(refused)
}

/// The network of a truth table: `table` has an action for each of the `2^n` inputs in product
/// order, `x0` the most significant bit. One rule per entry that is not `default`. `layout` is
/// `"weighted"` when none is given, or `"layered"`; `cap` is 16 when none is given.
#[wasm_bindgen]
pub fn build_compile_truth_table(
    table: JsValue,
    default: JsValue,
    actions: JsValue,
    #[wasm_bindgen(unchecked_param_type = "\"weighted\" | \"layered\" | undefined | null")] layout: Option<String>,
    cap: JsValue,
) -> Out<JsNetwork> {
    let layout = choice::<count::Layout>(layout)?;
    let cap = given(&cap).map(count).transpose()?.unwrap_or(16);
    build::compile_truth_table(
        &indices(&table, "a truth table")?,
        count(&default)?,
        count(&actions)?,
        layout,
        cap,
    )
    .map(JsNetwork)
    .map_err(refused)
}

/// A rule given as `[comparisons, action]`, each comparison `[coefficients, op, rhs]` with `op`
/// one of `">="`, `"<"`, `"<="`, `">"` and `"=="`: the shape `Lookup.rules` gives, read back.
fn rule_in(v: &JsValue) -> Out<build::Rule> {
    let parts = list(v, "a rule")?;
    let [comparisons, action] = parts.as_slice() else {
        return Err(outside(
            "a rule",
            format!("{} is not [comparisons, action]", show(v)),
        ));
    };
    let comparisons = list(comparisons, "a rule's comparisons")?
        .iter()
        .map(|c| {
            let parts = list(c, "a comparison")?;
            let [coefficients, op, rhs] = parts.as_slice() else {
                return Err(outside(
                    "a comparison",
                    format!("{} is not [coefficients, op, rhs]", show(c)),
                ));
            };
            let op = op
                .as_string()
                .ok_or_else(|| outside("a comparison", format!("{} is not a text", show(op))))?;
            Ok(build::Comparison {
                coefficients: exacts(coefficients)?,
                relation: op.parse().map_err(refused)?,
                rhs: exact(rhs)?,
            })
        })
        .collect::<Out<Vec<_>>>()?;
    Ok(build::Rule {
        comparisons,
        action: count(action)?,
    })
}

fn rules_in(v: &JsValue) -> Out<Vec<build::Rule>> {
    list(v, "the rules")?.iter().map(rule_in).collect()
}

/// Compiles a rule list: `rules` is an array of `[comparisons, action]`, a comparison
/// `[coefficients, op, rhs]` with `op` one of `">="`, `"<"`, `"<="`, `">"` and `"=="`. The first
/// rule that holds answers; `default` answers when none does. `actions` is the number of outputs.
/// `domain` lists every whole value of each input. `layout` is `"weighted"` when none is given,
/// or `"layered"`.
#[wasm_bindgen]
pub fn build_compile_rules(
    rules: JsValue,
    default: JsValue,
    actions: JsValue,
    domain: JsValue,
    #[wasm_bindgen(unchecked_param_type = "\"weighted\" | \"layered\" | undefined | null")] layout: Option<String>,
) -> Out<JsNetwork> {
    let layout = choice::<count::Layout>(layout)?;
    build::compile_rules(
        &rules_in(&rules)?,
        count(&default)?,
        count(&actions)?,
        &self::domain(&domain)?,
        layout,
    )
    .map(JsNetwork)
    .map_err(refused)
}

/// A network written by code, as data: one expression of named constructions, read and never
/// run, `new Recipe(text)`. `String(recipe)` is its canonical text, and `realize` builds it.
#[wasm_bindgen(js_name = Recipe)]
pub struct JsRecipe(build::Recipe);

#[wasm_bindgen(js_class = Recipe)]
impl JsRecipe {
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str) -> Out<JsRecipe> {
        build::Recipe::parse(text).map(JsRecipe).map_err(refused)
    }

    /// The construction's name.
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.0.name().into()
    }

    /// The length of the canonical text, in characters.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.length()
    }

    /// True when the two recipes are equal.
    pub fn equals(&self, other: &JsRecipe) -> bool {
        self.0 == other.0
    }

    /// The canonical text.
    #[wasm_bindgen(js_name = toString)]
    pub fn text(&self) -> String {
        self.0.to_string()
    }
}

/// The network a recipe describes, built exactly.
#[wasm_bindgen]
pub fn build_realize(recipe: &JsRecipe) -> Out<JsNetwork> {
    build::realize(&recipe.0).map(JsNetwork).map_err(refused)
}

// make.data

fn points_out(p: &data::Points) -> JsValue {
    let rows: Array = match p {
        data::Points::Classes(p) => p
            .iter()
            .map(|(x, y)| tuple(&[exacts_out(x), n(*y)]))
            .collect(),
        data::Points::Values(p) => p
            .iter()
            .map(|(x, y)| tuple(&[exacts_out(x), exact_out(y)]))
            .collect(),
    };
    rows.into()
}

/// A rule table and its reference network: `name`, `features`, `classes` (empty for a curve),
/// `domain`, `rules` and `default` (`null` and `undefined` when the table is not a rule list),
/// `points`, `length` and `reference`. A point is `[x, label]`, or `[x, value]` on a curve.
#[wasm_bindgen(js_name = Table)]
pub struct JsTable(data::Table);

#[wasm_bindgen(js_class = Table)]
impl JsTable {
    #[wasm_bindgen(getter)]
    pub fn name(&self) -> String {
        self.0.name.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn features(&self) -> Vec<String> {
        self.0.features.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn classes(&self) -> Vec<String> {
        self.0.classes.clone()
    }

    #[wasm_bindgen(getter)]
    pub fn domain(&self) -> Array {
        self.0.domain.iter().map(|v| exacts_out(v)).collect()
    }

    #[wasm_bindgen(getter)]
    pub fn default(&self) -> Option<usize> {
        self.0.default
    }

    /// The rule list the table was made from, as `Lookup.rules` gives one, or `null` when the
    /// table is not a rule list.
    #[wasm_bindgen(getter)]
    pub fn rules(&self) -> JsValue {
        match self.0.default {
            Some(_) => self.0.rules.iter().map(rule_out).collect::<Array>().into(),
            None => JsValue::NULL,
        }
    }

    #[wasm_bindgen(getter)]
    pub fn points(&self) -> JsValue {
        points_out(&self.0.points)
    }

    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.points.len()
    }

    #[wasm_bindgen(getter)]
    pub fn reference(&self) -> JsNetwork {
        JsNetwork(self.0.reference.clone())
    }

    /// The table as ledger fields: `record table`, its name, each input with its values, its classes, `answers`, its rule list as
    /// written or `-`, each point and its reference in the network grammar. `Table.read` reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A table read back from `bytes()`: refused with `OutsideDomain`, naming the first field
    /// that does not read.
    pub fn read(data: &[u8]) -> Out<JsTable> {
        data::Table::read(data).map(JsTable).map_err(refused)
    }
}

/// A table by name, `"D1"` to `"D8"`, its parameters drawn from `seed` where it has any.
#[wasm_bindgen]
pub fn data_from_rule(name: JsValue, seed: JsValue) -> Out<JsTable> {
    let Some(name) = name.as_string() else {
        return Err(outside(
            "a rule table",
            format!(
                "{} is not a table's name; in JavaScript a table is named, \"D1\" to \"D8\"",
                show(&name)
            ),
        ));
    };
    let seed = given(&seed).map(count).transpose()?.map(seed::Seed);
    data::from_rule(&name, seed).map(JsTable).map_err(refused)
}

/// What `checkEveryDraw` found: `count`, `smallestShare` (exact text) and `compilerExact`.
#[wasm_bindgen(js_name = Draws)]
pub struct JsDraws(data::Draws);

#[wasm_bindgen(js_class = Draws)]
impl JsDraws {
    /// The number of tables the ranges allow.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.0.count
    }

    /// The smallest share any class has in any of them, as exact text.
    #[wasm_bindgen(getter, js_name = smallestShare)]
    pub fn smallest_share(&self) -> String {
        self.0.smallest_share.to_string()
    }

    /// True when the compiler, weighted and layered, is right on every point of every one.
    #[wasm_bindgen(getter, js_name = compilerExact)]
    pub fn compiler_exact(&self) -> bool {
        self.0.compiler_exact
    }
}

/// Every table the ranges of `"D1"`, `"D2"` or `"D6"` allow, built and checked.
#[wasm_bindgen]
pub fn data_check_every_draw(name: &str) -> Out<JsDraws> {
    data::check_every_draw(name).map(JsDraws).map_err(refused)
}

/// The relabelled twin: label `y` becomes `permutation[y]`, by default `(y + 1) mod a`, and the
/// reference's output rows move the same way.
#[wasm_bindgen]
pub fn data_relabel_twin(table: &JsTable, permutation: JsValue) -> Out<JsTable> {
    let p = given(&permutation)
        .map(|p| indices(p, "a permutation"))
        .transpose()?;
    data::relabel_twin(&table.0, p.as_deref())
        .map(JsTable)
        .map_err(refused)
}

/// The feature twin: inputs `i` and `j` exchanged, in the points, the rules and the reference's
/// first layer.
#[wasm_bindgen]
pub fn data_feature_twin(table: &JsTable, i: JsValue, j: JsValue) -> Out<JsTable> {
    data::feature_twin(&table.0, count(&i)?, count(&j)?)
        .map(JsTable)
        .map_err(refused)
}

/// The three roles of a table's points: `split` (false when the whole table plays every role),
/// `aim`, `select` and `report`.
#[wasm_bindgen(js_name = Split)]
pub struct JsSplit(data::Split);

#[wasm_bindgen(js_class = Split)]
impl JsSplit {
    #[wasm_bindgen(getter)]
    pub fn split(&self) -> bool {
        self.0.split
    }

    #[wasm_bindgen(getter)]
    pub fn aim(&self) -> JsValue {
        points_out(&self.0.aim)
    }

    #[wasm_bindgen(getter)]
    pub fn select(&self) -> JsValue {
        points_out(&self.0.select)
    }

    #[wasm_bindgen(getter)]
    pub fn report(&self) -> JsValue {
        points_out(&self.0.report)
    }

    /// The split as ledger fields: `record split`, `split`, `answers`, then each part with its points. `Split.read` reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A split read back from `bytes()`: refused with `OutsideDomain`, naming the first field
    /// that does not read.
    pub fn read(data: &[u8]) -> Out<JsSplit> {
        data::Split::read(data).map(JsSplit).map_err(refused)
    }
}

/// Aim, select and report, class by class and input by input, from the stream `data.split` of
/// `seed`, every point of one input in the same part. A table of fewer than `4 · minimum` points
/// is not split; a part under `minimum` is refused. `minimum` defaults to 16.
#[wasm_bindgen]
pub fn data_split(table: &JsTable, seed: JsValue, minimum: JsValue) -> Out<JsSplit> {
    let minimum = match given(&minimum) {
        Some(m) => count(m)?,
        None => data::MINIMUM,
    };
    data::split(&table.0, seed::Seed(count(&seed)?), minimum)
        .map(JsSplit)
        .map_err(refused)
}

/// Labelled points: each item is `[x, class]`, with `x` a list of exact numbers and `class` an
/// index into the table's classes.
fn labelled(v: &JsValue, operation: &'static str) -> Out<Vec<table::Point>> {
    list(v, "the points")?
        .iter()
        .map(|item| {
            let pair = list(item, "a point")?;
            match pair.as_slice() {
                [x, y] if Array::is_array(x) => Ok((exacts(x)?, count(y)?)),
                _ => Err(outside(
                    operation,
                    format!("{} is not [x, class]", show(item)),
                )),
            }
        })
        .collect()
}

/// A table of observed points: `table`, named `observed`, with the majority lookup as its
/// reference; `ceiling`, the share of the points the best possible lookup gets right, as exact
/// text; and `conflicts`, the inputs seen in more than one class, in increasing order.
#[wasm_bindgen(js_name = Observed)]
pub struct JsObserved(data::Observed);

#[wasm_bindgen(js_class = Observed)]
impl JsObserved {
    #[wasm_bindgen(getter)]
    pub fn table(&self) -> JsTable {
        JsTable(self.0.table.clone())
    }

    #[wasm_bindgen(getter)]
    pub fn ceiling(&self) -> JsValue {
        exact_out(&self.0.ceiling)
    }

    #[wasm_bindgen(getter)]
    pub fn conflicts(&self) -> Array {
        self.0.conflicts.iter().map(|x| exacts_out(x)).collect()
    }

    /// The observed table as ledger fields: `record observed`, each input with its values, the
    /// classes, each point as given, `ceiling` and each conflict. The inputs are written with
    /// `features`, an array of names, one for each input, when given, so names are written beside
    /// the table and `fromPoints` keeps its `x0, x1, …`. `Observed.read` reads them back.
    pub fn bytes(&self, features: JsValue) -> Out<Vec<u8>> {
        let names = given(&features)
            .map(|f| strings(f, "the names"))
            .transpose()?;
        self.0.bytes(names.as_deref()).map_err(refused)
    }

    /// The SHA-256 of `bytes()` with the table's own names, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// An observed table read back from `bytes()`, with the names written there. The points go
    /// through `fromPoints`, whose checks run in its words; the ceiling and conflicts must be the
    /// ones it finds.
    pub fn read(data: &[u8]) -> Out<JsObserved> {
        data::Observed::read(data).map(JsObserved).map_err(refused)
    }
}

/// The table of observed points, each `[x, class]` with the class an index into `classes`, on
/// `domain`, which lists every value of each input.
#[wasm_bindgen]
pub fn data_from_points(domain: JsValue, classes: JsValue, points: JsValue) -> Out<JsObserved> {
    data::from_points(
        &self::domain(&domain)?,
        &strings(&classes, "the classes")?,
        &labelled(&points, "an observed table")?,
    )
    .map(JsObserved)
    .map_err(refused)
}

/// A rule as `[comparisons, action]`, each comparison `[coefficients, relation, rhs]` with the
/// numbers as exact texts.
fn rule_out(r: &build::Rule) -> JsValue {
    let comparisons: Array = r
        .comparisons
        .iter()
        .map(|c| {
            tuple(&[
                exacts_out(&c.coefficients),
                s(&c.relation.to_string()),
                exact_out(&c.rhs),
            ])
        })
        .collect();
    tuple(&[comparisons.into(), n(r.action)])
}

/// What a stream teaches by counting, then compiling: `rules`, one for each input kept, its
/// commonest class, as `[comparisons, action]`; `default`, the commonest class of all;
/// `reference`, the list compiled; `ceiling`, as exact text; `slack`, how far under the ceiling of
/// every point seen `ceiling` may be, `"0"` unless the k commonest dropped points; and
/// `conflicts`.
#[wasm_bindgen(js_name = Lookup)]
pub struct JsLookup(data::Lookup);

#[wasm_bindgen(js_class = Lookup)]
impl JsLookup {
    #[wasm_bindgen(getter)]
    pub fn rules(&self) -> Array {
        self.0.rules.iter().map(rule_out).collect()
    }

    #[wasm_bindgen(getter)]
    pub fn default(&self) -> usize {
        self.0.default
    }

    #[wasm_bindgen(getter)]
    pub fn reference(&self) -> JsNetwork {
        JsNetwork(self.0.reference.clone())
    }

    #[wasm_bindgen(getter)]
    pub fn ceiling(&self) -> JsValue {
        exact_out(&self.0.ceiling)
    }

    #[wasm_bindgen(getter)]
    pub fn slack(&self) -> JsValue {
        exact_out(&self.0.slack)
    }

    #[wasm_bindgen(getter)]
    pub fn conflicts(&self) -> Array {
        self.0.conflicts.iter().map(|x| exacts_out(x)).collect()
    }
}

/// A role a point is added in: `aim` or `select`, or `report`, which is refused.
fn role_of(role: &str) -> Out<table::Role> {
    role.parse().map_err(refused)
}

/// Multinomial naive Bayes, counted as a fold (DATA-NAIVE-BAYES), after McCallum & Nigam (1998):
/// `new NaiveBayesFold(terms, classes)` over a vocabulary of `terms` term indices; `add(document,
/// cls)` adds a labelled document of term indices, a token outside the vocabulary counted aside in
/// `outside`; `merge(other)` adds another fold's documents. `scores(document, fracBits)` is each
/// class's `log₂ θ_c + Σ N_t log₂ θ_{t|c}` at `2^fracBits` as decimal text, the word estimates with
/// the Laplacean prior, each logarithm within 2 units below, so a lead of `2(1 + n)` for a document
/// of `n` tokens in the vocabulary decides the exact posterior; `network(fracBits)` is the same
/// scores as a one-layer `Network` read by `decide`.
#[wasm_bindgen(js_name = NaiveBayesFold)]
pub struct JsNaiveBayesFold(data::NaiveBayesFold);

#[wasm_bindgen(js_class = NaiveBayesFold)]
impl JsNaiveBayesFold {
    #[wasm_bindgen(constructor)]
    pub fn new(terms: JsValue, classes: JsValue) -> Out<JsNaiveBayesFold> {
        data::NaiveBayesFold::new(count(&terms)?, count(&classes)?)
            .map(JsNaiveBayesFold)
            .map_err(refused)
    }

    /// Adds a document of class `cls`, given as its term indices.
    pub fn add(&mut self, document: JsValue, cls: JsValue) -> Out<()> {
        self.0
            .add(&indices(&document, "a document")?, count(&cls)?)
            .map_err(refused)
    }

    /// Adds every document of `other`, a fold of the same vocabulary and classes.
    pub fn merge(&mut self, other: &JsNaiveBayesFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// The vocabulary's size, `|V|`.
    #[wasm_bindgen(getter)]
    pub fn terms(&self) -> f64 {
        self.0.terms() as f64
    }

    /// The number of classes.
    #[wasm_bindgen(getter)]
    pub fn classes(&self) -> f64 {
        self.0.classes() as f64
    }

    /// The number of documents of each class, `D_c`.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[]")]
    pub fn documents(&self) -> JsValue {
        frozen(
            self.0
                .documents()
                .iter()
                .map(|d| JsValue::from_f64(*d as f64)),
        )
    }

    /// The tokens in the vocabulary of each class's documents, `N_c`.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[]")]
    pub fn tokens(&self) -> JsValue {
        frozen(self.0.tokens().iter().map(|d| JsValue::from_f64(*d as f64)))
    }

    /// The tokens added whose index lay outside the vocabulary.
    #[wasm_bindgen(getter)]
    pub fn outside(&self) -> f64 {
        self.0.outside() as f64
    }

    /// The distinct pairs of a class and a term seen in it.
    #[wasm_bindgen(getter)]
    pub fn distinct(&self) -> f64 {
        self.0.distinct() as f64
    }

    /// The occurrences of `term` in the documents of class `cls`, `N_ct`.
    pub fn count(&self, cls: JsValue, term: JsValue) -> Out<f64> {
        Ok(self.0.count(count(&cls)?, count(&term)?) as f64)
    }

    /// Each class's score of `document`, at `2^fracBits`, as decimal text.
    #[wasm_bindgen(unchecked_return_type = "readonly string[]")]
    pub fn scores(&self, document: JsValue, frac_bits: JsValue) -> Out<JsValue> {
        let scores = self
            .0
            .scores(&indices(&document, "a document")?, count(&frac_bits)?)
            .map_err(refused)?;
        Ok(frozen(scores.iter().map(|v| s(&v.to_string()))))
    }

    /// The fold compiled into a one-layer network whose outputs are the scores.
    pub fn network(&self, frac_bits: JsValue) -> Out<JsNetwork> {
        self.0
            .network(count(&frac_bits)?)
            .map(JsNetwork)
            .map_err(refused)
    }

    /// Whether `other` holds the same counts.
    pub fn equals(&self, other: &JsNaiveBayesFold) -> bool {
        self.0 == other.0
    }
}

/// Teaching by counting, then compiling: `fromPoints` as a fold the caller holds. `add(x, y,
/// role)` and `addAll(points, role)` add labelled points of a role, `aim` or `select`; the report
/// part never teaches. `result()` is the `Lookup` of the points kept, compiled now. `keep` is
/// `"all"` when none is given, `commonest k`, `last w`, or `only` with a filter on `role` or
/// `class`; `seen` and `kept` count the points. `bytes()`, `digest()` and
/// `ObservedFold.read(data)` write it, name it and read it back.
#[wasm_bindgen(js_name = ObservedFold)]
pub struct JsObservedFold(data::ObservedFold);

#[wasm_bindgen(js_class = ObservedFold)]
impl JsObservedFold {
    #[wasm_bindgen(constructor)]
    pub fn new(domain: JsValue, classes: JsValue, keep: Option<String>) -> Out<JsObservedFold> {
        data::ObservedFold::new(
            &self::domain(&domain)?,
            &strings(&classes, "the classes")?,
            keep_of(keep)?,
        )
        .map(JsObservedFold)
        .map_err(refused)
    }

    /// Adds one labelled point of a role, `aim` or `select`.
    pub fn add(&mut self, x: JsValue, y: JsValue, role: &str) -> Out<()> {
        let role = role_of(role)?;
        self.0.add(&exacts(&x)?, count(&y)?, role).map_err(refused)
    }

    /// Adds every `[x, class]` of the array, all of one role, in order; a point refused adds
    /// none.
    #[wasm_bindgen(js_name = addAll)]
    pub fn add_all(&mut self, points: JsValue, role: &str) -> Out<()> {
        let role = role_of(role)?;
        let points = labelled(&points, "an observed fold")?;
        self.0.add_all(&points, role).map_err(refused)
    }

    /// Adds the rows of `x`, a `Block` of shape `[n, inputs]`, each with its class from `y`, a
    /// `Block` of shape `[n]`, all of one role, in order; a point refused adds none.
    #[wasm_bindgen(js_name = addBlock)]
    pub fn add_block(&mut self, x: &JsBlock, y: &JsBlock, role: &str) -> Out<()> {
        let role = role_of(role)?;
        self.0.add_block(&x.0, &y.0, role).map_err(refused)
    }

    /// Adds every point of `other`, a fold of the same domain, classes and policy.
    pub fn merge(&mut self, other: &JsObservedFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// The majority lookup of the points kept, compiled now.
    pub fn result(&self) -> Out<JsLookup> {
        self.0.result().map(JsLookup).map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn seen(&self) -> f64 {
        self.0.seen() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn kept(&self) -> f64 {
        self.0.kept() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn keep(&self) -> String {
        self.0.keep().to_string()
    }

    /// The fold as ledger fields: `record observed-fold`, `keep`, each input's `values`, each
    /// `class`, each `count` or `item` kept, `totals` and `drops` for the k commonest, and
    /// `seen`. `ObservedFold.read` reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have.
    pub fn read(data: &[u8]) -> Out<JsObservedFold> {
        data::ObservedFold::read(data)
            .map(JsObservedFold)
            .map_err(refused)
    }
}

/// A split whose report part was given: `split`, aim and select from the table and report as
/// given; and `shared`, the inputs of the report part the table also holds, in increasing order.
#[wasm_bindgen(js_name = SplitGiven)]
pub struct JsSplitGiven(data::SplitGiven);

#[wasm_bindgen(js_class = SplitGiven)]
impl JsSplitGiven {
    #[wasm_bindgen(getter)]
    pub fn split(&self) -> JsSplit {
        JsSplit(self.0.split.clone())
    }

    #[wasm_bindgen(getter)]
    pub fn shared(&self) -> Array {
        self.0.shared.iter().map(|x| exacts_out(x)).collect()
    }

    /// The split as ledger fields: `record split-given`, each shared input, then the split's fields. `SplitGiven.read` reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A split read back from `bytes()`: refused with `OutsideDomain`, naming the first field
    /// that does not read.
    pub fn read(data: &[u8]) -> Out<JsSplitGiven> {
        data::SplitGiven::read(data)
            .map(JsSplitGiven)
            .map_err(refused)
    }
}

/// Aim and select from the table, input by input, from the stream `data.split` of `seed`, and
/// `report`, a part given as `[x, class]` items, kept apart. A table of fewer than
/// `3 · minimum` points is not split; a part under `minimum` is refused. `minimum` defaults
/// to 16.
#[wasm_bindgen]
pub fn data_split_given(
    table: &JsTable,
    report: JsValue,
    seed: JsValue,
    minimum: JsValue,
) -> Out<JsSplitGiven> {
    let minimum = match given(&minimum) {
        Some(m) => count(m)?,
        None => data::MINIMUM,
    };
    data::split_given(
        &table.0,
        &labelled(&report, "a split with a given report part")?,
        seed::Seed(count(&seed)?),
        minimum,
    )
    .map(JsSplitGiven)
    .map_err(refused)
}

// make.fault

/// Plants one fault: `"hot_unit"` with `{unit}`, `"output_bias"` with `{row}`,
/// `"swapped_outputs"` with `{rows: [i, j]}`, or `"mirrored_inputs"` with `{columns: [i, j]}`.
#[wasm_bindgen]
pub fn fault_plant(net: &JsNetwork, kind: &str, place: JsValue) -> Out<JsNetwork> {
    let kind: fault::Kind = kind.parse().map_err(refused)?;
    let field = |key: &str| -> Out<Option<JsValue>> {
        if given(&place).is_none() {
            return Ok(None);
        }
        let v = Reflect::get(&place, &s(key))?;
        Ok(given(&v).cloned())
    };
    let (unit, row, rows, columns) = (
        field("unit")?,
        field("row")?,
        field("rows")?,
        field("columns")?,
    );
    let named = match kind {
        fault::Kind::HotUnit => "{unit}",
        fault::Kind::OutputBias => "{row}",
        fault::Kind::SwappedOutputs => "{rows: [i, j]}",
        fault::Kind::MirroredInputs => "{columns: [i, j]}",
    };
    let given = [&unit, &row, &rows, &columns]
        .iter()
        .filter(|v| v.is_some())
        .count();
    let f = match (kind, &unit, &row, &rows, &columns) {
        (fault::Kind::HotUnit, Some(u), ..) => fault::Fault::HotUnit { unit: count(u)? },
        (fault::Kind::OutputBias, _, Some(r), ..) => fault::Fault::OutputBias { row: count(r)? },
        (fault::Kind::SwappedOutputs, _, _, Some(p), _) => fault::Fault::SwappedOutputs {
            rows: pair(p, "the rows")?,
        },
        (fault::Kind::MirroredInputs, _, _, _, Some(p)) => fault::Fault::MirroredInputs {
            columns: pair(p, "the columns")?,
        },
        _ => return Err(outside("a planted fault", format!("{kind} needs {named}"))),
    };
    if given != 1 {
        return Err(outside(
            "a planted fault",
            format!("{kind} takes {named} and nothing else"),
        ));
    }
    fault::plant(&net.0, f).map(JsNetwork).map_err(refused)
}

/// True when `faulty` holds the same numbers as `healthy` in other places: the same shape, and
/// in each layer the same multiset of weights and of biases.
#[wasm_bindgen]
pub fn fault_is_invisible(faulty: &JsNetwork, healthy: &JsNetwork) -> bool {
    fault::is_invisible(&faulty.0, &healthy.0)
}

// know.shrink

/// The network without `input`, which no unit of the first layer hears: the later inputs move
/// down one, and on the remaining inputs the function is unchanged.
#[wasm_bindgen]
pub fn shrink_drop_unheard_input(net: &JsNetwork, input: JsValue) -> Out<JsNetwork> {
    shrink::drop_unheard_input(&net.0, count(&input)?)
        .map(JsNetwork)
        .map_err(refused)
}

/// The network without the hidden units nothing hears; the function is unchanged everywhere.
#[wasm_bindgen]
pub fn shrink_drop_unheard(net: &JsNetwork) -> Out<JsNetwork> {
    shrink::drop_unheard(&net.0).map(JsNetwork).map_err(refused)
}

/// The network with proportional duplicate units merged into the earlier one.
#[wasm_bindgen]
pub fn shrink_merge_duplicates(net: &JsNetwork) -> Out<JsNetwork> {
    shrink::merge_duplicates(&net.0)
        .map(JsNetwork)
        .map_err(refused)
}

/// The network without its exact identity layers, plain or paired.
#[wasm_bindgen]
pub fn shrink_drop_identity_layers(net: &JsNetwork) -> Out<JsNetwork> {
    shrink::drop_identity_layers(&net.0)
        .map(JsNetwork)
        .map_err(refused)
}

/// The network without the relu units dead on the box; unchanged on the box, no claim off it.
#[wasm_bindgen]
pub fn shrink_drop_dead(net: &JsNetwork, r#box: JsValue) -> Out<JsNetwork> {
    shrink::drop_dead(&net.0, &ranges(&r#box)?)
        .map(JsNetwork)
        .map_err(refused)
}

// know.bound

/// A box: one `[lo, hi]` per input, exact.
fn ranges(v: &JsValue) -> Out<Vec<bound::Range>> {
    list(v, "a box")?
        .iter()
        .map(|r| exact_pair(r, "a range"))
        .collect()
}

/// Whether the decision at `x` survives rounding every weight and bias by at most `delta`: its
/// output's lower bound strictly above every other's upper bound, so a tie is never safe.
#[wasm_bindgen]
pub fn bound_decision_safe(net: &JsNetwork, x: JsValue, delta: JsValue) -> Out<bool> {
    bound::decision_safe(&net.0, &exacts(&x)?, &exact(&delta)?).map_err(refused)
}

/// Each relu layer's units as `"dead"`, `"active"` or `"unstable"` over the box; `null` for a
/// layer that is not relu.
#[wasm_bindgen]
pub fn bound_unit_status(net: &JsNetwork, r#box: JsValue) -> Out<Array> {
    let status = bound::unit_status(&net.0, &ranges(&r#box)?).map_err(refused)?;
    Ok(status
        .into_iter()
        .map(|layer| match layer {
            Some(units) => units.iter().map(|u| s(u.name())).collect::<Array>().into(),
            None => JsValue::NULL,
        })
        .collect())
}

/// Exact ranges as `[lo, hi]` texts.
fn ranges_out(rs: &[bound::Range]) -> JsValue {
    rs.iter()
        .map(|(lo, hi)| tuple(&[exact_out(lo), exact_out(hi)]))
        .collect::<Array>()
        .into()
}

/// Ranges layer by layer, each as `ranges_out` gives them.
fn layers_out(layers: &[Vec<bound::Range>]) -> JsValue {
    layers
        .iter()
        .map(|l| ranges_out(l))
        .collect::<Array>()
        .into()
}

/// The exact interval of each output over the box, one `[lo, hi]` per input; with `layers`, the
/// pre-activation interval of every layer instead. Refused for a tanh network, a box of the wrong
/// length, or `lo > hi`.
#[wasm_bindgen]
pub fn bound_interval(net: &JsNetwork, r#box: JsValue, layers: Option<bool>) -> Out<JsValue> {
    let domain = ranges(&r#box)?;
    if layers.unwrap_or(false) {
        return bound::interval_layers(&net.0, &domain)
            .map(|l| layers_out(&l))
            .map_err(refused);
    }
    bound::interval(&net.0, &domain)
        .map(|r| ranges_out(&r))
        .map_err(refused)
}

/// The bounds of each output over the box by linear relaxation, back-substituted to the input and
/// intersected with the interval step; with `layers`, every layer's pre-activation bounds. Never
/// looser than `interval`.
#[wasm_bindgen]
pub fn bound_linear(net: &JsNetwork, r#box: JsValue, layers: Option<bool>) -> Out<JsValue> {
    let domain = ranges(&r#box)?;
    if layers.unwrap_or(false) {
        return bound::linear_layers(&net.0, &domain)
            .map(|l| layers_out(&l))
            .map_err(refused);
    }
    bound::linear(&net.0, &domain)
        .map(|r| ranges_out(&r))
        .map_err(refused)
}

/// An objective given as `[coefficients, constant]`: one exact coefficient per output, and a
/// constant.
fn objective(v: &JsValue) -> Out<bound::Objective> {
    let parts = list(v, "an objective")?;
    match parts.as_slice() {
        [g, g0] => Ok((exacts(g)?, exact(g0)?)),
        _ => Err(outside(
            "an objective",
            format!("{} is not [coefficients, constant]", show(v)),
        )),
    }
}

/// A tree node as nested arrays: `["leaf", u]`, `["inactive", u, child]`, `["active", u, child]`
/// or `["branch", active, inactive]`, every multiplier exact text.
fn node_out(node: &bound::Node) -> JsValue {
    match node {
        bound::Node::Leaf(u) => tuple(&[s("leaf"), exacts_out(u)]),
        bound::Node::Inactive(u, c) => tuple(&[s("inactive"), exacts_out(u), node_out(c)]),
        bound::Node::Active(u, c) => tuple(&[s("active"), exacts_out(u), node_out(c)]),
        bound::Node::Branch(a, i) => tuple(&[s("branch"), node_out(a), node_out(i)]),
    }
}

/// A tree node read back from nested arrays; what does not read is a reason, not an error.
fn node_in(v: &JsValue) -> Result<bound::Node, String> {
    if !Array::is_array(v) {
        return Err("a node is not an array".into());
    }
    let parts: Vec<JsValue> = v.unchecked_ref::<Array>().iter().collect();
    let tag = parts
        .first()
        .ok_or("an empty node")?
        .as_string()
        .ok_or("a node's tag is not text")?;
    let mults = |i: usize| -> Result<Vec<Rational>, String> {
        let u = parts
            .get(i)
            .ok_or(format!("a {tag} node has no multipliers"))?;
        exacts(u).map_err(|_| format!("a {tag} node's multipliers are not exact numbers"))
    };
    let child = |i: usize| -> Result<Box<bound::Node>, String> {
        let c = parts
            .get(i)
            .ok_or(format!("a {tag} node is missing a child"))?;
        Ok(Box::new(node_in(c)?))
    };
    let want = |n: usize| {
        if parts.len() == n {
            Ok(())
        } else {
            Err(format!("a {tag} node has {} parts, not {n}", parts.len()))
        }
    };
    match tag.as_str() {
        "leaf" => {
            let n = bound::Node::Leaf(mults(1)?);
            want(2).map(|()| n)
        }
        "inactive" => {
            let n = bound::Node::Inactive(mults(1)?, child(2)?);
            want(3).map(|()| n)
        }
        "active" => {
            let n = bound::Node::Active(mults(1)?, child(2)?);
            want(3).map(|()| n)
        }
        "branch" => {
            let n = bound::Node::Branch(child(1)?, child(2)?);
            want(3).map(|()| n)
        }
        other => Err(format!("a node tagged {other:?}")),
    }
}

/// The leaves branch and bound may open before it is refused, when no `cap` is given.
const CAP: usize = 4096;

/// The exact maximum of `g · y + g0` over the box, by branch and bound, as a certificate:
/// `{bound, x, tree, leaves, branches, fixed}`, the numbers exact texts and the tree nested
/// arrays. `objective` is `[g, g0]`. Refused past `cap` leaves, 4096 unless given.
#[wasm_bindgen]
pub fn bound_complete(
    net: &JsNetwork,
    r#box: JsValue,
    objective: JsValue,
    cap: JsValue,
) -> Out<JsValue> {
    let cap = given(&cap).map(count).transpose()?.unwrap_or(CAP);
    let cert = bound::complete(&net.0, &ranges(&r#box)?, &self::objective(&objective)?, cap)
        .map_err(refused)?;
    let (leaves, branches, fixed) = cert.size();
    let o = Object::new();
    for (key, value) in [
        ("bound", exact_out(&cert.bound)),
        ("x", exacts_out(&cert.x)),
        ("tree", node_out(&cert.tree)),
        ("leaves", n(leaves)),
        ("branches", n(branches)),
        ("fixed", n(fixed)),
    ] {
        Reflect::set(&o, &s(key), &value)?;
    }
    Ok(o.into())
}

/// `["proven", bound]` when `g · y + g0 ≤ c` everywhere on the box, the boundary included, with
/// the exact maximum; otherwise `["counterexample", x]`. `cap` is 4096 unless given.
#[wasm_bindgen]
pub fn bound_query(
    net: &JsNetwork,
    r#box: JsValue,
    objective: JsValue,
    c: JsValue,
    cap: JsValue,
) -> Out<JsValue> {
    let cap = given(&cap).map(count).transpose()?.unwrap_or(CAP);
    let answer = bound::query(
        &net.0,
        &ranges(&r#box)?,
        &self::objective(&objective)?,
        &exact(&c)?,
        cap,
    )
    .map_err(refused)?;
    Ok(match answer {
        bound::Answer::Proven(b) => tuple(&[s("proven"), exact_out(&b)]),
        bound::Answer::Counterexample(x) => tuple(&[s("counterexample"), exacts_out(&x)]),
    })
}

/// The reasons a certificate fails, checked against the network alone; empty when it holds. The
/// certificate is read by its fields `bound`, `x` and `tree`, as `complete` gives them.
#[wasm_bindgen]
pub fn bound_verify(
    net: &JsNetwork,
    r#box: JsValue,
    objective: JsValue,
    certificate: JsValue,
) -> Out<Vec<String>> {
    let domain = ranges(&r#box)?;
    let objective = self::objective(&objective)?;
    let get = |k: &str| {
        Reflect::get(&certificate, &s(k))
            .ok()
            .filter(|v| given(v).is_some())
    };
    let Some(bound) = get("bound").and_then(|b| exact(&b).ok()) else {
        return Ok(vec!["the certificate has no exact bound".into()]);
    };
    let Some(x) = get("x").and_then(|x| exacts(&x).ok()) else {
        return Ok(vec!["the certificate has no exact point x".into()]);
    };
    let tree = match get("tree")
        .ok_or_else(|| "the certificate has no tree".to_string())
        .and_then(|t| node_in(&t))
    {
        Ok(t) => t,
        Err(reason) => return Ok(vec![format!("the tree does not read: {reason}")]),
    };
    let cert = bound::Certificate { bound, x, tree };
    bound::verify(&net.0, &domain, &objective, &cert).map_err(refused)
}

// know.read

/// A reading: a first-match rule list over `inputs` inputs and `outputs` outputs, read from its
/// text, `new RuleList(text, inputs, outputs)`. `String(list)` is its text; two readings are
/// equal when their normal forms are.
#[wasm_bindgen(js_name = RuleList)]
pub struct JsRuleList(read::RuleList);

#[wasm_bindgen(js_class = RuleList)]
impl JsRuleList {
    #[wasm_bindgen(constructor)]
    pub fn new(text: &str, inputs: JsValue, outputs: JsValue) -> Out<JsRuleList> {
        read::RuleList::parse(text, count(&inputs)?, count(&outputs)?)
            .map(JsRuleList)
            .map_err(refused)
    }

    /// A reading from rules as `compileRules` takes them, `[comparisons, action]`; `<=`, `>`
    /// and `==` are read as the two basic comparisons.
    #[wasm_bindgen(js_name = fromRules)]
    pub fn from_rules(
        rules: JsValue,
        default: JsValue,
        inputs: JsValue,
        outputs: JsValue,
    ) -> Out<JsRuleList> {
        read::RuleList::from_rules(
            &rules_in(&rules)?,
            count(&default)?,
            count(&inputs)?,
            count(&outputs)?,
        )
        .map(JsRuleList)
        .map_err(refused)
    }

    /// The lookup table of the points `[x, class]`: one rule for each point whose class is not
    /// `default`.
    pub fn lookup(
        points: JsValue,
        default: JsValue,
        inputs: JsValue,
        outputs: JsValue,
    ) -> Out<JsRuleList> {
        read::RuleList::lookup(
            &labelled(&points, "a lookup")?,
            count(&default)?,
            count(&inputs)?,
            count(&outputs)?,
        )
        .map(JsRuleList)
        .map_err(refused)
    }

    /// The rules as `[comparisons, action]`, each comparison `[coefficients, op, rhs]` with `op`
    /// `">="` or `"<"`, as written, and the numbers exact texts.
    #[wasm_bindgen(getter)]
    pub fn rules(&self) -> Array {
        self.0.rules().iter().map(rule_out).collect()
    }

    #[wasm_bindgen(getter)]
    pub fn default(&self) -> usize {
        self.0.default()
    }

    #[wasm_bindgen(getter)]
    pub fn inputs(&self) -> usize {
        self.0.inputs()
    }

    #[wasm_bindgen(getter)]
    pub fn outputs(&self) -> usize {
        self.0.outputs()
    }

    /// The number of comparisons.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> usize {
        self.0.size()
    }

    /// The normal form: each rule's comparisons sorted and without repeats.
    #[wasm_bindgen(js_name = normalForm)]
    pub fn normal_form(&self) -> JsRuleList {
        JsRuleList(self.0.normal_form())
    }

    /// The answer at `x`, one whole number for each input. A value that is not whole is
    /// `OutsideDomain`: `x <= c` is stored as `x < c + 1`, the same comparison only on whole
    /// numbers, so a reading has no answer between them.
    pub fn decide(&self, x: JsValue) -> Out<usize> {
        self.0.decide(&exacts(&x)?).map_err(refused)
    }

    /// True when the two readings have the same normal form.
    pub fn equals(&self, other: &JsRuleList) -> bool {
        self.0 == other.0
    }

    /// The rule list's text.
    #[wasm_bindgen(js_name = toString)]
    pub fn text(&self) -> String {
        self.0.to_string()
    }
}

/// A reading that may be absent, as `null`.
fn reading_out(r: Option<read::RuleList>) -> JsValue {
    r.map_or(JsValue::NULL, |r| JsRuleList(r).into())
}

/// The grade of a reading of a network on a domain: `[agreement, size]`, the agreement as exact
/// text. A domain holding a value that is not whole is `OutsideDomain`, as a reading has no
/// answer there.
#[wasm_bindgen]
pub fn read_grade(reading: &JsRuleList, net: &JsNetwork, domain: JsValue) -> Out<JsValue> {
    let (a, size) = read::grade(&reading.0, &net.0, &self::domain(&domain)?).map_err(refused)?;
    Ok(tuple(&[exact_out(&a), n(size)]))
}

/// The structure reader: the reading of a network of the compiler's kind, the same for every
/// permutation and positive rescaling of its hidden units, or `null`.
#[wasm_bindgen]
pub fn read_by_structure(net: &JsNetwork) -> Out<JsValue> {
    read::by_structure(&net.0).map(reading_out).map_err(refused)
}

/// The general reader: a reading of any relu network on a finite domain that agrees with it at
/// every point, by structure when the normalized network reads, else the least list of the
/// network's own first-layer steps within `cap` comparisons (6 unless given); `null` when none
/// agrees.
#[wasm_bindgen]
pub fn read_general(net: &JsNetwork, domain: JsValue, cap: JsValue) -> Out<JsValue> {
    let cap = given(&cap)
        .map(count)
        .transpose()?
        .unwrap_or(read::GENERAL_CAP);
    read::general(&net.0, &self::domain(&domain)?, cap)
        .map(reading_out)
        .map_err(refused)
}

/// The smallest reading in a declared class: lists whose comparisons have whole coefficients in
/// `-weight..=weight` (1 unless given), searched by size up to `cap` (6 unless given). Gives
/// `[lower, best, exact]`: no list in the class smaller than `lower` agrees; `best` agrees at
/// every point, or is `null`; and `exact` when `best` has size `lower`. The bound holds for the
/// class only.
#[wasm_bindgen]
pub fn read_smallest(
    net: &JsNetwork,
    domain: JsValue,
    weight: JsValue,
    cap: JsValue,
) -> Out<JsValue> {
    let weight = given(&weight).map(count).transpose()?.unwrap_or(1);
    let cap = given(&cap)
        .map(count)
        .transpose()?
        .unwrap_or(read::GENERAL_CAP);
    let s = read::smallest(&net.0, &self::domain(&domain)?, weight, cap).map_err(refused)?;
    Ok(tuple(&[
        n(s.lower),
        reading_out(s.best),
        JsValue::from_bool(s.exact),
    ]))
}

/// The position reader, the control: the reading of a network exactly as the compiler lays it
/// out, or `null`.
#[wasm_bindgen]
pub fn read_by_position(net: &JsNetwork) -> JsValue {
    reading_out(read::by_position(&net.0))
}

// host.task

/// A problem posed on a table (NB §5): what it gives the programmer, and how an answer is
/// scored. Built by `write`, `repair`, `grow`, `read`, `healthy` or `choose`.
#[wasm_bindgen(js_name = Task)]
pub struct JsTask(task::Task);

#[wasm_bindgen(js_class = Task)]
impl JsTask {
    /// P1: write a network at `arch` (an arch line) for the table's rule, using at most `limit`
    /// weights. `names` is `[input names, output names]`.
    pub fn write(
        table: &JsTable,
        names: JsValue,
        arch: &str,
        limit: JsValue,
        budget: JsValue,
    ) -> Out<JsTask> {
        let parts = list(&names, "the names")?;
        let [i, o] = parts.as_slice() else {
            return Err(outside(
                "the names",
                "they are not [input names, output names]".into(),
            ));
        };
        let (i, o) = (
            strings(i, "the input names")?,
            strings(o, "the output names")?,
        );
        task::Task::write(&table.0, (&i, &o), arch, count(&limit)?, count(&budget)?)
            .map(JsTask)
            .map_err(refused)
    }

    /// P2: repair `faulty`, scored on the report part of `split`. As NB §5 poses P2, the view
    /// gives the faulty network, that one fault exists and the healthy network's aim score, and
    /// never the rule, the inputs' and outputs' names, or the fault's kind or place: what the
    /// network should do is learned only through the oracle.
    pub fn repair(
        table: &JsTable,
        faulty: &JsNetwork,
        budget: JsValue,
        split: &JsSplit,
    ) -> Out<JsTask> {
        task::Task::repair(&table.0, &faulty.0, count(&budget)?, &split.0)
            .map(JsTask)
            .map_err(refused)
    }

    /// P3: grow `net` to `arch`, one unit or one layer larger, keeping its outputs.
    pub fn grow(table: &JsTable, net: &JsNetwork, arch: &str, budget: JsValue) -> Out<JsTask> {
        task::Task::grow(&table.0, &net.0, arch, count(&budget)?)
            .map(JsTask)
            .map_err(refused)
    }

    /// P4: read `net` as a rule.
    pub fn read(table: &JsTable, net: &JsNetwork) -> Out<JsTask> {
        task::Task::read(&table.0, &net.0)
            .map(JsTask)
            .map_err(refused)
    }

    /// P5: the negative control, a network right on the whole table.
    pub fn healthy(table: &JsTable, net: &JsNetwork, budget: JsValue) -> Out<JsTask> {
        task::Task::healthy(&table.0, &net.0, count(&budget)?)
            .map(JsTask)
            .map_err(refused)
    }

    /// P6: keep one of `candidates`, an array of networks (or their texts). The answer is the
    /// kept one's index, a number from 0.
    pub fn choose(table: &JsTable, candidates: JsValue, budget: JsValue) -> Out<JsTask> {
        let nets = list(&candidates, "the candidates")?
            .iter()
            .map(network_of)
            .collect::<Out<Vec<_>>>()?;
        task::Task::choose(&table.0, &nets, count(&budget)?)
            .map(JsTask)
            .map_err(refused)
    }

    /// The kind: `write`, `repair`, `grow`, `read`, `healthy` or `choose`.
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> String {
        self.0.kind().name().into()
    }

    /// The problem's number in NB §5: `P1` to `P6`.
    #[wasm_bindgen(getter)]
    pub fn problem(&self) -> String {
        self.0.kind().problem().into()
    }

    /// The view's bytes, each field as the ledger writes one.
    pub fn bytes(&self) -> Out<Vec<u8>> {
        self.0.bytes().map_err(refused)
    }

    /// The SHA-256 of the view's bytes, in hex.
    pub fn digest(&self) -> Out<String> {
        self.0.digest().map_err(refused)
    }

    /// The programmer's whole view: `[name, value]` pairs in the kind's order.
    pub fn view(&self) -> Out<JsValue> {
        let pairs: Array = self
            .0
            .view()
            .map_err(refused)?
            .iter()
            .map(|(k, v)| tuple(&[s(k), s(v)]))
            .collect();
        Ok(pairs.into())
    }

    /// The score of an answer, exact: an array in the kind's order, or `["refused", reasons]`. A
    /// bad answer is never thrown.
    pub fn score(&self, answer: JsValue) -> Out<JsValue> {
        Ok(verdict(
            &self.0.score(&self::answer(&answer)).map_err(refused)?,
        ))
    }
}

/// An answer as a programmer hands it: a text is a text, a whole number of at least 0 is an
/// index, and anything else is nothing, which the score refuses.
fn answer(v: &JsValue) -> task::Reply {
    if let Some(t) = v.as_string() {
        return task::Reply::Text(t);
    }
    let index = match v.dyn_ref::<BigInt>() {
        Some(b) => digits(b).parse::<usize>().ok(),
        None => v
            .as_f64()
            .and_then(safe_integer)
            .and_then(|i| usize::try_from(i).ok()),
    };
    index.map_or(task::Reply::Nothing, task::Reply::Index)
}

/// A verdict as an array: its figures in the kind's order, or `["refused", reasons]`.
fn verdict(v: &task::Verdict) -> JsValue {
    use task::Verdict as V;
    let b = |x: bool| JsValue::from_bool(x);
    match v {
        V::Write {
            right,
            used,
            within,
        } => tuple(&[exact_out(right), n(*used), b(*within)]),
        V::Repair {
            recovery,
            edit,
            full,
        } => tuple(&[
            recovery.as_ref().map_or(JsValue::NULL, exact_out),
            exact_out(edit),
            b(*full),
        ]),
        V::Grow { unchanged, right } => tuple(&[b(*unchanged), exact_out(right)]),
        V::Read { agreement, size } => tuple(&[exact_out(agreement), n(*size)]),
        V::Healthy { unchanged, damage } => tuple(&[b(*unchanged), exact_out(damage)]),
        V::Choose {
            any_right,
            kept_right,
            chance,
        } => tuple(&[b(*any_right), b(*kept_right), exact_out(chance)]),
        V::Refused(reasons) => {
            let reasons: Array = reasons.iter().map(|r| s(r)).collect();
            tuple(&[s("refused"), reasons.into()])
        }
    }
}

// host.socket

thread_local! {
    /// The prototype of this package's `Recipe`, taken from one made here.
    static RECIPE: JsValue = build::Recipe::parse("ident(1)")
        .map(|r| Object::get_prototype_of(&JsValue::from(JsRecipe(r))).into())
        .unwrap_or(JsValue::NULL);
}

/// Whether `v` is a `Recipe` of this package, as `instanceof` would say: its prototype is the
/// class's. Nothing is taken from `v`, which stays the caller's.
fn is_recipe(v: &JsValue) -> bool {
    v.is_object()
        && RECIPE.with(|p| !p.is_null() && JsValue::from(Object::get_prototype_of(v)) == *p)
}

/// A programmer's answer as JavaScript gives it: a text, read as the task's kind asks; a whole
/// number, a choice; a `Recipe`, or `{recipe}` with a recipe or its text, a recipe, or nothing when
/// it does not read; anything else, nothing. A recipe is taken in both shapes, as Python takes it.
fn submitted(v: &JsValue, kind: task::Kind) -> socket::Answer {
    if let Some(t) = v.as_string() {
        return socket::Answer::text(kind, &t);
    }
    if is_recipe(v) {
        return text_of(v, "a recipe")
            .ok()
            .and_then(|t| build::Recipe::parse(&t).ok())
            .map_or(socket::Answer::Nothing, socket::Answer::Recipe);
    }
    if v.is_object() && !Array::is_array(v) {
        let recipe = Reflect::get(v, &s("recipe")).ok();
        let text = recipe.as_ref().and_then(|r| text_of(r, "a recipe").ok());
        return text
            .and_then(|t| build::Recipe::parse(&t).ok())
            .map_or(socket::Answer::Nothing, socket::Answer::Recipe);
    }
    match answer(v) {
        task::Reply::Index(i) => socket::Answer::Choice(i),
        _ => socket::Answer::Nothing,
    }
}

/// An answer as JavaScript takes it back: a text, `{recipe}`, a number, or `null`.
fn answer_out(a: &socket::Answer) -> Out<JsValue> {
    use socket::Answer as A;
    Ok(match a {
        A::Network(t) | A::Edit(t) | A::Reading(t) => s(t),
        A::Recipe(r) => {
            let o = Object::new();
            Reflect::set(&o, &s("recipe"), &s(&r.to_string()))?;
            o.into()
        }
        A::Choice(i) => n(*i),
        A::Nothing => JsValue::NULL,
    })
}

/// An answer read back by its form and value, as `Outcome` gives them.
fn answer_of(form: &str, v: &JsValue) -> Out<socket::Answer> {
    use socket::Answer as A;
    Ok(match form {
        "network" => A::Network(text_of(v, "a network")?),
        "edit" => A::Edit(text_of(v, "an edit")?),
        "reading" => A::Reading(text_of(v, "a reading")?),
        "recipe" => A::Recipe(
            build::Recipe::parse(&text_of(&Reflect::get(v, &s("recipe"))?, "a recipe")?)
                .map_err(refused)?,
        ),
        "choice" => A::Choice(count(v)?),
        "nothing" => A::Nothing,
        other => {
            return Err(outside(
                "an outcome",
                format!("{other:?} is not an answer's form"),
            ))
        }
    })
}

/// What a session gives back: the `answer` as given, its `form`, its `verdict` (an array in the
/// kind's order, or `["refused", reasons]`), the scored `calls` spent, and the `view`'s digest.
#[wasm_bindgen(js_name = Outcome)]
pub struct JsOutcome(socket::Outcome);

#[wasm_bindgen(js_class = Outcome)]
impl JsOutcome {
    /// The answer: a text for a network, an edit or a reading, `{recipe}`, a number for a choice,
    /// or `null`.
    #[wasm_bindgen(getter)]
    pub fn answer(&self) -> Out<JsValue> {
        answer_out(&self.0.answer)
    }

    /// The answer's form: `network`, `edit`, `recipe`, `reading`, `choice` or `nothing`.
    #[wasm_bindgen(getter)]
    pub fn form(&self) -> String {
        self.0.answer.form().to_string()
    }

    /// The verdict, exact: an array in the kind's order, or `["refused", reasons]`.
    #[wasm_bindgen(getter)]
    pub fn verdict(&self) -> JsValue {
        verdict(&self.0.verdict)
    }

    /// The scored calls spent.
    #[wasm_bindgen(getter)]
    pub fn calls(&self) -> u32 {
        self.0.calls
    }

    /// The digest of the view shown.
    #[wasm_bindgen(getter)]
    pub fn view(&self) -> String {
        self.0.view.clone()
    }
}

/// What the reader gives back: the four outcomes (`network`, `twin`, `copy`, `random`), whether
/// the copy reads the same, whether the random network has a reading within the cap, whether the
/// answer on it is right, and the order the four were posed in.
#[wasm_bindgen(js_name = Readings)]
pub struct JsReadings(socket::Readings);

#[wasm_bindgen(js_class = Readings)]
impl JsReadings {
    /// The network's outcome.
    #[wasm_bindgen(getter)]
    pub fn network(&self) -> JsOutcome {
        JsOutcome(self.0.network.clone())
    }

    /// The relabelled twin's outcome.
    #[wasm_bindgen(getter)]
    pub fn twin(&self) -> JsOutcome {
        JsOutcome(self.0.twin.clone())
    }

    /// The symmetric copy's outcome.
    #[wasm_bindgen(getter)]
    pub fn copy(&self) -> JsOutcome {
        JsOutcome(self.0.copy.clone())
    }

    /// The random network's outcome.
    #[wasm_bindgen(getter)]
    pub fn random(&self) -> JsOutcome {
        JsOutcome(self.0.random.clone())
    }

    /// Whether the copy's reading is the network's.
    #[wasm_bindgen(getter)]
    pub fn same(&self) -> bool {
        self.0.same
    }

    /// Whether the exact reader finds a reading of the random network within the cap.
    #[wasm_bindgen(getter)]
    pub fn exists(&self) -> bool {
        self.0.exists
    }

    /// Whether the answer on the random network is right.
    #[wasm_bindgen(getter, js_name = "randomRight")]
    pub fn random_right(&self) -> bool {
        self.0.random_right
    }

    /// The names of the four, in the order they were posed.
    #[wasm_bindgen(getter)]
    pub fn order(&self) -> Vec<String> {
        self.0
            .order
            .iter()
            .map(|&i| socket::READER_NETWORKS[i].to_string())
            .collect()
    }
}

fn submitted_already() -> JsValue {
    outside("a session", "the answer has been submitted".into())
}

/// A task posed in a setting (`"once"`, `"budgeted"`, `"recipe"` or `"healthy"`) on a host of its
/// own, made from the host's arguments: `new Session(setting, task, table, parts, budget, {batch,
/// mode, seed, maxParams})`. The caller drives it, with no call outward: show `view` to the
/// programmer, `offer` the candidates it sends and `score` them in any order or at once, then
/// `submit` its answer for its `Outcome`.
#[wasm_bindgen(js_name = socket_Session)]
pub struct JsSocketSession(Option<socket::Session>);

#[wasm_bindgen(js_class = socket_Session)]
impl JsSocketSession {
    #[wasm_bindgen(constructor)]
    pub fn new(
        setting: &str,
        task: &JsTask,
        table: &JsTable,
        parts: &JsSplit,
        budget: &JsBudget,
        options: JsValue,
    ) -> Out<JsSocketSession> {
        let setting: socket::Setting = setting.parse().map_err(refused)?;
        let host = JsHost::new(table, parts, budget, options)?;
        let host = Rc::try_unwrap(host.0)
            .map_err(|_| outside("a session", "its host is held elsewhere".into()))?
            .into_inner();
        socket::Session::start(setting, &task.0, host)
            .map(|s| JsSocketSession(Some(s)))
            .map_err(refused)
    }

    fn session(&self) -> Out<&socket::Session> {
        self.0.as_ref().ok_or_else(submitted_already)
    }

    /// The setting's name.
    #[wasm_bindgen(getter)]
    pub fn setting(&self) -> Out<String> {
        Ok(self.session()?.setting().name().to_string())
    }

    /// The view's bytes, for the programmer.
    #[wasm_bindgen(getter)]
    pub fn view(&self) -> Out<Vec<u8>> {
        Ok(self.session()?.view().to_vec())
    }

    /// The view's digest.
    #[wasm_bindgen(getter)]
    pub fn digest(&self) -> Out<String> {
        Ok(self.session()?.digest().to_string())
    }

    /// The scored calls spent since the start.
    #[wasm_bindgen(getter)]
    pub fn calls(&self) -> Out<u32> {
        Ok(self.session()?.calls())
    }

    /// The scored calls left.
    #[wasm_bindgen(getter)]
    pub fn remaining(&self) -> Out<u32> {
        Ok(self.session()?.remaining())
    }

    /// Offers a candidate (a `Network`, a text, or plain layers) for a call: its gates, its place
    /// in the budget and its batch are fixed now.
    pub fn offer(&mut self, candidate: JsValue) -> Out<JsTicket> {
        let session = self.0.as_mut().ok_or_else(submitted_already)?;
        Ok(JsTicket::of(session.offer(&self::candidate(&candidate))))
    }

    /// The answer to an offered call: `[score, failed]`, or its refusal thrown. It changes
    /// nothing, so tickets may be scored in any order or at once.
    pub fn score(&self, ticket: &JsTicket) -> Out<JsValue> {
        let session = self.session()?;
        evaluated(ticket.answer(|t| session.score(t)))
    }

    /// Submits the one answer (a text, a number for a choice, a `Recipe` or `{recipe}`, or
    /// `null`), and ends the session.
    pub fn submit(&mut self, answer: JsValue) -> Out<JsOutcome> {
        let session = self.0.take().ok_or_else(submitted_already)?;
        let answer = submitted(&answer, session.kind());
        session.submit(answer).map(JsOutcome).map_err(refused)
    }
}

/// The index of a reader's network by its name.
fn reader_index(name: &str) -> Out<usize> {
    socket::READER_NETWORKS
        .iter()
        .position(|n| *n == name)
        .ok_or_else(|| {
            outside(
                "a socket",
                format!("{name:?} is not one of network, twin, copy and random"),
            )
        })
}

/// The reader setting driven by the caller: `new Reader(task, seed, cap)`, with the four
/// networks (`network`, `twin`, `copy`, `random`), the `order` to pose them in, drawn from
/// `seed`, and whether the random one has a reading within `cap`, all fixed at the start.
/// `view(name)` gives a network's view, and `submit({network, twin, copy, random})` the
/// `Readings` for the answers; a name not given is answered with nothing.
#[wasm_bindgen(js_name = Reader)]
pub struct JsReader(socket::Reader);

#[wasm_bindgen(js_class = Reader)]
impl JsReader {
    #[wasm_bindgen(constructor)]
    pub fn new(task: &JsTask, seed: JsValue, cap: JsValue) -> Out<JsReader> {
        let cap = match given(&cap) {
            None => read::GENERAL_CAP,
            Some(c) => count(c)?,
        };
        socket::Reader::start(&task.0, seed::Seed(count(&seed)?), cap)
            .map(JsReader)
            .map_err(refused)
    }

    /// The names of the four, in the order to pose them.
    #[wasm_bindgen(getter)]
    pub fn order(&self) -> Vec<String> {
        self.0
            .order()
            .iter()
            .map(|&i| socket::READER_NETWORKS[i].to_string())
            .collect()
    }

    /// The view of the network named `name`.
    pub fn view(&self, name: &str) -> Out<Vec<u8>> {
        self.0.view(reader_index(name)?).map_err(refused)
    }

    /// The readings for the answers, an object from each network's name to its answer.
    pub fn submit(&self, answers: JsValue) -> Out<JsReadings> {
        let mut given_answers = [
            socket::Answer::Nothing,
            socket::Answer::Nothing,
            socket::Answer::Nothing,
            socket::Answer::Nothing,
        ];
        if !answers.is_object() || Array::is_array(&answers) {
            return Err(outside(
                "a socket",
                format!("{} is not an object of answers", show(&answers)),
            ));
        }
        for key in Object::keys(answers.unchecked_ref::<Object>()).iter() {
            let name = key.as_string().unwrap_or_default();
            let value = Reflect::get(&answers, &key)?;
            given_answers[reader_index(&name)?] = submitted(&value, task::Kind::Read);
        }
        self.0
            .clone()
            .submit(given_answers)
            .map(JsReadings)
            .map_err(refused)
    }
}

// host.protocol

/// A protocol run, as kept: its seed, the calls declared before it, the order, every call as
/// `[repeat, slot, position, arm, view digest, answer digest, spent, member]`, and each arm's
/// judgement: `[successes, repeats, first reason]` for P1 and P3, `[successes, repeats, first
/// reason, network right, copy right, twin right]` for P4, and `[tag, unmet, figures]` for P2, P5
/// and P6. `bytes()` keeps it, and `Record.read` reads it back in any process.
#[wasm_bindgen(js_name = Record)]
pub struct JsRecord(protocol::Record);

fn optional(v: &Option<String>) -> JsValue {
    v.as_deref().map_or(JsValue::NULL, s)
}

fn judged(v: &fastwsp::measure::stat::Verdict) -> JsValue {
    let unmet: Array = v
        .unmet
        .iter()
        .map(|(condition, reason)| tuple(&[s(condition), s(reason)]))
        .collect();
    let figures = v.figures.as_deref().map_or(JsValue::NULL, exacts_out);
    tuple(&[s(v.tag), unmet.into(), figures])
}

#[wasm_bindgen(js_class = Record)]
impl JsRecord {
    /// The run's seed.
    #[wasm_bindgen(getter)]
    pub fn seed(&self) -> u64 {
        self.0.seed.0
    }

    /// The calls the server answered before the run, as declared.
    #[wasm_bindgen(getter)]
    pub fn before(&self) -> u64 {
        self.0.before
    }

    /// The arms' order in each repeat.
    #[wasm_bindgen(getter)]
    pub fn order(&self) -> Array {
        self.0.order.iter().map(|o| indices_out(o)).collect()
    }

    /// Every call, in the order made.
    #[wasm_bindgen(getter)]
    pub fn calls(&self) -> Array {
        self.0
            .calls
            .iter()
            .map(|c| {
                tuple(&[
                    n(c.repeat),
                    n(c.slot),
                    JsValue::from(c.position),
                    s(&c.arm),
                    s(&c.view),
                    s(&c.answer),
                    JsValue::from(c.spent),
                    c.member.map_or(JsValue::NULL, s),
                ])
            })
            .collect()
    }

    /// Each arm's name with its judgement.
    #[wasm_bindgen(getter)]
    pub fn judgements(&self) -> Out<Array> {
        self.0
            .judgements
            .iter()
            .map(|(name, j)| {
                let value = match j {
                    protocol::Judgement::Tally {
                        successes,
                        repeats,
                        first,
                    } => tuple(&[n(*successes), n(*repeats), optional(first)]),
                    protocol::Judgement::Members {
                        successes,
                        repeats,
                        first,
                        network,
                        copy,
                        twin,
                    } => tuple(&[
                        n(*successes),
                        n(*repeats),
                        optional(first),
                        n(*network),
                        n(*copy),
                        n(*twin),
                    ]),
                    protocol::Judgement::Verdict(v) => judged(v),
                    other => {
                        return Err(outside(
                            "a run's record",
                            format!("this release does not know the judgement {other:?}"),
                        ))
                    }
                };
                Ok(tuple(&[s(name), value]))
            })
            .collect()
    }

    /// The run as ledger fields, each `<name> SP <byte length> LF <value> LF`: everything the
    /// record holds, judgements too. `Record.read` reads the bytes back, in any process.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex: the run's name.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A record read back from `bytes()`, so `replay(a, Record.read(kept))` checks a kept run.
    /// Refused with `OutsideDomain`, naming the first field that does not read, and for bytes
    /// that do not write back to themselves.
    pub fn read(data: &[u8]) -> Out<JsRecord> {
        protocol::Record::read(data).map(JsRecord).map_err(refused)
    }

    /// True when the two records are the same run, call for call.
    pub fn equals(&self, other: &JsRecord) -> bool {
        self.0 == other.0
    }
}

/// The arms' order in each repeat: a cyclic Latin square drawn on the stream `protocol.order`.
#[wasm_bindgen]
pub fn protocol_order(seed: JsValue, k: JsValue, repeats: JsValue) -> Out<JsValue> {
    let order = protocol::order(seed::Seed(count(&seed)?), count(&k)?, count(&repeats)?)
        .map_err(refused)?;
    Ok(order
        .iter()
        .map(|o| indices_out(o))
        .collect::<Array>()
        .into())
}

/// Whether `b` replays `a`: `["yes", equal answers]` or `["no", the first difference]`. It is the
/// same run only with the same seed, `before` and order, then the same calls in the same order; a
/// run on another seed is another run, even where its order coincides.
#[wasm_bindgen]
pub fn protocol_replay(a: &JsRecord, b: &JsRecord) -> JsValue {
    match protocol::replay(&a.0, &b.0) {
        protocol::Replay::Yes(k) => tuple(&[s("yes"), n(k)]),
        protocol::Replay::No(why) => tuple(&[s("no"), s(&why)]),
    }
}

/// A protocol run settled before its first call: every refusal of a run, the order, and each
/// call's place, arm, member and view. `calls` lists them as `[repeat, slot, position, arm, view,
/// member]`; `start(i)` is call i's `Session`, on a fresh host of its own; `judge(plan, outcomes)`
/// makes the run's `Record` from one outcome for each call, however they were made.
#[wasm_bindgen(js_name = Plan)]
pub struct JsPlan(protocol::Plan);

#[wasm_bindgen(js_class = Plan)]
impl JsPlan {
    /// Every call, in the order a run makes them.
    #[wasm_bindgen(getter)]
    pub fn calls(&self) -> Array {
        self.0
            .calls()
            .iter()
            .map(|c| {
                tuple(&[
                    n(c.repeat),
                    n(c.slot),
                    JsValue::from_f64(c.position as f64),
                    s(&c.arm),
                    s(&c.view),
                    c.member.map_or(JsValue::NULL, s),
                ])
            })
            .collect()
    }

    /// The arms' order in each repeat.
    #[wasm_bindgen(getter)]
    pub fn order(&self) -> Array {
        self.0.order().iter().map(|row| indices_out(row)).collect()
    }

    /// Call `call`'s session: its task on a fresh host, in the zero-feedback setting at budget 0
    /// and the budgeted one otherwise.
    pub fn start(&self, call: JsValue) -> Out<JsSocketSession> {
        self.0
            .start(count(&call)?)
            .map(|s| JsSocketSession(Some(s)))
            .map_err(refused)
    }
}

/// The plan of a protocol run: a run's refusals, before any call. `arms` are the arms' names;
/// `rule` is a `SuccessRule` or its text.
#[wasm_bindgen]
pub fn protocol_plan(
    task: &JsTask,
    rule: JsValue,
    recorded: &str,
    arms: JsValue,
    repeats: JsValue,
    seed: JsValue,
    before: JsValue,
) -> Out<JsPlan> {
    let names = strings(&arms, "the arms' names")?;
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let before = given(&before).map(count).transpose()?.unwrap_or(0);
    protocol::plan(
        &task.0,
        &rule_of(&rule)?,
        recorded,
        &names,
        count(&repeats)?,
        seed::Seed(count(&seed)?),
        before,
    )
    .map(JsPlan)
    .map_err(refused)
}

/// The record of a planned run from its calls' outcomes, one for each call in `plan.calls`'s
/// order, each an `Outcome` or an object with its fields: the report pass, the controls and the
/// judgements, as a run gives them.
#[wasm_bindgen]
pub fn protocol_judge(plan: &JsPlan, outcomes: JsValue) -> Out<JsRecord> {
    let given = list(&outcomes, "a list of outcomes")?;
    let mut read = Vec::with_capacity(given.len());
    for (i, o) in given.iter().enumerate() {
        let form = text_of(&Reflect::get(o, &s("form"))?, "a form")?;
        let answer = answer_of(&form, &Reflect::get(o, &s("answer"))?)?;
        let verdict = plan.0.task(i).and_then(|t| t.score(&answer.reply()));
        read.push(socket::Outcome {
            verdict: verdict.map_err(refused)?,
            answer,
            calls: count(&Reflect::get(o, &s("calls"))?)?,
            view: text_of(&Reflect::get(o, &s("view"))?, "a view")?,
        });
    }
    protocol::judge(&plan.0, &read)
        .map(JsRecord)
        .map_err(refused)
}

// measure.stat

/// Answers, each a class index or `null` for an abstention.
fn answers(v: &JsValue) -> Out<Vec<Option<usize>>> {
    list(v, "a list of answers")?
        .iter()
        .map(|a| {
            if a.is_null() {
                Ok(None)
            } else {
                count(a).map(Some)
            }
        })
        .collect()
}

fn keys(v: &JsValue) -> Out<Vec<usize>> {
    list(v, "a list of keys")?.iter().map(count).collect()
}

/// Counts `answers` against `key`, item by item, where `null` is an abstention:
/// `{right, wrong, asked, coverage, risk}`, with the exact shares as texts and `risk` `null` when
/// nothing was answered.
#[wasm_bindgen(unchecked_return_type = "Selective")]
pub fn stat_selective(answers: JsValue, key: JsValue) -> Out<JsValue> {
    let got = stat::selective(&self::answers(&answers)?, &keys(&key)?).map_err(refused)?;
    selective_out(&got)
}

#[wasm_bindgen(typescript_custom_section)]
const SELECTIVE: &str = r#"
/** What a classifier that may abstain did, as `selective` and `SelectiveFold.result` give it: the
 * counts `right`, `wrong` and `asked`, with `coverage`, the share answered, and `risk`, the share
 * of the answers that are wrong (`null` when nothing was answered), as exact texts. A record, as
 * Rust's `Selective` is a struct. */
export type Selective = { right: number; wrong: number; asked: number; coverage: string; risk: string | null };
"#;

/// A count as `selective` gives it: `{right, wrong, asked, coverage, risk}`, typed `Selective`.
fn selective_out(got: &stat::Selective) -> Out<JsValue> {
    let o = Object::new();
    Reflect::set(&o, &s("right"), &JsValue::from_f64(got.right as f64))?;
    Reflect::set(&o, &s("wrong"), &JsValue::from_f64(got.wrong as f64))?;
    Reflect::set(&o, &s("asked"), &JsValue::from_f64(got.asked as f64))?;
    Reflect::set(&o, &s("coverage"), &exact_out(&got.coverage))?;
    Reflect::set(
        &o,
        &s("risk"),
        &got.risk.as_ref().map_or(JsValue::NULL, exact_out),
    )?;
    Ok(o.into())
}

/// Compares two classifiers that may abstain on the same items, right beating asked and asked
/// beating wrong: `[wins, losses]` of `a` against `b`.
#[wasm_bindgen]
pub fn stat_selective_paired(a: JsValue, b: JsValue, key: JsValue) -> Out<JsValue> {
    let (wins, losses) =
        stat::selective_paired(&answers(&a)?, &answers(&b)?, &keys(&key)?).map_err(refused)?;
    Ok(tuple(&[
        JsValue::from_f64(wins as f64),
        JsValue::from_f64(losses as f64),
    ]))
}

/// `selective` as a fold the caller holds: `add(answer, key)` and `addAll(answers, key)` add
/// items, `null` an abstention, and `result()` is `{right, wrong, asked, coverage, risk}` over the
/// items kept, as `selective` gives it. `keep` is `"all"` when none is given, or `only` with a
/// filter on `form` (answer or ask), `outcome` or `class`; `seen` and `kept` count the items.
/// `bytes()`, `digest()` and `SelectiveFold.read(data)` write it, name it and read it back.
#[wasm_bindgen(js_name = SelectiveFold)]
pub struct JsSelectiveFold(stat::SelectiveFold);

#[wasm_bindgen(js_class = SelectiveFold)]
impl JsSelectiveFold {
    #[wasm_bindgen(constructor)]
    pub fn new(keep: Option<String>) -> Out<JsSelectiveFold> {
        stat::SelectiveFold::new(keep_of(keep)?)
            .map(JsSelectiveFold)
            .map_err(refused)
    }

    /// Adds one item: its answer, `null` for an abstention, and its key.
    pub fn add(&mut self, answer: JsValue, key: JsValue) -> Out<()> {
        let answer = given(&answer).map(count).transpose()?;
        self.0.add(answer, count(&key)?).map_err(refused)
    }

    /// Adds every item of the arrays, in order; arrays that differ in length add none.
    #[wasm_bindgen(js_name = addAll)]
    pub fn add_all(&mut self, answers: JsValue, key: JsValue) -> Out<()> {
        self.0
            .add_all(&self::answers(&answers)?, &keys(&key)?)
            .map_err(refused)
    }

    /// Adds every item of `other`, a fold of the same policy.
    pub fn merge(&mut self, other: &JsSelectiveFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// The measures of the items kept.
    #[wasm_bindgen(unchecked_return_type = "Selective")]
    pub fn result(&self) -> Out<JsValue> {
        selective_out(&self.0.result().map_err(refused)?)
    }

    #[wasm_bindgen(getter)]
    pub fn seen(&self) -> f64 {
        self.0.seen() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn kept(&self) -> f64 {
        self.0.kept() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn keep(&self) -> String {
        self.0.keep().to_string()
    }

    /// The fold as ledger fields: `record selective-fold`, `keep`, `right`, `wrong`, `asked` and
    /// `seen`. `SelectiveFold.read` reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have.
    pub fn read(data: &[u8]) -> Out<JsSelectiveFold> {
        stat::SelectiveFold::read(data)
            .map(JsSelectiveFold)
            .map_err(refused)
    }
}

/// `selectivePaired` as a fold the caller holds: `add(a, b, key)` and `addAll(a, b, key)` add
/// items, and `result()` is `[wins, losses]` of `a` against `b` over the items kept. `keep` is
/// `"all"` when none is given, or `only class c`; `seen` and `kept` count the items. `bytes()`,
/// `digest()` and `SelectivePairedFold.read(data)` write it, name it and read it back.
#[wasm_bindgen(js_name = SelectivePairedFold)]
pub struct JsSelectivePairedFold(stat::SelectivePairedFold);

#[wasm_bindgen(js_class = SelectivePairedFold)]
impl JsSelectivePairedFold {
    #[wasm_bindgen(constructor)]
    pub fn new(keep: Option<String>) -> Out<JsSelectivePairedFold> {
        stat::SelectivePairedFold::new(keep_of(keep)?)
            .map(JsSelectivePairedFold)
            .map_err(refused)
    }

    /// Adds one item: the answers of `a` and `b`, `null` for an abstention, and its key.
    pub fn add(&mut self, a: JsValue, b: JsValue, key: JsValue) -> Out<()> {
        let a = given(&a).map(count).transpose()?;
        let b = given(&b).map(count).transpose()?;
        self.0.add(a, b, count(&key)?).map_err(refused)
    }

    /// Adds every item of the arrays, in order; arrays that differ in length add none.
    #[wasm_bindgen(js_name = addAll)]
    pub fn add_all(&mut self, a: JsValue, b: JsValue, key: JsValue) -> Out<()> {
        self.0
            .add_all(&answers(&a)?, &answers(&b)?, &keys(&key)?)
            .map_err(refused)
    }

    /// Adds every item of `other`, a fold of the same policy.
    pub fn merge(&mut self, other: &JsSelectivePairedFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// `[wins, losses]` of `a` against `b` over the items kept.
    pub fn result(&self) -> Out<JsValue> {
        let (wins, losses) = self.0.result().map_err(refused)?;
        Ok(tuple(&[
            JsValue::from_f64(wins as f64),
            JsValue::from_f64(losses as f64),
        ]))
    }

    #[wasm_bindgen(getter)]
    pub fn seen(&self) -> f64 {
        self.0.seen() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn kept(&self) -> f64 {
        self.0.kept() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn keep(&self) -> String {
        self.0.keep().to_string()
    }

    /// The fold as ledger fields: `record selective-pair-fold`, `keep`, `wins`, `losses`, `kept`
    /// and `seen`. `SelectivePairedFold.read` reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have.
    pub fn read(data: &[u8]) -> Out<JsSelectivePairedFold> {
        stat::SelectivePairedFold::read(data)
            .map(JsSelectivePairedFold)
            .map_err(refused)
    }
}

/// What one item got from a classifier that may abstain: `new Reply("answer", c)`, an ask
/// `new Reply("ask", lean, tie)` whose lean may be `null`, or `new Reply("nothing")`. `form` is
/// `answer`, `ask` or `nothing`; `choice` is the class an answer names or an ask leans to, or
/// `null`; `tie` is whether an ask leans only on a tie.
#[wasm_bindgen(js_name = Reply)]
pub struct JsReply(stat::Reply);

#[wasm_bindgen(js_class = Reply)]
impl JsReply {
    #[wasm_bindgen(constructor)]
    pub fn new(form: String, choice: JsValue, tie: Option<bool>) -> Out<JsReply> {
        let choice = given(&choice).map(count).transpose()?;
        stat::Reply::new(&form, choice, tie.unwrap_or(false))
            .map(JsReply)
            .map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn form(&self) -> String {
        self.0.form().into()
    }

    #[wasm_bindgen(getter)]
    pub fn choice(&self) -> JsValue {
        self.0.choice().map_or(JsValue::NULL, n)
    }

    #[wasm_bindgen(getter)]
    pub fn tie(&self) -> bool {
        self.0.tie()
    }

    /// The reply as ledger fields: `form`, `class` (the class, the lean or `-`) and, for an ask,
    /// `tie` (`yes` or `no`). A list's bytes are its replies' bytes joined, and `Reply.readAll`
    /// reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The replies the bytes hold, in order: refused with `OutsideDomain`, naming the first field
    /// that does not read, and as `new Reply` refuses a reply.
    #[wasm_bindgen(js_name = readAll)]
    pub fn read_all(data: &[u8]) -> Out<Vec<JsReply>> {
        stat::Reply::read_all(data)
            .map(|r| r.into_iter().map(JsReply).collect())
            .map_err(refused)
    }
}

/// A reply given as a `Reply`, or as any object with its `form`, `choice` and `tie`.
fn reply_of(v: &JsValue) -> Out<stat::Reply> {
    const WHAT: &str = "a reply";
    if !v.is_object() || Array::is_array(v) {
        return Err(outside(WHAT, format!("{} is not a reply", show(v))));
    }
    let form = Reflect::get(v, &s("form"))?
        .as_string()
        .ok_or_else(|| outside(WHAT, "it has no form".into()))?;
    let choice = Reflect::get(v, &s("choice"))?;
    let choice = given(&choice).map(count).transpose()?;
    let tie = Reflect::get(v, &s("tie"))?;
    let tie = match given(&tie) {
        None => false,
        Some(t) => t
            .as_bool()
            .ok_or_else(|| outside(WHAT, format!("its tie {} is not true or false", show(t))))?,
    };
    stat::Reply::new(&form, choice, tie).map_err(refused)
}

fn replies(v: &JsValue) -> Out<Vec<stat::Reply>> {
    list(v, "a list of replies")?.iter().map(reply_of).collect()
}

/// The reply of a network at `x`: the answer `decideOrAbstain` gives, or an ask that leans to
/// `decide`'s class, with `tie` when the two largest outputs are equal. `mode` is `"exact"` when
/// none is given, or `"float"`.
#[wasm_bindgen]
pub fn stat_reply(
    net: &JsNetwork,
    x: JsValue,
    margin: JsValue,
    mode: Option<String>,
) -> Out<JsReply> {
    let mode = net::Mode::named(mode.as_deref().unwrap_or("exact"), None).map_err(refused)?;
    stat::reply(&net.0, &exacts(&x)?, &exact(&margin)?, mode)
        .map(JsReply)
        .map_err(refused)
}

/// What a classifier that may abstain did, keeping each ask's lean: the counts `right`, `wrong`,
/// `asked`, `nothing`, `askedWithLean`, `askedWithoutLean`, `askedOnTie` and `askedLeanRight`;
/// `topRight` with its divisor `topOf`; and `coverage` and `risk` over the items that are not
/// nothing, as exact texts or `null`.
#[wasm_bindgen(js_name = SelectiveLean)]
pub struct JsSelectiveLean(stat::SelectiveLean);

#[wasm_bindgen(js_class = SelectiveLean)]
impl JsSelectiveLean {
    #[wasm_bindgen(getter)]
    pub fn right(&self) -> f64 {
        self.0.right as f64
    }

    #[wasm_bindgen(getter)]
    pub fn wrong(&self) -> f64 {
        self.0.wrong as f64
    }

    #[wasm_bindgen(getter)]
    pub fn asked(&self) -> f64 {
        self.0.asked as f64
    }

    #[wasm_bindgen(getter)]
    pub fn nothing(&self) -> f64 {
        self.0.nothing as f64
    }

    #[wasm_bindgen(getter = askedWithLean)]
    pub fn asked_with_lean(&self) -> f64 {
        self.0.asked_with_lean as f64
    }

    #[wasm_bindgen(getter = askedWithoutLean)]
    pub fn asked_without_lean(&self) -> f64 {
        self.0.asked_without_lean as f64
    }

    #[wasm_bindgen(getter = askedOnTie)]
    pub fn asked_on_tie(&self) -> f64 {
        self.0.asked_on_tie as f64
    }

    #[wasm_bindgen(getter = askedLeanRight)]
    pub fn asked_lean_right(&self) -> f64 {
        self.0.asked_lean_right as f64
    }

    #[wasm_bindgen(getter = topRight)]
    pub fn top_right(&self) -> f64 {
        self.0.top_right as f64
    }

    #[wasm_bindgen(getter = topOf)]
    pub fn top_of(&self) -> f64 {
        self.0.top_of as f64
    }

    #[wasm_bindgen(getter)]
    pub fn coverage(&self) -> JsValue {
        self.0.coverage.as_ref().map_or(JsValue::NULL, exact_out)
    }

    #[wasm_bindgen(getter)]
    pub fn risk(&self) -> JsValue {
        self.0.risk.as_ref().map_or(JsValue::NULL, exact_out)
    }
}

/// `selectiveLean` as a fold the caller holds: `add(reply, key)` and `addAll(replies, key)` add
/// items, `merge(other)` adds another fold's, and `result()` is `selectiveLean` over the items
/// kept, however they were split. `keep` is `"all"` when none is given, or `only` with a filter on
/// `form`, `outcome` or `class`; `seen` and `kept` count the items, and `items` is `seen`.
/// `bytes()`, `digest()` and `SelectiveLeanFold.read(data)` write it, name it and read it back.
#[wasm_bindgen(js_name = SelectiveLeanFold)]
pub struct JsSelectiveLeanFold(stat::SelectiveLeanFold);

#[wasm_bindgen(js_class = SelectiveLeanFold)]
impl JsSelectiveLeanFold {
    #[wasm_bindgen(constructor)]
    pub fn new(keep: Option<String>) -> Out<JsSelectiveLeanFold> {
        stat::SelectiveLeanFold::keeping(keep_of(keep)?)
            .map(JsSelectiveLeanFold)
            .map_err(refused)
    }

    /// Adds one item: its reply, a `Reply` or an object with its fields, and its key.
    pub fn add(&mut self, reply: JsValue, key: JsValue) -> Out<()> {
        let reply = reply_of(&reply)?;
        self.0.add(reply, count(&key)?).map_err(refused)
    }

    /// Adds every item of the arrays, in order; arrays that differ in length add none.
    #[wasm_bindgen(js_name = addAll)]
    pub fn add_all(&mut self, replies: JsValue, key: JsValue) -> Out<()> {
        self.0
            .add_all(&self::replies(&replies)?, &keys(&key)?)
            .map_err(refused)
    }

    /// Adds every item of `other`, a fold of the same policy.
    pub fn merge(&mut self, other: &JsSelectiveLeanFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn items(&self) -> f64 {
        self.0.items() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn seen(&self) -> f64 {
        self.0.seen() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn kept(&self) -> f64 {
        self.0.kept() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn keep(&self) -> String {
        self.0.keep().to_string()
    }

    /// The count of the items kept so far.
    pub fn result(&self) -> Out<JsSelectiveLean> {
        self.0.result().map(JsSelectiveLean).map_err(refused)
    }

    /// The fold as ledger fields: `record selective-lean-fold`, `keep`, `right`, `wrong`,
    /// `nothing`, `lean-right`, `lean-wrong`, `no-lean`, `on-tie` and `seen`.
    /// `SelectiveLeanFold.read` reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A fold read back from `bytes()`, to go on as it would have.
    pub fn read(data: &[u8]) -> Out<JsSelectiveLeanFold> {
        stat::SelectiveLeanFold::read(data)
            .map(JsSelectiveLeanFold)
            .map_err(refused)
    }
}

/// Counts `replies`, each a `Reply` or an object with its fields, against `key`, item by item.
#[wasm_bindgen]
pub fn stat_selective_lean(replies: JsValue, key: JsValue) -> Out<JsSelectiveLean> {
    stat::selective_lean(&self::replies(&replies)?, &keys(&key)?)
        .map(JsSelectiveLean)
        .map_err(refused)
}

/// Two classifiers that may abstain, compared item by item under a declared order: `wins`,
/// `losses` and `items`, and beside them `winsWithNothing`, `lossesWithNothing` and
/// `itemsWithNothing`.
#[wasm_bindgen(js_name = SelectiveLeanPaired)]
pub struct JsSelectiveLeanPaired(stat::SelectiveLeanPaired);

#[wasm_bindgen(js_class = SelectiveLeanPaired)]
impl JsSelectiveLeanPaired {
    #[wasm_bindgen(getter)]
    pub fn wins(&self) -> f64 {
        self.0.wins as f64
    }

    #[wasm_bindgen(getter)]
    pub fn losses(&self) -> f64 {
        self.0.losses as f64
    }

    #[wasm_bindgen(getter)]
    pub fn items(&self) -> f64 {
        self.0.items as f64
    }

    #[wasm_bindgen(getter = winsWithNothing)]
    pub fn wins_with_nothing(&self) -> f64 {
        self.0.wins_with_nothing as f64
    }

    #[wasm_bindgen(getter = lossesWithNothing)]
    pub fn losses_with_nothing(&self) -> f64 {
        self.0.losses_with_nothing as f64
    }

    #[wasm_bindgen(getter = itemsWithNothing)]
    pub fn items_with_nothing(&self) -> f64 {
        self.0.items_with_nothing as f64
    }
}

/// Compares `a` against `b` on the same items under `order`, `"right-asked-wrong"` or
/// `"right-or-not"`. Nothing is never right.
#[wasm_bindgen]
pub fn stat_selective_lean_paired(
    a: JsValue,
    b: JsValue,
    key: JsValue,
    #[wasm_bindgen(unchecked_param_type = "\"right-asked-wrong\" | \"right-or-not\"")]
    order: String,
) -> Out<JsSelectiveLeanPaired> {
    let order = chosen::<stat::PairOrder>(&order)?;
    stat::selective_lean_paired(&replies(&a)?, &replies(&b)?, &keys(&key)?, order)
        .map(JsSelectiveLeanPaired)
        .map_err(refused)
}

// measure.oracle

/// The budget: at most `calls` scored calls. `new Budget(0)` is the zero-feedback setting.
#[wasm_bindgen(js_name = Budget)]
pub struct JsBudget(oracle::Budget);

#[wasm_bindgen(js_class = Budget)]
impl JsBudget {
    #[wasm_bindgen(constructor)]
    pub fn new(calls: JsValue) -> Out<JsBudget> {
        Ok(JsBudget(oracle::Budget(count(&calls)?)))
    }

    #[wasm_bindgen(getter)]
    pub fn calls(&self) -> u32 {
        self.0 .0
    }
}

/// Fresh batches of `size ≥ 1` points, drawn with replacement from the aim part.
#[wasm_bindgen(js_name = Batch)]
pub struct JsBatch(oracle::Batch);

#[wasm_bindgen(js_class = Batch)]
impl JsBatch {
    #[wasm_bindgen(constructor)]
    pub fn new(size: JsValue) -> Out<JsBatch> {
        oracle::Batch::new(count(&size)?)
            .map(JsBatch)
            .map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn size(&self) -> usize {
        self.0.size()
    }
}

/// The field `key` of an options object, when the object and the field were given.
fn option(options: &JsValue, key: &str) -> Out<Option<JsValue>> {
    let Some(o) = given(options) else {
        return Ok(None);
    };
    if !o.is_object() || Array::is_array(o) {
        return Err(outside(
            "the options",
            format!("{} is not an object", show(o)),
        ));
    }
    let v = Reflect::get(o, &s(key))?;
    Ok(given(&v).cloned())
}

/// A batch, given as a `Batch` or an object with its `size`.
fn batch_of(v: &JsValue) -> Out<oracle::Batch> {
    if !v.is_object() || Array::is_array(v) {
        return Err(outside("a batch", format!("{} is not a Batch", show(v))));
    }
    oracle::Batch::new(count(&Reflect::get(v, &s("size"))?)?).map_err(refused)
}

/// The mode named by the option `mode`: `"exact"` when none is given, or `"float"`.
fn mode_of(options: &JsValue) -> Out<net::Mode> {
    match option(options, "mode")? {
        None => Ok(net::Mode::Exact),
        Some(m) => {
            let name = m
                .as_string()
                .ok_or_else(|| outside("a mode", format!("{} is not a mode's name", show(&m))))?;
            name.parse().map_err(refused)
        }
    }
}

/// The host of one table and its parts: `new Host(table, parts, budget, {batch, mode, seed,
/// maxParams})`. The programmer is handed only `aim`; the host alone `keeps` on the select part,
/// and the report part is read once.
///
/// `mode` is `"exact"` or `"float"`; with a `batch`, a `seed` is required, and every call scores
/// on a fresh batch drawn from its stream `oracle.batch`. `maxParams` is the size gate's limit,
/// by default the reference's parameter count.
#[wasm_bindgen(js_name = Host)]
pub struct JsHost(Rc<RefCell<oracle::Host>>);

#[wasm_bindgen(js_class = Host)]
impl JsHost {
    #[wasm_bindgen(constructor)]
    pub fn new(
        table: &JsTable,
        parts: &JsSplit,
        budget: &JsBudget,
        options: JsValue,
    ) -> Out<JsHost> {
        let batch = option(&options, "batch")?
            .map(|b| batch_of(&b))
            .transpose()?;
        let seed = option(&options, "seed")?
            .map(|v| count(&v))
            .transpose()?
            .map(seed::Seed);
        let max_params = option(&options, "maxParams")?
            .map(|v| wide_count(&v, "the size gate's limit"))
            .transpose()?;
        oracle::Host::new(
            &table.0,
            parts.0.clone(),
            budget.0,
            batch,
            mode_of(&options)?,
            seed,
            max_params,
        )
        .map(|h| JsHost(Rc::new(RefCell::new(h))))
        .map_err(refused)
    }

    /// The programmer's only handle: it scores on the aim part and reaches nothing else.
    #[wasm_bindgen(getter)]
    pub fn aim(&self) -> JsAim {
        JsAim(Rc::clone(&self.0))
    }

    /// The scored calls made so far.
    #[wasm_bindgen(getter)]
    pub fn calls(&self) -> u32 {
        self.0.borrow().calls()
    }

    /// The scored calls left.
    #[wasm_bindgen(getter)]
    pub fn remaining(&self) -> u32 {
        self.0.borrow().remaining()
    }

    /// The size gate's limit, as exact text, since it may pass 2^53: the `maxParams` given, and
    /// the reference's parameter count otherwise. For an observed table that is its majority
    /// lookup's size, which grows with the inputs seen.
    #[wasm_bindgen(getter, js_name = maxParams)]
    pub fn max_params(&self) -> String {
        self.0.borrow().max_params().to_string()
    }

    /// True when `candidate` scores at least as well as `incumbent` on the select part. It costs
    /// nothing.
    pub fn keeps(&self, candidate: &JsNetwork, incumbent: &JsNetwork) -> Out<bool> {
        self.0
            .borrow()
            .keeps(&candidate.0, &incumbent.0)
            .map_err(refused)
    }

    /// The score on the report part, as an exact text. It costs no call, and can be read once:
    /// the second reading is refused with `ReportRead`.
    pub fn report(&self, net: &JsNetwork) -> Out<String> {
        let read = self.0.borrow_mut().report(&net.0);
        read.map(|r| r.to_string()).map_err(refused)
    }
}

/// A score and the gates failed, as `[score, failed]`: the score an exact text or `null`.
fn scored(score: Option<Rational>, failed: Vec<gate::Gate>) -> JsValue {
    let failed: Array = failed.into_iter().map(|g| s(g.name())).collect();
    tuple(&[
        score.as_ref().map_or(JsValue::NULL, exact_out),
        failed.into(),
    ])
}

/// What a call answers: `(score, gates failed)`, or its refusal.
type Evaluated = Result<(Option<Rational>, Vec<gate::Gate>), fastwsp::Error>;

/// A call's answer as JavaScript takes it: `[score, failed]`, or the refusal thrown.
fn evaluated(result: Evaluated) -> Out<JsValue> {
    let (score, failed) = result.map_err(refused)?;
    Ok(scored(score, failed))
}

/// An offered call, as the host fixed it at the offer: `offer`, its place among the host's
/// offers, and `call`, its place among the scored calls, or `null` for an offer answered at once.
/// Scoring it keeps the answer with it, for its commit.
#[wasm_bindgen(js_name = Ticket)]
pub struct JsTicket {
    ticket: oracle::Ticket,
    result: RefCell<Option<Evaluated>>,
}

impl JsTicket {
    fn of(ticket: oracle::Ticket) -> Self {
        Self {
            ticket,
            result: RefCell::new(None),
        }
    }

    /// Its answer, scored by `score` the first time and kept.
    fn answer(&self, score: impl FnOnce(&oracle::Ticket) -> Evaluated) -> Evaluated {
        self.result
            .borrow_mut()
            .get_or_insert_with(|| score(&self.ticket))
            .clone()
    }
}

#[wasm_bindgen(js_class = Ticket)]
impl JsTicket {
    /// Its place among the host's offers, from 0.
    #[wasm_bindgen(getter)]
    pub fn offer(&self) -> f64 {
        self.ticket.offer() as f64
    }

    /// The scored calls when it was offered, itself included, or `null` when it costs nothing.
    #[wasm_bindgen(getter)]
    pub fn call(&self) -> JsValue {
        self.ticket
            .call()
            .map_or(JsValue::NULL, |c| JsValue::from_f64(f64::from(c)))
    }
}

/// The programmer's view of a host: `evaluate`, `calls` and `remaining`, and nothing else.
#[wasm_bindgen(js_name = Aim)]
pub struct JsAim(Rc<RefCell<oracle::Host>>);

#[wasm_bindgen(js_class = Aim)]
impl JsAim {
    /// Scores a candidate (a `Network`, a text, or plain layers) on the aim part: `[score, []]`
    /// with `score` an exact text, or `[null, failed]` naming the gates it fails, which costs no
    /// call. The call after the last is refused with `BudgetSpent`.
    pub fn evaluate(&self, candidate: JsValue) -> Out<JsValue> {
        let mut host = self.0.borrow_mut();
        let answer = host.aim().evaluate(&self::candidate(&candidate));
        let (score, failed) = answer.map_err(refused)?;
        Ok(scored(score, failed))
    }

    /// The scored calls made so far.
    #[wasm_bindgen(getter)]
    pub fn calls(&self) -> u32 {
        self.0.borrow().calls()
    }

    /// The scored calls left.
    #[wasm_bindgen(getter)]
    pub fn remaining(&self) -> u32 {
        self.0.borrow().remaining()
    }
}

fn scores_out(p: &(Rational, Rational)) -> JsValue {
    tuple(&[exact_out(&p.0), exact_out(&p.1)])
}

/// The host's record of a run: `start`, `best` and `final`, the `calls` spent, `seen` (the first
/// and the best score seen, or `null`), `aim` and `heldOut` (the scores of `start` and `best` on
/// the aim and the report part), `reported` (the final network on the report part) and `ceiling`
/// (the reference on the report part). Scores are exact texts.
#[wasm_bindgen(js_name = Run)]
pub struct JsRun(oracle::Run);

#[wasm_bindgen(js_class = Run)]
impl JsRun {
    #[wasm_bindgen(getter)]
    pub fn start(&self) -> JsNetwork {
        JsNetwork(self.0.start.clone())
    }

    #[wasm_bindgen(getter)]
    pub fn best(&self) -> JsNetwork {
        JsNetwork(self.0.best.clone())
    }

    #[wasm_bindgen(getter, js_name = "final")]
    pub fn last(&self) -> JsNetwork {
        JsNetwork(self.0.r#final.clone())
    }

    #[wasm_bindgen(getter)]
    pub fn calls(&self) -> u32 {
        self.0.calls
    }

    #[wasm_bindgen(getter)]
    pub fn seen(&self) -> JsValue {
        self.0.seen.as_ref().map_or(JsValue::NULL, scores_out)
    }

    #[wasm_bindgen(getter)]
    pub fn aim(&self) -> JsValue {
        scores_out(&self.0.aim)
    }

    #[wasm_bindgen(getter = heldOut)]
    pub fn held_out(&self) -> JsValue {
        scores_out(&self.0.held_out)
    }

    #[wasm_bindgen(getter)]
    pub fn reported(&self) -> String {
        self.0.reported.to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn ceiling(&self) -> String {
        self.0.ceiling.to_string()
    }

    /// The run as ledger fields: `record arm-run`, `calls`, `seen`, `aim`, `held-out`, `reported`, `ceiling`, then
    /// `start`, `best` and `final` in the network grammar. A score is exact in either mode, a count of
    /// points over their number. `Run.read` reads them back.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// A run read back from `bytes()`: refused with `OutsideDomain`, naming the first field
    /// that does not read.
    pub fn read(data: &[u8]) -> Out<JsRun> {
        oracle::Run::read(data).map(JsRun).map_err(refused)
    }
}

/// The exact share of the points `[[x, class], ...]` the network decides right: the re-score
/// that checks a float-mode result, as an exact text.
#[wasm_bindgen]
pub fn oracle_rescore_exact(net: &JsNetwork, points: JsValue) -> Out<String> {
    let points = labelled(&points, "a re-score")?;
    oracle::rescore_exact(&net.0, &points)
        .map(|r| r.to_string())
        .map_err(refused)
}

// measure.stat: errors, offers, gains and verdicts

fn exact_text(r: Result<Rational, fastwsp::Error>) -> Out<String> {
    r.map(|r| r.to_string()).map_err(refused)
}

/// The standard error of an accuracy `p` on `m` items, `√(p(1 − p)/m)`, as a number.
#[wasm_bindgen]
pub fn stat_se(p: JsValue, m: JsValue) -> Out<f64> {
    stat::se(&exact(&p)?, count(&m)?).map_err(refused)
}

/// The square of the standard error, `p(1 − p)/m`, as an exact text.
#[wasm_bindgen]
pub fn stat_se_variance(p: JsValue, m: JsValue) -> Out<String> {
    exact_text(stat::se_variance(&exact(&p)?, count(&m)?))
}

/// The standard error of a difference on one shared batch of `m` items, `w` won and `l` lost,
/// `(1/m)·√(w + l − (w − l)²/m)`, as a number.
#[wasm_bindgen]
pub fn stat_se_paired(w: JsValue, l: JsValue, m: JsValue) -> Out<f64> {
    stat::se_paired(count(&w)?, count(&l)?, count(&m)?).map_err(refused)
}

/// The square of the paired standard error, `(w + l − (w − l)²/m)/m²`, as an exact text.
#[wasm_bindgen]
pub fn stat_se_paired_variance(w: JsValue, l: JsValue, m: JsValue) -> Out<String> {
    exact_text(stat::se_paired_variance(count(&w)?, count(&l)?, count(&m)?))
}

/// The false gain from choosing the best of `k` candidates of true accuracy `p`, scored on `m`
/// items, over `trials` trials drawn from the stream `stat.selection` of `seed`: `[gain, bound]`,
/// the gain an exact text, the bound `√(2 ln k)·SE(p, m)` a number.
#[wasm_bindgen]
pub fn stat_selection_gain(
    k: JsValue,
    p: JsValue,
    m: JsValue,
    trials: JsValue,
    seed: JsValue,
) -> Out<JsValue> {
    let (gain, bound) = stat::selection_gain(
        count(&k)?,
        &exact(&p)?,
        count(&m)?,
        count(&trials)?,
        seed::Seed(count(&seed)?),
    )
    .map_err(refused)?;
    Ok(tuple(&[exact_out(&gain), JsValue::from_f64(bound)]))
}

/// The offer: the chance a right one is among `k` candidates, each right with chance `q`,
/// `1 − (1 − q)^k`, as an exact text.
#[wasm_bindgen]
pub fn stat_offer(q: JsValue, k: JsValue) -> Out<String> {
    exact_text(stat::offer(&exact(&q)?, count(&k)?))
}

/// The chance a pick at random among `k` candidates is right: `q`, whatever `k` is.
#[wasm_bindgen]
pub fn stat_random_pick(q: JsValue, k: JsValue) -> Out<String> {
    exact_text(stat::random_pick(&exact(&q)?, count(&k)?))
}

/// The expected score of a pick at random over cases `[[right, offered], ...]`: the mean of
/// `right/offered`, as an exact text.
#[wasm_bindgen]
pub fn stat_random_pick_cases(cases: JsValue) -> Out<String> {
    let cases = list(&cases, "the cases")?
        .iter()
        .map(|c| {
            let items = list(c, "a case")?;
            let [right, offered] = items.as_slice() else {
                return Err(outside(
                    "a case",
                    "it is not two counts [right, offered]".into(),
                ));
            };
            Ok((count(right)?, count(offered)?))
        })
        .collect::<Out<Vec<(u64, u64)>>>()?;
    exact_text(stat::random_pick_cases(&cases))
}

/// Width: `k` fresh candidates under a perfect chooser, `1 − (1 − q)^k`, as an exact text.
#[wasm_bindgen]
pub fn stat_width(q: JsValue, k: JsValue) -> Out<String> {
    exact_text(stat::width(&exact(&q)?, count(&k)?))
}

/// Depth: one candidate revised `k − 1` times, `1 − (1 − q)(1 − rho)^(k−1)`, as an exact text.
#[wasm_bindgen]
pub fn stat_depth(q: JsValue, rho: JsValue, k: JsValue) -> Out<String> {
    exact_text(stat::depth(&exact(&q)?, &exact(&rho)?, count(&k)?))
}

/// The four gains and the recovery of a run, or their means over runs, as exact texts: `seen`,
/// `true`, `heldOut`, `inPlace` and `recovery` (`seen` and `recovery` may be `null`), with `full`,
/// the number of full repairs, and `runs`.
/// Fisher's two-way analysis of variance of a table with one value a cell (STAT-TWO-WAY-ANOVA):
/// the sums of squares between the rows, between the columns, the remainder and the total, with
/// their degrees of freedom and mean squares, as exact texts and numbers, and the ratio of each
/// mean square to the remainder's (`null` where the remainder is 0).
#[wasm_bindgen(js_name = TwoWay)]
pub struct JsTwoWay(stat::TwoWay);

#[wasm_bindgen(js_class = TwoWay)]
impl JsTwoWay {
    #[wasm_bindgen(getter)]
    pub fn rows(&self) -> f64 {
        self.0.rows as f64
    }

    #[wasm_bindgen(getter)]
    pub fn columns(&self) -> f64 {
        self.0.columns as f64
    }

    #[wasm_bindgen(getter = ssRows)]
    pub fn ss_rows(&self) -> String {
        self.0.ss_rows.to_string()
    }

    #[wasm_bindgen(getter = ssColumns)]
    pub fn ss_columns(&self) -> String {
        self.0.ss_columns.to_string()
    }

    #[wasm_bindgen(getter = ssRemainder)]
    pub fn ss_remainder(&self) -> String {
        self.0.ss_remainder.to_string()
    }

    #[wasm_bindgen(getter = ssTotal)]
    pub fn ss_total(&self) -> String {
        self.0.ss_total.to_string()
    }

    #[wasm_bindgen(getter = dfRows)]
    pub fn df_rows(&self) -> f64 {
        self.0.df_rows as f64
    }

    #[wasm_bindgen(getter = dfColumns)]
    pub fn df_columns(&self) -> f64 {
        self.0.df_columns as f64
    }

    #[wasm_bindgen(getter = dfRemainder)]
    pub fn df_remainder(&self) -> f64 {
        self.0.df_remainder as f64
    }

    #[wasm_bindgen(getter = dfTotal)]
    pub fn df_total(&self) -> f64 {
        self.0.df_total as f64
    }

    #[wasm_bindgen(getter = msRows)]
    pub fn ms_rows(&self) -> String {
        self.0.ms_rows.to_string()
    }

    #[wasm_bindgen(getter = msColumns)]
    pub fn ms_columns(&self) -> String {
        self.0.ms_columns.to_string()
    }

    #[wasm_bindgen(getter = msRemainder)]
    pub fn ms_remainder(&self) -> String {
        self.0.ms_remainder.to_string()
    }

    #[wasm_bindgen(getter = fRows)]
    pub fn f_rows(&self) -> JsValue {
        optional_exact(&self.0.f_rows)
    }

    #[wasm_bindgen(getter = fColumns)]
    pub fn f_columns(&self) -> JsValue {
        optional_exact(&self.0.f_columns)
    }

    pub fn equals(&self, other: &JsTwoWay) -> bool {
        self.0 == other.0
    }
}

/// The table of a two-way analysis, folded a row at a time (STAT-TWO-WAY-ANOVA): `addRow` takes
/// one exact number a column, `merge` another fold of the same columns, and `result()` the
/// analysis. Its memory is in its columns, never in its rows.
#[wasm_bindgen(js_name = TwoWayFold)]
pub struct JsTwoWayFold(stat::TwoWayFold);

#[wasm_bindgen(js_class = TwoWayFold)]
impl JsTwoWayFold {
    #[wasm_bindgen(constructor)]
    pub fn new(columns: JsValue) -> Out<JsTwoWayFold> {
        stat::TwoWayFold::new(count(&columns)?)
            .map(JsTwoWayFold)
            .map_err(refused)
    }

    /// Adds one row, a value for each column; a refused row adds nothing.
    #[wasm_bindgen(js_name = addRow)]
    pub fn add_row(&mut self, row: JsValue) -> Out<()> {
        self.0.add_row(&exacts(&row)?).map_err(refused)
    }

    /// Adds every row of `other`, a fold of the same columns.
    pub fn merge(&mut self, other: &JsTwoWayFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// The analysis: refused for fewer than two rows or two columns.
    pub fn result(&self) -> Out<JsTwoWay> {
        self.0.result().map(JsTwoWay).map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn rows(&self) -> f64 {
        self.0.rows() as f64
    }

    #[wasm_bindgen(getter)]
    pub fn columns(&self) -> usize {
        self.0.columns()
    }

    #[wasm_bindgen(getter = columnSums)]
    pub fn column_sums(&self) -> JsValue {
        exacts_out(self.0.column_sums())
    }

    pub fn equals(&self, other: &JsTwoWayFold) -> bool {
        self.0 == other.0
    }
}

/// The two-way analysis of a whole table, an array of rows of exact numbers.
#[wasm_bindgen]
pub fn stat_two_way(table: JsValue) -> Out<JsTwoWay> {
    let rows = list(&table, "a table")?
        .iter()
        .map(exacts)
        .collect::<Out<Vec<_>>>()?;
    stat::two_way(&rows).map(JsTwoWay).map_err(refused)
}

/// A count going out: a number while it is a safe integer, a `BigInt` past 2⁵³ − 1, so it is
/// never rounded.
fn tally(n: u64) -> JsValue {
    if n < (1 << 53) {
        JsValue::from_f64(n as f64)
    } else {
        BigInt::from(n).into()
    }
}

/// Two coders' agreement beyond chance (STAT-COHEN-KAPPA, STAT-SCOTT-PI): the items, the items
/// agreed on, and as exact texts the agreement observed, the agreement expected by chance under
/// each coder's own distribution (Cohen's) and under one distribution for both (Scott's), and
/// Cohen's kappa and Scott's pi. A count is a number, or a `BigInt` past 2⁵³ − 1.
#[wasm_bindgen(js_name = InterCoder)]
pub struct JsInterCoder(stat::InterCoder);

#[wasm_bindgen(js_class = InterCoder)]
impl JsInterCoder {
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn items(&self) -> JsValue {
        tally(self.0.items)
    }

    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn agreed(&self) -> JsValue {
        tally(self.0.agreed)
    }

    #[wasm_bindgen(getter)]
    pub fn observed(&self) -> String {
        self.0.observed.to_string()
    }

    #[wasm_bindgen(getter = cohenExpected)]
    pub fn cohen_expected(&self) -> String {
        self.0.cohen_expected.to_string()
    }

    #[wasm_bindgen(getter = cohenKappa)]
    pub fn cohen_kappa(&self) -> String {
        self.0.cohen_kappa.to_string()
    }

    #[wasm_bindgen(getter = scottExpected)]
    pub fn scott_expected(&self) -> String {
        self.0.scott_expected.to_string()
    }

    #[wasm_bindgen(getter = scottPi)]
    pub fn scott_pi(&self) -> String {
        self.0.scott_pi.to_string()
    }

    pub fn equals(&self, other: &JsInterCoder) -> bool {
        self.0 == other.0
    }
}

/// Two coders' labels, folded an item at a time (STAT-COHEN-KAPPA, STAT-SCOTT-PI): `add` takes
/// one item's two categories, `addCount` a cell of a confusion table, `addAll` two arrays of
/// labels, `merge` another fold over the same categories, and `result()` kappa and pi. Its
/// memory is in its categories, never in its items.
#[wasm_bindgen(js_name = InterCoderFold)]
pub struct JsInterCoderFold(stat::InterCoderFold);

#[wasm_bindgen(js_class = InterCoderFold)]
impl JsInterCoderFold {
    #[wasm_bindgen(constructor)]
    pub fn new(categories: JsValue) -> Out<JsInterCoderFold> {
        stat::InterCoderFold::new(count(&categories)?)
            .map(JsInterCoderFold)
            .map_err(refused)
    }

    /// Adds one item, put in category `first` by the first coder and `second` by the second; a
    /// refused item adds nothing.
    pub fn add(&mut self, first: JsValue, second: JsValue) -> Out<()> {
        self.0.add(count(&first)?, count(&second)?).map_err(refused)
    }

    /// Adds `count` items, each put in category `first` by the first coder and `second` by the
    /// second: a cell of a confusion table. `count` may be a `BigInt`.
    #[wasm_bindgen(js_name = addCount)]
    pub fn add_count(&mut self, first: JsValue, second: JsValue, count: JsValue) -> Out<()> {
        self.0
            .add_count(
                self::count(&first)?,
                self::count(&second)?,
                self::count(&count)?,
            )
            .map_err(refused)
    }

    /// Adds the items of two arrays of labels, item by item; a refused call adds nothing.
    #[wasm_bindgen(js_name = addAll)]
    pub fn add_all(&mut self, first: JsValue, second: JsValue) -> Out<()> {
        self.0
            .add_all(&indices(&first, "labels")?, &indices(&second, "labels")?)
            .map_err(refused)
    }

    /// Adds every item of `other`, a fold over the same categories.
    pub fn merge(&mut self, other: &JsInterCoderFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    /// Kappa and pi: refused for no items, and where both coders put every item in one category.
    pub fn result(&self) -> Out<JsInterCoder> {
        self.0.result().map(JsInterCoder).map_err(refused)
    }

    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn items(&self) -> JsValue {
        tally(self.0.items())
    }

    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn agreed(&self) -> JsValue {
        tally(self.0.agreed())
    }

    #[wasm_bindgen(getter)]
    pub fn categories(&self) -> usize {
        self.0.categories()
    }

    #[wasm_bindgen(getter = firstCounts, unchecked_return_type = "ReadonlyArray<number | bigint>")]
    pub fn first_counts(&self) -> JsValue {
        frozen(self.0.first_counts().iter().map(|n| tally(*n)))
    }

    #[wasm_bindgen(getter = secondCounts, unchecked_return_type = "ReadonlyArray<number | bigint>")]
    pub fn second_counts(&self) -> JsValue {
        frozen(self.0.second_counts().iter().map(|n| tally(*n)))
    }

    pub fn equals(&self, other: &JsInterCoderFold) -> bool {
        self.0 == other.0
    }
}

/// Kappa and pi of two arrays of labels, item by item, over `categories` categories.
#[wasm_bindgen]
pub fn stat_inter_coder(first: JsValue, second: JsValue, categories: JsValue) -> Out<JsInterCoder> {
    stat::inter_coder(
        &indices(&first, "labels")?,
        &indices(&second, "labels")?,
        count(&categories)?,
    )
    .map(JsInterCoder)
    .map_err(refused)
}

/// How far a segmentation agrees with a reference, probe by probe (STAT-PK, STAT-WINDOWDIFF):
/// the probes, the probes Pk and WindowDiff each penalise, and as exact texts Pk and WindowDiff.
/// A count is a number, or a `BigInt` past 2⁵³ − 1.
#[wasm_bindgen(js_name = SegmentProbes)]
pub struct JsSegmentProbes(stat::SegmentProbes);

#[wasm_bindgen(js_class = SegmentProbes)]
impl JsSegmentProbes {
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn probes(&self) -> JsValue {
        tally(self.0.probes)
    }

    #[wasm_bindgen(getter = pkPenalties, unchecked_return_type = "number | bigint")]
    pub fn pk_penalties(&self) -> JsValue {
        tally(self.0.pk_penalties)
    }

    #[wasm_bindgen(getter = windowDiffPenalties, unchecked_return_type = "number | bigint")]
    pub fn window_diff_penalties(&self) -> JsValue {
        tally(self.0.window_diff_penalties)
    }

    #[wasm_bindgen(getter)]
    pub fn pk(&self) -> String {
        self.0.pk.to_string()
    }

    #[wasm_bindgen(getter = windowDiff)]
    pub fn window_diff(&self) -> String {
        self.0.window_diff.to_string()
    }

    pub fn equals(&self, other: &JsSegmentProbes) -> bool {
        self.0 == other.0
    }
}

/// Pk and WindowDiff of the `hypothesis` segmentation of a text of `units` units against the
/// `reference` one, by a probe of `k` units; a segmentation is an array of its boundaries as
/// gaps, gap `g` between unit `g` and unit `g + 1`, strictly increasing.
#[wasm_bindgen]
pub fn stat_segment_probes(
    units: JsValue,
    reference: JsValue,
    hypothesis: JsValue,
    k: JsValue,
) -> Out<JsSegmentProbes> {
    stat::segment_probes(
        count(&units)?,
        &indices(&reference, "boundaries")?,
        &indices(&hypothesis, "boundaries")?,
        count(&k)?,
    )
    .map(JsSegmentProbes)
    .map_err(refused)
}

/// What knowing an attribute's value tells of the classes of `N` items (STAT-INFORMATION-GAIN), in
/// bits: `prior`, `posterior` and `gain` as `Interval`s holding the true values; `items`, `N`, a
/// number or a `BigInt` past 2⁵³ − 1; `isZero`, true exactly when the value and the class are
/// independent; `order(other)`, -1, 0 or 1 as this gain is below, equal to or above `other`'s,
/// exactly.
#[wasm_bindgen(js_name = InformationGain)]
pub struct JsInformationGain(stat::InformationGain);

#[wasm_bindgen(js_class = InformationGain)]
impl JsInformationGain {
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn items(&self) -> JsValue {
        tally(self.0.items())
    }

    #[wasm_bindgen(getter)]
    pub fn prior(&self) -> JsInterval {
        JsInterval(self.0.prior())
    }

    #[wasm_bindgen(getter)]
    pub fn posterior(&self) -> JsInterval {
        JsInterval(self.0.posterior())
    }

    #[wasm_bindgen(getter)]
    pub fn gain(&self) -> JsInterval {
        JsInterval(self.0.gain())
    }

    #[wasm_bindgen(getter = isZero)]
    pub fn is_zero(&self) -> bool {
        self.0.is_zero()
    }

    /// -1, 0 or 1 as this gain is below, equal to or above `other`'s, exactly.
    pub fn order(&self, other: &JsInformationGain) -> Out<i8> {
        Ok(self.0.order(&other.0).map_err(refused)? as i8)
    }

    /// A copy of the gain.
    pub fn copy(&self) -> JsInformationGain {
        JsInformationGain(self.0.clone())
    }

    pub fn equals(&self, other: &JsInformationGain) -> bool {
        self.0 == other.0
    }
}

/// A gain of an array, taken as a copy of its own: wasm-bindgen gives Rust an object only by
/// taking it from JavaScript, and the caller keeps its gains.
fn gain_of(v: &JsValue) -> Out<stat::InformationGain> {
    const WHAT: &str = "a gain";
    let wrong = || outside(WHAT, format!("{} is not an InformationGain", show(v)));
    if !v.is_object() {
        return Err(wrong());
    }
    let copy = Reflect::get(v, &s("copy"))?
        .dyn_into::<js_sys::Function>()
        .map_err(|_| wrong())?
        .call0(v)?;
    <JsInformationGain as wasm_bindgen::convert::TryFromJsValue>::try_from_js_value(copy)
        .map(|g| g.0)
        .map_err(|_| wrong())
}

/// The largest of `gains`, an array of `InformationGain`, exactly, as `ChoiceFold` finds it:
/// `undefined` when every gain is 0 or there is none. The gains are read, not taken.
#[wasm_bindgen]
pub fn stat_choose(
    #[wasm_bindgen(unchecked_param_type = "readonly InformationGain[]")] gains: JsValue,
) -> Out<Option<JsChoice>> {
    let mut fold = stat::ChoiceFold::new();
    for g in list(&gains, "a list of gains")? {
        fold.add(&gain_of(&g)?).map_err(refused)?;
    }
    Ok(fold.choice().map(JsChoice))
}

/// The exact McNemar test of two classifiers compared item by item, and its mid-p (STAT-MCNEMAR,
/// STAT-MCNEMAR-MID-P): `exact` and `midExact` as exact texts where they fit in `i128`, else
/// `null`, and `bounds` and `midBounds`, intervals of doubles that hold them, always.
#[wasm_bindgen(js_name = McNemar)]
pub struct JsMcNemar(stat::McNemar);

#[wasm_bindgen(js_class = McNemar)]
impl JsMcNemar {
    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn wins(&self) -> JsValue {
        tally(self.0.wins())
    }

    #[wasm_bindgen(getter, unchecked_return_type = "number | bigint")]
    pub fn losses(&self) -> JsValue {
        tally(self.0.losses())
    }

    #[wasm_bindgen(getter, unchecked_return_type = "string | null")]
    pub fn exact(&self) -> JsValue {
        optional_exact(&self.0.exact())
    }

    #[wasm_bindgen(getter)]
    pub fn bounds(&self) -> JsInterval {
        JsInterval(self.0.bounds())
    }

    #[wasm_bindgen(getter = midExact, unchecked_return_type = "string | null")]
    pub fn mid_exact(&self) -> JsValue {
        optional_exact(&self.0.mid_exact())
    }

    #[wasm_bindgen(getter = midBounds)]
    pub fn mid_bounds(&self) -> JsInterval {
        JsInterval(self.0.mid_bounds())
    }

    pub fn equals(&self, other: &JsMcNemar) -> bool {
        self.0 == other.0
    }
}

/// The exact McNemar test and its mid-p from the items two classifiers disagree on: `wins` where
/// the first did better, `losses` where it did worse, as `selectivePaired` gives them; each a
/// safe integer or a `BigInt`.
#[wasm_bindgen]
pub fn stat_mcnemar(wins: JsValue, losses: JsValue) -> Out<JsMcNemar> {
    stat::mcnemar(count(&wins)?, count(&losses)?)
        .map(JsMcNemar)
        .map_err(refused)
}

/// The largest of some gains, found exactly: `best`, every index whose gain is the largest, in
/// increasing order; `multiplied`, the comparisons whole numbers settled.
#[wasm_bindgen(js_name = Choice)]
pub struct JsChoice(stat::Choice);

#[wasm_bindgen(js_class = Choice)]
impl JsChoice {
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[]")]
    pub fn best(&self) -> JsValue {
        frozen(self.0.best().iter().map(|i| n(*i)))
    }

    #[wasm_bindgen(getter)]
    pub fn multiplied(&self) -> usize {
        self.0.multiplied()
    }

    pub fn equals(&self, other: &JsChoice) -> bool {
        self.0 == other.0
    }
}

/// The largest gain so far, given one gain at a time (STAT-INFORMATION-GAIN): `add(gain)`, its
/// index the number added before it, the gain lent and not taken; `seen`; `choice`, a `Choice`,
/// or `undefined` while no gain added is above 0. Only the best gain seen is held. It stands for
/// `choose`, which an array of gains cannot be lent to.
#[wasm_bindgen(js_name = ChoiceFold)]
pub struct JsChoiceFold(stat::ChoiceFold);

#[wasm_bindgen(js_class = ChoiceFold)]
impl JsChoiceFold {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> JsChoiceFold {
        JsChoiceFold(stat::ChoiceFold::new())
    }

    /// Adds the next gain; refused, the fold unchanged, as `order` is.
    pub fn add(&mut self, gain: &JsInformationGain) -> Out<()> {
        self.0.add(&gain.0).map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn seen(&self) -> usize {
        self.0.seen()
    }

    #[wasm_bindgen(getter)]
    pub fn choice(&self) -> Option<JsChoice> {
        self.0.choice().map(JsChoice)
    }
}

/// The gain of an attribute whose values split `N` items among classes: `table[i][j]` the items
/// with value `i` and class `j`, each row a `Uint32Array`, a `BigUint64Array` or an array of whole
/// numbers.
#[wasm_bindgen]
pub fn stat_information_gain(table: JsValue) -> Out<JsInformationGain> {
    let rows = list(&table, "a table")?
        .iter()
        .map(weights_of)
        .collect::<Out<Vec<Vec<u64>>>>()?;
    stat::information_gain(&rows)
        .map(JsInformationGain)
        .map_err(refused)
}

/// The gain of a split of `N` items into parts of `counts`, each item its own class: the entropy
/// of the split. `counts` a `Uint32Array`, a `BigUint64Array` or an array of whole numbers.
#[wasm_bindgen]
pub fn stat_split_gain(counts: JsValue) -> Out<JsInformationGain> {
    stat::split_gain(&weights_of(&counts)?)
        .map(JsInformationGain)
        .map_err(refused)
}

/// The arrangements of a permutation test within blocks (STAT-PERMUTATION-TEST): `blocks` gives
/// each block's number of units; every arrangement but the identity where they number at most
/// `draws`, else `draws` drawn from `seed` on the stream `name`. `arrangement(k)` is an array of
/// the units, the unit put in each place; `pValue(observed, statistics)` judges the caller's
/// statistics, one an arrangement, by Phipson and Smyth's `(b + 1)/(m + 1)`.
#[wasm_bindgen(js_name = Permutations)]
pub struct JsPermutations(stat::Permutations);

#[wasm_bindgen(js_class = Permutations)]
impl JsPermutations {
    #[wasm_bindgen(constructor)]
    pub fn new(blocks: JsValue, draws: JsValue, seed: JsValue, name: &str) -> Out<JsPermutations> {
        let blocks = list(&blocks, "the blocks")?
            .iter()
            .map(count)
            .collect::<Out<Vec<usize>>>()?;
        stat::Permutations::new(&blocks, count(&draws)?, seed::Seed(count(&seed)?), name)
            .map(JsPermutations)
            .map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.0.count()
    }

    #[wasm_bindgen(getter)]
    pub fn exhaustive(&self) -> bool {
        self.0.exhaustive()
    }

    /// Every arrangement within the blocks, the identity included, as decimal text, or `null`
    /// past 2^128.
    #[wasm_bindgen(getter)]
    pub fn total(&self) -> JsValue {
        self.0
            .total()
            .map_or(JsValue::NULL, |t| JsValue::from_str(&t.to_string()))
    }

    #[wasm_bindgen(getter)]
    pub fn units(&self) -> usize {
        self.0.units()
    }

    /// Arrangement `k`, for `k` below `count`.
    pub fn arrangement(&self, k: JsValue) -> Out<Array> {
        let order = self.0.arrangement(count(&k)?).map_err(refused)?;
        Ok(order.into_iter().map(n).collect())
    }

    /// The p-value of `observed` against `statistics`, one for each arrangement.
    #[wasm_bindgen(js_name = pValue)]
    pub fn p_value(&self, observed: JsValue, statistics: JsValue) -> Out<JsPValue> {
        self.0
            .p_value(&exact(&observed)?, &exacts(&statistics)?)
            .map(JsPValue)
            .map_err(refused)
    }
}

/// A permutation test's judgement: `extreme`, the statistics at least the observed one;
/// `arrangements`, their number; `p`, `(extreme + 1)/(arrangements + 1)` as exact text; and
/// `exact`, whether the arrangements were every one but the identity.
#[wasm_bindgen(js_name = PValue)]
pub struct JsPValue(stat::PValue);

#[wasm_bindgen(js_class = PValue)]
impl JsPValue {
    #[wasm_bindgen(getter)]
    pub fn extreme(&self) -> usize {
        self.0.extreme
    }

    #[wasm_bindgen(getter)]
    pub fn arrangements(&self) -> usize {
        self.0.arrangements
    }

    #[wasm_bindgen(getter)]
    pub fn p(&self) -> String {
        self.0.p.to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn exact(&self) -> bool {
        self.0.exact
    }
}

#[wasm_bindgen(js_name = Gains)]
pub struct JsGains(stat::Gains);

fn optional_exact(r: &Option<Rational>) -> JsValue {
    r.as_ref().map_or(JsValue::NULL, exact_out)
}

#[wasm_bindgen(js_class = Gains)]
impl JsGains {
    #[wasm_bindgen(getter)]
    pub fn seen(&self) -> JsValue {
        optional_exact(&self.0.seen)
    }

    #[wasm_bindgen(getter, js_name = "true")]
    pub fn truth(&self) -> String {
        self.0.r#true.to_string()
    }

    #[wasm_bindgen(getter = heldOut)]
    pub fn held_out(&self) -> String {
        self.0.held_out.to_string()
    }

    #[wasm_bindgen(getter = inPlace)]
    pub fn in_place(&self) -> String {
        self.0.in_place.to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn recovery(&self) -> JsValue {
        optional_exact(&self.0.recovery)
    }

    #[wasm_bindgen(getter)]
    pub fn full(&self) -> usize {
        self.0.full
    }

    #[wasm_bindgen(getter)]
    pub fn runs(&self) -> usize {
        self.0.runs
    }
}

/// Two exact scores given as `[a, b]`.
fn scores_of(v: &JsValue, what: &'static str) -> Out<(Rational, Rational)> {
    let items = list(v, what)?;
    let [a, b] = items.as_slice() else {
        return Err(outside(what, "it is not two scores [a, b]".into()));
    };
    Ok((exact(a)?, exact(b)?))
}

/// A run, given as a `Run` or an object with its fields.
fn run_of(v: &JsValue) -> Out<oracle::Run> {
    const WHAT: &str = "a run";
    if !v.is_object() || Array::is_array(v) {
        return Err(outside(WHAT, format!("{} is not a run", show(v))));
    }
    let field = |key: &str| Reflect::get(v, &s(key));
    let seen = field("seen")?;
    Ok(oracle::Run {
        start: network_of(&field("start")?)?,
        best: network_of(&field("best")?)?,
        r#final: network_of(&field("final")?)?,
        calls: count(&field("calls")?)?,
        seen: given(&seen).map(|p| scores_of(p, WHAT)).transpose()?,
        aim: scores_of(&field("aim")?, WHAT)?,
        held_out: scores_of(&field("heldOut")?, WHAT)?,
        reported: exact(&field("reported")?)?,
        ceiling: exact(&field("ceiling")?)?,
    })
}

/// The gains of one `Run`, or their means over an array of runs.
#[wasm_bindgen]
pub fn stat_gains(runs: JsValue) -> Out<JsGains> {
    let runs = if Array::is_array(&runs) {
        list(&runs, "the runs")?
            .iter()
            .map(run_of)
            .collect::<Out<Vec<_>>>()?
    } else {
        vec![run_of(&runs)?]
    };
    stat::gains(&runs).map(JsGains).map_err(refused)
}

/// A problem's success rule and its values, fixed before a run: `new SuccessRule("P1",
/// {"size-limit": 57})`, each key one of the rule's own names, a value left out taking its
/// default. Its `toString()` is its `text`, so a rule can stand where its text is read.
#[wasm_bindgen(js_name = SuccessRule)]
pub struct JsSuccessRule(stat::SuccessRule);

#[wasm_bindgen(js_class = SuccessRule)]
impl JsSuccessRule {
    #[wasm_bindgen(constructor)]
    pub fn new(problem: &str, values: JsValue) -> Out<JsSuccessRule> {
        let mut named: Vec<(String, Rational)> = Vec::new();
        if let Some(values) = given(&values) {
            if !values.is_object() || Array::is_array(values) {
                return Err(outside(
                    "a success rule",
                    format!("its values {} are not an object", show(values)),
                ));
            }
            for key in Object::keys(values.unchecked_ref::<Object>()).iter() {
                let name = key.as_string().unwrap_or_default();
                named.push((name, exact(&Reflect::get(values, &key)?)?));
            }
        }
        let named: Vec<(&str, Rational)> = named.iter().map(|(k, v)| (k.as_str(), *v)).collect();
        stat::SuccessRule::new(problem, &named)
            .map(JsSuccessRule)
            .map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn problem(&self) -> String {
        self.0.problem().into()
    }

    /// The values, in the rule's order, as `[name, exact text]`.
    #[wasm_bindgen(getter)]
    pub fn values(&self) -> Array {
        self.0
            .values()
            .iter()
            .map(|(name, v)| tuple(&[s(name), exact_out(v)]))
            .collect()
    }

    #[wasm_bindgen(getter)]
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// The SHA-256 of the rule's text, in hex. A method, as `digest` is on every record and fold.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    #[wasm_bindgen(js_name = toString)]
    pub fn to_text(&self) -> String {
        self.0.text()
    }
}

/// A rule given as a `SuccessRule` or as its text.
fn rule_of(v: &JsValue) -> Out<stat::SuccessRule> {
    let text = text_of(v, "a success rule")?;
    stat::SuccessRule::read(&text).ok_or_else(|| {
        outside(
            "a success rule",
            format!("{} does not read as a success rule", show(v)),
        )
    })
}

/// One run's bits, each `true`, `false`, 0 or 1.
fn bits_of(v: &JsValue) -> Out<Vec<bool>> {
    list(v, "the bits")?
        .iter()
        .map(|b| match (b.as_bool(), b.as_f64()) {
            (Some(b), _) => Ok(b),
            (_, Some(0.0)) => Ok(false),
            (_, Some(1.0)) => Ok(true),
            _ => Err(outside("evidence", "a bit is true, false, 0 or 1".into())),
        })
        .collect()
}

/// Runs given as `[[bits, calls], ...]`.
fn bit_runs(v: &JsValue) -> Out<Vec<(Vec<bool>, u32)>> {
    list(v, "the runs")?
        .iter()
        .map(|r| {
            let items = list(r, "a run")?;
            let [bits, calls] = items.as_slice() else {
                return Err(outside("evidence", "a run is [bits, calls]".into()));
            };
            Ok((bits_of(bits)?, count(calls)?))
        })
        .collect()
}

fn flag(v: &JsValue, what: &'static str) -> Out<bool> {
    v.as_bool()
        .ok_or_else(|| outside(what, format!("{} is not true or false", show(v))))
}

/// What a run gives a success rule to judge, built for its problem: `write`, `repair`, `grow`,
/// `read`, `healthy` or `choose`.
#[wasm_bindgen(js_name = Evidence)]
pub struct JsEvidence(stat::Evidence);

#[wasm_bindgen(js_class = Evidence)]
impl JsEvidence {
    /// P1: the agreement on the whole table and the weights used.
    pub fn write(agreement: JsValue, params: JsValue) -> Out<JsEvidence> {
        Ok(JsEvidence(stat::Evidence::Write {
            agreement: exact(&agreement)?,
            params: wide_count(&params, "a parameter count")?,
        }))
    }

    /// P2: per-item bits on the shared report part of `m` items. `arm` and `search` are arrays of
    /// `[bits, calls]`, search run r beside repeat r; `placebo` is an array of bits.
    pub fn repair(
        m: JsValue,
        start: JsValue,
        ceiling: JsValue,
        arm: JsValue,
        search: JsValue,
        placebo: JsValue,
    ) -> Out<JsEvidence> {
        Ok(JsEvidence(stat::Evidence::Repair {
            m: count(&m)?,
            start: count(&start)?,
            ceiling: count(&ceiling)?,
            arm: bit_runs(&arm)?,
            search: bit_runs(&search)?,
            placebo: list(&placebo, "the placebo's bits")?
                .iter()
                .map(bits_of)
                .collect::<Out<_>>()?,
        }))
    }

    /// P3: the outputs at every point of the table, before and after growth, each an array of
    /// exact numbers.
    pub fn grow(before: JsValue, after: JsValue) -> Out<JsEvidence> {
        Ok(JsEvidence(stat::Evidence::Grow {
            before: domain(&before)?,
            after: domain(&after)?,
        }))
    }

    /// P4: the reading's agreement on the whole table, its size, and whether the symmetric copy
    /// reads the same.
    pub fn read(agreement: JsValue, size: JsValue, same: JsValue) -> Out<JsEvidence> {
        Ok(JsEvidence(stat::Evidence::Read {
            agreement: exact(&agreement)?,
            size: wide_count(&size, "a reading's size")?,
            same: flag(&same, "evidence")?,
        }))
    }

    /// P5: for each repeat, whether the final network differs from the start.
    pub fn healthy(changed: JsValue) -> Out<JsEvidence> {
        Ok(JsEvidence(stat::Evidence::Healthy {
            changed: list(&changed, "the changes")?
                .iter()
                .map(|c| flag(c, "evidence"))
                .collect::<Out<_>>()?,
        }))
    }

    /// P6: for each repeat, `[any right, kept right, chance]`, the chance the random pick's.
    pub fn choose(repeats: JsValue) -> Out<JsEvidence> {
        let repeats = list(&repeats, "the repeats")?
            .iter()
            .map(|r| {
                let items = list(r, "a repeat")?;
                let [any, kept, chance] = items.as_slice() else {
                    return Err(outside(
                        "evidence",
                        "a repeat is [any right, kept right, chance]".into(),
                    ));
                };
                Ok((
                    flag(any, "evidence")?,
                    flag(kept, "evidence")?,
                    exact(chance)?,
                ))
            })
            .collect::<Out<_>>()?;
        Ok(JsEvidence(stat::Evidence::Choose { repeats }))
    }
}

/// The verdict of `rule` on `evidence`, once its digest equals the one `recorded` before the run:
/// `[tag, unmet, figures]`, the tag `"success"`, `"partial"` or `"failed"`, the unmet conditions
/// as `[name, reason]`, and the figures as exact texts, or `null`: for P2 `[mean recovery, mean
/// placebo recovery, mean paired difference to random search, variance of that mean]`, for P6
/// `[kept right, repeats, sum of the random pick's chances]`.
#[wasm_bindgen]
pub fn stat_judge(rule: &JsSuccessRule, evidence: &JsEvidence, recorded: &str) -> Out<JsValue> {
    stat::judge(&rule.0, &evidence.0, recorded)
        .map(|v| judged(&v))
        .map_err(refused)
}

/// Whether the paired differences, one for each repeat, are above 0 by `k` standard errors of
/// their mean, run by run: mean > 0 and mean² > k² V. Equality is not above.
#[wasm_bindgen]
pub fn stat_above(differences: JsValue, k: JsValue) -> Out<bool> {
    stat::above(&exacts(&differences)?, &exact(&k)?).map_err(refused)
}

// measure.ledger

/// SHA-256 of `data`, in lowercase hex: the hash the ledger chains with, implemented in the crate.
#[wasm_bindgen]
pub fn ledger_sha256(data: &[u8]) -> String {
    ledger::hex(&ledger::sha256(data))
}

/// Records given as an array of byte arrays.
fn records_of(v: &JsValue) -> Out<Vec<Vec<u8>>> {
    list(v, "the records")?
        .iter()
        .map(|r| {
            r.dyn_ref::<Uint8Array>()
                .map(Uint8Array::to_vec)
                .ok_or_else(|| outside("a record", format!("{} is not a Uint8Array", show(r))))
        })
        .collect()
}

fn records_out(records: &[Vec<u8>]) -> Array {
    records
        .iter()
        .map(|r| JsValue::from(Uint8Array::from(r.as_slice())))
        .collect()
}

/// An append-only chain of records: `append(kind, fields, streams)`, `end()`, `records` (an
/// array of byte arrays), `head`, `length` and `bytes()`.
#[wasm_bindgen(js_name = Ledger)]
pub struct JsLedger(ledger::Ledger);

/// A record of `kind` with `fields`, an array of `[name, value]` texts; `streams` is `"-"` when
/// none is given.
fn record_of(kind: &str, fields: &JsValue, streams: Option<String>) -> Out<ledger::Record> {
    let fields = list(fields, "the fields")?
        .iter()
        .map(|f| {
            let pair = strings(f, "a field")?;
            let [name, value] = <[String; 2]>::try_from(pair)
                .map_err(|_| outside("a field", "it is not two texts [name, value]".into()))?;
            Ok((name, value))
        })
        .collect::<Out<_>>()?;
    let mut record = ledger::Record::new(kind, &streams.unwrap_or_else(|| "-".into()), &[]);
    record.fields = fields;
    Ok(record)
}

#[wasm_bindgen(js_class = Ledger)]
impl JsLedger {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> JsLedger {
        JsLedger(ledger::Ledger::new())
    }

    /// Appends a record of `kind` with `fields`, an array of `[name, value]` texts, chained to
    /// the record before. `streams` is `"-"` when none is given.
    pub fn append(&mut self, kind: &str, fields: JsValue, streams: Option<String>) -> Out<()> {
        let record = record_of(kind, &fields, streams)?;
        self.0.append(&record).map_err(refused)
    }

    /// Ends the ledger with the record `end`.
    pub fn end(&mut self) -> Out<()> {
        self.0.end().map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn records(&self) -> Array {
        records_out(self.0.records())
    }

    #[wasm_bindgen(getter)]
    pub fn head(&self) -> String {
        self.0.head()
    }

    /// The number of records.
    #[wasm_bindgen(getter)]
    pub fn length(&self) -> usize {
        self.0.records().len()
    }

    /// Every record's bytes, one after another.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }
}

/// A ledger passing through: `append(kind, fields, streams)` and `end()` each give the record's
/// bytes for the caller to keep where it likes, and the chain keeps only `head`, `count` and
/// `ended`. The bytes it gives, joined, are a `Ledger`'s `bytes()` for the same records.
/// `Chain.resume(head, count)` goes on from a chain's own head and count.
#[wasm_bindgen(js_name = Chain)]
pub struct JsChain(ledger::Chain);

#[wasm_bindgen(js_class = Chain)]
impl JsChain {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> JsChain {
        JsChain(ledger::Chain::new())
    }

    /// A chain that goes on from `count` records whose last has the hash `head`. Refused with
    /// `OutsideDomain`: a head that is not 64 lowercase hex digits, and a count of 0 with a head
    /// that is not 64 zeros, or the reverse.
    pub fn resume(head: &str, count: JsValue) -> Out<JsChain> {
        ledger::Chain::resume(head, self::count(&count)?)
            .map(JsChain)
            .map_err(refused)
    }

    /// Chains a record of `kind` with `fields`, an array of `[name, value]` texts, and gives its
    /// bytes. Refused as `Ledger.append` refuses.
    pub fn append(&mut self, kind: &str, fields: JsValue, streams: Option<String>) -> Out<Vec<u8>> {
        let record = record_of(kind, &fields, streams)?;
        self.0.append(&record).map_err(refused)
    }

    /// Ends the chain with the record `end` and gives its bytes.
    pub fn end(&mut self) -> Out<Vec<u8>> {
        self.0.end().map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn head(&self) -> String {
        self.0.head().into()
    }

    /// The number of records chained, the end included.
    #[wasm_bindgen(getter)]
    pub fn count(&self) -> usize {
        self.0.count()
    }

    #[wasm_bindgen(getter)]
    pub fn ended(&self) -> bool {
        self.0.ended()
    }
}

fn finished() -> JsValue {
    outside("a session", "the session has finished".into())
}

/// An oracle session that records itself in a ledger: `new Session(task, seed, budget, {batch,
/// mode, rule, view, before})`; `evaluate(answer)` and `report(answer)` as the oracle answers
/// them, `ledger` so far, and `finish()`, which ends and returns the ledger. `rule` is a
/// `SuccessRule` or its text.
#[wasm_bindgen(js_name = Session)]
pub struct JsSession(Option<ledger::Session>);

#[wasm_bindgen(js_class = Session)]
impl JsSession {
    #[wasm_bindgen(constructor)]
    pub fn new(task: &str, seed: JsValue, budget: &JsBudget, options: JsValue) -> Out<JsSession> {
        let batch = option(&options, "batch")?
            .map(|b| batch_of(&b))
            .transpose()?;
        let view = option(&options, "view")?
            .map(|v| {
                v.as_string()
                    .ok_or_else(|| outside("a view", format!("{} is not a text", show(&v))))
            })
            .transpose()?;
        let declared = ledger::Declared {
            rule: option(&options, "rule")?.map(|r| rule_of(&r)).transpose()?,
            view,
            before: option(&options, "before")?.map(|b| count(&b)).transpose()?,
        };
        ledger::Session::declared(
            task,
            seed::Seed(count(&seed)?),
            budget.0,
            batch,
            mode_of(&options)?,
            &declared,
        )
        .map(|s| JsSession(Some(s)))
        .map_err(refused)
    }

    /// Scores the answer (a text) on the aim part and records it: `[score, failed]` as
    /// `Aim.evaluate` gives it, or its refusal, thrown after it is recorded.
    pub fn evaluate(&mut self, answer: &str) -> Out<JsValue> {
        let session = self.0.as_mut().ok_or_else(finished)?;
        let (score, failed) = session.evaluate(answer).map_err(refused)?;
        Ok(scored(score, failed))
    }

    /// Offers the answer (a text) for a call: its gates, its place in the budget and its batch
    /// are fixed now, in offer order, and its record waits for `commit`.
    pub fn offer(&mut self, answer: &str) -> Out<JsTicket> {
        let session = self.0.as_mut().ok_or_else(finished)?;
        Ok(JsTicket::of(session.offer(answer)))
    }

    /// The answer to an offered call, `[score, failed]` as `evaluate` gives it, or its refusal
    /// thrown. It changes nothing, and the ticket keeps the answer for its commit.
    pub fn score(&self, ticket: &JsTicket) -> Out<JsValue> {
        let session = self.0.as_ref().ok_or_else(finished)?;
        evaluated(ticket.answer(|t| session.score(t)))
    }

    /// Commits an offered call with the answer its ticket keeps, scoring it now if it was never
    /// scored, and chains every record that no longer waits, in offer order: how many it chained.
    /// A ticket that is not an offer of this session waiting for its answer is refused with
    /// `OutsideDomain`.
    pub fn commit(&mut self, ticket: &JsTicket) -> Out<usize> {
        let session = self.0.as_mut().ok_or_else(finished)?;
        let result = ticket.answer(|t| session.score(t));
        session.commit(&ticket.ticket, result).map_err(refused)
    }

    /// Reads the report part for the answer (a text) and records it.
    pub fn report(&mut self, answer: &str) -> Out<String> {
        let session = self.0.as_mut().ok_or_else(finished)?;
        exact_text(session.report(answer))
    }

    /// The ledger so far, as a copy.
    #[wasm_bindgen(getter)]
    pub fn ledger(&self) -> Out<JsLedger> {
        let session = self.0.as_ref().ok_or_else(finished)?;
        Ok(JsLedger(session.ledger().clone()))
    }

    /// Ends the session and returns its ledger. The session cannot be used after.
    pub fn finish(&mut self) -> Out<JsLedger> {
        let session = self.0.take().ok_or_else(finished)?;
        Ok(JsLedger(session.finish()))
    }
}

/// Replays a session's records (an array of byte arrays): `null` when every byte is reproduced,
/// else `[record, field]` for the first field that differs, or `["end", null]` when there is no
/// end.
#[wasm_bindgen]
pub fn ledger_replay(records: JsValue) -> Out<JsValue> {
    Ok(match ledger::replay(&records_of(&records)?) {
        None => JsValue::NULL,
        Some(ledger::Divergence::At { record, field }) => tuple(&[n(record), s(&field)]),
        Some(ledger::Divergence::NoEnd) => tuple(&[s("end"), JsValue::NULL]),
    })
}

/// The first record whose `prev` is not the hash of the record before it, or `null`.
#[wasm_bindgen]
pub fn ledger_first_break(records: JsValue) -> Out<JsValue> {
    Ok(ledger::first_break(&records_of(&records)?).map_or(JsValue::NULL, n))
}

// search.arm

/// The arm that leaves the network as it is. Returns a `Run`, whose `final` is the network the
/// host left in place.
#[wasm_bindgen]
pub fn arm_no_edit(host: &JsHost, net: &JsNetwork) -> Out<JsRun> {
    let run = arm::no_edit(&mut host.0.borrow_mut(), &net.0);
    run.map(JsRun).map_err(refused)
}

/// The reference repair: the healthy network, left in place. Returns a `Run`.
#[wasm_bindgen]
pub fn arm_reference(host: &JsHost, net: &JsNetwork, healthy: &JsNetwork) -> Out<JsRun> {
    let run = arm::reference(&mut host.0.borrow_mut(), &net.0, &healthy.0);
    run.map(JsRun).map_err(refused)
}

/// The placebo: one random edit of `size` weights, from the stream `arm.placebo` of `seed`.
/// Returns a `Run`.
#[wasm_bindgen]
pub fn arm_placebo(host: &JsHost, net: &JsNetwork, size: JsValue, seed: JsValue) -> Out<JsRun> {
    let (size, seed) = (count(&size)?, seed::Seed(count(&seed)?));
    let run = arm::placebo(&mut host.0.borrow_mut(), &net.0, size, seed);
    run.map(JsRun).map_err(refused)
}

/// Random search under the host's budget: random edits of `size` weights of `net`, from the
/// stream `arm.search` of `seed`; the best proposed, and kept if the select part does not object.
/// Returns a `Run`.
#[wasm_bindgen]
pub fn arm_random_search(
    host: &JsHost,
    net: &JsNetwork,
    size: JsValue,
    seed: JsValue,
) -> Out<JsRun> {
    let (size, seed) = (count(&size)?, seed::Seed(count(&seed)?));
    let run = arm::random_search(&mut host.0.borrow_mut(), &net.0, size, seed);
    run.map(JsRun).map_err(refused)
}

/// The majority floor: the network that answers the aim part's commonest class everywhere.
/// Returns a `Run`.
#[wasm_bindgen]
pub fn arm_majority(host: &JsHost, net: &JsNetwork) -> Out<JsRun> {
    let run = arm::majority(&mut host.0.borrow_mut(), &net.0);
    run.map(JsRun).map_err(refused)
}

/// The trained arm: the start's architecture fitted by `steps` full-batch steps of size `rate` on
/// `labels` points of the aim part, drawn from the stream `arm.trained` of `seed`, the weights
/// rounded to 4 decimals. It spends no call; its price is in labels. `rate` is exact in either
/// mode, a safe integer, a `BigInt` or a text such as `"1/10"`. Returns a `Run`.
#[wasm_bindgen]
pub fn arm_trained(
    host: &JsHost,
    start: &JsNetwork,
    labels: JsValue,
    steps: JsValue,
    rate: JsValue,
    seed: JsValue,
) -> Out<JsRun> {
    let (labels, steps, rate) = (count(&labels)?, count(&steps)?, exact(&rate)?);
    let seed = seed::Seed(count(&seed)?);
    let run = arm::trained(
        &mut host.0.borrow_mut(),
        &start.0,
        labels,
        steps,
        &rate,
        seed,
    );
    run.map(JsRun).map_err(refused)
}

// search.choose

/// The candidate to keep, by index: the one scoring highest on the host's select part, a tie
/// going to the lowest index; one that does not read or fails a free gate is never kept, and
/// `null` when none is left. Each candidate is a `Network` or a text. It costs no call, and no
/// score leaves the host.
#[wasm_bindgen]
pub fn choose_pick(host: &JsHost, candidates: JsValue) -> Out<JsValue> {
    let candidates = list(&candidates, "the candidates")?
        .iter()
        .map(|c| text_of(c, "a candidate").map(|t| gate::Candidate::read(&t)))
        .collect::<Out<Vec<_>>>()?;
    let kept = choose::pick(&host.0.borrow(), &candidates).map_err(refused)?;
    Ok(kept.map_or(JsValue::NULL, n))
}

// search.repair

/// A specification given as a rule list's text, read against the network's inputs and outputs.
fn spec_of(v: &JsValue, net: &net::Network<Rational>) -> Out<read::RuleList> {
    let widths = net.widths();
    let (inputs, outputs) = (widths[0], widths[widths.len() - 1]);
    read::RuleList::parse(&text_of(v, "a rule list")?, inputs, outputs).map_err(refused)
}

/// A repair as `[network, move]`, `[network, null]` for a network left as it is, or `[null,
/// null]`. A move is `["outputs", order]`, `["inputs", order]` or `["program", text]`.
fn repaired(r: repair::Repair) -> JsValue {
    let Some((net, how)) = r else {
        return tuple(&[JsValue::NULL, JsValue::NULL]);
    };
    let how = match how {
        None => JsValue::NULL,
        Some(repair::Move::Outputs(o)) => tuple(&[s("outputs"), indices_out(&o)]),
        Some(repair::Move::Inputs(o)) => tuple(&[s("inputs"), indices_out(&o)]),
        Some(repair::Move::Program(t)) => tuple(&[s("program"), s(&t)]),
    };
    tuple(&[JsNetwork(net).into(), how])
}

/// The repair of a visible fault by structure: units with a common factor divided by it, and the
/// output biases set by the margin law, kept if the network then agrees with `spec` (a rule
/// list's text) everywhere on `domain`.
#[wasm_bindgen]
pub fn repair_visible(net: &JsNetwork, spec: JsValue, domain: JsValue) -> Out<JsValue> {
    let spec = spec_of(&spec, &net.0)?;
    let r = repair::visible(&net.0, &spec, &self::domain(&domain)?).map_err(refused)?;
    Ok(repaired(r))
}

/// The repair of an invisible fault by its class: the first transposition of two output rows,
/// then of two input columns, that agrees with `spec` (a rule list's text) everywhere on
/// `domain`.
#[wasm_bindgen]
pub fn repair_invisible(net: &JsNetwork, spec: JsValue, domain: JsValue) -> Out<JsValue> {
    let spec = spec_of(&spec, &net.0)?;
    let r = repair::invisible(&net.0, &spec, &self::domain(&domain)?).map_err(refused)?;
    Ok(repaired(r))
}

/// The candidates of `invisible`, in its order: `[[network, move], ...]`.
#[wasm_bindgen]
pub fn repair_invisible_candidates(net: &JsNetwork) -> Out<Array> {
    let candidates = repair::invisible_candidates(&net.0).map_err(refused)?;
    Ok(candidates
        .into_iter()
        .map(|(n, m)| repaired(Some((n, Some(m)))))
        .collect())
}

/// The repair guided by the structure reader's reading: a renaming of the outputs, then of the
/// inputs, that makes the reading the specification (a rule list's text), kept if it agrees
/// everywhere on `domain`.
#[wasm_bindgen]
pub fn repair_from_reading(net: &JsNetwork, spec: JsValue, domain: JsValue) -> Out<JsValue> {
    let spec = spec_of(&spec, &net.0)?;
    let r = repair::from_reading(&net.0, &spec, &self::domain(&domain)?).map_err(refused)?;
    Ok(repaired(r))
}

/// What a learner learned: `network`, the network it ends on; `edit`, the edit from the start to
/// it; `mistakes`, each `[pass, point, chosen]` in order; `passes`, the passes it made; and
/// `converged`, whether its last pass made no mistake.
#[wasm_bindgen(js_name = Learned)]
pub struct JsLearned(repair::Learned);

#[wasm_bindgen(js_class = Learned)]
impl JsLearned {
    #[wasm_bindgen(getter)]
    pub fn network(&self) -> JsNetwork {
        JsNetwork(self.0.network.clone())
    }

    #[wasm_bindgen(getter)]
    pub fn edit(&self) -> JsEdit {
        JsEdit(self.0.edit.clone())
    }

    #[wasm_bindgen(getter)]
    pub fn mistakes(&self) -> Array {
        self.0
            .mistakes
            .iter()
            .map(|m| tuple(&[n(m.pass), n(m.point), n(m.chosen)]))
            .collect()
    }

    #[wasm_bindgen(getter)]
    pub fn passes(&self) -> usize {
        self.0.passes
    }

    #[wasm_bindgen(getter)]
    pub fn converged(&self) -> bool {
        self.0.converged
    }
}

/// The perceptron (Collins 2002, Figure 2) from any one-layer linear network: `points` are
/// `[x, class]`, and each mistake adds the point to its class's row and subtracts it from the
/// chosen one's, with 1 to and from their biases, for at most `passes` passes.
#[wasm_bindgen]
pub fn repair_perceptron(start: &JsNetwork, points: JsValue, passes: JsValue) -> Out<JsLearned> {
    let points = labelled(&points, "the perceptron")?;
    repair::perceptron(&start.0, &points, count(&passes)?)
        .map(JsLearned)
        .map_err(refused)
}

/// The averaged perceptron (Collins 2002, §2.5): the run `perceptron` makes from the same
/// arguments, its network each weight and bias's exact mean over every point of every pass, a run
/// that converges early holding its last weights through the passes it does not run.
#[wasm_bindgen]
pub fn repair_averaged_perceptron(
    start: &JsNetwork,
    points: JsValue,
    passes: JsValue,
) -> Out<JsLearned> {
    let points = labelled(&points, "the averaged perceptron")?;
    repair::averaged_perceptron(&start.0, &points, count(&passes)?)
        .map(JsLearned)
        .map_err(refused)
}

/// Winnow (Littlestone 1988) over inputs of 0 and 1 and two classes: `variant` is
/// `"eliminate"` (WINNOW1) or `"demote"` (WINNOW2), its weights exact, as a two-output network.
#[wasm_bindgen]
pub fn repair_winnow(
    points: JsValue,
    alpha: JsValue,
    theta: JsValue,
    #[wasm_bindgen(unchecked_param_type = "\"eliminate\" | \"demote\"")] variant: &str,
    passes: JsValue,
) -> Out<JsLearned> {
    let points = labelled(&points, "Winnow")?;
    let variant = chosen::<repair::Winnow>(variant)?;
    repair::winnow(
        &points,
        exact(&alpha)?,
        exact(&theta)?,
        variant,
        count(&passes)?,
    )
    .map(JsLearned)
    .map_err(refused)
}
