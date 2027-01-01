//! The binding of `fastwsp::ground::wide`.

use super::{
    choice_in, chosen_in, count, digits, exact, frozen, given, list, n, outside, overflow, refused,
    safe_integer, show, signed, JsRational, Out, INEXACT,
};
use fastwsp::ground::wide;
use js_sys::{Array, BigInt, Object};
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
pub(crate) fn integer(v: &JsValue, budget: u32) -> Out<wide::WideInteger> {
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

/// A whole number as a `BigInt`, whatever its size: its limbs cross as hexadecimal text.
pub(crate) fn big_int(x: &wide::WideInteger) -> Out<BigInt> {
    let mut hex = String::from("0x0");
    for byte in x.bytes()[24..].iter().rev() {
        hex.push_str(&format!("{byte:02x}"));
    }
    let magnitude = BigInt::new(&JsValue::from_str(&hex)).map_err(JsValue::from)?;
    Ok(if x.signum() < 0 {
        -magnitude
    } else {
        magnitude
    })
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
        big_int(&self.0)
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

    /// The quotient `rounding` gives (`"nearest_even"`, `"floor"`, `"ceiling"`, `"towards_zero"`,
    /// `"away_from_zero"` or `"nearest_away"`, which must be given), and the remainder on the side
    /// that rounding gives.
    #[wasm_bindgen(js_name = divRemRounded)]
    pub fn div_rem_rounded(
        &self,
        divisor: &JsWideInteger,
        #[wasm_bindgen(
            unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\""
        )]
        rounding: JsValue,
    ) -> Out<JsWideDivision> {
        self.0
            .div_rem_rounded(&divisor.0, chosen_in::<wide::Rounding>(&rounding)?)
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
pub struct JsWideRational(pub(crate) wide::WideRational);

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

    /// The float `rounding` gives (`"nearest_even"`, `"floor"`, `"ceiling"`, `"towards_zero"`,
    /// `"away_from_zero"` or `"nearest_away"`, `"nearest_even"` when none is given), with `edge` past the largest finite float
    /// (`"refuse"`, `"extended"` or `"largest"`, `"refuse"` when none is given).
    #[wasm_bindgen(js_name = toF64)]
    pub fn to_f64(
        &self,
        #[wasm_bindgen(
            unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\" | undefined | null"
        )]
        rounding: JsValue,
        #[wasm_bindgen(
            unchecked_param_type = "\"refuse\" | \"extended\" | \"largest\" | undefined | null"
        )]
        edge: JsValue,
    ) -> Out<f64> {
        self.0
            .to_f64(
                choice_in::<wide::Rounding>(&rounding)?,
                choice_in::<wide::Edge>(&edge)?,
            )
            .map_err(refused)
    }

    /// The largest float at or below the value and the smallest at or above it, a frozen
    /// `[lo, hi]`; `"largest"` is refused for every value.
    #[wasm_bindgen(js_name = encloseF64, unchecked_return_type = "readonly [number, number]")]
    pub fn enclose_f64(
        &self,
        #[wasm_bindgen(
            unchecked_param_type = "\"refuse\" | \"extended\" | \"largest\" | undefined | null"
        )]
        edge: JsValue,
    ) -> Out<JsValue> {
        let (lo, hi) = self
            .0
            .enclose_f64(choice_in::<wide::Edge>(&edge)?)
            .map_err(refused)?;
        Ok(frozen([JsValue::from_f64(lo), JsValue::from_f64(hi)]))
    }

    /// The whole number `rounding` gives (`"nearest_even"` when none is given), at the value's
    /// budget; it never refuses.
    pub fn whole(
        &self,
        #[wasm_bindgen(
            unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\" | undefined | null"
        )]
        rounding: JsValue,
    ) -> Out<JsWideInteger> {
        Ok(JsWideInteger(
            self.0.whole(choice_in::<wide::Rounding>(&rounding)?),
        ))
    }

    /// The multiple of `10^-digits` that `rounding` gives (`"nearest_even"` when none is given); a
    /// negative `digits` rounds to tens, hundreds and so on. A power, a scaled value or a result
    /// past the budget is `BudgetSpent`.
    #[wasm_bindgen(js_name = roundTo)]
    pub fn round_to(
        &self,
        digits: JsValue,
        #[wasm_bindgen(
            unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\" | undefined | null"
        )]
        rounding: JsValue,
    ) -> Out<JsWideRational> {
        let digits = places(&digits, self.0.budget())?;
        self.0
            .round_to(digits, choice_in::<wide::Rounding>(&rounding)?)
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

/// The float `rounding` gives for an exact number within `i128`, as `Rational` reads one; it never
/// refuses such a value. A wider value goes through `WideRational` and its `toF64`.
#[wasm_bindgen]
pub fn wide_f64_of(
    x: JsValue,
    #[wasm_bindgen(
        unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\" | undefined | null"
    )]
    rounding: JsValue,
) -> Out<f64> {
    let x = exact(&x)?;
    Ok(wide::f64_of(&x, choice_in::<wide::Rounding>(&rounding)?))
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
    #[wasm_bindgen(
        unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\" | undefined | null"
    )]
    rounding: JsValue,
    #[wasm_bindgen(
        unchecked_param_type = "\"refuse\" | \"extended\" | \"largest\" | undefined | null"
    )]
    edge: JsValue,
) -> Out<bool> {
    let claimed = claimed_number(&claimed)?;
    wide::check_f64(
        &value.0,
        claimed,
        choice_in::<wide::Rounding>(&rounding)?,
        choice_in::<wide::Edge>(&edge)?,
    )
    .map_err(refused)
}

