//! The binding of `fastwsp::ground::lp`'s rows with strict ones (LP-STRICT).

use super::{fraction, fractions, items, lp_rows, outside, refused, Exact, PyRow};
use fastwsp::ground::{lp, num};
use pyo3::prelude::*;
use pyo3::types::{PyBool, PyBytes};

/// The marks of strict rows: a list or a tuple of `True` and `False`. Anything else is refused
/// with `OutsideDomain`, as JavaScript refuses it, and never with a `TypeError` of the binding's.
fn marks(strict: &Bound<'_, PyAny>) -> PyResult<Vec<bool>> {
    let what = "the marks of strict rows";
    let shown = |ob: &Bound<'_, PyAny>| ob.repr().map_or_else(|_| "?".into(), |r| r.to_string());
    let list =
        items(strict).ok_or_else(|| outside(what, format!("{} is not a list", shown(strict))))?;
    list.iter()
        .map(|mark| {
            if mark.is_instance_of::<PyBool>() {
                mark.extract::<bool>()
            } else {
                Err(outside(
                    what,
                    format!("{} is not True or False", shown(mark)),
                ))
            }
        })
        .collect()
}

/// An answer as its tuple, `("point", x, gap)` or `("none", y)`, every number a `Fraction`.
fn feasible_out<'py>(py: Python<'py>, answer: &lp::Feasible) -> PyResult<Bound<'py, PyAny>> {
    Ok(match answer {
        lp::Feasible::Point { x, gap } => ("point", fractions(py, x)?, fraction(py, gap)?)
            .into_pyobject(py)?
            .into_any(),
        lp::Feasible::None { y } => ("none", fractions(py, y)?).into_pyobject(py)?.into_any(),
        other => {
            return Err(outside(
                "rows with strict ones",
                format!("this release does not know the answer {other:?}"),
            ))
        }
    })
}

/// An answer of `lp_feasible` read back from its tuple; what does not read is a reason.
fn feasible_in(ob: &Bound<'_, PyAny>) -> Result<lp::Feasible, String> {
    let parts = items(ob).ok_or("the answer is not a tuple")?;
    let tag: String = parts
        .first()
        .ok_or("the answer is empty")?
        .extract()
        .map_err(|_| "the answer's tag is not text")?;
    let want = |n: usize| {
        if parts.len() == n {
            Ok(())
        } else {
            Err(format!("a {tag} answer has {} parts, not {n}", parts.len()))
        }
    };
    let exacts = |what: &str| -> Result<Vec<num::Rational>, String> {
        let v: Vec<Exact> = parts[1]
            .extract()
            .map_err(|_| format!("the {what} of a {tag} answer is not a list of exact numbers"))?;
        Ok(v.into_iter().map(|v| v.0).collect())
    };
    match tag.as_str() {
        "point" => {
            want(3)?;
            let gap: Exact = parts[2]
                .extract()
                .map_err(|_| "the gap of a point answer is not an exact number")?;
            Ok(lp::Feasible::Point {
                x: exacts("point")?,
                gap: gap.0,
            })
        }
        "none" => {
            want(2)?;
            Ok(lp::Feasible::None {
                y: exacts("multipliers")?,
            })
        }
        other => Err(format!("an answer tagged {other:?}")),
    }
}

/// An answer handed in to be written: one that does not read is refused with `OutsideDomain`.
fn feasible_given(ob: &Bound<'_, PyAny>) -> PyResult<lp::Feasible> {
    feasible_in(ob).map_err(|reason| {
        outside(
            "rows with strict ones",
            format!("the answer does not read: {reason}"),
        )
    })
}

