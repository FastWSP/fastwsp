//! The binding of `fastwsp::ground::wide`.

use super::{
    count, digits, exact, frozen, given, outside, overflow, refused, safe_integer, show, signed,
    JsRational, Out, INEXACT,
};
use fastwsp::ground::wide;
use js_sys::BigInt;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;

/// The budget given, or the default of 64 limbs.
fn limbs(budget: &JsValue) -> Out<u32> {
    Ok(given(budget)
        .map(count::<u32>)
        .transpose()?
        .unwrap_or(wide::DEFAULT_LIMBS))
}

/// A whole number read at `budget`: a `BigInt` or decimal text of any size, or a safe integer.
fn integer(v: &JsValue, budget: u32) -> Out<wide::WideInteger> {
    if let Some(b) = v.dyn_ref::<BigInt>() {
        return wide::WideInteger::parse(&digits(b), budget).map_err(refused);
    }
    if let Some(t) = v.as_string() {
        return wide::WideInteger::parse(&t, budget).map_err(refused);
    }
    let Some(x) = v.as_f64() else {
        return Err(outside(
            "an integer",
            format!("{} is not a whole number", show(v)),
        ));
    };
    let Some(i) = safe_integer(x) else {
        return Err(refused(fastwsp::Error::InexactRefused {
            operation: INEXACT,
        }));
    };
    wide::WideInteger::new(i, budget).map_err(refused)
}

/// A whole number of any size, under a budget of 64-bit limbs: `new WideInteger(value, budget)`
/// reads a `BigInt`, decimal text or a safe integer at `budget` limbs, 64 when none is given.
/// Arithmetic is exact, and a result that needs more limbs than the smaller budget of its
/// operands is refused with `BudgetSpent`.
#[wasm_bindgen(js_name = WideInteger)]
pub struct JsWideInteger(wide::WideInteger);

#[wasm_bindgen(js_class = WideInteger)]
impl JsWideInteger {
    #[wasm_bindgen(constructor)]
    pub fn new(value: JsValue, budget: JsValue) -> Out<JsWideInteger> {
        integer(&value, limbs(&budget)?).map(JsWideInteger)
    }

    /// Reads decimal text, `-?\d+`, exactly.
    pub fn parse(text: &str, budget: JsValue) -> Out<JsWideInteger> {
        wide::WideInteger::parse(text, limbs(&budget)?)
            .map(JsWideInteger)
            .map_err(refused)
    }

    /// The value whose canonical bytes these are.
    pub fn read(bytes: &[u8], budget: JsValue) -> Out<JsWideInteger> {
        wide::WideInteger::read(bytes, limbs(&budget)?)
            .map(JsWideInteger)
            .map_err(refused)
    }

    /// The canonical bytes: a header line of 24 bytes, then the limbs, little-endian.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The number of limbs this value may hold.
    #[wasm_bindgen(getter)]
    pub fn budget(&self) -> u32 {
        self.0.budget()
    }

    /// The limbs held: 0 for zero.
    #[wasm_bindgen(getter)]
    pub fn limbs(&self) -> u32 {
        self.0.limbs()
    }

    /// The bit length of the magnitude: 0 for zero.
    #[wasm_bindgen(getter)]
    pub fn bits(&self) -> u32 {
        self.0.bits() as u32
    }

    /// -1, 0 or 1.
    #[wasm_bindgen(getter)]
    pub fn signum(&self) -> i32 {
        self.0.signum()
    }

    /// The same number under another budget.
    #[wasm_bindgen(js_name = withBudget)]
    pub fn with_budget(&self, budget: JsValue) -> Out<JsWideInteger> {
        self.0
            .with_budget(count(&budget)?)
            .map(JsWideInteger)
            .map_err(refused)
    }

