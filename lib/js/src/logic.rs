//! The binding of `fastwsp::ground::logic` (LOGIC-FORMULA). A value crosses as its text, so each
//! function reads the text it is given.

use super::{exact_out, exacts, exacts_out, list, outside, refused, show, signed, tuple, Out};
use fastwsp::ground::logic;
use js_sys::Array;
use wasm_bindgen::prelude::*;

/// The truths of the statements: an array of `true` and `false`.
fn logic_truths(v: &JsValue) -> Out<Vec<bool>> {
    list(v, "the truths of statements")?
        .iter()
        .map(|truth| {
            truth.as_bool().ok_or_else(|| {
                outside(
                    "the truths of statements",
                    format!("{} is not true or false", show(truth)),
                )
            })
        })
        .collect()
}

/// The literals as the crate takes them, up to the first no 32-bit variable can be, and that one.
fn logic_literals(v: &JsValue) -> Out<(Vec<i32>, Option<i128>)> {
    let mut fit = Vec::new();
    for literal in list(v, "the literals of base rows")? {
        let literal = signed(&literal)?;
        match i32::try_from(literal) {
            Ok(l) => fit.push(l),
            Err(_) => return Ok((fit, Some(literal))),
        }
    }
    Ok((fit, None))
}

/// Literals as an array of numbers.
fn logic_numbers(literals: &[i32]) -> JsValue {
    literals
        .iter()
        .map(|l| JsValue::from(*l))
        .collect::<Array>()
        .into()
}

/// The canonical text of the claims a text writes (LOGIC-FORMULA): one line a declaration,
/// `statement`, `real` or `whole` and a name, then one line a claim, a name, `:` and a formula
/// over the declared statements and comparisons of linear sides, joined by `not`, `and`, `or`,
/// `implies` and `iff`. Reading it again gives the same text. Refused with `GrammarError`, every
/// line that does not read named in `errors` with its number and the first thing wrong with it,
/// and with `OutsideDomain` when the text, or its canonical text, is over 1,048,576 bytes.
#[wasm_bindgen]
pub fn logic_canonical(text: &str) -> Out<String> {
    logic::canonical(text).map_err(refused)
}

/// The SHA-256 of the canonical text of the claims a text writes, in lowercase hex: two texts
/// write the same claims exactly when their digests are equal. Refused as `canonical` refuses.
#[wasm_bindgen]
pub fn logic_digest(text: &str) -> Out<String> {
    logic::digest(text).map_err(refused)
}

/// Each claim's answer at a full assignment, an array of `true` and `false`: `statements` holds
/// one truth for each declared statement and `numbers` one exact number for each declared `real`
/// or `whole`, both in the order of the declarations. Refused as `canonical` refuses; with
/// `OutsideDomain` when either list has the wrong length or a `whole` number is given a
/// fraction; and with `Overflow` when a product or a sum needs more than 128 bits.
#[wasm_bindgen]
pub fn logic_value(text: &str, statements: JsValue, numbers: JsValue) -> Out<JsValue> {
    let (statements, numbers) = (logic_truths(&statements)?, exacts(&numbers)?);
    let answers = logic::value(text, &statements, &numbers).map_err(refused)?;
    Ok(answers
        .into_iter()
        .map(JsValue::from_bool)
        .collect::<Array>()
        .into())
}

/// The normal form of the claims a text writes, `[statements, rows, definitions, clauses, tops]`.
/// Variables are numbered from 1: the `statements` declared statements, then the base rows, then
/// the `definitions`, one a joined part. A base row is `[a, beta, strict]`, `a · x ≤ beta`, or
/// `a · x < beta` where `strict` is true, with one exact text of `a` for each declared number. A
/// clause is an array of literals, `+v` or `-v`, and `tops` holds one literal a claim, true
/// exactly when the claim is; no claim is asserted. Refused as `canonical` refuses; with
/// `OutsideDomain` when `r` base rows of `n` declared numbers hold more than 1,048,576 cells,
/// counted as `r × (n + 1)`; and with `Overflow` when a number past 128 bits is needed.
#[wasm_bindgen]
pub fn logic_clauses(text: &str) -> Out<JsValue> {
    let found = logic::clauses(&logic::parse(text).map_err(refused)?).map_err(refused)?;
    let rows: Array = found
        .rows
        .iter()
        .map(|((a, beta), strict)| {
            tuple(&[exacts_out(a), exact_out(beta), JsValue::from_bool(*strict)])
        })
        .collect();
    let clauses: Array = found.clauses.iter().map(|c| logic_numbers(c)).collect();
    Ok(tuple(&[
        JsValue::from(found.statements),
        rows.into(),
        JsValue::from(found.definitions),
        clauses.into(),
        logic_numbers(&found.tops),
    ]))
}

/// The rows and strict marks that literals of base rows say, `[rows, strict]`, for the claims a
/// text writes: `+v` is the base row of variable `v` as it is, and `-v` the row that holds
/// exactly where it does not. A row is `[a, beta]` of exact text, and the pair is what
/// `ground.lp.feasible` takes. Refused as `clauses` refuses; with `OutsideDomain` when a literal
/// is 0 or is not a base row's variable, or the rows asked for hold more than 1,048,576 cells;
/// and with `Overflow` when a number changed in sign needs more than 128 bits.
#[wasm_bindgen]
pub fn logic_rows(text: &str, literals: JsValue) -> Out<JsValue> {
    let (fit, past) = logic_literals(&literals)?;
    let (rows, strict) = logic::rows(text, &fit).map_err(refused)?;
    if let Some(literal) = past {
        return Err(outside(
            "reading claims",
            format!("{literal} is not a base row"),
        ));
    }
    let rows: Array = rows
        .iter()
        .map(|(a, beta)| tuple(&[exacts_out(a), exact_out(beta)]))
        .collect();
    let strict: Array = strict.into_iter().map(JsValue::from_bool).collect();
    Ok(tuple(&[rows.into(), strict.into()]))
}