/// Whether `claimed`, a `WideRational` taken by its value, is the value of the float `rounding`
/// gives for `value` with `edge`; a zero claim matches either zero.
#[wasm_bindgen]
pub fn wide_check_f64_exact(
    value: &JsWideRational,
    claimed: &JsWideRational,
    #[wasm_bindgen(
        unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\" | undefined | null"
    )]
    rounding: JsValue,
    #[wasm_bindgen(
        unchecked_param_type = "\"refuse\" | \"extended\" | \"largest\" | undefined | null"
    )]
    edge: JsValue,
) -> Out<bool> {
    wide::check_f64_exact(
        &value.0,
        &claimed.0,
        choice_in::<wide::Rounding>(&rounding)?,
        choice_in::<wide::Edge>(&edge)?,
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
    #[wasm_bindgen(
        unchecked_param_type = "\"refuse\" | \"extended\" | \"largest\" | undefined | null"
    )]
    edge: JsValue,
) -> Out<bool> {
    let (lo, hi) = (claimed_number(&lo)?, claimed_number(&hi)?);
    wide::check_enclosure(&value.0, lo, hi, choice_in::<wide::Edge>(&edge)?).map_err(refused)
}

/// A number of decimal places for a wide value, as `Rational.round` reads `ndigits`: outside
/// `i32` the power `10^|digits|` passes every budget, so it is refused as the budget refuses one.
fn places(digits: &JsValue, budget: u32) -> Out<i32> {
    i32::try_from(signed(digits)?).map_err(|_| refused(fastwsp::Error::BudgetSpent { budget }))
}

/// The whole number `rounding` gives for an exact number within `i128`, as `Rational` reads one,
/// as its decimal text, as `Rational.round()` gives a whole number; it never refuses such a value.
#[wasm_bindgen]
pub fn wide_whole_of(
    r: JsValue,
    #[wasm_bindgen(
        unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\" | undefined | null"
    )]
    rounding: JsValue,
) -> Out<String> {
    let r = exact(&r)?;
    Ok(wide::whole_of(&r, choice_in::<wide::Rounding>(&rounding)?).to_string())
}

/// The multiple of `10^-digits` that `rounding` gives for an exact number within `i128`, as a
/// `Rational`; with `"nearest_even"`, `Rational.round(digits)`. Refused with `Overflow` exactly
/// where `Rational.round` refuses.
#[wasm_bindgen]
pub fn wide_round_of(
    r: JsValue,
    digits: JsValue,
    #[wasm_bindgen(
        unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\" | undefined | null"
    )]
    rounding: JsValue,
) -> Out<JsRational> {
    let r = exact(&r)?;
    let digits = i32::try_from(signed(&digits)?).map_err(|_| overflow("rational rounding"))?;
    wide::round_of(&r, digits, choice_in::<wide::Rounding>(&rounding)?)
        .map(JsRational)
        .map_err(refused)
}