    /// The number as a `BigInt`, whatever its size: its limbs cross as hexadecimal text.
    #[wasm_bindgen(js_name = toBigInt)]
    pub fn to_big_int(&self) -> Out<BigInt> {
        let mut hex = String::from("0x0");
        for byte in self.0.bytes()[24..].iter().rev() {
            hex.push_str(&format!("{byte:02x}"));
        }
        let magnitude = BigInt::new(&JsValue::from_str(&hex)).map_err(JsValue::from)?;
        Ok(if self.0.signum() < 0 {
            -magnitude
        } else {
            magnitude
        })
    }

    /// The number with its sign turned.
    pub fn neg(&self) -> JsWideInteger {
        JsWideInteger(self.0.negated())
    }

    pub fn add(&self, o: &JsWideInteger) -> Out<JsWideInteger> {
        self.0.checked_add(&o.0).map(JsWideInteger).map_err(refused)
    }

    pub fn sub(&self, o: &JsWideInteger) -> Out<JsWideInteger> {
        self.0.checked_sub(&o.0).map(JsWideInteger).map_err(refused)
    }

    pub fn mul(&self, o: &JsWideInteger) -> Out<JsWideInteger> {
        self.0.checked_mul(&o.0).map(JsWideInteger).map_err(refused)
    }

    /// Euclidean division: the quotient and a remainder that is never negative.
    #[wasm_bindgen(js_name = divRem)]
    pub fn div_rem(&self, divisor: &JsWideInteger) -> Out<JsWideDivision> {
        self.0
            .div_rem(&divisor.0)
            .map(JsWideDivision)
            .map_err(refused)
    }

    /// The quotient `rounding` gives (`"nearest_even"`, `"floor"`, `"ceiling"` or
    /// `"towards_zero"`, which must be given), and the remainder on the side that rounding gives.
    #[wasm_bindgen(js_name = divRemRounded)]
    pub fn div_rem_rounded(
        &self,
        divisor: &JsWideInteger,
        rounding: JsValue,
    ) -> Out<JsWideDivision> {
        self.0
            .div_rem_rounded(&divisor.0, rounding_needed(&rounding)?)
            .map(JsWideDivision)
            .map_err(refused)
    }

    /// The greatest common divisor, never negative.
    pub fn gcd(&self, o: &JsWideInteger) -> Out<JsWideInteger> {
        self.0.gcd(&o.0).map(JsWideInteger).map_err(refused)
    }

    /// The floor of the square root and the remainder, a `Root`.
    #[wasm_bindgen(js_name = sqrtRem)]
    pub fn sqrt_rem(&self) -> Out<JsWideRoot> {
        self.0.sqrt_rem().map(JsWideRoot).map_err(refused)
    }

    /// -1, 0 or 1 as this number is below, equal to or above `o`.
    pub fn compare(&self, o: &JsWideInteger) -> i32 {
        self.0.cmp(&o.0) as i32
    }

    pub fn equals(&self, o: &JsWideInteger) -> bool {
        self.0 == o.0
    }

    #[wasm_bindgen(js_name = toString)]
    pub fn text(&self) -> String {
        self.0.to_string()
    }
}

/// A quotient and a remainder: what `WideInteger.divRem` returns and `checkDivision` checks, and
/// what `WideInteger.divRemRounded` returns and `checkDivisionRounded` checks.
#[wasm_bindgen(js_name = wide_Division)]
pub struct JsWideDivision(wide::Division);

#[wasm_bindgen(js_class = wide_Division)]
impl JsWideDivision {
    #[wasm_bindgen(constructor)]
    pub fn new(quotient: &JsWideInteger, remainder: &JsWideInteger) -> JsWideDivision {
        JsWideDivision(wide::Division::new(quotient.0.clone(), remainder.0.clone()))
    }

    /// The quotient.
    #[wasm_bindgen(getter)]
    pub fn quotient(&self) -> JsWideInteger {
        JsWideInteger(self.0.quotient.clone())
    }

