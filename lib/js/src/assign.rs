//! The binding of `fastwsp::ground::assign`.

use super::{count, frozen, given, list, n, outside, refused, s, show, signed, Out};
use fastwsp::ground::assign;
use js_sys::{Array, BigInt, Reflect};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// Whole numbers below 2^32 of an array: nodes, rows or columns.
fn nodes_in(v: &JsValue, what: &'static str) -> Out<Vec<u32>> {
    list(v, what)?.iter().map(count).collect()
}

/// A relation's pairs: an array of `[left, right]`.
fn pairs_in(v: &JsValue) -> Out<Vec<(u32, u32)>> {
    list(v, "the pairs")?
        .iter()
        .map(|p| match list(p, "a pair")?.as_slice() {
            [a, b] => Ok((count(a)?, count(b)?)),
            _ => Err(outside(
                "a pair",
                format!("{} is not two nodes [left, right]", show(p)),
            )),
        })
        .collect()
}

/// A table's cells, row by row: a whole number each, or `null` (or `undefined`) for a forbidden
/// cell.
fn costs_in(v: &JsValue) -> Out<Vec<Option<i128>>> {
    list(v, "the cells")?
        .iter()
        .map(|c| given(c).map(signed).transpose())
        .collect()
}

/// Prices of an array: each a safe integer or a `BigInt` within 128 bits.
fn prices_in(v: &JsValue, what: &'static str) -> Out<Vec<i128>> {
    list(v, what)?.iter().map(signed).collect()
}

/// Whole numbers going out as a frozen array of numbers.
fn nodes_out(v: &[u32]) -> JsValue {
    frozen(v.iter().map(|&x| n(x as usize)))
}

/// Costs, prices and totals going out as a frozen array of `BigInt`s, never rounded.
fn wide_out(v: &[i128]) -> JsValue {
    frozen(v.iter().map(|&x| JsValue::from(BigInt::from(x))))
}

/// A pairing of a two-sided relation and a cover (ASSIGN-MATCHING): `new Matching(left, right,
/// pairs, coverLeft, coverRight)`, the pairs `[left, right]` by left node, increasing, and each
/// list of the cover increasing. `matching` gives one whose cover is as large as its pairing,
/// which proves it largest; one built here is judged by `verifyMatching`. Refused with
/// `OutsideDomain`: a side above 2^20, pairs not strictly increasing by left node, a node outside
/// its side, a list of the cover not strictly increasing. `bytes()`, `digest()` and
/// `Matching.read(data)` write it, name it and read it back; `copy()` gives a copy of its own.
#[wasm_bindgen(js_name = assign_Matching)]
pub struct JsAssignMatching(pub(crate) assign::Matching);

impl JsAssignMatching {
    /// The class of a pairing the crate gave, for any binding file of this crate.
    pub(crate) fn of(m: assign::Matching) -> Self {
        Self(m)
    }
}

#[wasm_bindgen(js_class = assign_Matching)]
impl JsAssignMatching {
    #[wasm_bindgen(constructor)]
    pub fn new(
        left: JsValue,
        right: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly (readonly [number, number])[]")]
        pairs: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] cover_left: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] cover_right: JsValue,
    ) -> Out<JsAssignMatching> {
        assign::Matching::new(
            count(&left)?,
            count(&right)?,
            pairs_in(&pairs)?,
            nodes_in(&cover_left, "the cover's left nodes")?,
            nodes_in(&cover_right, "the cover's right nodes")?,
        )
        .map(JsAssignMatching)
        .map_err(refused)
    }

    /// The number of left nodes.
    #[wasm_bindgen(getter)]
    pub fn left(&self) -> usize {
        self.0.left()
    }

    /// The number of right nodes.
    #[wasm_bindgen(getter)]
    pub fn right(&self) -> usize {
        self.0.right()
    }

    /// The pairs, a frozen array of frozen `[left, right]`, by left node, increasing.
    #[wasm_bindgen(
        getter,
        unchecked_return_type = "readonly (readonly [number, number])[]"
    )]
    pub fn pairs(&self) -> JsValue {
        frozen(
            self.0
                .pairs()
                .iter()
                .map(|&(a, b)| frozen([n(a as usize), n(b as usize)])),
        )
    }

    /// The number of pairs.
    #[wasm_bindgen(getter)]
    pub fn size(&self) -> usize {
        self.0.size()
    }

    /// The left nodes of the cover, a frozen array, increasing.
    #[wasm_bindgen(getter = coverLeft, unchecked_return_type = "readonly number[]")]
    pub fn cover_left(&self) -> JsValue {
        nodes_out(self.0.cover_left())
    }

    /// The right nodes of the cover, a frozen array, increasing.
    #[wasm_bindgen(getter = coverRight, unchecked_return_type = "readonly number[]")]
    pub fn cover_right(&self) -> JsValue {
        nodes_out(self.0.cover_right())
    }

    /// The bytes, a `Uint8Array`: the line `assign-matching 1`, the two sides, the number of
    /// pairs and each pair, then each list of the cover with its length; every number 8 bytes,
    /// little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The pairing whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would not
    /// write. It reads structure: whether the pairing is largest is `verifyMatching`'s question.
    pub fn read(data: &[u8]) -> Out<JsAssignMatching> {
        assign::Matching::read(data)
            .map(JsAssignMatching)
            .map_err(refused)
    }

    /// A copy of the pairing.
    pub fn copy(&self) -> JsAssignMatching {
        JsAssignMatching(self.0.clone())
    }
}

