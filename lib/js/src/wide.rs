//! The binding of `fastwsp::ground::wide`.

use super::{
    count, digits, exact, given, outside, refused, safe_integer, show, JsRational, Out, INEXACT,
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

/// A quotient and a remainder: what `WideInteger.divRem` returns and `checkDivision` checks.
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

    /// The remainder: never negative, and below the divisor's magnitude.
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
    let Some(claimed) = claimed.as_f64() else {
        return Err(outside(
            "a claimed float",
            format!("{} is not a number", show(&claimed)),
        ));
    };
    wide::check_nearest(&value.0, claimed).map_err(refused)
}