    /// The remainder, below the divisor's magnitude: never negative from `divRem`, and from
    /// `divRemRounded` on the side its rounding gives.
    #[wasm_bindgen(getter)]
    pub fn remainder(&self) -> JsWideInteger {
        JsWideInteger(self.0.remainder.clone())
    }
}

/// Whether `claimed` is the Euclidean division of `dividend` by `divisor`, by multiplication alone.
#[wasm_bindgen]
pub fn wide_check_division(
    dividend: &JsWideInteger,
    divisor: &JsWideInteger,
    claimed: &JsWideDivision,
) -> Out<bool> {
    wide::check_division(&dividend.0, &divisor.0, &claimed.0).map_err(refused)
}

/// The floor of a square root with its remainder: what `WideInteger.sqrtRem` returns and
/// `checkRoot` checks.
#[wasm_bindgen(js_name = wide_Root)]
pub struct JsWideRoot(wide::Root);

#[wasm_bindgen(js_class = wide_Root)]
impl JsWideRoot {
    #[wasm_bindgen(constructor)]
    pub fn new(root: &JsWideInteger, remainder: &JsWideInteger) -> JsWideRoot {
        JsWideRoot(wide::Root::new(root.0.clone(), remainder.0.clone()))
    }

    /// The root: the largest whole number whose square is not above the number.
    #[wasm_bindgen(getter)]
    pub fn root(&self) -> JsWideInteger {
        JsWideInteger(self.0.root.clone())
    }

    /// The remainder: never negative, and at most twice the root.
    #[wasm_bindgen(getter)]
    pub fn remainder(&self) -> JsWideInteger {
        JsWideInteger(self.0.remainder.clone())
    }
}

/// Whether `claimed` is the floor of the square root of `n` with its remainder, by one product and
/// one sum.
#[wasm_bindgen]
pub fn wide_check_root(n: &JsWideInteger, claimed: &JsWideRoot) -> Out<bool> {
    wide::check_root(&n.0, &claimed.0).map_err(refused)
}

/// The quotient and remainder of two digit lists, with the count of the two rare steps.
#[wasm_bindgen(js_name = wide_DigitDivision)]
pub struct JsWideDigitDivision(wide::DigitDivision);

#[wasm_bindgen(js_class = wide_DigitDivision)]
impl JsWideDigitDivision {
    /// The digits of the quotient, least significant first, with no zero on top.
    #[wasm_bindgen(getter)]
    pub fn quotient(&self) -> Vec<u64> {
        self.0.quotient.clone()
    }

    /// The digits of the remainder, in the same form.
    #[wasm_bindgen(getter)]
    pub fn remainder(&self) -> Vec<u64> {
        self.0.remainder.clone()
    }

    /// How many times an estimated digit was lowered before the subtraction.
    #[wasm_bindgen(getter)]
    pub fn corrections(&self) -> u32 {
        self.0.corrections
    }

    /// How many times the divisor was added back after a subtraction went below zero.
    #[wasm_bindgen(getter, js_name = addBacks)]
    pub fn add_backs(&self) -> u32 {
        self.0.add_backs
    }
}

/// Long division of two digit lists in base `2^bits`, digits least significant first, each list a
/// `BigUint64Array`.
#[wasm_bindgen]
pub fn wide_divide_digits(
    dividend: &[u64],
    divisor: &[u64],
    bits: JsValue,
) -> Out<JsWideDigitDivision> {
    wide::divide_digits(dividend, divisor, count(&bits)?)
        .map(JsWideDigitDivision)
        .map_err(refused)
}

/// A fraction of two wide whole numbers, in lowest terms, with a positive denominator:
/// `new WideRational(numerator, denominator, budget)` reads each part as `WideInteger` does, the
/// denominator 1 and the budget 64 limbs when none is given. Arithmetic is exact; a result either
/// part of which needs more limbs than the budget is refused.
#[wasm_bindgen(js_name = WideRational)]
pub struct JsWideRational(wide::WideRational);