/// Whether `claimed`, a `WideInteger`, is the whole number `rounding` gives for `value`; it never
/// refuses.
#[wasm_bindgen]
pub fn wide_check_whole(
    value: &JsWideRational,
    claimed: &JsWideInteger,
    #[wasm_bindgen(
        unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\" | undefined | null"
    )]
    rounding: JsValue,
) -> Out<bool> {
    wide::check_whole(
        &value.0,
        &claimed.0,
        choice_in::<wide::Rounding>(&rounding)?,
    )
    .map_err(refused)
}

/// Whether `claimed`, a `WideRational`, is the multiple of `10^-digits` that `rounding` gives for
/// `value`; `BudgetSpent` only where `10^|digits|` passes the ceiling.
#[wasm_bindgen]
pub fn wide_check_rounded(
    value: &JsWideRational,
    digits: JsValue,
    claimed: &JsWideRational,
    #[wasm_bindgen(
        unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\" | undefined | null"
    )]
    rounding: JsValue,
) -> Out<bool> {
    let digits = places(&digits, wide::MAX_LIMBS)?;
    wide::check_rounded(
        &value.0,
        digits,
        &claimed.0,
        choice_in::<wide::Rounding>(&rounding)?,
    )
    .map_err(refused)
}

/// Whether `claimed`, a `Division`, is the quotient `rounding` gives (which must be given) for
/// `dividend / divisor`, with its remainder; a divisor of zero is `OutsideDomain`.
#[wasm_bindgen]
pub fn wide_check_division_rounded(
    dividend: &JsWideInteger,
    divisor: &JsWideInteger,
    claimed: &JsWideDivision,
    #[wasm_bindgen(
        unchecked_param_type = "\"nearest_even\" | \"floor\" | \"ceiling\" | \"towards_zero\" | \"away_from_zero\" | \"nearest_away\""
    )]
    rounding: JsValue,
) -> Out<bool> {
    wide::check_division_rounded(
        &dividend.0,
        &divisor.0,
        &claimed.0,
        chosen_in::<wide::Rounding>(&rounding)?,
    )
    .map_err(refused)
}

/// A count of doubles going out: a number while it is a safe integer, a `BigInt` past 2⁵³ − 1.
fn steps_out(n: i128) -> JsValue {
    if n.unsigned_abs() < 1 << 53 {
        JsValue::from_f64(n as f64)
    } else {
        BigInt::from(n).into()
    }
}

/// The signed number of doubles from `from` to `to`, each a `number` taken by its bits: above
/// zero where `to` lies above `from`, the two infinities one place past the largest float, and
/// the two zeros one place (`"same"`, when none is given) or two (`"apart"`). A count is a
/// number, or a `BigInt` past 2⁵³ − 1. A NaN at either end is `OutsideDomain`.
#[wasm_bindgen(unchecked_return_type = "number | bigint")]
pub fn wide_float_steps(
    from: JsValue,
    to: JsValue,
    #[wasm_bindgen(unchecked_param_type = "\"same\" | \"apart\" | undefined | null")]
    zeros: JsValue,
) -> Out<JsValue> {
    let (from, to) = (claimed_number(&from)?, claimed_number(&to)?);
    wide::float_steps(from, to, choice_in::<wide::Zeros>(&zeros)?)
        .map(steps_out)
        .map_err(refused)
}

/// Whether `claimed`, a safe integer or a `BigInt`, is `floatSteps(from, to, zeros)`, counted by
/// a checker written apart.
#[wasm_bindgen]
pub fn wide_check_float_steps(
    from: JsValue,
    to: JsValue,
    #[wasm_bindgen(unchecked_param_type = "number | bigint")] claimed: JsValue,
    #[wasm_bindgen(unchecked_param_type = "\"same\" | \"apart\" | undefined | null")]
    zeros: JsValue,
) -> Out<bool> {
    let (from, to) = (claimed_number(&from)?, claimed_number(&to)?);
    let claimed = signed(&claimed)?;
    wide::check_float_steps(from, to, claimed, choice_in::<wide::Zeros>(&zeros)?).map_err(refused)
}