/// A cheapest assignment with its prices (ASSIGN-COST): `new Assignment(columns, total,
/// rowPrices, columnPrices, order, second)`, the column of each row, the total, a price for each
/// row and each column, and exactly one of `order`, the rows in an order that shows it the only
/// cheapest, and `second`, another assignment as cheap; `undefined` or `null` is not given.
/// `cheapest` gives one that its prices prove; one built here is judged by `verifyCheapest`.
/// Refused with `OutsideDomain`: both or neither of `order` and `second`, more than 1,024 rows, a
/// list not as long as `columns`, a column or a row not below the side, a price past 2^112 in
/// size. A total and a price come out as `BigInt`. `bytes()`, `digest()` and
/// `Assignment.read(data)` write it, name it and read it back; `copy()` gives a copy of its own.
#[wasm_bindgen(js_name = assign_Assignment)]
pub struct JsAssignAssignment(pub(crate) assign::Assignment);

impl JsAssignAssignment {
    /// The class of an assignment the crate gave, for any binding file of this crate.
    pub(crate) fn of(a: assign::Assignment) -> Self {
        Self(a)
    }
}

#[wasm_bindgen(js_class = assign_Assignment)]
impl JsAssignAssignment {
    #[wasm_bindgen(constructor)]
    pub fn new(
        #[wasm_bindgen(unchecked_param_type = "readonly number[]")] columns: JsValue,
        #[wasm_bindgen(unchecked_param_type = "number | bigint")] total: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly (number | bigint)[]")] row_prices: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly (number | bigint)[]")]
        column_prices: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[] | null | undefined")]
        order: JsValue,
        #[wasm_bindgen(unchecked_param_type = "readonly number[] | null | undefined")]
        second: JsValue,
    ) -> Out<JsAssignAssignment> {
        let only = match (given(&order), given(&second)) {
            (Some(order), None) => assign::Only::Yes {
                order: nodes_in(order, "the order")?,
            },
            (None, Some(second)) => assign::Only::No {
                second: nodes_in(second, "the second assignment")?,
            },
            _ => {
                return Err(outside(
                    "a cheapest assignment",
                    "exactly one of order and second is given".into(),
                ))
            }
        };
        assign::Assignment::new(
            nodes_in(&columns, "the columns")?,
            signed(&total)?,
            prices_in(&row_prices, "the prices of the rows")?,
            prices_in(&column_prices, "the prices of the columns")?,
            only,
        )
        .map(JsAssignAssignment)
        .map_err(refused)
    }

    /// The number of rows, and of columns.
    #[wasm_bindgen(getter)]
    pub fn side(&self) -> usize {
        self.0.side()
    }

    /// The column of each row, a frozen array.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[]")]
    pub fn columns(&self) -> JsValue {
        nodes_out(self.0.columns())
    }

    /// The total, as given, a `BigInt`.
    #[wasm_bindgen(getter)]
    pub fn total(&self) -> BigInt {
        BigInt::from(self.0.total())
    }

    /// The price of each row, a frozen array of `BigInt`.
    #[wasm_bindgen(getter = rowPrices, unchecked_return_type = "readonly bigint[]")]
    pub fn row_prices(&self) -> JsValue {
        wide_out(self.0.row_prices())
    }