#[wasm_bindgen(js_class = WideRational)]
impl JsWideRational {
    #[wasm_bindgen(constructor)]
    pub fn new(numerator: JsValue, denominator: JsValue, budget: JsValue) -> Out<JsWideRational> {
        let budget = limbs(&budget)?;
        let numerator = integer(&numerator, budget)?;
        let denominator = match given(&denominator) {
            Some(d) => integer(d, budget)?,
            None => wide::WideInteger::new(1, budget).map_err(refused)?,
        };
        wide::WideRational::new(&numerator, &denominator)
            .map(JsWideRational)
            .map_err(refused)
    }

    /// Reads `p`, `p/q` or a decimal such as `-2.5`, exactly.
    pub fn parse(text: &str, budget: JsValue) -> Out<JsWideRational> {
        wide::WideRational::parse(text, limbs(&budget)?)
            .map(JsWideRational)
            .map_err(refused)
    }

    /// The value whose canonical bytes these are.
    pub fn read(bytes: &[u8], budget: JsValue) -> Out<JsWideRational> {
        wide::WideRational::read(bytes, limbs(&budget)?)
            .map(JsWideRational)
            .map_err(refused)
    }

    /// An exact number, as `Rational` reads one, under `budget` limbs.
    #[wasm_bindgen(js_name = fromRational)]
    pub fn from_rational(r: JsValue, budget: JsValue) -> Out<JsWideRational> {
        wide::WideRational::from_rational(&exact(&r)?, limbs(&budget)?)
            .map(JsWideRational)
            .map_err(refused)
    }

    /// The exact value of a `number`, read from its bits, under `budget` limbs; `-0` gives 0. What
    /// is not a `number` is refused; NaN and the infinities with `OutsideDomain`, and a part past
    /// `budget` with `BudgetSpent`.
    #[wasm_bindgen(js_name = fromF64)]
    pub fn from_f64(x: JsValue, budget: JsValue) -> Out<JsWideRational> {
        let Some(x) = x.as_f64() else {
            return Err(outside("a float", format!("{} is not a number", show(&x))));
        };
        wide::WideRational::from_f64(x, limbs(&budget)?)
            .map(JsWideRational)
            .map_err(refused)
    }

    /// The fraction as a `Rational`, refused with `Overflow` where a part does not fit one.
    #[wasm_bindgen(js_name = toRational)]
    pub fn to_rational(&self) -> Out<JsRational> {
        self.0.to_rational().map(JsRational).map_err(refused)
    }

    /// The canonical bytes: a header line, then the numerator's limbs and the denominator's.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// The numerator: it carries the sign.
    #[wasm_bindgen(getter)]
    pub fn numerator(&self) -> JsWideInteger {
        JsWideInteger(self.0.numerator().clone())
    }

    /// The denominator: always positive.
    #[wasm_bindgen(getter)]
    pub fn denominator(&self) -> JsWideInteger {
        JsWideInteger(self.0.denominator().clone())
    }

    /// The number of limbs each part may hold.
    #[wasm_bindgen(getter)]
    pub fn budget(&self) -> u32 {
        self.0.budget()
    }

    /// The same fraction under another budget.
    #[wasm_bindgen(js_name = withBudget)]
    pub fn with_budget(&self, budget: JsValue) -> Out<JsWideRational> {
        self.0
            .with_budget(count(&budget)?)
            .map(JsWideRational)
            .map_err(refused)
    }

    /// The nearest 64-bit float, a tie going to the even one; `Overflow` from `2^1024 − 2^970`.
    #[wasm_bindgen(js_name = nearestF64)]
    pub fn nearest_f64(&self) -> Out<f64> {
        self.0.nearest_f64().map_err(refused)
    }

