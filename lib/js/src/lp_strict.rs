//! The binding of `fastwsp::ground::lp`'s rows with strict ones (LP-STRICT).

use super::{
    exact, exact_out, exacts, exacts_out, list, lp_rows, outside, refused, s, show, tuple, Out,
};
use fastwsp::ground::lp;
use js_sys::Array;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// The marks: an array of `true` and `false`, one a row.
fn marks(v: &JsValue) -> Out<Vec<bool>> {
    list(v, "the marks of strict rows")?
        .iter()
        .map(|mark| {
            mark.as_bool().ok_or_else(|| {
                outside(
                    "the marks of strict rows",
                    format!("{} is not true or false", show(mark)),
                )
            })
        })
        .collect()
}

/// An answer as its array, `["point", x, gap]` or `["none", y]`, every number exact text.
fn feasible_out(answer: &lp::Feasible) -> Out<JsValue> {
    Ok(match answer {
        lp::Feasible::Point { x, gap } => tuple(&[s("point"), exacts_out(x), exact_out(gap)]),
        lp::Feasible::None { y } => tuple(&[s("none"), exacts_out(y)]),
        other => {
            return Err(outside(
                "rows with strict ones",
                format!("this release does not know the answer {other:?}"),
            ))
        }
    })
}

/// An answer of `lp_feasible` read back from its array; what does not read is a reason.
fn feasible_in(v: &JsValue) -> Result<lp::Feasible, String> {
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
            Err(format!("a {tag} answer has {} parts, not {n}", parts.len()))
        }
    };
    let exacts_of = |what: &str| {
        exacts(&parts[1])
            .map_err(|_| format!("the {what} of a {tag} answer is not a list of exact numbers"))
    };
    match tag.as_str() {
        "point" => {
            want(3)?;
            let gap =
                exact(&parts[2]).map_err(|_| "the gap of a point answer is not an exact number")?;
            Ok(lp::Feasible::Point {
                x: exacts_of("point")?,
                gap,
            })
        }
        "none" => {
            want(2)?;
            Ok(lp::Feasible::None {
                y: exacts_of("multipliers")?,
            })
        }
        other => Err(format!("an answer tagged {other:?}")),
    }
}

/// An answer handed in to be written: one that does not read is refused with `OutsideDomain`.
fn feasible_given(v: &JsValue) -> Out<lp::Feasible> {
    feasible_in(v).map_err(|reason| {
        outside(
            "rows with strict ones",
            format!("the answer does not read: {reason}"),
        )
    })
}

/// Whether one point meets rows `a_r · x ≤ beta_r`, those marked `true` in `strict` as
/// `a_r · x < beta_r` (LP-STRICT), with what proves the answer: `["point", x, gap]`, `x` meeting
/// every row and every strict one by `gap`, which is above zero and the largest there is up to
/// 1; or `["none", y]`, one multiplier a row, `y ≥ 0` with `Σ y_r a_r = 0` and `Σ y_r beta_r`
/// below zero, or zero with a strict row among those `y` uses. Every number is exact text.
/// Refused with `OutsideDomain` when the marks are not as many as the rows, a row's width is not
/// the first row's, or `m` rows of `n` numbers need more than 1,048,576 numbers, counted as
/// `(m + 1)(n + 2) + (n + 1)(m + n + 3)`; and with `Overflow` when a number past 128 bits is
/// needed. The rows are taken in one order of their own, so the order they are given in decides
/// nothing: the same rows get the same answer, its multipliers following their rows.
#[wasm_bindgen]
pub fn lp_feasible(rows: JsValue, strict: JsValue) -> Out<JsValue> {
    feasible_out(&lp::feasible(&lp_rows(&rows)?, &marks(&strict)?).map_err(refused)?)
}

/// The reasons an answer of `feasible` does not hold for `rows` and the marks `strict`, checked
/// exactly against them alone; empty when it holds. An answer that does not read, or a vector of
/// the wrong length, is a reason. Refused with `OutsideDomain` when the marks are not as many as
/// the rows or a row's width is not the first row's. Every sum is exact past 128 bits, in whole
/// numbers of up to 4,096 limbs, and `Overflow` only past them, which no answer of `feasible`
/// reaches.
#[wasm_bindgen]
pub fn lp_verify_feasible(rows: JsValue, strict: JsValue, answer: JsValue) -> Out<Vec<String>> {
    let (rows, strict) = (lp_rows(&rows)?, marks(&strict)?);
    let answer = match feasible_in(&answer) {
        Ok(a) => a,
        Err(reason) => return Ok(vec![format!("the answer does not read: {reason}")]),
    };
    lp::verify_feasible(&rows, &strict, &answer).map_err(refused)
}

/// The canonical bytes of an answer of `feasible`, a `Uint8Array`: a text line, `feasible point
/// <n>` or `feasible none <m>`, padded with spaces to a multiple of 8 bytes with its line feed,
/// then each number in 32 bytes, its numerator and its denominator as little-endian 128-bit
/// integers. An answer that does not read is refused with `OutsideDomain`.
#[wasm_bindgen]
pub fn lp_feasible_bytes(answer: JsValue) -> Out<Vec<u8>> {
    Ok(lp::feasible_bytes(&feasible_given(&answer)?))
}

/// The answer whose canonical bytes these are, as `feasible` gives one. Refused with
/// `OutsideDomain` unless they are exactly the bytes `feasibleBytes` writes for it. It does not
/// judge the answer: `verifyFeasible` does.
#[wasm_bindgen]
pub fn lp_feasible_read(data: &[u8]) -> Out<JsValue> {
    feasible_out(&lp::feasible_read(data).map_err(refused)?)
}

/// The SHA-256 of an answer's canonical bytes, in lowercase hex. An answer that does not read is
/// refused with `OutsideDomain`.
#[wasm_bindgen]
pub fn lp_feasible_digest(answer: JsValue) -> Out<String> {
    Ok(lp::feasible_digest(&feasible_given(&answer)?))
}