    /// The price of each column, a frozen array of `BigInt`.
    #[wasm_bindgen(getter = columnPrices, unchecked_return_type = "readonly bigint[]")]
    pub fn column_prices(&self) -> JsValue {
        wide_out(self.0.column_prices())
    }

    /// Whether it is the only cheapest assignment.
    #[wasm_bindgen(getter)]
    pub fn only(&self) -> bool {
        self.0.only()
    }

    /// The order of the rows that shows it the only one, a frozen array; `undefined` when it is
    /// not.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[] | undefined")]
    pub fn order(&self) -> JsValue {
        self.0.order().map_or(JsValue::UNDEFINED, nodes_out)
    }

    /// The second assignment, its column for each row, a frozen array; `undefined` when it is the
    /// only one.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly number[] | undefined")]
    pub fn second(&self) -> JsValue {
        self.0.second().map_or(JsValue::UNDEFINED, nodes_out)
    }

    /// The bytes, a `Uint8Array`: the line `assign-cheapest 1`, the side, each row's column, the
    /// total, the prices of the rows and then of the columns, one byte `01` for the only one or
    /// `00`, and the order or the second assignment; a count 8 bytes and a price or a total 16,
    /// two's complement, every number little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of `bytes()`, in hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The assignment whose bytes these are. Refused with `OutsideDomain`: bytes `bytes()` would
    /// not write. It reads structure: whether it is cheapest is `verifyCheapest`'s question.
    pub fn read(data: &[u8]) -> Out<JsAssignAssignment> {
        assign::Assignment::read(data)
            .map(JsAssignAssignment)
            .map_err(refused)
    }

    /// A copy of the assignment.
    pub fn copy(&self) -> JsAssignAssignment {
        JsAssignAssignment(self.0.clone())
    }
}

/// An answer of `cheapest` as its frozen pair: `["found", assignment]` or `["short", matching]`.
fn cheapest_out(answer: assign::Cheapest) -> Out<JsValue> {
    Ok(match answer {
        assign::Cheapest::Found(a) => frozen([s("found"), JsAssignAssignment::of(a).into()]),
        assign::Cheapest::Short(m) => frozen([s("short"), JsAssignMatching::of(m).into()]),
        other => {
            return Err(outside(
                "a cheapest assignment",
                format!("this release does not know the answer {other:?}"),
            ))
        }
    })
}

/// The copy an object of this package gives, by its `copy()`; the caller keeps the object.
fn copied(v: &JsValue) -> Option<JsValue> {
    if !v.is_object() {
        return None;
    }
    let copy = Reflect::get(v, &s("copy"))
        .ok()?
        .dyn_into::<js_sys::Function>()
        .ok()?;
    copy.call0(v).ok()
}

/// An answer of `cheapest` read back from its pair; what does not read is a reason.
fn cheapest_in(v: &JsValue) -> Result<assign::Cheapest, String> {
    if !Array::is_array(v) {
        return Err("the answer is not an array".into());
    }
    let parts: Vec<JsValue> = v.unchecked_ref::<Array>().iter().collect();
    let [word, value] = parts.as_slice() else {
        let held = match parts.len() {
            1 => "1 value".to_string(),
            n => format!("{n} values"),
        };
        return Err(format!("the answer holds {held}, not 2"));
    };
    let word = word.as_string().ok_or("the answer's word is not text")?;
    match word.as_str() {
        "found" => copied(value)
            .and_then(|c| {
                <JsAssignAssignment as wasm_bindgen::convert::TryFromJsValue>::try_from_js_value(c)
                    .ok()
            })
            .map(|a| assign::Cheapest::Found(a.0))
            .ok_or_else(|| "a found answer does not hold an Assignment".into()),
        "short" => copied(value)
            .and_then(|c| {
                <JsAssignMatching as wasm_bindgen::convert::TryFromJsValue>::try_from_js_value(c)
                    .ok()
            })
            .map(|m| assign::Cheapest::Short(m.0))
            .ok_or_else(|| "a short answer does not hold a Matching".into()),
        other => Err(format!("an answer named {other:?}")),
    }
}

/// An answer handed in to be written: one that does not read is refused with `OutsideDomain`.
fn cheapest_given(v: &JsValue) -> Out<assign::Cheapest> {
    cheapest_in(v).map_err(|reason| {
        outside(
            "a cheapest assignment",
            format!("the answer does not read: {reason}"),
        )
    })
}