    /// The float `rounding` gives (`"nearest_even"`, `"floor"`, `"ceiling"` or `"towards_zero"`,
    /// `"nearest_even"` when none is given), with `edge` past the largest finite float
    /// (`"refuse"`, `"extended"` or `"largest"`, `"refuse"` when none is given).
    #[wasm_bindgen(js_name = toF64)]
    pub fn to_f64(&self, rounding: JsValue, edge: JsValue) -> Out<f64> {
        self.0
            .to_f64(rounding_in(&rounding)?, edge_in(&edge)?)
            .map_err(refused)
    }

    /// The largest float at or below the value and the smallest at or above it, a frozen
    /// `[lo, hi]`; `"largest"` is refused for every value.
    #[wasm_bindgen(js_name = encloseF64, unchecked_return_type = "readonly [number, number]")]
    pub fn enclose_f64(&self, edge: JsValue) -> Out<JsValue> {
        let (lo, hi) = self.0.enclose_f64(edge_in(&edge)?).map_err(refused)?;
        Ok(frozen([JsValue::from_f64(lo), JsValue::from_f64(hi)]))
    }

    /// The whole number `rounding` gives (`"nearest_even"` when none is given), at the value's
    /// budget; it never refuses.
    pub fn whole(&self, rounding: JsValue) -> Out<JsWideInteger> {
        Ok(JsWideInteger(self.0.whole(rounding_in(&rounding)?)))
    }

    /// The multiple of `10^-digits` that `rounding` gives (`"nearest_even"` when none is given); a
    /// negative `digits` rounds to tens, hundreds and so on. A power, a scaled value or a result
    /// past the budget is `BudgetSpent`.
    #[wasm_bindgen(js_name = roundTo)]
    pub fn round_to(&self, digits: JsValue, rounding: JsValue) -> Out<JsWideRational> {
        let digits = places(&digits, self.0.budget())?;
        self.0
            .round_to(digits, rounding_in(&rounding)?)
            .map(JsWideRational)
            .map_err(refused)
    }

    /// The fraction with its sign turned.
    pub fn neg(&self) -> JsWideRational {
        JsWideRational(self.0.negated())
    }

    pub fn add(&self, o: &JsWideRational) -> Out<JsWideRational> {
        self.0
            .checked_add(&o.0)
            .map(JsWideRational)
            .map_err(refused)
    }

    pub fn sub(&self, o: &JsWideRational) -> Out<JsWideRational> {
        self.0
            .checked_sub(&o.0)
            .map(JsWideRational)
            .map_err(refused)
    }

    pub fn mul(&self, o: &JsWideRational) -> Out<JsWideRational> {
        self.0
            .checked_mul(&o.0)
            .map(JsWideRational)
            .map_err(refused)
    }

    pub fn div(&self, o: &JsWideRational) -> Out<JsWideRational> {
        self.0
            .checked_div(&o.0)
            .map(JsWideRational)
            .map_err(refused)
    }

    /// -1, 0 or 1 as this fraction is below, equal to or above `o`.
    pub fn compare(&self, o: &JsWideRational) -> i32 {
        self.0.cmp(&o.0) as i32
    }

    pub fn equals(&self, o: &JsWideRational) -> bool {
        self.0 == o.0
    }

    #[wasm_bindgen(js_name = toString)]
    pub fn text(&self) -> String {
        self.0.to_string()
    }
}

/// Whether `claimed` is the fraction `numerator / denominator`, by cross-multiplication alone.
#[wasm_bindgen]
pub fn wide_check_fraction(
    numerator: &JsWideInteger,
    denominator: &JsWideInteger,
    claimed: &JsWideRational,
) -> Out<bool> {
    wide::check_fraction(&numerator.0, &denominator.0, &claimed.0).map_err(refused)
}

/// Whether `claimed`, a `number` taken by its bits, is the float nearest to `value`. What is not a
/// `number` is refused, never read as one.
#[wasm_bindgen]
pub fn wide_check_nearest(value: &JsWideRational, claimed: JsValue) -> Out<bool> {
    wide::check_nearest(&value.0, claimed_number(&claimed)?).map_err(refused)
}