/// The error of `claimed`, a `number` taken by its bits, against `value`: the claim's exact value
/// less the value, a `WideRational` at the value's budget, as it is (`"exact"`, when none is
/// given) or in units in the last place of the claim (`"claim_ulp"`) or of the binade that holds
/// the value (`"value_ulp"`). A NaN or infinite claim is `OutsideDomain`, a part past the value's
/// budget `BudgetSpent`.
#[wasm_bindgen]
pub fn wide_float_error(
    value: &JsWideRational,
    claimed: JsValue,
    #[wasm_bindgen(
        unchecked_param_type = "\"exact\" | \"claim_ulp\" | \"value_ulp\" | undefined | null"
    )]
    unit: JsValue,
) -> Out<JsWideRational> {
    let claimed = claimed_number(&claimed)?;
    wide::float_error(&value.0, claimed, choice_in::<wide::ErrorUnit>(&unit)?)
        .map(JsWideRational)
        .map_err(refused)
}

/// Whether `error` is `floatError(value, claimed, unit)`, held by a checker written apart, with
/// no budget on its products.
#[wasm_bindgen]
pub fn wide_check_float_error(
    value: &JsWideRational,
    claimed: JsValue,
    error: &JsWideRational,
    #[wasm_bindgen(
        unchecked_param_type = "\"exact\" | \"claim_ulp\" | \"value_ulp\" | undefined | null"
    )]
    unit: JsValue,
) -> Out<bool> {
    let claimed = claimed_number(&claimed)?;
    wide::check_float_error(
        &value.0,
        claimed,
        &error.0,
        choice_in::<wide::ErrorUnit>(&unit)?,
    )
    .map_err(refused)
}

/// A wide fraction at the ceiling, for a matrix or a vector: text, `p`, `p/q` or a decimal; a
/// `BigInt`; a safe integer; or an object read by its text, as a `WideRational`, a `WideInteger` or
/// a `Rational` is. Any other number is `InexactRefused`, and anything else `OutsideDomain`.
fn wide_value(v: &JsValue) -> Out<wide::WideRational> {
    if let Some(t) = v.as_string() {
        return wide::WideRational::parse(&t, wide::MAX_LIMBS).map_err(refused);
    }
    if let Some(b) = v.dyn_ref::<BigInt>() {
        return wide::WideRational::parse(&digits(b), wide::MAX_LIMBS).map_err(refused);
    }
    if let Some(x) = v.as_f64() {
        let Some(i) = safe_integer(x) else {
            return Err(refused(fastwsp::Error::InexactRefused {
                operation: INEXACT,
            }));
        };
        let i = wide::WideInteger::new(i, wide::MAX_LIMBS).map_err(refused)?;
        return Ok(wide::WideRational::integer(&i));
    }
    if v.is_object() && !Array::is_array(v) {
        let text: String = v.unchecked_ref::<Object>().to_string().into();
        if let Ok(r) = wide::WideRational::parse(&text, wide::MAX_LIMBS) {
            return Ok(r);
        }
    }
    Err(outside(
        "an exact number",
        format!("{} is not a number, a BigInt or a text", show(v)),
    ))
}

/// The wide fractions of an array, each read as `wide_value` reads one.
fn wide_values(v: &JsValue) -> Out<Vec<wide::WideRational>> {
    list(v, "a list of exact numbers")?
        .iter()
        .map(wide_value)
        .collect()
}

/// Wide fractions as a frozen array of `WideRational`.
fn wide_out(values: &[wide::WideRational]) -> JsValue {
    frozen(
        values
            .iter()
            .map(|x| JsValue::from(JsWideRational(x.clone()))),
    )
}

/// Indexes as a frozen array of numbers.
fn indexes_out(values: &[usize]) -> JsValue {
    frozen(values.iter().map(|&i| n(i)))
}

/// The indexes of an array, each a count.
fn indexes_in(v: &JsValue, what: &'static str) -> Out<Vec<usize>> {
    list(v, what)?.iter().map(count::<usize>).collect()
}

