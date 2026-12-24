//! The binding of `fastwsp::ground::logic` (LOGIC-FORMULA). A value crosses as its text, so each
//! function reads the text it is given.

use super::{fraction, fractions, outside, refused, Exact, Signed};
use fastwsp::ground::{logic, num};
use pyo3::prelude::*;

/// The literals as the crate takes them, up to the first no 32-bit variable can be, and that one.
fn logic_literals(literals: &[Signed]) -> (Vec<i32>, Option<i128>) {
    let mut fit = Vec::with_capacity(literals.len());
    for literal in literals {
        match i32::try_from(literal.0) {
            Ok(l) => fit.push(l),
            Err(_) => return (fit, Some(literal.0)),
        }
    }
    (fit, None)
}

/// The canonical text of the claims a text writes (LOGIC-FORMULA): one line a declaration,
/// `statement`, `real` or `whole` and a name, then one line a claim, a name, `:` and a formula
/// over the declared statements and comparisons of linear sides, joined by `not`, `and`, `or`,
/// `implies` and `iff`. Reading it again gives the same text. Refused with `GrammarError`, every
/// line that does not read named in `errors` with its number and the first thing wrong with it,
/// and with `OutsideDomain` when the text, or its canonical text, is over 1,048,576 bytes.
#[pyfunction]
fn logic_canonical(text: &str) -> PyResult<String> {
    logic::canonical(text).map_err(refused)
}

/// The SHA-256 of the canonical text of the claims a text writes, in lowercase hex: two texts
/// write the same claims exactly when their digests are equal. Refused as `canonical` refuses.
#[pyfunction]
fn logic_digest(text: &str) -> PyResult<String> {
    logic::digest(text).map_err(refused)
}

/// Each claim's answer at a full assignment: `statements` holds one truth for each declared
/// statement and `numbers` one exact number for each declared `real` or `whole`, both in the
/// order of the declarations. Refused as `canonical` refuses; with `OutsideDomain` when either
/// list has the wrong length or a `whole` number is given a fraction; and with `Overflow` when a
/// product or a sum needs more than 128 bits.
#[pyfunction]
fn logic_value(text: &str, statements: Vec<bool>, numbers: Vec<Exact>) -> PyResult<Vec<bool>> {
    let numbers: Vec<num::Rational> = numbers.into_iter().map(|n| n.0).collect();
    logic::value(text, &statements, &numbers).map_err(refused)
}

/// The normal form of the claims a text writes, `(statements, rows, definitions, clauses, tops)`.
/// Variables are numbered from 1: the `statements` declared statements, then the base rows, then
/// the `definitions`, one a joined part. A base row is `(a, beta, strict)`, `a · x ≤ beta`, or
/// `a · x < beta` where `strict` is true, with one `Fraction` of `a` for each declared number. A
/// clause is a list of literals, `+v` or `-v`, and `tops` holds one literal a claim, true exactly
/// when the claim is; no claim is asserted. Refused as `canonical` refuses; with `OutsideDomain`
/// when `r` base rows of `n` declared numbers hold more than 1,048,576 cells, counted as
/// `r × (n + 1)`; and with `Overflow` when a number past 128 bits is needed.
#[pyfunction]
fn logic_clauses<'py>(py: Python<'py>, text: &str) -> PyResult<Bound<'py, PyAny>> {
    let found = logic::clauses(&logic::parse(text).map_err(refused)?).map_err(refused)?;
    let mut rows = Vec::with_capacity(found.rows.len());
    for ((a, beta), strict) in &found.rows {
        rows.push((fractions(py, a)?, fraction(py, beta)?, *strict));
    }
    let parts = (
        found.statements,
        rows,
        found.definitions,
        found.clauses,
        found.tops,
    );
    Ok(parts.into_pyobject(py)?.into_any())
}

/// The rows and strict marks that literals of base rows say, `(rows, strict)`, for the claims a
/// text writes: `+v` is the base row of variable `v` as it is, and `-v` the row that holds
/// exactly where it does not. A row is `(a, beta)` of `Fraction`s, and the pair is what
/// `fastwsp.ground.lp.feasible` takes. Refused as `clauses` refuses; with `OutsideDomain` when a
/// literal is 0 or is not a base row's variable, or the rows asked for hold more than 1,048,576
/// cells; and with `Overflow` when a number changed in sign needs more than 128 bits.
#[pyfunction]
fn logic_rows<'py>(
    py: Python<'py>,
    text: &str,
    literals: Vec<Signed>,
) -> PyResult<Bound<'py, PyAny>> {
    let (fit, past) = logic_literals(&literals);
    let (rows, strict) = logic::rows(text, &fit).map_err(refused)?;
    if let Some(literal) = past {
        return Err(outside(
            "reading claims",
            format!("{literal} is not a base row"),
        ));
    }
    let mut out = Vec::with_capacity(rows.len());
    for (a, beta) in &rows {
        out.push((fractions(py, a)?, fraction(py, beta)?));
    }
    Ok((out, strict).into_pyobject(py)?.into_any())
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(logic_canonical, m)?)?;
    m.add_function(wrap_pyfunction!(logic_digest, m)?)?;
    m.add_function(wrap_pyfunction!(logic_value, m)?)?;
    m.add_function(wrap_pyfunction!(logic_clauses, m)?)?;
    m.add_function(wrap_pyfunction!(logic_rows, m)?)?;
    Ok(())
}