/// A claimed float, a `number` taken by its bits; anything else is refused, never read as one.
fn claimed_number(claimed: &JsValue) -> Out<f64> {
    claimed.as_f64().ok_or_else(|| {
        outside(
            "a claimed float",
            format!("{} is not a number", show(claimed)),
        )
    })
}

/// A rounding from its word, `"nearest_even"` when none is given.
fn rounding_in(v: &JsValue) -> Out<wide::Rounding> {
    let Some(v) = given(v) else {
        return Ok(wide::Rounding::NearestEven);
    };
    match v.as_string().as_deref() {
        Some("nearest_even") => Ok(wide::Rounding::NearestEven),
        Some("floor") => Ok(wide::Rounding::Floor),
        Some("ceiling") => Ok(wide::Rounding::Ceiling),
        Some("towards_zero") => Ok(wide::Rounding::TowardsZero),
        _ => Err(outside(
            "a rounding",
            format!(
                "{} is not \"nearest_even\", \"floor\", \"ceiling\" or \"towards_zero\"",
                show(v)
            ),
        )),
    }
}

/// An edge from its word, `"refuse"` when none is given.
fn edge_in(v: &JsValue) -> Out<wide::Edge> {
    let Some(v) = given(v) else {
        return Ok(wide::Edge::Refuse);
    };
    match v.as_string().as_deref() {
        Some("refuse") => Ok(wide::Edge::Refuse),
        Some("extended") => Ok(wide::Edge::Extended),
        Some("largest") => Ok(wide::Edge::Largest),
        _ => Err(outside(
            "an edge",
            format!("{} is not \"refuse\", \"extended\" or \"largest\"", show(v)),
        )),
    }
}

/// The float `rounding` gives for an exact number within `i128`, as `Rational` reads one; it never
/// refuses such a value. A wider value goes through `WideRational` and its `toF64`.
#[wasm_bindgen]
pub fn wide_f64_of(x: JsValue, rounding: JsValue) -> Out<f64> {
    let x = exact(&x)?;
    Ok(wide::f64_of(&x, rounding_in(&rounding)?))
}

/// The nearest float to an exact number within `i128`, a tie to the even one.
#[wasm_bindgen]
pub fn wide_nearest_f64_of(x: JsValue) -> Out<f64> {
    Ok(wide::nearest_f64_of(&exact(&x)?))
}

/// Whether `claimed`, a `number` taken by its bits, is the float `rounding` gives for `value` with
/// `edge`.
#[wasm_bindgen]
pub fn wide_check_f64(
    value: &JsWideRational,
    claimed: JsValue,
    rounding: JsValue,
    edge: JsValue,
) -> Out<bool> {
    let claimed = claimed_number(&claimed)?;
    wide::check_f64(&value.0, claimed, rounding_in(&rounding)?, edge_in(&edge)?).map_err(refused)
}

/// Whether `claimed`, a `WideRational` taken by its value, is the value of the float `rounding`
/// gives for `value` with `edge`; a zero claim matches either zero.
#[wasm_bindgen]
pub fn wide_check_f64_exact(
    value: &JsWideRational,
    claimed: &JsWideRational,
    rounding: JsValue,
    edge: JsValue,
) -> Out<bool> {
    wide::check_f64_exact(
        &value.0,
        &claimed.0,
        rounding_in(&rounding)?,
        edge_in(&edge)?,
    )
    .map_err(refused)
}

/// Whether `claimed`, a `WideRational` taken by its value, is the value of the float nearest to
/// `value`.
#[wasm_bindgen]
pub fn wide_check_nearest_exact(value: &JsWideRational, claimed: &JsWideRational) -> Out<bool> {
    wide::check_nearest_exact(&value.0, &claimed.0).map_err(refused)
}