/// Whether one point meets rows `a_r · x ≤ beta_r`, those marked `True` in `strict` as
/// `a_r · x < beta_r` (LP-STRICT), with what proves the answer: `("point", x, gap)`, `x` meeting
/// every row and every strict one by `gap`, which is above zero and the largest there is up to
/// 1; or `("none", y)`, one multiplier a row, `y ≥ 0` with `Σ y_r a_r = 0` and `Σ y_r beta_r`
/// below zero, or zero with a strict row among those `y` uses. Every number is a `Fraction`.
/// Refused with `OutsideDomain` when the marks are not as many as the rows, a row's width is not
/// the first row's, or `m` rows of `n` numbers need more than 1,048,576 numbers, counted as
/// `(m + 1)(n + 2) + (n + 1)(m + n + 3)`; and with `Overflow` when a number past 128 bits is
/// needed. The rows are taken in one order of their own, so the order they are given in decides
/// nothing: the same rows get the same answer, its multipliers following their rows.
#[pyfunction]
fn lp_feasible<'py>(
    py: Python<'py>,
    rows: Vec<PyRow>,
    strict: &Bound<'_, PyAny>,
) -> PyResult<Bound<'py, PyAny>> {
    let strict = marks(strict)?;
    feasible_out(py, &lp::feasible(&lp_rows(rows), &strict).map_err(refused)?)
}

/// The reasons an answer of `feasible` does not hold for `rows` and the marks `strict`, checked
/// exactly against them alone; empty when it holds. An answer that does not read, or a vector of
/// the wrong length, is a reason. Refused with `OutsideDomain` when the marks are not as many as
/// the rows or a row's width is not the first row's. Every sum is exact past 128 bits, in whole
/// numbers of up to 4,096 limbs, and `Overflow` only past them, which no answer of `feasible`
/// reaches.
#[pyfunction]
fn lp_verify_feasible(
    rows: Vec<PyRow>,
    strict: &Bound<'_, PyAny>,
    answer: &Bound<'_, PyAny>,
) -> PyResult<Vec<String>> {
    let strict = marks(strict)?;
    let answer = match feasible_in(answer) {
        Ok(a) => a,
        Err(reason) => return Ok(vec![format!("the answer does not read: {reason}")]),
    };
    lp::verify_feasible(&lp_rows(rows), &strict, &answer).map_err(refused)
}

/// The canonical bytes of an answer of `feasible`: a text line, `feasible point <n>` or
/// `feasible none <m>`, padded with spaces to a multiple of 8 bytes with its line feed, then each
/// number in 32 bytes, its numerator and its denominator as little-endian 128-bit integers. An
/// answer that does not read is refused with `OutsideDomain`.
#[pyfunction]
fn lp_feasible_bytes<'py>(
    py: Python<'py>,
    answer: &Bound<'py, PyAny>,
) -> PyResult<Bound<'py, PyBytes>> {
    Ok(PyBytes::new(
        py,
        &lp::feasible_bytes(&feasible_given(answer)?),
    ))
}

/// The answer whose canonical bytes these are, as `feasible` gives one. Refused with
/// `OutsideDomain` unless they are exactly the bytes `feasible_bytes` writes for it. It does not
/// judge the answer: `verify_feasible` does.
#[pyfunction]
fn lp_feasible_read<'py>(py: Python<'py>, data: &[u8]) -> PyResult<Bound<'py, PyAny>> {
    feasible_out(py, &lp::feasible_read(data).map_err(refused)?)
}

/// The SHA-256 of an answer's canonical bytes, in lowercase hex. An answer that does not read is
/// refused with `OutsideDomain`.
#[pyfunction]
fn lp_feasible_digest(answer: &Bound<'_, PyAny>) -> PyResult<String> {
    Ok(lp::feasible_digest(&feasible_given(answer)?))
}

pub(crate) fn register(m: &Bound<'_, PyModule>) -> PyResult<()> {
    m.add_function(wrap_pyfunction!(lp_feasible, m)?)?;
    m.add_function(wrap_pyfunction!(lp_verify_feasible, m)?)?;
    m.add_function(wrap_pyfunction!(lp_feasible_bytes, m)?)?;
    m.add_function(wrap_pyfunction!(lp_feasible_read, m)?)?;
    m.add_function(wrap_pyfunction!(lp_feasible_digest, m)?)?;
    Ok(())
}
