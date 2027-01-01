//! The binding of `fastwsp::ground::seed`'s rounding onto a grid and weighted draw (SEED-ROUND,
//! SEED-CHOICE). A stream is given as a seed, a whole number, and a name.

use super::{chosen, count, exact, exacts, frozen, refused, s, Out};
use fastwsp::ground::{num, seed};
use js_sys::Array;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

fn stream_of(seed: &JsValue, name: &str) -> Out<seed::Stream> {
    Ok(seed::Seed(count(seed)?).stream(name))
}

/// The weights of a draw, read one by one into a list made at their number once, so that up to
/// 2^20 of them cross with nothing held beside the list; anything but an array is refused as
/// any list of exact numbers is.
fn weights_of(v: &JsValue) -> Out<Vec<num::Rational>> {
    if !Array::is_array(v) {
        return exacts(v);
    }
    let items = v.unchecked_ref::<Array>();
    let mut out = Vec::with_capacity(items.length() as usize);
    for item in items.iter() {
        out.push(exact(&item)?);
    }
    Ok(out)
}

/// A fraction rounded onto a grid by chance (SEED-ROUND): `x`, `grid`, the grid points `low`
/// and `high` either side and the `chance` of going up, as exact texts, the words read from
/// position `at`, `used` of them, each a `BigInt`, and whether it went `up`. `new Rounded(x,
/// grid, low, high, chance, at, used, up)` builds one to be checked by `verifyRounded`. `free()`
/// it when done.
#[wasm_bindgen(js_name = seed_Rounded)]
pub struct JsRounded(seed::Rounded);

#[wasm_bindgen(js_class = seed_Rounded)]
impl JsRounded {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        x: JsValue,
        grid: JsValue,
        low: JsValue,
        high: JsValue,
        chance: JsValue,
        at: JsValue,
        used: JsValue,
        up: bool,
    ) -> Out<JsRounded> {
        seed::Rounded::new(
            exact(&x)?,
            exact(&grid)?,
            exact(&low)?,
            exact(&high)?,
            exact(&chance)?,
            count(&at)?,
            count(&used)?,
            up,
        )
        .map(JsRounded)
        .map_err(refused)
    }

    #[wasm_bindgen(getter)]
    pub fn x(&self) -> String {
        self.0.x().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn grid(&self) -> String {
        self.0.grid().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn low(&self) -> String {
        self.0.low().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn high(&self) -> String {
        self.0.high().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn chance(&self) -> String {
        self.0.chance().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn at(&self) -> u64 {
        self.0.at()
    }

    #[wasm_bindgen(getter)]
    pub fn used(&self) -> u64 {
        self.0.used()
    }

    #[wasm_bindgen(getter)]
    pub fn up(&self) -> bool {
        self.0.up()
    }

    #[wasm_bindgen(getter)]
    pub fn result(&self) -> String {
        self.0.result().to_string()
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

    pub fn equals(&self, other: &JsRounded) -> bool {
        self.0 == other.0
    }
}

/// `x` rounded onto the whole multiples of `grid`, up with the chance of its remainder, by one
/// uniform draw on the stream `name` of `seed` from position `at`.
#[wasm_bindgen]
pub fn seed_round_onto(
    x: JsValue,
    grid: JsValue,
    seed: JsValue,
    name: &str,
    at: JsValue,
) -> Out<JsRounded> {
    let (x, grid) = (exact(&x)?, exact(&grid)?);
    seed::round_onto(&x, &grid, &stream_of(&seed, name)?, count(&at)?)
        .map(JsRounded)
        .map_err(refused)
}

/// The reasons `rounded` is not the true rounding of its own `x` onto its own grid from its own
/// position on the stream `name` of `seed`: a frozen array of texts, empty when it is.
#[wasm_bindgen]
pub fn seed_verify_rounded(seed: JsValue, name: &str, rounded: &JsRounded) -> Out<JsValue> {
    seed::verify_rounded(&stream_of(&seed, name)?, &rounded.0)
        .map(|reasons| frozen(reasons.iter().map(|r| s(r))))
        .map_err(refused)
}

/// One weighted draw (SEED-CHOICE): its `scale` (`plain` or `exp`), the number of `options`,
/// the option drawn, `index`, and what it read from position `at`: `used` words, a `BigInt`
/// as `at` is, in `draws` uniform draws, `refused` of its rounds not accepting the option they
/// picked. `new Choice(scale, options, index, at, used, draws, refused)` builds one to be checked
/// by `verifyChoice`. `free()` it when done.
#[wasm_bindgen(js_name = seed_Choice)]
pub struct JsChoice(seed::Choice);

#[wasm_bindgen(js_class = seed_Choice)]
impl JsChoice {
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "\"plain\" | \"exp\"")] scale: &str,
        option_count: JsValue,
        index: JsValue,
        at: JsValue,
        used: JsValue,
        draws: JsValue,
        refused: JsValue,
    ) -> Out<JsChoice> {
        let scale = chosen::<seed::Scale>(scale)?;
        seed::Choice::new(
            scale,
            count(&option_count)?,
            count(&index)?,
            count(&at)?,
            count(&used)?,
            count(&draws)?,
            count(&refused)?,
        )
        .map(JsChoice)
        .map_err(self::refused)
    }

    #[wasm_bindgen(getter)]
    pub fn scale(&self) -> String {
        self.0.scale().as_str().to_string()
    }

    #[wasm_bindgen(getter)]
    pub fn options(&self) -> usize {
        self.0.options()
    }

    #[wasm_bindgen(getter)]
    pub fn index(&self) -> usize {
        self.0.index()
    }

    #[wasm_bindgen(getter)]
    pub fn at(&self) -> u64 {
        self.0.at()
    }

    #[wasm_bindgen(getter)]
    pub fn used(&self) -> u64 {
        self.0.used()
    }

    #[wasm_bindgen(getter)]
    pub fn draws(&self) -> u32 {
        self.0.draws()
    }

    #[wasm_bindgen(getter)]
    pub fn refused(&self) -> u32 {
        self.0.refused()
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

    pub fn equals(&self, other: &JsChoice) -> bool {
        self.0 == other.0
    }
}

/// One option of `weights` drawn in proportion to its weight (`scale` `plain`) or to exp of it
/// (`exp`), with no float, on the stream `name` of `seed` from position `at`, in at most
/// `budget` uniform draws.
#[wasm_bindgen]
pub fn seed_choose(
    weights: JsValue,
    #[wasm_bindgen(unchecked_param_type = "\"plain\" | \"exp\"")] scale: &str,
    seed: JsValue,
    name: &str,
    at: JsValue,
    budget: JsValue,
) -> Out<JsChoice> {
    let (weights, scale) = (weights_of(&weights)?, chosen::<seed::Scale>(scale)?);
    let stream = stream_of(&seed, name)?;
    seed::choose(&weights, scale, &stream, count(&at)?, count(&budget)?)
        .map(JsChoice)
        .map_err(refused)
}

/// The reasons `choice` is not the true draw from `weights` on its own scale from its own
/// position on the stream `name` of `seed`: a frozen array of texts, empty when it is.
#[wasm_bindgen]
pub fn seed_verify_choice(
    weights: JsValue,
    seed: JsValue,
    name: &str,
    choice: &JsChoice,
) -> Out<JsValue> {
    seed::verify_choice(&weights_of(&weights)?, &stream_of(&seed, name)?, &choice.0)
        .map(|reasons| frozen(reasons.iter().map(|r| s(r))))
        .map_err(refused)
}
