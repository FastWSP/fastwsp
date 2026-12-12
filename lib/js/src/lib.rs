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
//! a `BigInt` or such a text is read exactly; any other JavaScript number is refused with
//! `InexactRefused`, never approximated. A `u64` crosses as a `BigInt`; counts and indices as
//! numbers.

use fastwsp::ground::{edit, gate, net, num, seed, text};
use fastwsp::host::{protocol, task};
use fastwsp::know::shrink;
use fastwsp::law::table;
use fastwsp::make::{data, fault, grow};
use fastwsp::measure::stat;
use js_sys::{Array, BigInt, Object, Reflect};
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

/// A JavaScript number, `BigInt` or text read as an exact rational.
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

/// A whole number of at least `least`, for the quantity `what`: a safe integer or a `BigInt`.
/// Anything else, or a smaller number, is refused as `OutsideDomain`, and one too large as
/// `Overflow`.
fn whole(v: &JsValue, least: u8, what: &'static str) -> Out<u128> {
    let not_whole = || outside(what, format!("{} is not a whole number", show(v)));
    let i: i128 = if let Some(b) = v.dyn_ref::<BigInt>() {
        digits(b).parse().map_err(|_| overflow(what))?
    } else if let Some(x) = v.as_f64() {
        safe_integer(x).ok_or_else(not_whole)?
    } else {
        return Err(not_whole());
    };
    if i < i128::from(least) {
        return Err(outside(what, format!("{} is below {least}", show(v))));
    }
    u128::try_from(i).map_err(|_| overflow(what))
}

/// A count or an index: a whole number of at least 0.
fn count<T: TryFrom<u128>>(v: &JsValue) -> Out<T> {
    T::try_from(whole(v, 0, "a count")?).map_err(|_| overflow("a count"))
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
                let w: Array = l.w_all().chunks(l.cols()).map(exacts_out).collect();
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

// ground.num

/// A bound on how far float mode's outputs can lie from the exact ones, over every point of
/// `domain` (one array of exact values per input). It is 0 where every value is exactly a
/// double. A tanh layer is refused with `OutsideDomain`.
#[wasm_bindgen]
pub fn num_float_error(net: &JsNetwork, domain: JsValue) -> Out<f64> {
    num::float_error(&net.0, &self::domain(&domain)?).map_err(refused)
}

// ground.text

/// Reads a network from its text. A `GrammarError`'s `errors` lists every unreadable line.
#[wasm_bindgen]
pub fn text_parse(text: &str) -> Out<JsNetwork> {
    text::parse(text).map(JsNetwork).map_err(refused)
}

fn layout(layout: Option<String>, decimals: &JsValue) -> Out<(text::Layout, Option<u32>)> {
    let layout = layout
        .as_deref()
        .unwrap_or("dense")
        .parse()
        .map_err(refused)?;
    let decimals = given(decimals).map(count::<u32>).transpose()?;
    Ok((layout, decimals))
}

/// Writes a network as text: layout `"dense"` (the default) or `"sparse"`; `decimals` rounds
/// to that many digits.
#[wasm_bindgen]
pub fn text_render(net: &JsNetwork, layout: Option<String>, decimals: JsValue) -> Out<String> {
    let (layout, decimals) = self::layout(layout, &decimals)?;
    Ok(text::render(&net.0, layout, decimals.into()))
}

/// The length of a network's text, in characters.
#[wasm_bindgen]
pub fn text_length(net: &JsNetwork, layout: Option<String>, decimals: JsValue) -> Out<usize> {
    let (layout, decimals) = self::layout(layout, &decimals)?;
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
        count(&max_params)?,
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

// law.table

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
    let s = table::support(&net.0, &self::domain(&domain)?, &parts).map_err(refused)?;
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
    Ok(tuple(&[tuple(&places), exact_out(&s.reached)]))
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
/// `domain`, `default` (`undefined` when the table is not a rule list), `points`, `length` and
/// `reference`. A point is `[x, label]`, or `[x, value]` on a curve.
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
}

/// The programmer's whole view: `[name, value]` pairs in the kind's order.
#[wasm_bindgen]
pub fn task_view(task: &JsTask) -> Out<JsValue> {
    let pairs: Array = task
        .0
        .view()
        .map_err(refused)?
        .iter()
        .map(|(k, v)| tuple(&[s(k), s(v)]))
        .collect();
    Ok(pairs.into())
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

/// The score of an answer, exact: an array in the kind's order, or `["refused", reasons]`. A bad
/// answer is never thrown.
#[wasm_bindgen]
pub fn task_score(task: &JsTask, answer: JsValue) -> Out<JsValue> {
    Ok(verdict(
        &task.0.score(&self::answer(&answer)).map_err(refused)?,
    ))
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
    pub fn judgements(&self) -> Array {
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
                };
                tuple(&[s(name), value])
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
#[wasm_bindgen]
pub fn stat_selective(answers: JsValue, key: JsValue) -> Out<JsValue> {
    let got = stat::selective(&self::answers(&answers)?, &keys(&key)?).map_err(refused)?;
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

/// A count of replies that grows item by item: `add(reply, key)`, `merge(other)`, `items` and
/// `result()`, which is `selectiveLean` over the items added, however they were split.
#[wasm_bindgen(js_name = SelectiveLeanFold)]
pub struct JsSelectiveLeanFold(stat::SelectiveLeanFold);

#[wasm_bindgen(js_class = SelectiveLeanFold)]
impl JsSelectiveLeanFold {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::new_without_default)]
    pub fn new() -> JsSelectiveLeanFold {
        JsSelectiveLeanFold(stat::SelectiveLeanFold::new())
    }

    /// Adds one item: its reply, a `Reply` or an object with its fields, and its key.
    pub fn add(&mut self, reply: JsValue, key: JsValue) -> Out<()> {
        let reply = reply_of(&reply)?;
        self.0.add(reply, count(&key)?).map_err(refused)
    }

    /// Adds every item of `other`.
    pub fn merge(&mut self, other: &JsSelectiveLeanFold) -> Out<()> {
        self.0.merge(&other.0).map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn items(&self) -> f64 {
        self.0.items() as f64
    }

    /// The count of the items added so far.
    pub fn result(&self) -> Out<JsSelectiveLean> {
        self.0.result().map(JsSelectiveLean).map_err(refused)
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
    order: String,
) -> Out<JsSelectiveLeanPaired> {
    let order: stat::PairOrder = order.parse().map_err(refused)?;
    stat::selective_lean_paired(&replies(&a)?, &replies(&b)?, &keys(&key)?, order)
        .map(JsSelectiveLeanPaired)
        .map_err(refused)
}