/// A matrix of wide fractions, `rows × columns`: `new Matrix(rows, columns, entries, budget)`, the
/// entries an array given row by row, the budget in 64-bit limbs (64 when none is given) for each
/// entry and for every number its elimination holds. Refused with `OutsideDomain`: a budget outside
/// 1 to 1,024; more than 64 rows or columns; `entries` not `rows · columns` long; or
/// `rows · (columns + rows + 1) · budget` past 2²⁰. An entry past the budget is `BudgetSpent`.
#[wasm_bindgen(js_name = wide_Matrix)]
pub struct JsWideMatrix(pub(crate) wide::Matrix);

#[wasm_bindgen(js_class = wide_Matrix)]
impl JsWideMatrix {
    #[wasm_bindgen(constructor)]
    pub fn new(
        rows: JsValue,
        columns: JsValue,
        entries: JsValue,
        budget: JsValue,
    ) -> Out<JsWideMatrix> {
        let (rows, columns) = (count::<usize>(&rows)?, count::<usize>(&columns)?);
        let budget = limbs(&budget)?;
        wide::Matrix::new(rows, columns, wide_values(&entries)?, budget)
            .map(JsWideMatrix)
            .map_err(refused)
    }

    /// The number of rows.
    #[wasm_bindgen(getter)]
    pub fn rows(&self) -> usize {
        self.0.rows()
    }

    /// The number of columns.
    #[wasm_bindgen(getter)]
    pub fn columns(&self) -> usize {
        self.0.columns()
    }

    /// The budget in 64-bit limbs.
    #[wasm_bindgen(getter)]
    pub fn budget(&self) -> u32 {
        self.0.budget()
    }

    /// The entry at `row` and `column`, counted from 0, or `undefined` outside the matrix.
    pub fn entry(&self, row: JsValue, column: JsValue) -> Out<Option<JsWideRational>> {
        let (row, column) = (count::<usize>(&row)?, count::<usize>(&column)?);
        Ok(self.0.entry(row, column).cloned().map(JsWideRational))
    }

    /// The canonical bytes: the line `wide matrix <rows> <columns>`, filled to a multiple of 8
    /// bytes, then the bytes of each entry, row by row. The budget is not in them.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// Whether the shapes and the entries are equal, whatever the budgets.
    pub fn equals(&self, o: &JsWideMatrix) -> bool {
        self.0 == o.0
    }
}

/// What `eliminate` gives and `verifyElimination` checks: `new Elimination(rows, columns,
/// pivotRows, pivotColumns, lower, upper, reduced, determinant, budget)`, the rank, the pivot rows
/// in the order taken and the pivot columns, increasing; the factors of the pivot rows, `lower`
/// (rank by rank, 1 on its diagonal and 0 above it) and `upper` (rank by columns, row `k` 0 before
/// its pivot column and not 0 at it), with `lower · upper` the pivot rows of the matrix; the
/// reduced rows (rank by columns, the identity on the pivot columns), of which every row of the
/// matrix is a combination; and, for a square matrix, the determinant (`undefined` or `null` for
/// any other). The constructor tests the shapes alone; whether the value belongs to a matrix is
/// the checker's.
#[wasm_bindgen(js_name = wide_Elimination)]
pub struct JsWideElimination(wide::Elimination);