/// A largest pairing of the relation `pairs`, each `[left, right]`, between `left` and `right`
/// nodes, with a cover of its size (ASSIGN-MATCHING), a `Matching`. The cover holds every left
/// node some smallest cover holds and every right node all of them hold, so it is fixed by the
/// relation; which largest pairing is given is the method's, the same on every platform. A
/// repeated pair and the order of the pairs change nothing. Refused with `OutsideDomain`, in this
/// order: a side above 2^20, more than 2^20 pairs, a pair with a node outside its side.
#[wasm_bindgen]
pub fn assign_matching(
    left: JsValue,
    right: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly (readonly [number, number])[]")] pairs: JsValue,
) -> Out<JsAssignMatching> {
    assign::matching(count(&left)?, count(&right)?, &pairs_in(&pairs)?)
        .map(JsAssignMatching)
        .map_err(refused)
}

/// The reasons `answer` is not a largest pairing of the relation `pairs` proved by its cover,
/// checked against the relation alone; empty when it holds. Refused as `matching` refuses a
/// relation.
#[wasm_bindgen]
pub fn assign_verify_matching(
    left: JsValue,
    right: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly (readonly [number, number])[]")] pairs: JsValue,
    answer: &JsAssignMatching,
) -> Out<Vec<String>> {
    assign::verify_matching(count(&left)?, count(&right)?, &pairs_in(&pairs)?, &answer.0)
        .map_err(refused)
}

/// A cheapest one-to-one assignment of the rows of a square table to its columns (ASSIGN-COST):
/// `costs` the cells row by row, a whole number each (a safe integer or a `BigInt`) or `null`
/// where the row may not take the column. The answer is `["found", assignment]`, of the
/// cheapest the least in order of the rows' columns, with the prices that prove it, every row's
/// as high as it can be while none is above zero, and whether it is the only one; or, where the
/// allowed cells cannot seat every row, `["short", matching]`, a largest pairing of them with its
/// cover. Refused, in this order: with `OutsideDomain`, a side above 1,024 and a table that is
/// not `side * side` cells; with `Overflow`, an allowed cost past 2^100 in size.
#[wasm_bindgen(
    unchecked_return_type = "readonly [\"found\", assign_Assignment] | readonly [\"short\", assign_Matching]"
)]
pub fn assign_cheapest(
    side: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly (number | bigint | null)[]")] costs: JsValue,
) -> Out<JsValue> {
    cheapest_out(assign::cheapest(count(&side)?, &costs_in(&costs)?).map_err(refused)?)
}

/// The reasons `answer`, a pair as `cheapest` gives it, is not a cheapest assignment of the table
/// proved by its prices, or not a largest pairing of its allowed cells short of the side,
/// checked against the table alone; empty when it holds. An answer that does not read is the one
/// reason. Refused as `cheapest` refuses a table.
#[wasm_bindgen]
pub fn assign_verify_cheapest(
    side: JsValue,
    #[wasm_bindgen(unchecked_param_type = "readonly (number | bigint | null)[]")] costs: JsValue,
    answer: JsValue,
) -> Out<Vec<String>> {
    let answer = match cheapest_in(&answer) {
        Ok(a) => a,
        Err(reason) => return Ok(vec![format!("the answer does not read: {reason}")]),
    };
    assign::verify_cheapest(count(&side)?, &costs_in(&costs)?, &answer).map_err(refused)
}

/// The bytes of an answer of `cheapest`, a `Uint8Array`: an assignment's own, or the line
/// `assign-short 1` and the pairing's. An answer that does not read is refused with
/// `OutsideDomain`.
#[wasm_bindgen]
pub fn assign_cheapest_bytes(answer: JsValue) -> Out<Vec<u8>> {
    Ok(assign::cheapest_bytes(&cheapest_given(&answer)?))
}

/// The answer whose bytes these are, as `cheapest` gives one. Refused with `OutsideDomain` unless
/// they are exactly the bytes `cheapestBytes` writes for it.
#[wasm_bindgen(
    unchecked_return_type = "readonly [\"found\", assign_Assignment] | readonly [\"short\", assign_Matching]"
)]
pub fn assign_cheapest_read(data: &[u8]) -> Out<JsValue> {
    cheapest_out(assign::cheapest_read(data).map_err(refused)?)
}

/// The SHA-256 of an answer's bytes, in hex. An answer that does not read is refused with
/// `OutsideDomain`.
#[wasm_bindgen]
pub fn assign_cheapest_digest(answer: JsValue) -> Out<String> {
    Ok(assign::cheapest_digest(&cheapest_given(&answer)?))
}