/// Whether `lo` and `hi`, two `number`s taken by their bits, are `value.encloseF64(edge)`.
#[wasm_bindgen]
pub fn wide_check_enclosure(
    value: &JsWideRational,
    lo: JsValue,
    hi: JsValue,
    edge: JsValue,
) -> Out<bool> {
    let (lo, hi) = (claimed_number(&lo)?, claimed_number(&hi)?);
    wide::check_enclosure(&value.0, lo, hi, edge_in(&edge)?).map_err(refused)
}

/// A rounding from its word, which must be given: `undefined` and `null` are refused as any other
/// value that is not one of the four words.
fn rounding_needed(v: &JsValue) -> Out<wide::Rounding> {
    if given(v).is_none() {
        return Err(outside(
            "a rounding",
            format!(
                "{} is not \"nearest_even\", \"floor\", \"ceiling\" or \"towards_zero\"",
                show(v)
            ),
        ));
    }
    rounding_in(v)
}

/// A number of decimal places for a wide value, as `Rational.round` reads `ndigits`: outside
/// `i32` the power `10^|digits|` passes every budget, so it is refused as the budget refuses one.
fn places(digits: &JsValue, budget: u32) -> Out<i32> {
    i32::try_from(signed(digits)?).map_err(|_| refused(fastwsp::Error::BudgetSpent { budget }))
}

/// The whole number `rounding` gives for an exact number within `i128`, as `Rational` reads one,
/// as its decimal text, as `Rational.round()` gives a whole number; it never refuses such a value.
#[wasm_bindgen]
pub fn wide_whole_of(r: JsValue, rounding: JsValue) -> Out<String> {
    let r = exact(&r)?;
    Ok(wide::whole_of(&r, rounding_in(&rounding)?).to_string())
}

/// The multiple of `10^-digits` that `rounding` gives for an exact number within `i128`, as a
/// `Rational`; with `"nearest_even"`, `Rational.round(digits)`. Refused with `Overflow` exactly
/// where `Rational.round` refuses.
#[wasm_bindgen]
pub fn wide_round_of(r: JsValue, digits: JsValue, rounding: JsValue) -> Out<JsRational> {
    let r = exact(&r)?;
    let digits = i32::try_from(signed(&digits)?).map_err(|_| overflow("rational rounding"))?;
    wide::round_of(&r, digits, rounding_in(&rounding)?)
        .map(JsRational)
        .map_err(refused)
}

/// Whether `claimed`, a `WideInteger`, is the whole number `rounding` gives for `value`; it never
/// refuses.
#[wasm_bindgen]
pub fn wide_check_whole(
    value: &JsWideRational,
    claimed: &JsWideInteger,
    rounding: JsValue,
) -> Out<bool> {
    wide::check_whole(&value.0, &claimed.0, rounding_in(&rounding)?).map_err(refused)
}

/// Whether `claimed`, a `WideRational`, is the multiple of `10^-digits` that `rounding` gives for
/// `value`; `BudgetSpent` only where `10^|digits|` passes the ceiling.
#[wasm_bindgen]
pub fn wide_check_rounded(
    value: &JsWideRational,
    digits: JsValue,
    claimed: &JsWideRational,
    rounding: JsValue,
) -> Out<bool> {
    let digits = places(&digits, wide::MAX_LIMBS)?;
    wide::check_rounded(&value.0, digits, &claimed.0, rounding_in(&rounding)?).map_err(refused)
}

/// Whether `claimed`, a `Division`, is the quotient `rounding` gives (which must be given) for
/// `dividend / divisor`, with its remainder; a divisor of zero is `OutsideDomain`.
#[wasm_bindgen]
pub fn wide_check_division_rounded(
    dividend: &JsWideInteger,
    divisor: &JsWideInteger,
    claimed: &JsWideDivision,
    rounding: JsValue,
) -> Out<bool> {
    wide::check_division_rounded(
        &dividend.0,
        &divisor.0,
        &claimed.0,
        rounding_needed(&rounding)?,
    )
    .map_err(refused)
}