#[wasm_bindgen(js_class = wide_Elimination)]
impl JsWideElimination {
    #[wasm_bindgen(constructor)]
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rows: JsValue,
        columns: JsValue,
        pivot_rows: JsValue,
        pivot_columns: JsValue,
        lower: JsValue,
        upper: JsValue,
        reduced: JsValue,
        determinant: JsValue,
        budget: JsValue,
    ) -> Out<JsWideElimination> {
        let (rows, columns) = (count::<usize>(&rows)?, count::<usize>(&columns)?);
        let pivot_rows = indexes_in(&pivot_rows, "the pivot rows")?;
        let pivot_columns = indexes_in(&pivot_columns, "the pivot columns")?;
        let (lower, upper) = (wide_values(&lower)?, wide_values(&upper)?);
        let reduced = wide_values(&reduced)?;
        let determinant = given(&determinant).map(wide_value).transpose()?;
        wide::Elimination::new(
            rows,
            columns,
            pivot_rows,
            pivot_columns,
            lower,
            upper,
            reduced,
            determinant,
            limbs(&budget)?,
        )
        .map(JsWideElimination)
        .map_err(refused)
    }

    /// The number of rows of the matrix.
    #[wasm_bindgen(getter)]
    pub fn rows(&self) -> usize {
        self.0.rows()
    }

    /// The number of columns of the matrix.
    #[wasm_bindgen(getter)]
    pub fn columns(&self) -> usize {
        self.0.columns()
    }

    /// The budget in 64-bit limbs.
    #[wasm_bindgen(getter)]
    pub fn budget(&self) -> u32 {
        self.0.budget()
    }

    /// The rank: the number of pivots.
    #[wasm_bindgen(getter)]
    pub fn rank(&self) -> usize {
        self.0.rank()
    }

    /// The pivot rows, in the order taken, a frozen array.
    #[wasm_bindgen(getter, js_name = pivotRows, unchecked_return_type = "readonly number[]")]
    pub fn pivot_rows(&self) -> JsValue {
        indexes_out(self.0.pivot_rows())
    }

    /// The pivot columns, increasing, a frozen array.
    #[wasm_bindgen(getter, js_name = pivotColumns, unchecked_return_type = "readonly number[]")]
    pub fn pivot_columns(&self) -> JsValue {
        indexes_out(self.0.pivot_columns())
    }

    /// `lower`, rank by rank, row by row, a frozen array.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly WideRational[]")]
    pub fn lower(&self) -> JsValue {
        wide_out(self.0.lower())
    }

    /// `upper`, rank by columns, row by row, a frozen array.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly WideRational[]")]
    pub fn upper(&self) -> JsValue {
        wide_out(self.0.upper())
    }

    /// The reduced rows, rank by columns, row by row, a frozen array.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly WideRational[]")]
    pub fn reduced(&self) -> JsValue {
        wide_out(self.0.reduced())
    }

    /// The determinant of a square matrix, or `undefined`.
    #[wasm_bindgen(getter)]
    pub fn determinant(&self) -> Option<JsWideRational> {
        self.0.determinant().cloned().map(JsWideRational)
    }

    /// A basis of the null space, read from the reduced rows: for each column `f` that is not a
    /// pivot column, increasing, the vector that is 1 at `f`, 0 at every other column that is not a
    /// pivot column, and minus the reduced row's entry at `f` at each pivot column; a frozen array
    /// of frozen arrays.
    #[wasm_bindgen(js_name = nullSpace, unchecked_return_type = "readonly (readonly WideRational[])[]")]
    pub fn null_space(&self) -> JsValue {
        frozen(self.0.null_space().iter().map(|v| wide_out(v)))
    }

    /// The canonical bytes: the line `wide elimination <rows> <columns> <rank> <d>`, `d` 1 where a
    /// determinant follows and 0 where none does, filled to a multiple of 8 bytes; the pivot rows
    /// and then the pivot columns as little-endian `u64`; then the bytes of `lower`, `upper`,
    /// `reduced` and the determinant. The budget is not in them.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// Whether every part is equal, whatever the budgets.
    pub fn equals(&self, o: &JsWideElimination) -> bool {
        self.0 == o.0
    }
}

/// What `solve` gives and `verifySolution` checks: `Solution.solved(x)`, a point `x` with
/// `A x = b`, one entry a column, or `Solution.refuted(y)`, a combination `y` of the equations with
/// `y A = 0` and `y b ≠ 0`, one entry a row, which proves that no point exists.
#[wasm_bindgen(js_name = wide_Solution)]
pub struct JsWideSolution(wide::Solution);

#[wasm_bindgen(js_class = wide_Solution)]
impl JsWideSolution {
    /// A point claimed to solve the system.
    pub fn solved(x: JsValue) -> Out<JsWideSolution> {
        Ok(JsWideSolution(wide::Solution::solved(wide_values(&x)?)))
    }

