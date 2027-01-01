//! The binding of the spaces of `fastwsp::ground::vec`: a space as a value, and what two rows of
//! one space share.

use super::vec_int16::JsInt16Vectors;
use super::{
    chosen, count, frozen, given, list, outside, overflow, refused, s, show, signed, strings,
};
use super::{tally, JsInt8Vectors, Out};
use fastwsp::ground::vec;
use js_sys::BigInt;
use wasm_bindgen::prelude::*;

const MEETING: &str = "a meeting of two vectors";

/// A digest given as a text, or nothing for `undefined` or `null`.
fn digest_in(v: &JsValue, what: &'static str) -> Out<Option<String>> {
    match given(v) {
        None => Ok(None),
        Some(t) => t
            .as_string()
            .map(Some)
            .ok_or_else(|| outside(what, format!("{} is not a text", show(t)))),
    }
}

/// A space as a value (VEC-SPACE): `new Space(width, coding, family, splitter, rules)`, the
/// declaration of how texts became vectors. `coding` is one of the words `counts`, `int8` and
/// `int16`, `family` one of `none`, `fnv1a64` and `fnv1a64-signed`, and `splitter` and `rules`
/// digests of 64 lowercase hex digits, or left out. `width` goes out as a number while it is a
/// safe integer and a `BigInt` past it.
#[wasm_bindgen(js_name = vec_Space)]
pub struct JsVecSpace(pub(crate) vec::Space);

/// The class of a space, for a binding that returns one.
pub(crate) fn space_out(v: vec::Space) -> JsVecSpace {
    JsVecSpace(v)
}

#[wasm_bindgen(js_class = vec_Space)]
impl JsVecSpace {
    #[wasm_bindgen(constructor)]
    pub fn new(
        width: JsValue,
        #[wasm_bindgen(unchecked_param_type = "\"counts\" | \"int8\" | \"int16\"")] coding: &str,
        #[wasm_bindgen(unchecked_param_type = "\"none\" | \"fnv1a64\" | \"fnv1a64-signed\"")]
        family: &str,
        splitter: JsValue,
        rules: JsValue,
    ) -> Out<JsVecSpace> {
        let width: u64 = count(&width)?;
        let coding = chosen::<vec::Coding>(coding)?;
        let family = chosen::<vec::Family>(family)?;
        let splitter = digest_in(&splitter, "a vector space")?;
        let rules = digest_in(&rules, "a vector space")?;
        vec::Space::new(splitter.as_deref(), rules.as_deref(), family, width, coding)
            .map(space_out)
            .map_err(refused)
    }

    /// The digest of the splitter, or `undefined`.
    #[wasm_bindgen(getter)]
    pub fn splitter(&self) -> Option<String> {
        self.0.splitter().map(String::from)
    }

    /// The digest of the rules, or `undefined`.
    #[wasm_bindgen(getter)]
    pub fn rules(&self) -> Option<String> {
        self.0.rules().map(String::from)
    }

    /// How a token found its slot, as its word.
    #[wasm_bindgen(getter)]
    pub fn family(&self) -> String {
        self.0.family().as_str().into()
    }

    /// The number of slots, which is the dimension.
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> JsValue {
        tally(self.0.width())
    }

    /// What a coordinate is, as its word.
    #[wasm_bindgen(getter)]
    pub fn coding(&self) -> String {
        self.0.coding().as_str().into()
    }

    /// The text, six lines.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// The bytes: the text in UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// Nothing when the two spaces have one digest. Refused with `OutsideDomain`, naming both
    /// digests, otherwise.
    pub fn same(&self, other: &JsVecSpace) -> Out<()> {
        self.0.same(&other.0).map_err(refused)
    }

    /// The row the space declares for `tokens`, made by `hashedCounts` over the width, each
    /// `[slot, count]`; a slot is a number, or a `BigInt` when the width passes 2⁵³ − 1. Refused
    /// with `OutsideDomain` under the family `none`.
    pub fn counts(&self, tokens: JsValue) -> Out<JsValue> {
        let counts = self
            .0
            .counts(&strings(&tokens, "tokens")?)
            .map_err(refused)?;
        let big = self.0.width() > (1 << 53) - 1;
        Ok(frozen(counts.into_iter().map(|(slot, c)| {
            let slot = if big {
                BigInt::from(slot).into()
            } else {
                JsValue::from_f64(slot as f64)
            };
            frozen([slot, JsValue::from_f64(c as f64)])
        })))
    }

    /// Nothing when the coding is `int8` and the vectors' dimension is the width. Refused with
    /// `OutsideDomain` otherwise.
    #[wasm_bindgen(js_name = holdsInt8)]
    pub fn holds_int8(&self, vectors: &JsInt8Vectors) -> Out<()> {
        self.0.holds_int8(&vectors.0).map_err(refused)
    }

    /// Nothing when the coding is `int16` and the vectors' dimension is the width. Refused with
    /// `OutsideDomain` otherwise.
    #[wasm_bindgen(js_name = holdsInt16)]
    pub fn holds_int16(&self, vectors: &JsInt16Vectors) -> Out<()> {
        self.0.holds_int16(&vectors.0).map_err(refused)
    }
}

/// What two rows of one space share (VEC-SPACE): `new Meeting(space, shared, first, dot)`, the
/// digest of the space, the number of slots where neither row is 0, the least of them and the
/// exact dot product over them, `first` and `dot` left out exactly when `shared` is 0. A count
/// or a slot goes in as a safe integer or a `BigInt` and out as a number while it is a safe
/// integer and a `BigInt` past it; `dot` goes in as a safe integer or a `BigInt` and out as its
/// decimal text, or `undefined`.
#[wasm_bindgen(js_name = vec_Meeting)]
pub struct JsVecMeeting(pub(crate) vec::Meeting);

/// The class of a meeting, for a binding that returns one.
pub(crate) fn meeting_out(v: vec::Meeting) -> JsVecMeeting {
    JsVecMeeting(v)
}

#[wasm_bindgen(js_class = vec_Meeting)]
impl JsVecMeeting {
    #[wasm_bindgen(constructor)]
    pub fn new(space: &str, shared: JsValue, first: JsValue, dot: JsValue) -> Out<JsVecMeeting> {
        let shared: u64 = count(&shared)?;
        let first: Option<u64> = given(&first).map(count).transpose()?;
        let dot = given(&dot).map(signed).transpose()?;
        vec::Meeting::new(space, shared, first, dot)
            .map(meeting_out)
            .map_err(refused)
    }

    /// The one digest both spaces have.
    #[wasm_bindgen(getter)]
    pub fn space(&self) -> String {
        self.0.space().into()
    }

    /// The number of slots where neither row is 0.
    #[wasm_bindgen(getter)]
    pub fn shared(&self) -> JsValue {
        tally(self.0.shared())
    }

    /// The least shared slot, or `undefined`.
    #[wasm_bindgen(getter)]
    pub fn first(&self) -> JsValue {
        self.0.first().map_or(JsValue::UNDEFINED, tally)
    }

    /// The dot product over the shared slots as decimal text, or `undefined` when nothing was
    /// scored.
    #[wasm_bindgen(getter)]
    pub fn dot(&self) -> JsValue {
        self.0
            .dot()
            .map_or(JsValue::UNDEFINED, |d| s(&d.to_string()))
    }

    /// Whether no slot is shared.
    #[wasm_bindgen(getter, js_name = isDisjoint)]
    pub fn is_disjoint(&self) -> bool {
        self.0.is_disjoint()
    }

    /// The text, six lines.
    pub fn text(&self) -> String {
        self.0.text()
    }

    /// The bytes: the text in UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }
}

/// A row as an array of `[slot, value]` pairs, each a safe integer or a `BigInt`: a slot that is
/// negative is no slot, and one past 64 bits is past every width, each refused with
/// `OutsideDomain`, and a value outside a 64-bit integer with `Overflow`.
fn meeting_row(v: &JsValue, name: &str) -> Out<Vec<(u64, i64)>> {
    list(v, MEETING)?
        .iter()
        .enumerate()
        .map(|(k, pair)| {
            let items = list(pair, MEETING)?;
            let [slot, value] = &items[..] else {
                return Err(outside(
                    MEETING,
                    format!(
                        "row {name}, entry {k}: {} is not a [slot, value] pair",
                        show(pair)
                    ),
                ));
            };
            let slot = signed(slot)?;
            let slot = u64::try_from(slot).map_err(|_| {
                let why = if slot < 0 {
                    "is no slot: a slot is a whole number from 0"
                } else {
                    "is past every width"
                };
                outside(MEETING, format!("row {name}, entry {k}: slot {slot} {why}"))
            })?;
            let value = i64::try_from(signed(value)?).map_err(|_| overflow(MEETING))?;
            Ok((slot, value))
        })
        .collect()
}

/// What row `a` of `spaceA` and row `b` of `spaceB` share: the slots where neither is 0, the least
/// of them and the exact dot product over them. Refused with `OutsideDomain` for two spaces whose
/// digests differ, then for an entry out of its place in row `a` and then in row `b`; with
/// `Overflow` when the dot product leaves 128 bits.
#[wasm_bindgen]
pub fn vec_meet(
    space_a: &JsVecSpace,
    a: JsValue,
    space_b: &JsVecSpace,
    b: JsValue,
) -> Out<JsVecMeeting> {
    let (a, b) = (meeting_row(&a, "a")?, meeting_row(&b, "b")?);
    vec::meet(&space_a.0, &a, &space_b.0, &b)
        .map(meeting_out)
        .map_err(refused)
}

/// The reasons `meeting` is not what the two rows share, an empty frozen array when it holds,
/// checked without `meet`. Refused as `meet` refuses.
#[wasm_bindgen]
pub fn vec_verify_meeting(
    space_a: &JsVecSpace,
    a: JsValue,
    space_b: &JsVecSpace,
    b: JsValue,
    meeting: &JsVecMeeting,
) -> Out<JsValue> {
    let (a, b) = (meeting_row(&a, "a")?, meeting_row(&b, "b")?);
    vec::verify_meeting(&space_a.0, &a, &space_b.0, &b, &meeting.0)
        .map(|r| frozen(r.iter().map(|x| s(x))))
        .map_err(refused)
}