    /// A combination of the equations claimed to prove that no point solves the system.
    pub fn refuted(y: JsValue) -> Out<JsWideSolution> {
        Ok(JsWideSolution(wide::Solution::refuted(wide_values(&y)?)))
    }

    /// Whether it is a point.
    #[wasm_bindgen(getter, js_name = isSolved)]
    pub fn is_solved(&self) -> bool {
        self.0.is_solved()
    }

    /// The point, a frozen array, or `undefined` for a refutation.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly WideRational[] | undefined")]
    pub fn point(&self) -> JsValue {
        self.0.point().map_or(JsValue::UNDEFINED, wide_out)
    }

    /// The combination of the equations, a frozen array, or `undefined` for a point.
    #[wasm_bindgen(getter, unchecked_return_type = "readonly WideRational[] | undefined")]
    pub fn combination(&self) -> JsValue {
        self.0.combination().map_or(JsValue::UNDEFINED, wide_out)
    }

    /// The smallest budget of its entries, 4,096 when it has none.
    #[wasm_bindgen(getter)]
    pub fn budget(&self) -> u32 {
        self.0.budget()
    }

    /// The canonical bytes: the line `wide solution x <len>` or `wide solution y <len>`, filled to
    /// a multiple of 8 bytes, then the bytes of each entry.
    pub fn bytes(&self) -> Vec<u8> {
        self.0.bytes()
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        self.0.digest()
    }

    /// Whether the kinds and the entries are equal, whatever the budgets.
    pub fn equals(&self, o: &JsWideSolution) -> bool {
        self.0 == o.0
    }
}

/// The rank, the null space and the determinant of `a`, with the factors and the reduced rows that
/// prove them, by elimination free of fractions, each division exact, under the pivot rule `pivot`
/// (`"first"` when none is given): `"first"`, the first row not yet taken with an entry not zero in
/// the pivot column, or `"fewest_bits"`, the one whose entry has the fewest bits, the first of
/// those on a tie. The rank, the pivot columns, the reduced rows, the null space and the
/// determinant do not depend on the rule. A number past the matrix's budget is `BudgetSpent`, and
/// nothing partial is returned.
#[wasm_bindgen]
pub fn wide_eliminate(
    a: &JsWideMatrix,
    #[wasm_bindgen(unchecked_param_type = "\"first\" | \"fewest_bits\" | undefined | null")] pivot: JsValue,
) -> Out<JsWideElimination> {
    let pivot = choice_in::<wide::Pivot>(&pivot)?;
    wide::eliminate(&a.0, pivot)
        .map(JsWideElimination)
        .map_err(refused)
}

/// The reasons `claimed` is not the elimination of `a`, empty when it is: by products and sums
/// alone, with no division and nothing of `eliminate`; it never refuses what `eliminate` gives.
#[wasm_bindgen]
pub fn wide_verify_elimination(a: &JsWideMatrix, claimed: &JsWideElimination) -> Out<Vec<String>> {
    wide::verify_elimination(&a.0, &claimed.0).map_err(refused)
}

/// `A x = b` solved, or refuted with a combination of the equations, under the pivot rule `pivot`
/// (`"first"` when none is given, or `"fewest_bits"`); `b` an array of one exact number for each
/// row. A point is the same under either rule; a refutation may differ, and each holds.
#[wasm_bindgen]
pub fn wide_solve(
    a: &JsWideMatrix,
    b: JsValue,
    #[wasm_bindgen(unchecked_param_type = "\"first\" | \"fewest_bits\" | undefined | null")] pivot: JsValue,
) -> Out<JsWideSolution> {
    let pivot = choice_in::<wide::Pivot>(&pivot)?;
    wide::solve(&a.0, &wide_values(&b)?, pivot)
        .map(JsWideSolution)
        .map_err(refused)
}

/// The reasons `claimed` does not hold for `A x = b`, empty when it does: a point with `A x = b`,
/// or a combination with `y A = 0` and `y b ≠ 0`.
#[wasm_bindgen]
pub fn wide_verify_solution(
    a: &JsWideMatrix,
    b: JsValue,
    claimed: &JsWideSolution,
) -> Out<Vec<String>> {
    wide::verify_solution(&a.0, &wide_values(&b)?, &claimed.0).map_err(refused)
}
