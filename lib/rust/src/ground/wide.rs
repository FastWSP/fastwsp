//! `wide`: whole numbers and fractions of any size, under a stated budget of 64-bit limbs.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - WIDE-INTEGER whole numbers of any size, under a stated budget of 64-bit limbs: [`WideInteger`], [`Division`], [`check_division`], [`DigitDivision`], [`divide_digits`], [`Root`], [`check_root`], [`DEFAULT_LIMBS`], [`MAX_LIMBS`], [`MAX_DIGITS`], implemented
//! - WIDE-RATIONAL fractions of two wide whole numbers, in lowest terms, under the same budget: [`WideRational`], [`check_fraction`], [`check_nearest`], implemented
//! - WIDE-FLOAT a wide fraction as a double in a chosen direction, a double as a wide fraction, each checked: [`Rounding`], [`Edge`], [`WideRational::to_f64`], [`WideRational::enclose_f64`], [`WideRational::from_f64`], [`f64_of`], [`nearest_f64_of`], [`check_f64`], [`check_f64_exact`], [`check_nearest_exact`], [`check_enclosure`], implemented
//! - WIDE-ROUND an exact number to a whole number or a decimal place in a chosen direction, and a quotient by a chosen rounding, each checked: [`WideRational::whole`], [`WideRational::round_to`], [`WideInteger::div_rem_rounded`], [`whole_of`], [`round_of`], [`check_whole`], [`check_rounded`], [`check_division_rounded`], implemented
//!
//! A [`Rational`] holds two `i128` and refuses what passes them. A [`WideInteger`] holds as many
//! 64-bit limbs as its value needs, up to the budget it was made with, and refuses a result that
//! would need more with [`Error::BudgetSpent`]: nothing partial is returned and the operands are
//! untouched. A result's budget is the smaller of its operands'. No value passes [`MAX_LIMBS`].
//!
//! [`WideInteger::div_rem`] is Euclidean: its remainder is never negative, and below the divisor's
//! magnitude. [`WideInteger::div_rem_rounded`] gives the quotient a chosen [`Rounding`] gives, and
//! its remainder takes the side that rounding gives, its magnitude below the divisor's. The one
//! kernel, [`divide_digits`], takes the digit size as a parameter, so the code that runs on 64-bit
//! limbs is the code tested on every dividend and divisor of a small base. A [`Division`] is
//! checked by [`check_division`] and a fraction by [`check_fraction`], each by multiplication
//! alone.
//!
//! [`WideInteger::sqrt_rem`] gives the floor of a square root with its remainder, checked by
//! [`check_root`] with one product and one sum; [`WideRational::nearest_f64`] gives the nearest
//! 64-bit float, a tie going to the even one, checked by [`check_nearest`] against the midpoints
//! to the float's two neighbours.
//!
//! [`WideRational::to_f64`] gives the float of a chosen [`Rounding`], towards the nearest, either
//! infinity or zero, with a chosen [`Edge`] past the largest finite float, and
//! [`WideRational::enclose_f64`] the two floats either side; [`WideRational::from_f64`] gives a
//! float's exact value. Each answer is checked by a checker written apart: [`check_f64`] for a
//! float claimed by its bits, [`check_f64_exact`] for a float claimed by its exact value, and
//! [`check_enclosure`] for the two ends.
//!
//! [`WideRational::whole`] gives the whole number a chosen [`Rounding`] gives of a fraction,
//! [`WideRational::round_to`] the multiple of `10^−digits`, and [`whole_of`] and [`round_of`] the
//! same for a [`Rational`]; each is checked by a checker written apart, [`check_whole`],
//! [`check_rounded`] and [`check_division_rounded`], by the order of fractions and the side of the
//! remainder.
//!
//! A [`WideRational`] is a fraction of two wide integers in lowest terms with a positive
//! denominator, and it implements [`Scalar`], the one numeric trait.

use crate::ground::num::{Rational, Scalar};
use crate::ground::text::{hex, Sha256};
use crate::Error;
use std::borrow::Cow;
use std::cmp::Ordering;
use std::fmt;
use std::hash::{Hash, Hasher};

/// The budget a binding gives where none is stated: 64 limbs, 4,096 bits.
pub const DEFAULT_LIMBS: u32 = 64;

/// The ceiling no value passes: 4,096 limbs, 262,144 bits.
pub const MAX_LIMBS: u32 = 4096;

/// The longest digit list [`divide_digits`] takes.
pub const MAX_DIGITS: usize = 262_144;

/// What a part of a fraction may hold while it is worked on, before the fraction is reduced:
/// twice the ceiling, the size of a product of two parts.
const WORKING_LIMBS: u32 = 2 * MAX_LIMBS;

/// Ten to the nineteenth, the largest power of ten below 2^64: decimal text goes 19 digits at a time.
const TEN_19: u64 = 10_000_000_000_000_000_000;

/// The digits without the zeros on top.
fn trim(mut digits: Vec<u64>) -> Vec<u64> {
    while digits.last() == Some(&0) {
        digits.pop();
    }
    digits
}

/// The order of two magnitudes, neither with a zero on top.
fn mag_cmp(a: &[u64], b: &[u64]) -> Ordering {
    a.len()
        .cmp(&b.len())
        .then_with(|| a.iter().rev().cmp(b.iter().rev()))
}

/// The sum of two magnitudes: a carry of 0 or 1 a limb.
fn mag_add(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (long, short) = if a.len() >= b.len() { (a, b) } else { (b, a) };
    let mut out = Vec::with_capacity(long.len() + 1);
    let mut carry = false;
    for (i, &x) in long.iter().enumerate() {
        let (s, first) = x.overflowing_add(short.get(i).copied().unwrap_or(0));
        let (s, second) = s.overflowing_add(u64::from(carry));
        out.push(s);
        carry = first || second;
    }
    if carry {
        out.push(1);
    }
    out
}

/// `a − b` for magnitudes with `a ≥ b`: a borrow of 0 or 1 a limb.
fn mag_sub(a: &[u64], b: &[u64]) -> Vec<u64> {
    let mut out = Vec::with_capacity(a.len());
    let mut borrow = false;
    for (i, &x) in a.iter().enumerate() {
        let (d, first) = x.overflowing_sub(b.get(i).copied().unwrap_or(0));
        let (d, second) = d.overflowing_sub(u64::from(borrow));
        out.push(d);
        borrow = first || second;
    }
    trim(out)
}

/// The schoolbook product of two magnitudes, one `u128` product a pair of limbs.
fn mag_mul(a: &[u64], b: &[u64]) -> Vec<u64> {
    if a.is_empty() || b.is_empty() {
        return Vec::new();
    }
    let mut out = vec![0u64; a.len() + b.len()];
    for (i, &x) in a.iter().enumerate() {
        let mut carry = 0u128;
        for (j, &y) in b.iter().enumerate() {
            // (2^64 − 1)² + 2(2^64 − 1) = 2^128 − 1: it never passes a u128.
            let t = u128::from(x) * u128::from(y) + u128::from(out[i + j]) + carry;
            out[i + j] = t as u64;
            carry = t >> 64;
        }
        out[i + b.len()] = carry as u64;
    }
    trim(out)
}

/// The sum of two signed magnitudes.
fn signed_add(a_negative: bool, a: &[u64], b_negative: bool, b: &[u64]) -> (bool, Vec<u64>) {
    if a_negative == b_negative {
        (a_negative, mag_add(a, b))
    } else if mag_cmp(a, b) == Ordering::Less {
        (b_negative, mag_sub(b, a))
    } else {
        (a_negative, mag_sub(a, b))
    }
}

/// Division of a digit list by one digit of the same base: the quotient and the remainder.
fn short_division(digits: &[u64], divisor: u64, bits: u32) -> (Vec<u64>, u64) {
    let mut quotient = vec![0u64; digits.len()];
    let mut rest = 0u128;
    for (q, &d) in quotient.iter_mut().zip(digits).rev() {
        // rest < divisor < 2^bits, so rest·2^bits + d < 2^(2·bits) ≤ 2^128.
        let t = (rest << bits) | u128::from(d);
        *q = (t / u128::from(divisor)) as u64;
        rest = t % u128::from(divisor);
    }
    (trim(quotient), rest as u64)
}

/// Long division in base `2^bits`, for digits below the base and a divisor that is not zero.
fn long_division(dividend: &[u64], divisor: &[u64], bits: u32) -> DigitDivision {
    let held = |d: &[u64]| d.iter().rposition(|&x| x != 0).map_or(0, |i| i + 1);
    // K0: the zeros on top are dropped.
    let (u, v) = (&dividend[..held(dividend)], &divisor[..held(divisor)]);
    let n = v.len();
    let mut out = DigitDivision {
        quotient: Vec::new(),
        remainder: Vec::new(),
        corrections: 0,
        add_backs: 0,
    };
    let Some(&top) = v.last() else {
        return out;
    };
    if u.len() < n {
        out.remainder = u.to_vec();
        return out;
    }
    if n == 1 {
        let (quotient, rest) = short_division(u, top, bits);
        out.quotient = quotient;
        out.remainder = trim(vec![rest]);
        return out;
    }
    let base = 1u128 << bits;
    let mask = base - 1;
    let m = u.len() - n;
    // K1: scale by f = ⌊b / (v[n−1] + 1)⌋, so that the divisor's top digit is at least ⌊b/2⌋ and
    // f·V still has n digits. The dividend takes one digit more, even where f is 1.
    let f = base / (u128::from(top) + 1);
    let scaled = |digits: &[u64], extra: bool| {
        let mut out = Vec::with_capacity(digits.len() + 1);
        let mut carry = 0u128;
        for &d in digits {
            let t = u128::from(d) * f + carry;
            out.push((t & mask) as u64);
            carry = t >> bits;
        }
        if extra {
            out.push(carry as u64);
        }
        out
    };
    let (mut un, vn) = (scaled(u, true), scaled(v, false));
    let (v1, v2) = (u128::from(vn[n - 1]), u128::from(vn[n - 2]));
    let mut quotient = vec![0u64; m + 1];
    for j in (0..=m).rev() {
        // K2: the estimate from the window's top two digits and the divisor's top digit.
        let t = (u128::from(un[j + n]) << bits) | u128::from(un[j + n - 1]);
        let (mut qhat, mut rhat) = (t / v1, t % v1);
        // K3: the estimate lowered while it is not a digit, or while its product with the divisor's
        // top two digits passes the window's top three. The product is formed only where the
        // estimate is below the base, and r̂·b only where r̂ is, so neither passes a u128.
        while qhat >= base || qhat * v2 > ((rhat << bits) | u128::from(un[j + n - 2])) {
            qhat -= 1;
            rhat += v1;
            out.corrections += 1;
            if rhat >= base {
                break;
            }
        }
        // K4: q̂·V taken from the window, digit by digit with carry and borrow.
        let (mut carry, mut borrow) = (0u128, 0u128);
        for i in 0..n {
            let product = qhat * u128::from(vn[i]) + carry;
            carry = product >> bits;
            let take = (product & mask) + borrow;
            let have = u128::from(un[j + i]);
            borrow = u128::from(have < take);
            un[j + i] = (have + borrow * base - take) as u64;
        }
        let (take, have) = (carry + borrow, u128::from(un[j + n]));
        let mut negative = have < take;
        un[j + n] = (have + u128::from(negative) * base - take) as u64;
        // K5: the divisor added back while the window is negative; the carry out of its top digit
        // ends it and is dropped.
        while negative {
            let mut carry = 0u128;
            for i in 0..n {
                let sum = u128::from(un[j + i]) + u128::from(vn[i]) + carry;
                un[j + i] = (sum & mask) as u64;
                carry = sum >> bits;
            }
            let sum = u128::from(un[j + n]) + carry;
            un[j + n] = (sum & mask) as u64;
            negative = sum >> bits == 0;
            qhat -= 1;
            out.add_backs += 1;
        }
        // K6: the quotient's digit.
        quotient[j] = qhat as u64;
    }
    out.quotient = trim(quotient);
    // The remainder is the low n digits, unscaled: an exact short division by f.
    out.remainder = short_division(&un[..n], f as u64, bits).0;
    out
}

/// Euclid's steps on two magnitudes: gcd(a, b) = gcd(b, a mod b), and gcd(a, 0) = a.
fn mag_gcd(a: &[u64], b: &[u64]) -> Vec<u64> {
    let (mut x, mut y) = (a.to_vec(), b.to_vec());
    while !y.is_empty() {
        let rest = long_division(&x, &y, 64).remainder;
        x = std::mem::replace(&mut y, rest);
    }
    x
}

/// The magnitude a run of decimal digits names, read 19 digits at a time, or `None` once it holds
/// more than `cap` limbs.
fn decimal(digits: &str, cap: usize) -> Option<Vec<u64>> {
    let mut out: Vec<u64> = Vec::new();
    for chunk in digits.as_bytes().chunks(19) {
        let (mut value, mut scale) = (0u64, 1u64);
        for b in chunk {
            value = value * 10 + u64::from(b - b'0');
            scale *= 10;
        }
        let mut carry = u128::from(value);
        for limb in &mut out {
            let t = u128::from(*limb) * u128::from(scale) + carry;
            *limb = t as u64;
            carry = t >> 64;
        }
        if carry != 0 {
            out.push(carry as u64);
        }
        if out.len() > cap {
            return None;
        }
    }
    Some(out)
}

/// Whether a text is one decimal digit or more.
fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit())
}

/// A header line, padded with spaces so that it and its line feed fill a multiple of 8 bytes.
fn head(mut line: String) -> String {
    while !(line.len() + 1).is_multiple_of(8) {
        line.push(' ');
    }
    line.push('\n');
    line
}

/// The header line of canonical bytes that begin with `name`, and the limb counts it states;
/// `None` where there is no such line within 32 bytes, where it does not state `parts` counts, or
/// where a count passes [`MAX_LIMBS`]. Nothing is allocated for the limbs here.
fn unhead<'a>(bytes: &'a [u8], name: &str, parts: usize) -> Option<(&'a str, Vec<usize>)> {
    let end = bytes.iter().take(32).position(|&b| b == b'\n')?;
    let line = std::str::from_utf8(&bytes[..=end]).ok()?;
    let mut words = line.strip_prefix(name)?.trim_end().split(' ');
    words.next()?;
    let counts = words
        .map(|word| {
            word.parse::<usize>()
                .ok()
                .filter(|&n| n <= MAX_LIMBS as usize)
        })
        .collect::<Option<Vec<usize>>>()?;
    (counts.len() == parts).then_some((line, counts))
}

/// The limbs of a body of whole limbs, each little-endian.
fn limbs_of(body: &[u8]) -> Vec<u64> {
    body.as_chunks::<8>()
        .0
        .iter()
        .map(|&c| u64::from_le_bytes(c))
        .collect()
}

/// The budget, where it is 1 to [`MAX_LIMBS`].
fn budget_checked(budget: u32) -> Result<u32, Error> {
    if (1..=MAX_LIMBS).contains(&budget) {
        Ok(budget)
    } else {
        Err(Error::OutsideDomain {
            operation: "wide budget",
            reason: format!("a budget is 1 to {MAX_LIMBS} limbs, and {budget} was given"),
        })
    }
}

/// A whole number of any size, under a budget of 64-bit limbs.
///
/// It is a sign and a magnitude in limbs, with the number of limbs it may hold: `1 ..=`
/// [`MAX_LIMBS`]. A result's budget is the smaller of its operands', and a result that needs more
/// limbs than that is refused with [`Error::BudgetSpent`], the budget in limbs. Equality, order
/// and hashing go by the number alone; the budget is not part of the value, nor of its bytes.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::WideInteger;
/// use fastwsp::Error;
///
/// let two_64 = WideInteger::parse("18446744073709551616", 3)?;
/// let square = two_64.checked_mul(&two_64)?;
/// assert_eq!(square.to_string(), "340282366920938463463374607431768211456");
/// assert_eq!((square.limbs(), square.bits(), square.budget()), (3, 129, 3));
/// // The same product under a budget of two limbs is refused, never cut short.
/// let narrow = two_64.with_budget(2)?;
/// assert_eq!(narrow.checked_mul(&narrow), Err(Error::BudgetSpent { budget: 2 }));
/// // Division is Euclidean: the remainder is never negative.
/// let d = WideInteger::new(-7, 64)?.div_rem(&WideInteger::new(2, 64)?)?;
/// assert_eq!((d.quotient.to_i128()?, d.remainder.to_i128()?), (-4, 1));
/// assert_eq!(WideInteger::read(&square.bytes(), 3)?, square);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct WideInteger {
    negative: bool,
    limbs: Vec<u64>,
    budget: u32,
}

impl WideInteger {
    /// The value of a magnitude with no zero on top, or `BudgetSpent` where it passes the budget.
    fn from_parts(negative: bool, limbs: Vec<u64>, budget: u32) -> Result<Self, Error> {
        if limbs.len() > budget as usize {
            return Err(Error::BudgetSpent { budget });
        }
        Ok(Self {
            negative: negative && !limbs.is_empty(),
            limbs,
            budget,
        })
    }

    /// A number below 2^64 at a budget already checked.
    fn small(value: u64, budget: u32) -> Self {
        Self {
            negative: false,
            limbs: trim(vec![value]),
            budget,
        }
    }

    /// The whole number `value` under `budget` limbs. Refused: a budget outside `1 ..=`
    /// [`MAX_LIMBS`] with `OutsideDomain`, and a value that needs more limbs than the budget with
    /// `BudgetSpent`.
    pub fn new(value: i128, budget: u32) -> Result<Self, Error> {
        let budget = budget_checked(budget)?;
        let magnitude = value.unsigned_abs();
        let limbs = trim(vec![magnitude as u64, (magnitude >> 64) as u64]);
        Self::from_parts(value < 0, limbs, budget)
    }

    /// Reads decimal text, `-?\d+`. Leading zeros and `-0` are read. Text outside the grammar is a
    /// `GrammarError`, and a number that needs more limbs than the budget is `BudgetSpent`.
    pub fn parse(text: &str, budget: u32) -> Result<Self, Error> {
        let budget = budget_checked(budget)?;
        let body = text.strip_prefix('-').unwrap_or(text);
        if !is_digits(body) {
            return Err(Error::GrammarError {
                errors: vec![(1, format!("{text:?} is not a whole number"))],
            });
        }
        let limbs = decimal(body, budget as usize).ok_or(Error::BudgetSpent { budget })?;
        Self::from_parts(body.len() < text.len(), limbs, budget)
    }

    /// The value whose canonical bytes these are, under `budget` limbs. Bytes that are not exactly
    /// as [`WideInteger::bytes`] writes them are refused with `OutsideDomain`, and a value of more
    /// limbs than the budget with `BudgetSpent`. The tests run in one order and the first refusal
    /// is returned: the budget; the line, with a count above [`MAX_LIMBS`]; the length, before
    /// anything is allocated; the canonical form; and last the count against the budget.
    pub fn read(bytes: &[u8], budget: u32) -> Result<Self, Error> {
        let budget = budget_checked(budget)?;
        let refuse = |reason: &str| Error::OutsideDomain {
            operation: "reading a wide integer",
            reason: reason.into(),
        };
        let (line, counts) = unhead(bytes, "wide integer ", 1).ok_or_else(|| {
            refuse("the bytes do not begin with a line `wide integer <sign> <limbs>` within the ceiling")
        })?;
        let body = &bytes[line.len()..];
        if body.len() != 8 * counts[0] {
            return Err(refuse("the length is not the line's and 8 bytes a limb"));
        }
        let limbs = limbs_of(body);
        let negative = line.as_bytes().get(13) == Some(&b'-');
        if limbs.last() == Some(&0) {
            return Err(refuse("the top limb is zero"));
        }
        let value = Self {
            negative: negative && !limbs.is_empty(),
            limbs,
            budget,
        };
        if value.head() != line {
            return Err(refuse(
                "the header is not the one these limbs are written with",
            ));
        }
        if value.limbs.len() > budget as usize {
            return Err(Error::BudgetSpent { budget });
        }
        Ok(value)
    }

    /// The header line: `wide integer <sign> <limbs>`, the sign `-`, `0` or `+`.
    fn head(&self) -> String {
        let sign = match self.signum() {
            -1 => '-',
            0 => '0',
            _ => '+',
        };
        head(format!("wide integer {sign} {}", self.limbs.len()))
    }

    /// The canonical bytes: the line `wide integer <sign> <limbs>`, padded with spaces so that it
    /// and its line feed fill 24 bytes, then the limbs of the magnitude, least significant first,
    /// each little-endian. The budget is not in the bytes.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = self.head().into_bytes();
        out.reserve(8 * self.limbs.len());
        for limb in &self.limbs {
            out.extend_from_slice(&limb.to_le_bytes());
        }
        out
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.head().as_bytes());
        for limb in &self.limbs {
            hasher.update(&limb.to_le_bytes());
        }
        hex(&hasher.finish())
    }

    /// The number of limbs this value may hold.
    pub fn budget(&self) -> u32 {
        self.budget
    }

    /// The same number under another budget, or `BudgetSpent` where it holds more limbs than that.
    pub fn with_budget(&self, budget: u32) -> Result<Self, Error> {
        Self::from_parts(self.negative, self.limbs.clone(), budget_checked(budget)?)
    }

    /// The limbs held: 0 for zero.
    pub fn limbs(&self) -> u32 {
        self.limbs.len() as u32
    }

    /// The bit length of the magnitude: 0 for zero.
    pub fn bits(&self) -> u64 {
        self.limbs.last().map_or(0, |top| {
            64 * self.limbs.len() as u64 - u64::from(top.leading_zeros())
        })
    }

    /// −1, 0 or 1.
    pub fn signum(&self) -> i32 {
        match (self.limbs.is_empty(), self.negative) {
            (true, _) => 0,
            (false, true) => -1,
            (false, false) => 1,
        }
    }

    /// The number as an `i128`, or `Overflow` where it does not fit one.
    pub fn to_i128(&self) -> Result<i128, Error> {
        let narrow = Error::Overflow {
            operation: "narrowing a wide integer",
        };
        if self.limbs.len() > 2 {
            return Err(narrow);
        }
        let limb = |i: usize| u128::from(self.limbs.get(i).copied().unwrap_or(0));
        let magnitude = limb(0) | (limb(1) << 64);
        if self.negative {
            0i128.checked_sub_unsigned(magnitude)
        } else {
            i128::try_from(magnitude).ok()
        }
        .ok_or(narrow)
    }

    /// The number with its sign turned; zero stays zero.
    pub fn negated(&self) -> Self {
        Self {
            negative: !self.negative && !self.limbs.is_empty(),
            limbs: self.limbs.clone(),
            budget: self.budget,
        }
    }

    /// `self + o`, or `BudgetSpent` where the sum needs more limbs than the smaller budget.
    pub fn checked_add(&self, o: &Self) -> Result<Self, Error> {
        let (negative, limbs) = signed_add(self.negative, &self.limbs, o.negative, &o.limbs);
        Self::from_parts(negative, limbs, self.budget.min(o.budget))
    }

    /// `self − o`, or `BudgetSpent` where the difference needs more limbs than the smaller budget.
    pub fn checked_sub(&self, o: &Self) -> Result<Self, Error> {
        let (negative, limbs) = signed_add(self.negative, &self.limbs, !o.negative, &o.limbs);
        Self::from_parts(negative, limbs, self.budget.min(o.budget))
    }

    /// `self × o`, or `BudgetSpent` where the product needs more limbs than the smaller budget. A
    /// product that cannot fit is refused from the limb counts, before anything is allocated.
    pub fn checked_mul(&self, o: &Self) -> Result<Self, Error> {
        let budget = self.budget.min(o.budget);
        let (a, b) = (self.limbs.len(), o.limbs.len());
        if a > 0 && b > 0 && a + b - 1 > budget as usize {
            return Err(Error::BudgetSpent { budget });
        }
        Self::from_parts(
            self.negative != o.negative,
            mag_mul(&self.limbs, &o.limbs),
            budget,
        )
    }

    /// Euclidean division: the one pair with `self = quotient × divisor + remainder` and
    /// `0 ≤ remainder < |divisor|`. A divisor of zero is `OutsideDomain`; a quotient or a remainder
    /// of more limbs than the smaller budget is `BudgetSpent`.
    pub fn div_rem(&self, divisor: &Self) -> Result<Division, Error> {
        if divisor.limbs.is_empty() {
            return Err(Error::OutsideDomain {
                operation: "wide division",
                reason: "division by zero".into(),
            });
        }
        let budget = self.budget.min(divisor.budget);
        let DigitDivision {
            mut quotient,
            mut remainder,
            ..
        } = long_division(&self.limbs, &divisor.limbs, 64);
        // Below zero with a remainder left: one more divisor is taken, so the remainder turns
        // positive. |n| = q·|d| + r becomes n = −(q + 1)·|d| + (|d| − r).
        if self.negative && !remainder.is_empty() {
            quotient = mag_add(&quotient, &[1]);
            remainder = mag_sub(&divisor.limbs, &remainder);
        }
        Ok(Division {
            quotient: Self::from_parts(self.negative != divisor.negative, quotient, budget)?,
            remainder: Self::from_parts(false, remainder, budget)?,
        })
    }

    /// The greatest common divisor, never negative: `gcd(a, 0)` is `|a|`, and `gcd(0, 0)` is 0 by
    /// declaration. `BudgetSpent` where it holds more limbs than the smaller budget.
    pub fn gcd(&self, o: &Self) -> Result<Self, Error> {
        Self::from_parts(
            false,
            mag_gcd(&self.limbs, &o.limbs),
            self.budget.min(o.budget),
        )
    }
}

impl PartialEq for WideInteger {
    fn eq(&self, o: &Self) -> bool {
        self.negative == o.negative && self.limbs == o.limbs
    }
}

impl Eq for WideInteger {}

impl Ord for WideInteger {
    fn cmp(&self, o: &Self) -> Ordering {
        match (self.negative, o.negative) {
            (false, true) => Ordering::Greater,
            (true, false) => Ordering::Less,
            (false, false) => mag_cmp(&self.limbs, &o.limbs),
            (true, true) => mag_cmp(&o.limbs, &self.limbs),
        }
    }
}

impl PartialOrd for WideInteger {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Hash for WideInteger {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.negative.hash(state);
        self.limbs.hash(state);
    }
}

impl fmt::Display for WideInteger {
    /// Decimal, with no leading zero and no `-0`: the magnitude divided by 10^19 at a time.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // One piece takes more than 63 bits, so the pieces are at most a 64th more than the limbs.
        let mut rest = self.limbs.clone();
        let mut pieces = Vec::with_capacity(rest.len() + rest.len() / 64 + 1);
        while !rest.is_empty() {
            // The magnitude is divided where it stands: no second copy is held.
            let mut piece = 0u128;
            for limb in rest.iter_mut().rev() {
                let t = (piece << 64) | u128::from(*limb);
                *limb = (t / u128::from(TEN_19)) as u64;
                piece = t % u128::from(TEN_19);
            }
            pieces.push(piece as u64);
            while rest.last() == Some(&0) {
                rest.pop();
            }
        }
        if self.negative {
            f.write_str("-")?;
        }
        write!(f, "{}", pieces.last().copied().unwrap_or(0))?;
        pieces
            .iter()
            .rev()
            .skip(1)
            .try_for_each(|piece| write!(f, "{piece:019}"))
    }
}

/// A quotient and a remainder: what [`WideInteger::div_rem`] returns and [`check_division`] checks,
/// and what [`WideInteger::div_rem_rounded`] returns and [`check_division_rounded`] checks.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_division, Division, WideInteger};
///
/// let (n, d) = (WideInteger::new(7, 64)?, WideInteger::new(-2, 64)?);
/// let claimed = Division::new(WideInteger::new(-3, 64)?, WideInteger::new(1, 64)?);
/// assert_eq!(n.div_rem(&d)?, claimed);
/// assert!(check_division(&n, &d, &claimed)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Division {
    /// The quotient.
    pub quotient: WideInteger,
    /// The remainder, below the divisor's magnitude: never negative from `div_rem`, and from
    /// `div_rem_rounded` on the side its rounding gives.
    pub remainder: WideInteger,
}

impl Division {
    /// A claimed quotient and remainder, as given: [`check_division`] says whether it is right.
    pub fn new(quotient: WideInteger, remainder: WideInteger) -> Self {
        Self {
            quotient,
            remainder,
        }
    }
}

/// Whether `claimed` is the Euclidean division of `dividend` by `divisor`: its remainder is not
/// negative and lies below `|divisor|`, and `quotient × divisor + remainder` is the dividend.
///
/// It multiplies and adds; it never divides. The sign and the range are tested before the
/// arithmetic, so no operand's own budget decides the answer, and the product and the sum are
/// formed with no budget, at most `2·MAX_LIMBS + 1` limbs, so that it never refuses an answer
/// [`WideInteger::div_rem`] gives. A divisor of zero is `OutsideDomain`; it refuses nothing else.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_division, Division, WideInteger};
///
/// let w = |n: i128| WideInteger::new(n, 64);
/// assert!(check_division(&w(-7)?, &w(2)?, &Division::new(w(-4)?, w(1)?))?);
/// // −7 = −3·2 − 1 holds as arithmetic, and is refused: a remainder is never negative.
/// assert!(!check_division(&w(-7)?, &w(2)?, &Division::new(w(-3)?, w(-1)?))?);
/// assert!(check_division(&w(1)?, &w(0)?, &Division::new(w(0)?, w(1)?)).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_division(
    dividend: &WideInteger,
    divisor: &WideInteger,
    claimed: &Division,
) -> Result<bool, Error> {
    if divisor.signum() == 0 {
        return Err(Error::OutsideDomain {
            operation: "wide division",
            reason: "division by zero".into(),
        });
    }
    let (q, r) = (&claimed.quotient, &claimed.remainder);
    // 0 ≤ r < |d|, by the magnitudes, before any product.
    if r.signum() < 0 || mag_cmp(&r.limbs, &divisor.limbs) != Ordering::Less {
        return Ok(false);
    }
    // dividend = q·d + r, with no budget on the product or the sum.
    let product = mag_mul(&q.limbs, &divisor.limbs);
    let (negative, sum) = signed_add(q.negative != divisor.negative, &product, false, &r.limbs);
    Ok(signed_order((negative, &sum), (dividend.negative, &dividend.limbs)) == Ordering::Equal)
}

/// The quotient and remainder of two digit lists, with the count of the two rare steps.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::divide_digits;
///
/// // 2051 by 513 in base 16, digits least significant first: 3, remainder 512.
/// let d = divide_digits(&[3, 0, 8], &[1, 0, 2], 4)?;
/// assert_eq!((d.quotient, d.remainder), (vec![3], vec![0, 0, 2]));
/// assert_eq!((d.corrections, d.add_backs), (0, 1));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct DigitDivision {
    /// The digits of the quotient, least significant first, with no zero on top: empty for zero.
    pub quotient: Vec<u64>,
    /// The digits of the remainder, in the same form.
    pub remainder: Vec<u64>,
    /// How many times an estimated digit was lowered before the subtraction.
    pub corrections: u32,
    /// How many times the divisor was added back after a subtraction went below zero.
    pub add_backs: u32,
}

impl DigitDivision {
    /// A digit division of the four parts given: it places them and checks nothing.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::wide::{divide_digits, DigitDivision};
    ///
    /// let d = divide_digits(&[3, 0, 8], &[1, 0, 2], 4)?;
    /// assert_eq!(d, DigitDivision::new(vec![3], vec![0, 0, 2], 0, 1));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(quotient: Vec<u64>, remainder: Vec<u64>, corrections: u32, add_backs: u32) -> Self {
        Self {
            quotient,
            remainder,
            corrections,
            add_backs,
        }
    }
}

/// Long division of two digit lists in base `2^bits`, digits least significant first: the digits
/// of `⌊U/V⌋` and of `U mod V`.
///
/// The steps are fixed, so the two counts are part of the value. Zeros on top are dropped; a
/// dividend shorter than the divisor is its own remainder; a divisor of one digit is divided a
/// digit at a time. Otherwise both are scaled by `f = ⌊b / (v + 1)⌋`, `v` the divisor's top digit,
/// and each digit of the quotient is estimated from the top two digits of what is left and the
/// divisor's top digit, lowered while its product with the divisor's top two digits passes the top
/// three (a correction), the product subtracted, and the divisor added back while the difference
/// is negative (an add-back). The digit size is the one parameter, so the code that runs at 64
/// bits is the code tested on every case of a small base.
///
/// Refused with `OutsideDomain`: `bits` of 0 or above 64, a digit not below `2^bits`, a divisor
/// that is zero or empty. A list longer than [`MAX_DIGITS`] is `BudgetSpent`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::divide_digits;
///
/// // 4096 by 257 in base 16: 15, remainder 241, after one correction and one add-back.
/// let d = divide_digits(&[0, 0, 0, 1], &[1, 0, 1], 4)?;
/// assert_eq!((d.quotient, d.remainder), (vec![15], vec![1, 15]));
/// assert_eq!((d.corrections, d.add_backs), (1, 1));
/// // The same step on 64-bit digits.
/// let d = divide_digits(&[3, 0, 1 << 63], &[1, 0, 1 << 61], 64)?;
/// assert_eq!((d.quotient, d.remainder, d.add_backs), (vec![3], vec![0, 0, 1 << 61], 1));
/// assert!(divide_digits(&[4], &[1], 2).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn divide_digits(dividend: &[u64], divisor: &[u64], bits: u32) -> Result<DigitDivision, Error> {
    let refuse = |reason: String| Error::OutsideDomain {
        operation: "digit division",
        reason,
    };
    if !(1..=64).contains(&bits) {
        return Err(refuse(format!(
            "a digit holds 1 to 64 bits, and {bits} were given"
        )));
    }
    if dividend.len() > MAX_DIGITS || divisor.len() > MAX_DIGITS {
        return Err(Error::BudgetSpent {
            budget: MAX_DIGITS as u32,
        });
    }
    if let Some(digit) = dividend
        .iter()
        .chain(divisor)
        .find(|&&d| bits < 64 && d >> bits != 0)
    {
        return Err(refuse(format!("the digit {digit} is not below 2^{bits}")));
    }
    if divisor.iter().all(|&d| d == 0) {
        return Err(refuse("the divisor is zero".into()));
    }
    Ok(long_division(dividend, divisor, bits))
}

/// A fraction of two wide whole numbers, in lowest terms, with a positive denominator.
///
/// Both parts stand at one budget, and the budget holds for the numerator and for the denominator
/// of each reduced result: a result either part of which needs more limbs is refused with
/// [`Error::BudgetSpent`]. Each result is formed by cross-multiplication and divided once by the
/// greatest common divisor of its two parts. Equality, order and hashing go by the number alone.
/// It is a [`Scalar`]: `zero` and `one` stand at [`MAX_LIMBS`], so in code generic over the trait
/// the caller's own values set the budget.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::wide::{WideInteger, WideRational};
/// use fastwsp::Error;
///
/// let a = WideRational::new(&WideInteger::new(6, 64)?, &WideInteger::new(-4, 64)?)?;
/// assert_eq!(a.to_string(), "-3/2");
/// assert_eq!(a, WideRational::parse("-1.5", 64)?);
/// // (7/8)^48 passes what a Rational holds, and stays exact here.
/// let step = WideRational::parse("7/8", 64)?;
/// let mut power = WideRational::parse("1", 64)?;
/// for _ in 0..48 {
///     power = power.checked_mul(&step)?;
/// }
/// assert_eq!(power.denominator().bits(), 145);
/// assert!(matches!(power.to_rational(), Err(Error::Overflow { .. })));
/// assert_eq!(a.to_rational()?, Rational::new(-3, 2)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug)]
pub struct WideRational {
    numerator: WideInteger,
    denominator: WideInteger,
}

/// The fraction of a signed numerator and a denominator that is not zero, in lowest terms, or
/// `BudgetSpent` where a reduced part needs more limbs than the budget.
fn lowest(
    negative: bool,
    numerator: Vec<u64>,
    denominator: Vec<u64>,
    budget: u32,
) -> Result<WideRational, Error> {
    let common = mag_gcd(&numerator, &denominator);
    let (numerator, denominator) = if common == [1] {
        (numerator, denominator)
    } else {
        (
            long_division(&numerator, &common, 64).quotient,
            long_division(&denominator, &common, 64).quotient,
        )
    };
    Ok(WideRational {
        numerator: WideInteger::from_parts(negative, numerator, budget)?,
        denominator: WideInteger::from_parts(false, denominator, budget)?,
    })
}

/// The refusal of a zero denominator.
fn zero_denominator() -> Error {
    Error::OutsideDomain {
        operation: "wide rational",
        reason: "a denominator of zero".into(),
    }
}

impl WideRational {
    /// `numerator / denominator` in lowest terms, at the smaller of the two budgets. A denominator
    /// of zero is `OutsideDomain`; a reduced part of more limbs than the budget is `BudgetSpent`.
    pub fn new(numerator: &WideInteger, denominator: &WideInteger) -> Result<Self, Error> {
        if denominator.limbs.is_empty() {
            return Err(zero_denominator());
        }
        lowest(
            numerator.negative != denominator.negative,
            numerator.limbs.clone(),
            denominator.limbs.clone(),
            numerator.budget.min(denominator.budget),
        )
    }

    /// The whole number `n` as a fraction, at its budget.
    pub fn integer(n: &WideInteger) -> Self {
        Self {
            numerator: n.clone(),
            denominator: WideInteger::small(1, n.budget),
        }
    }

    /// A [`Rational`] under `budget` limbs, or `BudgetSpent` where a part needs more.
    pub fn from_rational(r: &Rational, budget: u32) -> Result<Self, Error> {
        Ok(Self {
            numerator: WideInteger::new(r.numerator(), budget)?,
            denominator: WideInteger::new(r.denominator(), budget)?,
        })
    }

    /// The fraction as a [`Rational`], or `Overflow` where a part does not fit an `i128`.
    pub fn to_rational(&self) -> Result<Rational, Error> {
        let narrow = |part: &WideInteger| {
            part.to_i128().map_err(|_| Error::Overflow {
                operation: "narrowing a wide rational",
            })
        };
        Rational::new(narrow(&self.numerator)?, narrow(&self.denominator)?)
    }

    /// Reads the library's number grammar, `-?\d+(/\d+|\.\d+)?`: a decimal is the fraction it
    /// names. Text outside the grammar is a `GrammarError`, a denominator of zero `OutsideDomain`,
    /// and a reduced part of more limbs than the budget `BudgetSpent`.
    ///
    /// Each part is read whole before the fraction is reduced, so `6/4` is read at any budget that
    /// holds `3/2`. A part that as written holds more than twice [`MAX_LIMBS`] limbs, which takes
    /// more than 157,826 digits, is refused with `BudgetSpent { budget: 8192 }` before anything is
    /// reduced, whatever the fraction would reduce to. Zeros in front hold no limb.
    pub fn parse(text: &str, budget: u32) -> Result<Self, Error> {
        let budget = budget_checked(budget)?;
        let refuse = || Error::GrammarError {
            errors: vec![(1, format!("{text:?} is not a rational number"))],
        };
        let body = text.strip_prefix('-').unwrap_or(text);
        // The digits of the numerator and of the denominator, as written.
        let (numerator, denominator) = if let Some((p, q)) = body.split_once('/') {
            if !is_digits(p) || !is_digits(q) {
                return Err(refuse());
            }
            (Cow::Borrowed(p), Cow::Borrowed(q))
        } else if let Some((whole, places)) = body.split_once('.') {
            if !is_digits(whole) || !is_digits(places) {
                return Err(refuse());
            }
            // w.ddd is the whole number wddd over ten to the number of places.
            let scale = format!("1{}", "0".repeat(places.len()));
            (Cow::Owned(format!("{whole}{places}")), Cow::Owned(scale))
        } else {
            if !is_digits(body) {
                return Err(refuse());
            }
            (Cow::Borrowed(body), Cow::Borrowed("1"))
        };
        if denominator.bytes().all(|b| b == b'0') {
            return Err(zero_denominator());
        }
        // A part is read up to what a working product holds, and no further.
        let read = |digits: &str| {
            decimal(digits, WORKING_LIMBS as usize).ok_or(Error::BudgetSpent {
                budget: WORKING_LIMBS,
            })
        };
        lowest(
            body.len() < text.len(),
            read(&numerator)?,
            read(&denominator)?,
            budget,
        )
    }

    /// The value whose canonical bytes these are, under `budget` limbs. Bytes that are not exactly
    /// as [`WideRational::bytes`] writes them, or that hold a fraction not in lowest terms, are
    /// refused with `OutsideDomain`, and a part of more limbs than the budget with `BudgetSpent`,
    /// in the order of [`WideInteger::read`].
    pub fn read(bytes: &[u8], budget: u32) -> Result<Self, Error> {
        let budget = budget_checked(budget)?;
        let refuse = |reason: &str| Error::OutsideDomain {
            operation: "reading a wide rational",
            reason: reason.into(),
        };
        let (line, counts) = unhead(bytes, "wide rational ", 2).ok_or_else(|| {
            refuse(
                "the bytes do not begin with a line `wide rational <sign> <limbs> <limbs>` within the ceiling",
            )
        })?;
        let body = &bytes[line.len()..];
        if body.len() != 8 * (counts[0] + counts[1]) {
            return Err(refuse("the length is not the line's and 8 bytes a limb"));
        }
        let mut limbs = limbs_of(body);
        let denominator = limbs.split_off(counts[0]);
        let negative = line.as_bytes().get(14) == Some(&b'-');
        if limbs.last() == Some(&0) || denominator.last().copied().unwrap_or(0) == 0 {
            return Err(refuse("a top limb is zero, or the denominator is"));
        }
        let value = Self {
            numerator: WideInteger {
                negative: negative && !limbs.is_empty(),
                limbs,
                budget,
            },
            denominator: WideInteger {
                negative: false,
                limbs: denominator,
                budget,
            },
        };
        if value.head() != line {
            return Err(refuse(
                "the header is not the one these limbs are written with",
            ));
        }
        if mag_gcd(&value.numerator.limbs, &value.denominator.limbs) != [1] {
            return Err(refuse("the fraction is not in lowest terms"));
        }
        if value
            .numerator
            .limbs
            .len()
            .max(value.denominator.limbs.len())
            > budget as usize
        {
            return Err(Error::BudgetSpent { budget });
        }
        Ok(value)
    }

    /// The header line: `wide rational <sign> <limbs> <limbs>`.
    fn head(&self) -> String {
        let sign = match self.numerator.signum() {
            -1 => '-',
            0 => '0',
            _ => '+',
        };
        head(format!(
            "wide rational {sign} {} {}",
            self.numerator.limbs.len(),
            self.denominator.limbs.len()
        ))
    }

    /// The canonical bytes: the line `wide rational <sign> <n> <d>`, the numerator's sign and the
    /// two limb counts, padded with spaces so that it and its line feed fill a multiple of 8
    /// bytes; then the numerator's limbs and the denominator's, least significant first, each
    /// little-endian. The budget is not in the bytes.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = self.head().into_bytes();
        out.reserve(8 * (self.numerator.limbs.len() + self.denominator.limbs.len()));
        for limb in self.numerator.limbs.iter().chain(&self.denominator.limbs) {
            out.extend_from_slice(&limb.to_le_bytes());
        }
        out
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(self.head().as_bytes());
        for limb in self.numerator.limbs.iter().chain(&self.denominator.limbs) {
            hasher.update(&limb.to_le_bytes());
        }
        hex(&hasher.finish())
    }

    /// The numerator: it carries the sign.
    pub fn numerator(&self) -> &WideInteger {
        &self.numerator
    }

    /// The denominator: always positive.
    pub fn denominator(&self) -> &WideInteger {
        &self.denominator
    }

    /// The number of limbs each part may hold.
    pub fn budget(&self) -> u32 {
        self.numerator.budget
    }

    /// The same fraction under another budget, or `BudgetSpent` where a part holds more limbs.
    pub fn with_budget(&self, budget: u32) -> Result<Self, Error> {
        Ok(Self {
            numerator: self.numerator.with_budget(budget)?,
            denominator: self.denominator.with_budget(budget)?,
        })
    }

    /// The fraction with its sign turned.
    pub fn negated(&self) -> Self {
        Self {
            numerator: self.numerator.negated(),
            denominator: self.denominator.clone(),
        }
    }

    /// `(a·d ± c·b) / (b·d)` for `a/b` and `c/d`, in lowest terms.
    fn sum(&self, o: &Self, o_negative: bool) -> Result<Self, Error> {
        let (numerator_negative, numerator) = {
            let left = mag_mul(&self.numerator.limbs, &o.denominator.limbs);
            let right = mag_mul(&o.numerator.limbs, &self.denominator.limbs);
            signed_add(self.numerator.negative, &left, o_negative, &right)
        };
        let denominator = mag_mul(&self.denominator.limbs, &o.denominator.limbs);
        lowest(
            numerator_negative,
            numerator,
            denominator,
            self.budget().min(o.budget()),
        )
    }

    /// `self + o`, or `BudgetSpent` where a reduced part needs more limbs than the smaller budget.
    pub fn checked_add(&self, o: &Self) -> Result<Self, Error> {
        self.sum(o, o.numerator.negative)
    }

    /// `self − o`, or `BudgetSpent` where a reduced part needs more limbs than the smaller budget.
    pub fn checked_sub(&self, o: &Self) -> Result<Self, Error> {
        self.sum(o, !o.numerator.negative)
    }

    /// `self × o`, or `BudgetSpent` where a reduced part needs more limbs than the smaller budget.
    pub fn checked_mul(&self, o: &Self) -> Result<Self, Error> {
        lowest(
            self.numerator.negative != o.numerator.negative,
            mag_mul(&self.numerator.limbs, &o.numerator.limbs),
            mag_mul(&self.denominator.limbs, &o.denominator.limbs),
            self.budget().min(o.budget()),
        )
    }

    /// `self ÷ o`. Division by zero is `OutsideDomain`; a reduced part of more limbs than the
    /// smaller budget is `BudgetSpent`.
    pub fn checked_div(&self, o: &Self) -> Result<Self, Error> {
        if o.numerator.limbs.is_empty() {
            return Err(zero_denominator());
        }
        lowest(
            self.numerator.negative != o.numerator.negative,
            mag_mul(&self.numerator.limbs, &o.denominator.limbs),
            mag_mul(&self.denominator.limbs, &o.numerator.limbs),
            self.budget().min(o.budget()),
        )
    }
}

impl PartialEq for WideRational {
    fn eq(&self, o: &Self) -> bool {
        self.numerator == o.numerator && self.denominator == o.denominator
    }
}

impl Eq for WideRational {}

impl Ord for WideRational {
    /// By cross-multiplication: the denominators are positive.
    fn cmp(&self, o: &Self) -> Ordering {
        let signs = self.numerator.signum().cmp(&o.numerator.signum());
        if signs != Ordering::Equal {
            return signs;
        }
        let left = mag_mul(&self.numerator.limbs, &o.denominator.limbs);
        let right = mag_mul(&o.numerator.limbs, &self.denominator.limbs);
        if self.numerator.negative {
            mag_cmp(&right, &left)
        } else {
            mag_cmp(&left, &right)
        }
    }
}

impl PartialOrd for WideRational {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl Hash for WideRational {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.numerator.hash(state);
        self.denominator.hash(state);
    }
}

impl fmt::Display for WideRational {
    /// `p` where the denominator is 1, otherwise `p/q`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.denominator.limbs == [1] {
            write!(f, "{}", self.numerator)
        } else {
            write!(f, "{}/{}", self.numerator, self.denominator)
        }
    }
}

impl Scalar for WideRational {
    fn zero() -> Self {
        Self::integer(&WideInteger::small(0, MAX_LIMBS))
    }

    fn one() -> Self {
        Self::integer(&WideInteger::small(1, MAX_LIMBS))
    }

    fn add(&self, o: &Self) -> Result<Self, Error> {
        self.checked_add(o)
    }

    fn mul(&self, o: &Self) -> Result<Self, Error> {
        self.checked_mul(o)
    }

    /// The value where it is positive, otherwise zero at the value's budget.
    fn relu(&self) -> Self {
        if self.numerator.signum() > 0 {
            self.clone()
        } else {
            Self::integer(&WideInteger::small(0, self.budget()))
        }
    }

    /// tanh of a fraction is irrational except at 0, so it is refused.
    fn tanh(&self) -> Result<Self, Error> {
        Err(Error::InexactRefused { operation: "tanh" })
    }
}

/// Whether `claimed` is the fraction `numerator / denominator`: the denominator is not zero and
/// `numerator × claimed.denominator` equals `claimed.numerator × denominator`.
///
/// It multiplies; it never divides and never takes a greatest common divisor. It proves the value,
/// not the lowest terms: those are the type's own invariant. The products are formed with no
/// budget, at most `2·MAX_LIMBS` limbs, so that it never refuses the fraction [`WideRational::new`]
/// gives. A denominator of zero is `OutsideDomain`; it refuses nothing else.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_fraction, WideInteger, WideRational};
///
/// let w = |n: i128| WideInteger::new(n, 64);
/// let claimed = WideRational::parse("-3/2", 64)?;
/// assert!(check_fraction(&w(6)?, &w(-4)?, &claimed)?);
/// assert!(!check_fraction(&w(6)?, &w(4)?, &claimed)?);
/// assert!(check_fraction(&w(6)?, &w(0)?, &claimed).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_fraction(
    numerator: &WideInteger,
    denominator: &WideInteger,
    claimed: &WideRational,
) -> Result<bool, Error> {
    if denominator.signum() == 0 {
        return Err(zero_denominator());
    }
    // numerator·b = a·denominator for the claim a/b, b positive, with no budget on the products.
    let (a, b) = (claimed.numerator(), claimed.denominator());
    let left = mag_mul(&numerator.limbs, &b.limbs);
    let right = mag_mul(&a.limbs, &denominator.limbs);
    Ok(signed_order(
        (numerator.negative, &left),
        (a.negative != denominator.negative, &right),
    ) == Ordering::Equal)
}

/// A magnitude times `2^by`.
fn shifted_up(m: &[u64], by: u64) -> Vec<u64> {
    if m.is_empty() {
        return Vec::new();
    }
    let (words, bits) = ((by / 64) as usize, (by % 64) as u32);
    let mut out = vec![0u64; words];
    out.reserve(m.len() + 1);
    let mut carry = 0u64;
    for &limb in m {
        out.push(if bits == 0 {
            limb
        } else {
            (limb << bits) | carry
        });
        carry = if bits == 0 { 0 } else { limb >> (64 - bits) };
    }
    out.push(carry);
    trim(out)
}

/// A magnitude halved, rounded down.
fn halved(m: &[u64]) -> Vec<u64> {
    let mut out = Vec::with_capacity(m.len());
    for (i, &limb) in m.iter().enumerate() {
        let above = m.get(i + 1).copied().unwrap_or(0);
        out.push((limb >> 1) | (above << 63));
    }
    trim(out)
}

/// The floor of the square root of `n` by Newton's iteration on whole numbers, from `start`, which
/// must not be below the root: `s ← u; u ← ⌊(s + ⌊n / s⌋) / 2⌋` until `u ≥ s`, and the root is
/// `s`. Each `u` formed is shown to `seen`, the last one included.
fn newton_root(n: &[u64], start: Vec<u64>, seen: &mut dyn FnMut(&[u64])) -> Vec<u64> {
    let mut u = start;
    loop {
        let s = u;
        let quotient = long_division(n, &s, 64).quotient;
        u = halved(&mag_add(&s, &quotient));
        seen(&u);
        if mag_cmp(&u, &s) != Ordering::Less {
            return s;
        }
    }
}

/// The floor of a square root with its remainder: what [`WideInteger::sqrt_rem`] returns and
/// [`check_root`] checks.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_root, Root, WideInteger};
///
/// let n = WideInteger::new(123_456_789, 64)?;
/// let claimed = Root::new(WideInteger::new(11_111, 64)?, WideInteger::new(2_468, 64)?);
/// assert_eq!(n.sqrt_rem()?, claimed);
/// assert!(check_root(&n, &claimed)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Root {
    /// The root `s`: the largest whole number whose square is not above the number.
    pub root: WideInteger,
    /// The remainder `r = n − s²`: never negative, and at most `2s`.
    pub remainder: WideInteger,
}

impl Root {
    /// A claimed root and remainder, as given: [`check_root`] says whether it is right.
    pub fn new(root: WideInteger, remainder: WideInteger) -> Self {
        Self { root, remainder }
    }
}

/// The refusal of a square root of a number below zero.
fn negative_root() -> Error {
    Error::OutsideDomain {
        operation: "a wide square root",
        reason: "a whole square root is taken of a number that is not below zero".into(),
    }
}

impl WideInteger {
    /// The floor of the square root and the remainder: the one pair `(s, r)` with `s ≥ 0`,
    /// `s² + r = self` and `0 ≤ r ≤ 2s`, so that `s² ≤ self < (s + 1)²`, both at this number's
    /// budget, which they always fit. The root of 0 is 0. A number below zero is `OutsideDomain`.
    ///
    /// The root is found by Newton's iteration on whole numbers, `u ← ⌊(s + ⌊n / s⌋) / 2⌋`, from
    /// two to the power of half the bit length, rounded up, which is not below the root, until `u`
    /// stops falling; each pass is one long division.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::wide::WideInteger;
    ///
    /// let root = WideInteger::new(u64::MAX.into(), 64)?.sqrt_rem()?;
    /// assert_eq!((root.root.to_i128()?, root.remainder.to_i128()?), (4_294_967_295, 8_589_934_590));
    /// assert!(WideInteger::new(-1, 64)?.sqrt_rem().is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn sqrt_rem(&self) -> Result<Root, Error> {
        if self.negative {
            return Err(negative_root());
        }
        let budget = self.budget;
        if self.limbs.is_empty() {
            return Ok(Root::new(Self::small(0, budget), Self::small(0, budget)));
        }
        // n < 2^bits ≤ (2^⌈bits / 2⌉)², so the start is not below the root.
        let half = self.bits().div_ceil(2);
        let mut start = vec![0u64; (half / 64) as usize];
        start.push(1 << (half % 64));
        let root = newton_root(&self.limbs, start, &mut |_| {});
        let remainder = mag_sub(&self.limbs, &mag_mul(&root, &root));
        Ok(Root::new(
            Self::from_parts(false, root, budget)?,
            Self::from_parts(false, remainder, budget)?,
        ))
    }
}

/// Whether `claimed` is the floor of the square root of `n` with its remainder: the root and the
/// remainder are not negative, the root has at most half the bits of `n`, rounded up, the
/// remainder is at most twice the root, and `root² + remainder` is `n`.
///
/// It multiplies and adds; it never divides. The signs and the sizes are tested before any
/// product, on copies restated at [`MAX_LIMBS`], so every product it forms fits the ceiling and no
/// number is refused but one below zero, which is `OutsideDomain`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_root, Root, WideInteger};
///
/// let w = |n: i128| WideInteger::new(n, 64);
/// assert!(check_root(&w(17)?, &Root::new(w(4)?, w(1)?))?);
/// // 3² + 8 is 17, but the claim is false: a remainder above twice the root is not the floor's.
/// assert!(!check_root(&w(17)?, &Root::new(w(3)?, w(8)?))?);
/// assert!(check_root(&w(-1)?, &Root::new(w(0)?, w(0)?)).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_root(n: &WideInteger, claimed: &Root) -> Result<bool, Error> {
    if n.signum() < 0 {
        return Err(Error::OutsideDomain {
            operation: "a wide square root",
            reason: "a whole square root is checked of a number that is not below zero".into(),
        });
    }
    let (root, remainder) = (&claimed.root, &claimed.remainder);
    if root.signum() < 0 || remainder.signum() < 0 || root.bits() > n.bits().div_ceil(2) {
        return Ok(false);
    }
    let root = root.with_budget(MAX_LIMBS)?;
    if *remainder > root.checked_add(&root)? {
        return Ok(false);
    }
    let square = root.checked_mul(&root)?;
    Ok(square.checked_add(&remainder.with_budget(MAX_LIMBS)?)? == *n)
}

impl WideRational {
    /// The finite 64-bit float nearest to this fraction, and of two equally near the one whose
    /// last bit is 0, the subnormal floats included; the sign is the fraction's, so a negative
    /// fraction nearer zero than half the least subnormal gives `-0.0`, and 0 gives `+0.0`.
    ///
    /// A fraction whose nearest float, the exponent unbounded, would be `2^1024` or more is refused
    /// with `Overflow`: exactly those of magnitude `2^1024 − 2^970` or more. The float is found by
    /// one long division of whole numbers, scaled by a power of two so that the quotient holds 53
    /// bits, or fewer below the normal range, and rounded by the doubled remainder against the
    /// divisor; it is then written from its significand and exponent by its bits. No float
    /// arithmetic is used on the way.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::wide::WideRational;
    /// use fastwsp::Error;
    ///
    /// assert_eq!(WideRational::parse("1/10", 64)?.nearest_f64()?, 0.1);
    /// // 2^53 + 1 lies halfway between two floats: the even one is taken.
    /// let tie = WideRational::parse("9007199254740993", 64)?;
    /// assert_eq!(tie.nearest_f64()?.to_bits(), 0x4340_0000_0000_0000);
    /// let past = WideRational::parse(&"9".repeat(400), 64)?;
    /// assert_eq!(past.nearest_f64(), Err(Error::Overflow { operation: "the nearest float" }));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn nearest_f64(&self) -> Result<f64, Error> {
        let overflow = Error::Overflow {
            operation: "the nearest float",
        };
        let (a, q) = (&self.numerator.limbs, &self.denominator.limbs);
        if a.is_empty() {
            return Ok(f64::from_bits(0));
        }
        let sign = u64::from(self.numerator.negative) << 63;
        // With k the difference of the bit lengths, a/q lies above 2^(k − 1) and below 2^(k + 1).
        let k = self.numerator.bits() as i64 - self.denominator.bits() as i64;
        if k > 1024 {
            // a/q > 2^1024: past every float.
            return Err(overflow);
        }
        if k < -1076 {
            // a/q < 2^−1076, less than half the least subnormal: a zero of the fraction's sign.
            return Ok(f64::from_bits(sign));
        }
        // The exponent e with 2^52 ≤ a / (q·2^e) < 2^53, raised to −1074 where it is lower.
        let at_least = if k >= 0 {
            mag_cmp(a, &shifted_up(q, k as u64)) != Ordering::Less
        } else {
            mag_cmp(&shifted_up(a, k.unsigned_abs()), q) != Ordering::Less
        };
        let mut e = (k - if at_least { 52 } else { 53 }).max(-1074);
        if e > 971 {
            return Err(overflow);
        }
        let (dividend, divisor) = if e >= 0 {
            (Cow::Borrowed(a), Cow::Owned(shifted_up(q, e as u64)))
        } else {
            (
                Cow::Owned(shifted_up(a, e.unsigned_abs())),
                Cow::Borrowed(q),
            )
        };
        let DigitDivision {
            quotient,
            remainder,
            ..
        } = long_division(&dividend, &divisor, 64);
        let mut n = quotient.first().copied().unwrap_or(0);
        // Round to nearest: up where the doubled remainder passes the divisor, and at a tie where
        // the quantity is odd.
        match mag_cmp(&mag_add(&remainder, &remainder), &divisor) {
            Ordering::Greater => n += 1,
            Ordering::Equal if n % 2 == 1 => n += 1,
            _ => {}
        }
        if n == 1 << 53 {
            (n, e) = (1 << 52, e + 1);
        }
        if e > 971 {
            return Err(overflow);
        }
        // A normal float is (2^52 + m)·2^e with the biased exponent e + 1075; a subnormal one, or
        // zero, is m·2^−1074 with the biased exponent 0.
        let bits = if n >> 52 == 0 {
            n
        } else {
            (((e + 1075) as u64) << 52) | (n - (1 << 52))
        };
        Ok(f64::from_bits(sign | bits))
    }
}

/// Whether `claimed` is the float nearest to `value`, as [`WideRational::nearest_f64`] gives it.
///
/// `claimed` is read by its bits alone. It is false where `claimed` is not finite; for a value of
/// 0, true exactly when `claimed` is `+0.0`; false where the sign bit is not the value's sign.
/// Then, with `g` the magnitude of `claimed` and `g−`, `g+` the floats whose bits are one less and
/// one more (`g+` of the largest float is `2^1024`, and 0 has no `g−`), it is true exactly when
/// `|value|` lies between the midpoints `(g− + g) / 2` (0 for `g = 0`) and `(g + g+) / 2`, a value
/// on a midpoint only where the last bit of `claimed` is 0. Before that, a value above `2^1025`
/// is false, and one below `2^−1076` is true exactly when `g` is 0, each by the bit lengths of its
/// numerator and denominator alone.
///
/// It never refuses: each midpoint is a whole number over `2^1075`, its parts at most 34 limbs,
/// and it is compared with `|value|` by the order of fractions, which takes no budget.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_nearest, WideRational};
///
/// let third = WideRational::parse("1/3", 64)?;
/// let x = third.nearest_f64()?;
/// assert!(check_nearest(&third, x)?);
/// assert!(!check_nearest(&third, f64::from_bits(x.to_bits() + 1))?);
/// assert!(!check_nearest(&third, -x)? && !check_nearest(&third, f64::NAN)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_nearest(value: &WideRational, claimed: f64) -> Result<bool, Error> {
    let bits = claimed.to_bits();
    let (negative, g) = (bits >> 63 == 1, bits & !(1 << 63));
    if g >> 52 == 0x7ff {
        return Ok(false);
    }
    let sign = value.numerator().signum();
    if sign == 0 {
        return Ok(bits == 0);
    }
    if negative != (sign < 0) {
        return Ok(false);
    }
    let span = value.numerator().bits() as i64 - value.denominator().bits() as i64;
    if span >= 1026 {
        return Ok(false);
    }
    if span <= -1077 {
        return Ok(g == 0);
    }
    // 2^k by squaring, at the ceiling.
    let two_to = |mut k: u64| -> Result<WideInteger, Error> {
        let (mut out, mut base) = (
            WideInteger::new(1, MAX_LIMBS)?,
            WideInteger::new(2, MAX_LIMBS)?,
        );
        while k > 0 {
            if k % 2 == 1 {
                out = out.checked_mul(&base)?;
            }
            k /= 2;
            if k > 0 {
                base = base.checked_mul(&base)?;
            }
        }
        Ok(out)
    };
    // The float of bits b is N·2^e with e ≥ −1074; times 2^1074 it is the whole N·2^(e + 1074).
    let whole = |b: u64| -> Result<WideInteger, Error> {
        let (biased, low) = (b >> 52, b & ((1 << 52) - 1));
        let (n, scale) = if biased == 0 {
            (low, 0)
        } else {
            (low | (1 << 52), biased - 1)
        };
        WideInteger::new(n.into(), MAX_LIMBS)?.checked_mul(&two_to(scale)?)
    };
    // A midpoint of two neighbours: the sum of their wholes over 2^1075.
    let unit = two_to(1075)?;
    let midpoint = |b: u64| -> Result<WideRational, Error> {
        WideRational::new(&whole(b)?.checked_add(&whole(b + 1)?)?, &unit)
    };
    // |value| against a midpoint, with no copy of the value: for a negative value, |value| is above
    // m exactly when −m is above the value.
    let against = |m: WideRational| {
        if sign < 0 {
            m.negated().cmp(value)
        } else {
            value.cmp(&m)
        }
    };
    let even = g % 2 == 0;
    let above = g == 0
        || match against(midpoint(g - 1)?) {
            Ordering::Greater => true,
            Ordering::Equal => even,
            Ordering::Less => false,
        };
    let below = match against(midpoint(g)?) {
        Ordering::Less => true,
        Ordering::Equal => even,
        Ordering::Greater => false,
    };
    Ok(above && below)
}

/// A direction of rounding: to a 64-bit float, as [`WideRational::to_f64`] takes it and the
/// checkers [`check_f64`] and [`check_f64_exact`] hold it, the four rounding modes of IEEE 754 as
/// Brent and Zimmermann (2010, §3.1.9) state them; and to a whole number, a decimal place or a
/// quotient, as [`WideRational::whole`], [`WideRational::round_to`] and
/// [`WideInteger::div_rem_rounded`] take it and [`check_whole`], [`check_rounded`] and
/// [`check_division_rounded`] hold it, the floor, the ceiling, the truncation and the nearest
/// whole number with a tie to the even one, as Boute (1992, p. 131) states the four. Two more
/// reach both: away from zero, the mode Brent and Zimmermann name beside the four (p. 87), and
/// the nearest with a tie away from zero, the rounding Goldberg (1991) sets against a tie to the
/// even one. The default is `NearestEven`, the rounding of [`WideRational::nearest_f64`] and of
/// `Rational::round`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{Edge, Rounding, WideRational};
///
/// let third = WideRational::parse("-1/3", 64)?;
/// let bits = |r: Rounding| third.to_f64(r, Edge::Refuse).map(f64::to_bits);
/// assert_eq!(bits(Rounding::Floor)?, 0xbfd5_5555_5555_5556);
/// assert_eq!(bits(Rounding::Ceiling)?, 0xbfd5_5555_5555_5555);
/// assert_eq!(bits(Rounding::TowardsZero)?, bits(Rounding::Ceiling)?);
/// assert_eq!(bits(Rounding::AwayFromZero)?, bits(Rounding::Floor)?);
/// assert_eq!(bits(Rounding::NearestAway)?, bits(Rounding::NearestEven)?);
/// assert_eq!(Rounding::default(), Rounding::NearestEven);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Rounding {
    /// The nearest, and of two equally near the even one: the float whose last bit is 0, or the
    /// even whole number.
    #[default]
    NearestEven,
    /// The largest float, or whole number, at or below the value: towards −∞.
    Floor,
    /// The smallest float, or whole number, at or above the value: towards +∞.
    Ceiling,
    /// Towards zero: `Floor` for a value at or above zero, `Ceiling` for one below it.
    TowardsZero,
    /// Away from zero: `Ceiling` for a value above zero, `Floor` for one below it.
    AwayFromZero,
    /// The nearest, and of two equally near the one farther from zero.
    NearestAway,
}

impl crate::Choice for Rounding {
    const OPERATION: &'static str = "a rounding";
    const ALL: &'static [Self] = &[
        Self::NearestEven,
        Self::Floor,
        Self::Ceiling,
        Self::TowardsZero,
        Self::AwayFromZero,
        Self::NearestAway,
    ];
    const WORDS: &'static [&'static str] = &[
        "nearest_even",
        "floor",
        "ceiling",
        "towards_zero",
        "away_from_zero",
        "nearest_away",
    ];
}

/// What a rounding gives where its result, the exponent unbounded, passes the largest finite
/// float, `MAX = 2^1024 − 2^971`. The default is `Refuse`, as [`WideRational::nearest_f64`]
/// refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{Edge, Rounding, WideRational};
/// use fastwsp::Error;
///
/// let huge = WideRational::parse(&format!("{}", u128::MAX), 64)?.checked_mul(
///     &WideRational::parse(&"9".repeat(300), 64)?,
/// )?;
/// let overflow = Err(Error::Overflow { operation: "the nearest float" });
/// assert_eq!(huge.to_f64(Rounding::Floor, Edge::Refuse), overflow);
/// assert_eq!(huge.to_f64(Rounding::Floor, Edge::Extended)?, f64::MAX);
/// assert_eq!(huge.to_f64(Rounding::Ceiling, Edge::Extended)?, f64::INFINITY);
/// assert_eq!(huge.to_f64(Rounding::Ceiling, Edge::Largest)?, f64::MAX);
/// assert_eq!(Edge::default(), Edge::Refuse);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Edge {
    /// Refused with `Overflow`, operation "the nearest float".
    #[default]
    Refuse,
    /// The directions read on the floats with −∞ and +∞ added: `NearestEven`, `NearestAway` and
    /// `AwayFromZero` give the infinity of the value's sign, `Floor` the largest of them at or
    /// below the value, `Ceiling` the smallest at or above it, and `TowardsZero` the largest
    /// finite float of the value's sign.
    Extended,
    /// The largest finite float with the value's sign, in every direction: a saturation, which
    /// does not hold a value past it (for `Ceiling` of a positive value it lies below the value).
    Largest,
}

impl crate::Choice for Edge {
    const OPERATION: &'static str = "an edge";
    const ALL: &'static [Self] = &[Self::Refuse, Self::Extended, Self::Largest];
    const WORDS: &'static [&'static str] = &["refuse", "extended", "largest"];
}

/// The bits of the largest finite float, `2^1024 − 2^971`.
const LARGEST_BITS: u64 = 0x7fef_ffff_ffff_ffff;

/// The bits of +∞.
const INFINITE_BITS: u64 = 0x7ff0_0000_0000_0000;

/// What a direction asks of the magnitude once the sign is known (Brent and Zimmermann 2010,
/// p. 87): the nearest with a tie to the even one, the nearest with a tie away from zero, cut
/// towards zero, or lifted away from it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Nearest,
    NearestAway,
    Truncate,
    Lift,
}

/// The step of a direction for a value of this sign.
fn step_of(rounding: Rounding, negative: bool) -> Step {
    match (rounding, negative) {
        (Rounding::NearestEven, _) => Step::Nearest,
        (Rounding::NearestAway, _) => Step::NearestAway,
        (Rounding::TowardsZero, _) | (Rounding::Floor, false) | (Rounding::Ceiling, true) => {
            Step::Truncate
        }
        (Rounding::AwayFromZero, _) | (Rounding::Floor, true) | (Rounding::Ceiling, false) => {
            Step::Lift
        }
    }
}

/// A `Rational` as a fraction of at most two limbs a part, which always holds it.
fn wide_of(r: &Rational) -> WideRational {
    let part = |n: i128| {
        let m = n.unsigned_abs();
        WideInteger {
            negative: n < 0,
            limbs: trim(vec![m as u64, (m >> 64) as u64]),
            budget: 2,
        }
    };
    WideRational {
        numerator: part(r.numerator()),
        denominator: part(r.denominator()),
    }
}

impl WideRational {
    /// The bits of the magnitude of the rounding by `step` with the exponent unbounded, or `None`
    /// where that passes the largest finite float.
    fn rounded_bits(&self, step: Step) -> Option<u64> {
        let (a, q) = (&self.numerator.limbs, &self.denominator.limbs);
        if a.is_empty() {
            return Some(0);
        }
        // With k the difference of the bit lengths, a/q lies above 2^(k − 1) and below 2^(k + 1).
        let k = self.numerator.bits() as i64 - self.denominator.bits() as i64;
        if k > 1024 {
            // a/q > 2^1024: past every float in every direction.
            return None;
        }
        if k < -1076 {
            // a/q < 2^−1076: zero, or the least subnormal where the magnitude is lifted.
            return Some(u64::from(step == Step::Lift));
        }
        // The exponent e with 2^52 ≤ a / (q·2^e) < 2^53, raised to −1074 where it is lower.
        let at_least = if k >= 0 {
            mag_cmp(a, &shifted_up(q, k as u64)) != Ordering::Less
        } else {
            mag_cmp(&shifted_up(a, k.unsigned_abs()), q) != Ordering::Less
        };
        let mut e = (k - if at_least { 52 } else { 53 }).max(-1074);
        if e > 971 {
            return None;
        }
        let (dividend, divisor) = if e >= 0 {
            (Cow::Borrowed(a), Cow::Owned(shifted_up(q, e as u64)))
        } else {
            (
                Cow::Owned(shifted_up(a, e.unsigned_abs())),
                Cow::Borrowed(q),
            )
        };
        let DigitDivision {
            quotient,
            remainder,
            ..
        } = long_division(&dividend, &divisor, 64);
        let mut n = quotient.first().copied().unwrap_or(0);
        // The round bit and the sticky bit of the book's Table 3.1, read from the remainder: to
        // nearest, up where the doubled remainder passes the divisor, and at a tie where the
        // quantity is odd, or always with a tie away; truncated, never; lifted, wherever the
        // remainder is not zero.
        let up = match step {
            Step::Nearest => match mag_cmp(&mag_add(&remainder, &remainder), &divisor) {
                Ordering::Greater => true,
                Ordering::Equal => n % 2 == 1,
                Ordering::Less => false,
            },
            Step::NearestAway => {
                mag_cmp(&mag_add(&remainder, &remainder), &divisor) != Ordering::Less
            }
            Step::Truncate => false,
            Step::Lift => remainder.iter().any(|&limb| limb != 0),
        };
        if up {
            n += 1;
        }
        if n == 1 << 53 {
            (n, e) = (1 << 52, e + 1);
        }
        if e > 971 {
            return None;
        }
        // A normal float is (2^52 + m)·2^e with the biased exponent e + 1075; a subnormal one, or
        // zero, is m·2^−1074 with the biased exponent 0.
        Some(if n >> 52 == 0 {
            n
        } else {
            (((e + 1075) as u64) << 52) | (n - (1 << 52))
        })
    }

    /// The float `rounding` gives for this fraction with the exponent unbounded, then `edge`
    /// where that passes the largest finite float, `MAX = 2^1024 − 2^971`.
    ///
    /// `NearestEven` is the nearest, a tie to the even one, and `NearestAway` the nearest, a tie to
    /// the one farther from zero; `Floor` the largest float at or below the value, `Ceiling` the
    /// smallest at or above it, `TowardsZero` the one of the two nearer zero and `AwayFromZero`
    /// the one farther from it. The subnormal floats are kept, and a zero result has the value's
    /// sign (`+0.0` for 0 in every direction), so `Ceiling` of a value just below zero is `-0.0`.
    /// The result passes `MAX` exactly from `2^1024 − 2^970` for `NearestEven` and `NearestAway`,
    /// from `2^1024` for `Floor` and `TowardsZero`, and from just above `MAX` for `Ceiling` and
    /// `AwayFromZero`, mirrored below zero. There,
    /// [`Edge::Refuse`] refuses with `Overflow`, [`Edge::Extended`] gives what the direction
    /// gives on the floats with the two infinities added, and [`Edge::Largest`] gives `MAX` with
    /// the value's sign. `nearest_f64()` is `to_f64(Rounding::NearestEven, Edge::Refuse)`.
    ///
    /// The float is found by one long division of whole numbers, as `nearest_f64` finds it, and
    /// rounded by the remainder as the direction asks of the magnitude; no float arithmetic is
    /// used on the way.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::wide::{Edge, Rounding, WideRational};
    ///
    /// let tenth = WideRational::parse("1/10", 64)?;
    /// assert_eq!(tenth.to_f64(Rounding::NearestEven, Edge::Refuse)?, 0.1);
    /// assert_eq!(tenth.to_f64(Rounding::Floor, Edge::Refuse)?, 0.09999999999999999);
    /// let tiny = WideRational::parse("-1", 64)?.checked_div(&WideRational::parse(&"9".repeat(400), 64)?)?;
    /// assert_eq!(tiny.to_f64(Rounding::Ceiling, Edge::Refuse)?.to_bits(), (-0.0f64).to_bits());
    /// assert_eq!(tiny.to_f64(Rounding::Floor, Edge::Refuse)?.to_bits(), 0x8000_0000_0000_0001);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn to_f64(&self, rounding: Rounding, edge: Edge) -> Result<f64, Error> {
        let negative = self.numerator.negative;
        let sign = u64::from(negative) << 63;
        let step = step_of(rounding, negative);
        let bits = match self.rounded_bits(step) {
            Some(bits) => bits,
            None => match edge {
                Edge::Refuse => {
                    return Err(Error::Overflow {
                        operation: "the nearest float",
                    })
                }
                Edge::Largest => LARGEST_BITS,
                Edge::Extended if step == Step::Truncate => LARGEST_BITS,
                Edge::Extended => INFINITE_BITS,
            },
        };
        Ok(f64::from_bits(sign | bits))
    }

    /// The largest float at or below this fraction and the smallest at or above it: `(lo, hi)`,
    /// `(to_f64(Floor, edge), to_f64(Ceiling, edge))`. `lo` and `hi` are one float where the value
    /// is one, and otherwise `hi` is the next float above `lo`; 0 gives `(0.0, 0.0)`, and a value
    /// just below zero `(-2^−1074, -0.0)`.
    ///
    /// Past the largest finite float, [`Edge::Refuse`] refuses with `Overflow` where either end
    /// does, from just above `MAX` either way, and [`Edge::Extended`] gives an infinite end
    /// (`(MAX, +∞)` above `MAX`). [`Edge::Largest`] is refused for every value, before the value
    /// is read, with `OutsideDomain`: a saturated end does not hold the value.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::wide::{Edge, WideRational};
    ///
    /// let third = WideRational::parse("1/3", 64)?;
    /// assert_eq!(third.enclose_f64(Edge::Refuse)?, (0.3333333333333333, 0.33333333333333337));
    /// assert!(third.enclose_f64(Edge::Largest).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn enclose_f64(&self, edge: Edge) -> Result<(f64, f64), Error> {
        if edge == Edge::Largest {
            return Err(Error::OutsideDomain {
                operation: "an enclosure",
                reason: "a saturated end does not hold the value".into(),
            });
        }
        Ok((
            self.to_f64(Rounding::Floor, edge)?,
            self.to_f64(Rounding::Ceiling, edge)?,
        ))
    }

    /// The exact value of a finite float, read from its bits; `-0.0` gives 0. A budget outside
    /// `1 ..=` [`MAX_LIMBS`] is `OutsideDomain`, then NaN and the infinities are `OutsideDomain`,
    /// and a part needing more than `budget` limbs is `BudgetSpent`. No float holds more than 17
    /// limbs a part: the least subnormal is `1/2^1074`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::wide::WideRational;
    /// use fastwsp::Error;
    ///
    /// let tenth = WideRational::from_f64(0.1, 64)?;
    /// assert_eq!(tenth.to_string(), "3602879701896397/36028797018963968");
    /// assert_eq!(tenth.nearest_f64()?, 0.1);
    /// assert_eq!(WideRational::from_f64(5e-324, 17)?.denominator().bits(), 1075);
    /// assert_eq!(WideRational::from_f64(5e-324, 16), Err(Error::BudgetSpent { budget: 16 }));
    /// assert!(WideRational::from_f64(f64::NAN, 64).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn from_f64(x: f64, budget: u32) -> Result<Self, Error> {
        let budget = budget_checked(budget)?;
        if !x.is_finite() {
            return Err(Error::OutsideDomain {
                operation: "an exact float",
                reason: format!("{x} is not a finite number"),
            });
        }
        let bits = x.to_bits();
        let (biased, low) = ((bits >> 52) & 0x7ff, bits & ((1 << 52) - 1));
        // A normal float is (2^52 + m)·2^(biased − 1075), a subnormal one m·2^−1074.
        let (m, e) = if biased == 0 {
            (low, -1074)
        } else {
            (low | 1 << 52, biased as i64 - 1075)
        };
        if m == 0 {
            return Ok(Self {
                numerator: WideInteger::small(0, budget),
                denominator: WideInteger::small(1, budget),
            });
        }
        // The odd part over a power of two, so the fraction stands in lowest terms.
        let zeros = m.trailing_zeros();
        let (m, e) = (m >> zeros, e + i64::from(zeros));
        let (numerator, denominator) = if e >= 0 {
            (shifted_up(&[m], e as u64), vec![1])
        } else {
            (vec![m], shifted_up(&[1], e.unsigned_abs()))
        };
        Ok(Self {
            numerator: WideInteger::from_parts(bits >> 63 == 1, numerator, budget)?,
            denominator: WideInteger::from_parts(false, denominator, budget)?,
        })
    }
}

/// The float `rounding` gives for a [`Rational`], as [`WideRational::to_f64`] gives it. It never
/// refuses: `|r| <= 2^127`, which `i128::MIN` reaches, lies far below the largest float.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::wide::{f64_of, Rounding};
///
/// let r = Rational::new(1_252_281_126_245_216_946_637, 9_938_239_455_012_149)?;
/// assert_eq!(f64_of(&r, Rounding::NearestEven).to_bits(), 0x40fe_c365_5a94_83fb);
/// assert_eq!(f64_of(&r, Rounding::Floor).to_bits(), 0x40fe_c365_5a94_83fa);
/// // Rational's own to_f64 is within three units of the last place, here two away.
/// assert_eq!(r.to_f64().to_bits(), 0x40fe_c365_5a94_83fd);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn f64_of(r: &Rational, rounding: Rounding) -> f64 {
    let negative = r.numerator() < 0;
    let bits = wide_of(r)
        .rounded_bits(step_of(rounding, negative))
        .unwrap_or(LARGEST_BITS);
    f64::from_bits(u64::from(negative) << 63 | bits)
}

/// The nearest float to a [`Rational`], a tie to the even one: `f64_of(r, Rounding::NearestEven)`.
/// It never refuses: `|r| <= 2^127`, which `i128::MIN` reaches.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::wide::nearest_f64_of;
///
/// assert_eq!(nearest_f64_of(&Rational::new(1, 10)?), 0.1);
/// assert_eq!(nearest_f64_of(&Rational::new(i128::MIN, 1)?), -(2f64.powi(127)));
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn nearest_f64_of(r: &Rational) -> f64 {
    f64_of(r, Rounding::NearestEven)
}

/// A claim as the checkers read it: no float, a zero (with its sign, or none for an exact 0), an
/// infinity, or a finite magnitude `significand·2^unit` with `2^52 <= significand < 2^53`, or
/// below `2^52` where `unit` is −1074.
enum ClaimRead {
    NotAFloat,
    Zero(Option<bool>),
    Infinite(bool),
    Finite {
        negative: bool,
        significand: u64,
        unit: i64,
    },
}

/// A claimed float read by its bits alone (the encoding of Brent and Zimmermann 2010, §3.1.5).
fn claim_of_bits(claimed: f64) -> ClaimRead {
    let bits = claimed.to_bits();
    let (negative, g) = (bits >> 63 == 1, bits & !(1 << 63));
    let (biased, low) = (g >> 52, g & ((1 << 52) - 1));
    match (biased, low) {
        (0x7ff, 0) => ClaimRead::Infinite(negative),
        (0x7ff, _) => ClaimRead::NotAFloat,
        (0, 0) => ClaimRead::Zero(Some(negative)),
        (0, _) => ClaimRead::Finite {
            negative,
            significand: low,
            unit: -1074,
        },
        _ => ClaimRead::Finite {
            negative,
            significand: low | 1 << 52,
            unit: biased as i64 - 1075,
        },
    }
}

/// A claimed exact number read by its value alone: a float's value exactly when, in lowest terms
/// `m·2^e` with `m` odd, `m < 2^53`, `e >= -1074` and `m·2^e < 2^1024`, read from its limbs.
fn claim_of_value(claimed: &WideRational) -> ClaimRead {
    let (n, d) = (&claimed.numerator.limbs, &claimed.denominator.limbs);
    let Some(low) = n.iter().position(|&limb| limb != 0) else {
        return ClaimRead::Zero(None);
    };
    // The denominator a power of two: one bit set, in its top limb.
    let top = d.len() - 1;
    if d[..top].iter().any(|&limb| limb != 0) || d[top].count_ones() != 1 {
        return ClaimRead::NotAFloat;
    }
    let below = 64 * top as i64 + i64::from(d[top].trailing_zeros());
    // The numerator's odd part m, of at most 53 bits, and the exponent e.
    let shift = n[low].trailing_zeros();
    let zeros = 64 * low as u64 + u64::from(shift);
    if claimed.numerator.bits() - zeros > 53 {
        return ClaimRead::NotAFloat;
    }
    let mut m = n[low] >> shift;
    if shift > 0 {
        m |= n.get(low + 1).copied().unwrap_or(0) << (64 - shift);
    }
    let e = zeros as i64 - below;
    let length = i64::from(64 - m.leading_zeros());
    if e < -1074 || length + e > 1024 {
        return ClaimRead::NotAFloat;
    }
    // 2^t <= |c| < 2^(t + 1); the unit is 2^(t − 52) in the normal range and 2^−1074 below it.
    let t = length + e - 1;
    let unit = if t >= -1022 { t - 52 } else { -1074 };
    ClaimRead::Finite {
        negative: claimed.numerator.negative,
        significand: m << (e - unit),
        unit,
    }
}

/// Whether a claim, read by [`claim_of_bits`] or [`claim_of_value`], is what `rounding` and
/// `edge` give for `value`: the edge first, then the zeros, then the claim against the value by
/// the order of fractions, at the claim's own scale.
fn claim_holds(
    value: &WideRational,
    claim: ClaimRead,
    rounding: Rounding,
    edge: Edge,
) -> Result<bool, Error> {
    let sign = value.numerator().signum();
    let negative = sign < 0;
    // What the direction asks of |value| once its sign is known: the nearest with a tie to the
    // even one, the nearest with a tie to the larger, the float at or below |value|, or the one
    // at or above it.
    #[derive(PartialEq)]
    enum Side {
        Near,
        NearUp,
        Low,
        High,
    }
    let side = match (rounding, negative) {
        (Rounding::NearestEven, _) => Side::Near,
        (Rounding::NearestAway, _) => Side::NearUp,
        (Rounding::TowardsZero, _) | (Rounding::Floor, false) | (Rounding::Ceiling, true) => {
            Side::Low
        }
        (Rounding::AwayFromZero, _) | (Rounding::Floor, true) | (Rounding::Ceiling, false) => {
            Side::High
        }
    };
    // 2^k by squaring, at the ceiling.
    let two_to = |mut k: u64| -> Result<WideInteger, Error> {
        let (mut out, mut base) = (
            WideInteger::new(1, MAX_LIMBS)?,
            WideInteger::new(2, MAX_LIMBS)?,
        );
        while k > 0 {
            if k % 2 == 1 {
                out = out.checked_mul(&base)?;
            }
            k /= 2;
            if k > 0 {
                base = base.checked_mul(&base)?;
            }
        }
        Ok(out)
    };
    // The fraction count·2^x.
    let scaled = |count: i128, x: i64| -> Result<WideRational, Error> {
        let count = WideInteger::new(count, MAX_LIMBS)?;
        if x >= 0 {
            Ok(WideRational::integer(
                &count.checked_mul(&two_to(x.unsigned_abs())?)?,
            ))
        } else {
            WideRational::new(&count, &two_to(x.unsigned_abs())?)
        }
    };
    // |value| against a bound that is not below zero, with no copy of the value.
    let against = |bound: &WideRational| {
        if negative {
            bound.negated().cmp(value)
        } else {
            value.cmp(bound)
        }
    };
    let span = value.numerator().bits() as i64 - value.denominator().bits() as i64;
    // (1) The edge: |value| > 2^(span − 1) and |value| < 2^(span + 1).
    let beyond = sign != 0
        && match span {
            ..=1022 => false,
            1025.. => true,
            _ => match side {
                Side::Near | Side::NearUp => {
                    against(&scaled((1 << 54) - 1, 970)?) != Ordering::Less
                }
                Side::Low => against(&scaled(1, 1024)?) != Ordering::Less,
                Side::High => against(&scaled((1 << 53) - 1, 971)?) == Ordering::Greater,
            },
        };
    if beyond {
        let largest = match edge {
            Edge::Refuse => return Ok(false),
            Edge::Largest => true,
            Edge::Extended => side == Side::Low,
        };
        return Ok(match claim {
            ClaimRead::Finite {
                negative: n,
                significand,
                unit,
            } => largest && n == negative && significand == (1 << 53) - 1 && unit == 971,
            ClaimRead::Infinite(n) => !largest && n == negative,
            _ => false,
        });
    }
    // (2) The zeros: the result is a zero of the value's sign, +0.0 for 0.
    let zero = sign == 0
        || (span <= -1073
            && match side {
                Side::Near => against(&scaled(1, -1075)?) != Ordering::Greater,
                Side::NearUp => against(&scaled(1, -1075)?) == Ordering::Less,
                Side::Low => against(&scaled(1, -1074)?) == Ordering::Less,
                Side::High => false,
            });
    let (n, significand, unit) = match claim {
        ClaimRead::Zero(n) => return Ok(zero && n.is_none_or(|n| n == negative)),
        ClaimRead::NotAFloat | ClaimRead::Infinite(_) => return Ok(false),
        ClaimRead::Finite {
            negative,
            significand,
            unit,
        } => (negative, significand, unit),
    };
    if zero || n != negative {
        return Ok(false);
    }
    // (3) In quarters of the claim's unit: the claim is 4M, its neighbours 4M + 4 above and
    // 4M − 4 below, or 4M − 2 below a power of two above the least normal float.
    let m = i128::from(significand) * 4;
    let gap = if significand == 1 << 52 && unit >= -1073 {
        2
    } else {
        4
    };
    let at = |count: i128| scaled(count, unit - 2).map(|bound| against(&bound));
    let even = significand % 2 == 0;
    let between = |lo: Ordering, hi: Ordering, ends: bool| {
        (lo == Ordering::Greater || (ends && lo == Ordering::Equal))
            && (hi == Ordering::Less || (ends && hi == Ordering::Equal))
    };
    Ok(match side {
        Side::Near => between(at(m - gap / 2)?, at(m + 2)?, even),
        // The lower midpoint, in magnitude, taken; the upper one not.
        Side::NearUp => at(m - gap / 2)? != Ordering::Less && at(m + 2)? == Ordering::Less,
        Side::Low => at(m)? != Ordering::Less && at(m + 4)? == Ordering::Less,
        Side::High => at(m - gap)? == Ordering::Greater && at(m)? != Ordering::Greater,
    })
}

/// Whether `claimed`, a float read by its bits alone, has the bits of
/// `value.to_f64(rounding, edge)`: false where that refuses and for a NaN. A zero claim keeps its
/// sign.
///
/// It is written apart from the method and calls nothing of it: the edge of the direction by the
/// order of fractions with `MAX` and with powers of two it builds by squaring, then the zeros,
/// then any other claim `x` by its neighbours among the floats extended past `MAX` by `2^1024`:
/// `NearestEven` exactly when `|value|` lies between the midpoints to them, on one only where the
/// last bit of `x` is 0; `NearestAway` exactly when `|value|` lies at or above the lower midpoint
/// and below the upper; `Floor` exactly when `x <= value < x⁺`, `Ceiling` exactly when `x⁻ <
/// value <= x`, `TowardsZero` as `Floor` at or above zero and `Ceiling` below it, and
/// `AwayFromZero` as `Ceiling` at or above zero and `Floor` below it. It never refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_f64, Edge, Rounding, WideRational};
///
/// let third = WideRational::parse("1/3", 64)?;
/// assert!(check_f64(&third, 0.33333333333333337, Rounding::Ceiling, Edge::Refuse)?);
/// assert!(!check_f64(&third, 0.3333333333333333, Rounding::Ceiling, Edge::Refuse)?);
/// assert!(check_f64(&third, 0.3333333333333333, Rounding::Floor, Edge::Refuse)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_f64(
    value: &WideRational,
    claimed: f64,
    rounding: Rounding,
    edge: Edge,
) -> Result<bool, Error> {
    claim_holds(value, claim_of_bits(claimed), rounding, edge)
}

/// Whether `claimed`, read by its value alone, is the exact value of a finite float and that float
/// is `value.to_f64(rounding, edge)`: a zero claim matches either zero, and an infinite result no
/// claim.
///
/// It is written apart from the method and calls nothing of it: `claimed` is a float's value
/// exactly when its denominator is a power of two and, with `m` the numerator's odd part and `e`
/// the exponent of `|claimed| = m·2^e`, `m < 2^53`, `e >= -1074` and `m·2^e < 2^1024`, each read
/// from its limbs; then it is held to `value` as [`check_f64`] holds a float, at the claim's own
/// scale. It never refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_f64_exact, Edge, Rounding, WideRational};
///
/// let tenth = WideRational::parse("1/10", 64)?;
/// // The exact value of 0.1, the float just above a tenth.
/// let above = WideRational::parse("3602879701896397/36028797018963968", 64)?;
/// assert!(check_f64_exact(&tenth, &above, Rounding::Ceiling, Edge::Refuse)?);
/// assert!(!check_f64_exact(&tenth, &above, Rounding::Floor, Edge::Refuse)?);
/// // A tenth is no float's value.
/// assert!(!check_f64_exact(&tenth, &tenth, Rounding::Ceiling, Edge::Refuse)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_f64_exact(
    value: &WideRational,
    claimed: &WideRational,
    rounding: Rounding,
    edge: Edge,
) -> Result<bool, Error> {
    claim_holds(value, claim_of_value(claimed), rounding, edge)
}

/// Whether `claimed`, read by its value alone, is the exact value of the float nearest to `value`:
/// `check_f64_exact(value, claimed, Rounding::NearestEven, Edge::Refuse)`. A claim of 0 is true
/// exactly when `|value| <= 2^−1075`, and a value at or past `2^1024 − 2^970` is false for every
/// claim. It never refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_nearest_exact, WideRational};
///
/// let w = |text: &str| WideRational::parse(text, 64);
/// assert!(check_nearest_exact(&w("1")?, &w("1")?)?);
/// // 1/3 is no float's value; and the nearest to a half is not 1.
/// assert!(!check_nearest_exact(&w("1/3")?, &w("1/3")?)?);
/// assert!(!check_nearest_exact(&w("1/2")?, &w("1")?)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_nearest_exact(value: &WideRational, claimed: &WideRational) -> Result<bool, Error> {
    check_f64_exact(value, claimed, Rounding::NearestEven, Edge::Refuse)
}

/// Whether `(lo, hi)`, two floats read by their bits alone, has the bits of
/// `value.enclose_f64(edge)`: `lo` as [`check_f64`] holds `Floor`'s result and `hi` as it holds
/// `Ceiling`'s, under `edge`. Under [`Edge::Largest`] it is false for every pair, as the method
/// refuses every value. It never refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_enclosure, Edge, WideRational};
///
/// let third = WideRational::parse("1/3", 64)?;
/// assert!(check_enclosure(&third, 0.3333333333333333, 0.33333333333333337, Edge::Refuse)?);
/// assert!(!check_enclosure(&third, 0.3333333333333333, 0.3333333333333333, Edge::Refuse)?);
/// assert!(!check_enclosure(&third, 0.3333333333333333, 0.33333333333333337, Edge::Largest)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_enclosure(value: &WideRational, lo: f64, hi: f64, edge: Edge) -> Result<bool, Error> {
    if edge == Edge::Largest {
        return Ok(false);
    }
    Ok(check_f64(value, lo, Rounding::Floor, edge)?
        && check_f64(value, hi, Rounding::Ceiling, edge)?)
}

/// The quotient `rounding` gives of `|n| / |d|`, for a quotient below zero where `negative`, by one
/// long division of whole numbers rounded by its remainder: its magnitude, whether it was taken one
/// above the truncated quotient, and the truncated division's remainder. `d` is not zero.
fn rounded_quotient(
    n: &[u64],
    d: &[u64],
    negative: bool,
    rounding: Rounding,
) -> (Vec<u64>, bool, Vec<u64>) {
    let DigitDivision {
        quotient,
        remainder,
        ..
    } = long_division(n, d, 64);
    // To nearest, up where the doubled remainder passes the divisor, and at a tie where the
    // quotient is odd, or always with a tie away; truncated, never; lifted, wherever the
    // remainder is not zero.
    let up = match step_of(rounding, negative) {
        Step::Nearest => match mag_cmp(&mag_add(&remainder, &remainder), d) {
            Ordering::Greater => true,
            Ordering::Equal => quotient.first().is_some_and(|&low| low % 2 == 1),
            Ordering::Less => false,
        },
        Step::NearestAway => mag_cmp(&mag_add(&remainder, &remainder), d) != Ordering::Less,
        Step::Truncate => false,
        Step::Lift => !remainder.is_empty(),
    };
    let quotient = if up {
        mag_add(&quotient, &[1])
    } else {
        quotient
    };
    (quotient, up, remainder)
}

/// `10^k` at `budget`, by squaring: `BudgetSpent` where it needs more limbs than the budget, from
/// the exponent alone where `k` is at least `20·budget` (`10^20 > 2^64`), and otherwise by the
/// checked product, the base squared only while a bit of `k` is left.
fn ten_to(k: u32, budget: u32) -> Result<WideInteger, Error> {
    if u64::from(k) >= 20 * u64::from(budget) {
        return Err(Error::BudgetSpent { budget });
    }
    let (mut out, mut base, mut k) = (
        WideInteger::small(1, budget),
        WideInteger::small(10, budget),
        k,
    );
    while k > 0 {
        if k % 2 == 1 {
            out = out.checked_mul(&base)?;
        }
        k /= 2;
        if k > 0 {
            base = base.checked_mul(&base)?;
        }
    }
    Ok(out)
}

impl WideRational {
    /// The whole number `rounding` gives of this fraction, at its budget: `Floor` the largest at
    /// or below it, `Ceiling` the smallest at or above it, `TowardsZero` the one of the two nearer
    /// zero, `AwayFromZero` the one farther from it, `NearestEven` the nearest, of two equally
    /// near the even one, and `NearestAway` the nearest, of two equally near the one farther from
    /// zero.
    ///
    /// It is the quotient of the numerator by the denominator under that rounding, by one long
    /// division of whole numbers rounded by its remainder. It never refuses: the result is no
    /// larger in magnitude than the numerator.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::wide::{Rounding, WideRational};
    ///
    /// let v = WideRational::parse("-7/2", 64)?;
    /// let whole = |r: Rounding| v.whole(r).to_i128();
    /// assert_eq!(whole(Rounding::Floor)?, -4);
    /// assert_eq!(whole(Rounding::Ceiling)?, -3);
    /// assert_eq!(whole(Rounding::TowardsZero)?, -3);
    /// // A tie goes to the even one.
    /// assert_eq!(whole(Rounding::NearestEven)?, -4);
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn whole(&self, rounding: Rounding) -> WideInteger {
        let negative = self.numerator.negative;
        let (limbs, _, _) = rounded_quotient(
            &self.numerator.limbs,
            &self.denominator.limbs,
            negative,
            rounding,
        );
        // |p/q| rounded is at most ⌈|p|/q⌉ ≤ |p|, so it holds no more limbs than the numerator.
        WideInteger {
            negative: negative && !limbs.is_empty(),
            limbs,
            budget: self.numerator.budget,
        }
    }

    /// The multiple of `10^−digits` that `rounding` gives of this fraction: the whole number of
    /// `v·10^digits` over `10^digits`, a negative `digits` rounding to tens, hundreds and so on, as
    /// `whole(v / 10^−digits)·10^−digits`. With `NearestEven` it is `Rational::round` for a wide
    /// fraction.
    ///
    /// Refused with `BudgetSpent`, the value's budget, where `10^|digits|`, the scaled value in
    /// lowest terms, or the result needs more limbs than that budget: the power from `|digits|`
    /// alone where it is at least 20 times the budget, before anything is formed.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::wide::{Rounding, WideRational};
    /// use fastwsp::Error;
    ///
    /// let w = |text: &str| WideRational::parse(text, 64);
    /// assert_eq!(w("2/3")?.round_to(3, Rounding::Floor)?, w("333/500")?);
    /// assert_eq!(w("2/3")?.round_to(3, Rounding::NearestEven)?, w("667/1000")?);
    /// assert_eq!(w("1250")?.round_to(-2, Rounding::Ceiling)?, w("1300")?);
    /// assert_eq!(w("1/3")?.round_to(1300, Rounding::Floor), Err(Error::BudgetSpent { budget: 64 }));
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn round_to(&self, digits: i32, rounding: Rounding) -> Result<WideRational, Error> {
        let power = ten_to(digits.unsigned_abs(), self.budget())?;
        let scale = WideRational::integer(&power);
        let scaled = if digits >= 0 {
            self.checked_mul(&scale)?
        } else {
            self.checked_div(&scale)?
        };
        let k = scaled.whole(rounding);
        if digits >= 0 {
            WideRational::new(&k, &power)
        } else {
            Ok(WideRational::integer(&k.checked_mul(&power)?))
        }
    }
}

impl WideInteger {
    /// The quotient `rounding` gives of `self / divisor`, and the remainder
    /// `self − divisor × quotient`, whose magnitude is below the divisor's: `Floor` takes the
    /// remainder on the divisor's side, as Python's `divmod` does; `Ceiling` on the other side;
    /// `TowardsZero` on the dividend's side, as Rust's `/` and `%` on integers and JavaScript's on
    /// `BigInt` do; `AwayFromZero` on the side opposite the dividend's; `NearestEven` the
    /// remainder of least magnitude, of two equally small the one whose quotient is even; and
    /// `NearestAway` the remainder of least magnitude, of two equally small the one opposite the
    /// dividend's sign. [`WideInteger::div_rem`], the Euclidean division, is `Floor` for a
    /// positive divisor and `Ceiling` for a negative one.
    ///
    /// A divisor of zero is `OutsideDomain`, operation "wide division"; a quotient or a remainder
    /// of more limbs than the smaller budget is `BudgetSpent`, as `div_rem` refuses.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::wide::{Rounding, WideInteger};
    ///
    /// let (n, d) = (WideInteger::new(7, 64)?, WideInteger::new(-2, 64)?);
    /// let pair = |r: Rounding| -> Result<(i128, i128), fastwsp::Error> {
    ///     let q = n.div_rem_rounded(&d, r)?;
    ///     Ok((q.quotient.to_i128()?, q.remainder.to_i128()?))
    /// };
    /// assert_eq!(pair(Rounding::Floor)?, (-4, -1));
    /// assert_eq!(pair(Rounding::Ceiling)?, (-3, 1));
    /// assert_eq!(pair(Rounding::TowardsZero)?, (7 / -2, 7 % -2));
    /// assert_eq!(pair(Rounding::NearestEven)?, (-4, -1));
    /// assert!(n.div_rem_rounded(&WideInteger::new(0, 64)?, Rounding::Floor).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn div_rem_rounded(&self, divisor: &Self, rounding: Rounding) -> Result<Division, Error> {
        if divisor.limbs.is_empty() {
            return Err(Error::OutsideDomain {
                operation: "wide division",
                reason: "division by zero".into(),
            });
        }
        let budget = self.budget.min(divisor.budget);
        let negative = self.negative != divisor.negative;
        let (quotient, up, remainder) =
            rounded_quotient(&self.limbs, &divisor.limbs, negative, rounding);
        // |n| = q·|d| + r with the truncated q; one above, the remainder is r − |d| on the side of
        // the dividend, so |d| − r on the other side.
        let (remainder_negative, remainder) = if up {
            (!self.negative, mag_sub(&divisor.limbs, &remainder))
        } else {
            (self.negative, remainder)
        };
        Ok(Division {
            quotient: Self::from_parts(negative, quotient, budget)?,
            remainder: Self::from_parts(remainder_negative, remainder, budget)?,
        })
    }
}

/// The whole number `rounding` gives of `n / d` for a positive `d`: never past `i128`, since it is
/// at most `⌈|n|/d⌉` in magnitude.
fn whole_i128(n: i128, d: i128, rounding: Rounding) -> i128 {
    let (floor, rest) = (n.div_euclid(d), n.rem_euclid(d));
    let up = match rounding {
        Rounding::Floor => false,
        Rounding::Ceiling => rest != 0,
        Rounding::TowardsZero => n < 0 && rest != 0,
        Rounding::AwayFromZero => n > 0 && rest != 0,
        Rounding::NearestEven => match rest.cmp(&(d - rest)) {
            Ordering::Less => false,
            Ordering::Greater => true,
            Ordering::Equal => floor % 2 != 0,
        },
        Rounding::NearestAway => match rest.cmp(&(d - rest)) {
            Ordering::Less => false,
            Ordering::Greater => true,
            Ordering::Equal => n > 0,
        },
    };
    // Where it rises the rest is not zero, so d ≥ 2 and floor < n/d ≤ i128::MAX / 2.
    if up {
        floor + 1
    } else {
        floor
    }
}

/// The whole number `rounding` gives of a [`Rational`], as [`WideRational::whole`] gives it. It
/// never refuses: the result is no larger in magnitude than the numerator, so it fits an `i128`,
/// and it is `i128::MIN` only for `i128::MIN` itself. With `NearestEven` it is the numerator of
/// `r.round(0)`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::wide::{whole_of, Rounding};
///
/// let r = Rational::new(-1, 3)?;
/// assert_eq!(whole_of(&r, Rounding::Floor), -1);
/// assert_eq!(whole_of(&r, Rounding::Ceiling), 0);
/// assert_eq!(whole_of(&Rational::new(5, 2)?, Rounding::NearestEven), 2);
/// assert_eq!(whole_of(&Rational::integer(i128::MIN), Rounding::Floor), i128::MIN);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn whole_of(r: &Rational, rounding: Rounding) -> i128 {
    whole_i128(r.numerator(), r.denominator(), rounding)
}

/// The multiple of `10^−digits` that `rounding` gives of a [`Rational`], a negative `digits`
/// rounding to tens, hundreds and so on. With `NearestEven` it is `r.round(digits)`, and it
/// refuses exactly where `Rational::round` refuses, in every direction, with its operation:
/// `Overflow`, "rational rounding", where `10^|digits|` passes `i128`, and "rational
/// multiplication" where the scaled value `r·10^digits` in lowest terms, or for a negative
/// `digits` the result, passes it.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
/// use fastwsp::ground::wide::{round_of, Rounding};
/// use fastwsp::Error;
///
/// let quarter = Rational::new(1, 4)?;
/// assert_eq!(round_of(&quarter, 1, Rounding::Ceiling)?, Rational::new(3, 10)?);
/// assert_eq!(round_of(&quarter, 1, Rounding::NearestEven)?, quarter.round(1)?);
/// let big = Rational::integer(i128::MAX);
/// assert_eq!(round_of(&big, -1, Rounding::Floor)?.numerator(), i128::MAX - 7);
/// let refused = Err(Error::Overflow { operation: "rational multiplication" });
/// assert_eq!(round_of(&big, -1, Rounding::Ceiling), refused);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn round_of(r: &Rational, digits: i32, rounding: Rounding) -> Result<Rational, Error> {
    let scale = Rational::integer(10i128.checked_pow(digits.unsigned_abs()).ok_or(
        Error::Overflow {
            operation: "rational rounding",
        },
    )?);
    let scaled = if digits >= 0 {
        r.checked_mul(&scale)?
    } else {
        r.checked_div(&scale)?
    };
    let k = Rational::integer(whole_i128(
        scaled.numerator(),
        scaled.denominator(),
        rounding,
    ));
    if digits >= 0 {
        k.checked_div(&scale)
    } else {
        k.checked_mul(&scale)
    }
}

/// The order of two signed magnitudes, a zero of either sign being zero: the checkers' own.
fn signed_order(a: (bool, &[u64]), b: (bool, &[u64])) -> Ordering {
    match (a.0 && !a.1.is_empty(), b.0 && !b.1.is_empty()) {
        (false, true) => Ordering::Greater,
        (true, false) => Ordering::Less,
        (false, false) => mag_cmp(a.1, b.1),
        (true, true) => mag_cmp(b.1, a.1),
    }
}

/// Whether the whole number `c` is what `rounding` gives of `p / q`, for a positive `q`, by the
/// order of fractions on products formed with no budget: `Floor` exactly when
/// `c·q ≤ p < (c + 1)·q`, `Ceiling` when `(c − 1)·q < p ≤ c·q`, `TowardsZero` as `Floor` for
/// `p ≥ 0` and `Ceiling` below, `AwayFromZero` as `Ceiling` for `p ≥ 0` and `Floor` below,
/// `NearestEven` when `|2p − 2c·q| < q`, or `= q` with `c` even, and `NearestAway` when
/// `|2p − 2c·q| < q`, or `= q` with `|c|·q > |p|`. Each condition is homogeneous in `(p, q)`, so
/// the parts need not be in lowest terms.
fn whole_holds(p: (bool, &[u64]), q: &[u64], c: (bool, &[u64]), rounding: Rounding) -> bool {
    let cq = mag_mul(c.1, q);
    // Floor's window: c·q ≤ p < (c + 1)·q.
    let low = || {
        let (negative, next) = signed_add(c.0, &cq, false, q);
        signed_order((c.0, &cq), p) != Ordering::Greater
            && signed_order(p, (negative, &next)) == Ordering::Less
    };
    // Ceiling's window: (c − 1)·q < p ≤ c·q.
    let high = || {
        let (negative, before) = signed_add(c.0, &cq, true, q);
        signed_order((negative, &before), p) == Ordering::Less
            && signed_order(p, (c.0, &cq)) != Ordering::Greater
    };
    match rounding {
        Rounding::Floor => low(),
        Rounding::Ceiling => high(),
        Rounding::TowardsZero if p.0 && !p.1.is_empty() => high(),
        Rounding::TowardsZero => low(),
        Rounding::AwayFromZero if p.0 && !p.1.is_empty() => low(),
        Rounding::AwayFromZero => high(),
        Rounding::NearestEven | Rounding::NearestAway => {
            let (_, gap) = signed_add(p.0, p.1, !c.0, &cq);
            match mag_cmp(&mag_add(&gap, &gap), q) {
                Ordering::Less => true,
                Ordering::Equal if rounding == Rounding::NearestEven => {
                    c.1.first().is_none_or(|&low| low % 2 == 0)
                }
                Ordering::Equal => mag_cmp(&cq, p.1) == Ordering::Greater,
                Ordering::Greater => false,
            }
        }
    }
}

/// Whether `claimed` is the whole number `rounding` gives of `value`, as [`WideRational::whole`]
/// gives it.
///
/// It is written apart from the method and calls nothing of it: with `value = p/q`, it holds the
/// claim `c` to the conditions of the direction by the order of fractions, `Floor` exactly when
/// `c·q ≤ p < (c + 1)·q`, `Ceiling` when `(c − 1)·q < p ≤ c·q`, `TowardsZero` as `Floor` at or above
/// zero and `Ceiling` below it, `AwayFromZero` as `Ceiling` at or above zero and `Floor` below it,
/// `NearestEven` when `|2p − 2c·q| < q`, or `= q` with `c` even, and `NearestAway` when
/// `|2p − 2c·q| < q`, or `= q` with `|c|·q > |p|`. The products are formed with no budget, at most
/// `2·MAX_LIMBS + 1` limbs, so it never refuses.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_whole, Rounding, WideInteger, WideRational};
///
/// let v = WideRational::parse("5/2", 64)?;
/// let w = |n: i128| WideInteger::new(n, 64);
/// assert!(check_whole(&v, &w(2)?, Rounding::NearestEven)?);
/// assert!(!check_whole(&v, &w(3)?, Rounding::NearestEven)?);
/// assert!(check_whole(&v, &w(3)?, Rounding::Ceiling)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_whole(
    value: &WideRational,
    claimed: &WideInteger,
    rounding: Rounding,
) -> Result<bool, Error> {
    let (p, q) = (value.numerator(), value.denominator());
    Ok(whole_holds(
        (p.negative, &p.limbs),
        &q.limbs,
        (claimed.negative, &claimed.limbs),
        rounding,
    ))
}

/// Whether `claimed` is the multiple of `10^−digits` that `rounding` gives of `value`, as
/// [`WideRational::round_to`] gives it.
///
/// It is written apart from the method and calls nothing of it. First the claim `a/b` is held to
/// the grid, from its own parts alone: for `digits ≥ 0`, `b` divides `10^digits`, and the claim at
/// the grid's scale is `w = a·(10^digits / b)`; for a negative `digits`, `b` is 1 and `10^−digits`
/// divides `a`, and `w = a / 10^−digits`; each division is [`WideInteger::div_rem`] at
/// [`MAX_LIMBS`], the number type's own. A claim off the grid is false. Then `w` is held to
/// `p·10^digits / q`, or `p / (q·10^−digits)`, as [`check_whole`] holds a claim, with every product
/// formed with no budget, at most `3·MAX_LIMBS + 1` limbs.
///
/// `BudgetSpent { budget: 4096 }` where `10^|digits|` passes the ceiling, `|digits|` above 78,913,
/// as `round_to` decides it at [`MAX_LIMBS`]; it refuses nothing else.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_rounded, Rounding, WideRational};
///
/// let w = |text: &str| WideRational::parse(text, 64);
/// let third = w("1/3")?;
/// assert!(check_rounded(&third, 1, &w("3/10")?, Rounding::Floor)?);
/// assert!(!check_rounded(&third, 1, &w("2/5")?, Rounding::Floor)?);
/// // A third is within the window, but it is not on the grid of tenths.
/// assert!(!check_rounded(&third, 1, &third, Rounding::Floor)?);
/// assert!(check_rounded(&third, i32::MAX, &third, Rounding::Floor).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_rounded(
    value: &WideRational,
    digits: i32,
    claimed: &WideRational,
    rounding: Rounding,
) -> Result<bool, Error> {
    // 10^|digits| at the ceiling by squaring, refused where it passes the ceiling: from the
    // exponent alone at 20·MAX_LIMBS and above, otherwise by the checked product.
    let mut left = digits.unsigned_abs();
    if u64::from(left) >= 20 * u64::from(MAX_LIMBS) {
        return Err(Error::BudgetSpent { budget: MAX_LIMBS });
    }
    let (mut power, mut base) = (
        WideInteger::new(1, MAX_LIMBS)?,
        WideInteger::new(10, MAX_LIMBS)?,
    );
    while left > 0 {
        if left % 2 == 1 {
            power = power.checked_mul(&base)?;
        }
        left /= 2;
        if left > 0 {
            base = base.checked_mul(&base)?;
        }
    }
    // (1) The claim on the grid, read from its own parts.
    let (a, b) = (claimed.numerator(), claimed.denominator());
    let (w_negative, w) = if digits >= 0 {
        let share = power.div_rem(&b.with_budget(MAX_LIMBS)?)?;
        if share.remainder.signum() != 0 {
            return Ok(false);
        }
        (a.negative, mag_mul(&a.limbs, &share.quotient.limbs))
    } else {
        if b.limbs != [1] {
            return Ok(false);
        }
        let share = a.with_budget(MAX_LIMBS)?.div_rem(&power)?;
        if share.remainder.signum() != 0 {
            return Ok(false);
        }
        (share.quotient.negative, share.quotient.limbs)
    };
    // (2) The window, at the grid's scale.
    let (p, q) = (value.numerator(), value.denominator());
    Ok(if digits >= 0 {
        let scaled = mag_mul(&p.limbs, &power.limbs);
        whole_holds((p.negative, &scaled), &q.limbs, (w_negative, &w), rounding)
    } else {
        let scaled = mag_mul(&q.limbs, &power.limbs);
        whole_holds((p.negative, &p.limbs), &scaled, (w_negative, &w), rounding)
    })
}

/// Whether `claimed` is the quotient `rounding` gives of `dividend / divisor`, with its remainder,
/// as [`WideInteger::div_rem_rounded`] gives it.
///
/// It is written apart from the method and calls nothing of it: the remainder `r` is below the
/// divisor `d` in magnitude and on the side of the direction, `Floor` zero or of the sign of `d`,
/// `Ceiling` zero or of the other sign, `TowardsZero` zero or of the sign of the dividend,
/// `AwayFromZero` zero or of the other sign, `NearestEven` with `2|r| < |d|`, or `2|r| = |d|` and
/// the quotient even, and `NearestAway` with `2|r| < |d|`, or `2|r| = |d|` and `r` of the sign
/// opposite the dividend's; then
/// `dividend = d × quotient + r`, the product formed with no budget. A divisor of zero is
/// `OutsideDomain`, operation "wide division"; it refuses nothing else.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_division_rounded, Division, Rounding, WideInteger};
///
/// let w = |n: i128| WideInteger::new(n, 64);
/// let (n, d) = (w(7)?, w(2)?);
/// assert!(check_division_rounded(&n, &d, &Division::new(w(4)?, w(-1)?), Rounding::Ceiling)?);
/// // 7 = 2·4 − 1 holds as arithmetic, and is refused: a floor's remainder has the divisor's sign.
/// assert!(!check_division_rounded(&n, &d, &Division::new(w(4)?, w(-1)?), Rounding::Floor)?);
/// assert!(check_division_rounded(&n, &w(0)?, &Division::new(w(0)?, w(7)?), Rounding::Floor).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_division_rounded(
    dividend: &WideInteger,
    divisor: &WideInteger,
    claimed: &Division,
    rounding: Rounding,
) -> Result<bool, Error> {
    if divisor.signum() == 0 {
        return Err(Error::OutsideDomain {
            operation: "wide division",
            reason: "division by zero".into(),
        });
    }
    let (q, r) = (&claimed.quotient, &claimed.remainder);
    // |r| < |d|, and r on the side the direction gives, before any product.
    if mag_cmp(&r.limbs, &divisor.limbs) != Ordering::Less {
        return Ok(false);
    }
    let side = r.signum() == 0
        || match rounding {
            Rounding::Floor => r.negative == divisor.negative,
            Rounding::Ceiling => r.negative != divisor.negative,
            Rounding::TowardsZero => r.negative == dividend.negative,
            Rounding::AwayFromZero => r.negative != dividend.negative,
            Rounding::NearestEven => match mag_cmp(&mag_add(&r.limbs, &r.limbs), &divisor.limbs) {
                Ordering::Less => true,
                Ordering::Equal => q.limbs.first().is_none_or(|&low| low % 2 == 0),
                Ordering::Greater => false,
            },
            Rounding::NearestAway => match mag_cmp(&mag_add(&r.limbs, &r.limbs), &divisor.limbs) {
                Ordering::Less => true,
                Ordering::Equal => r.negative != dividend.negative,
                Ordering::Greater => false,
            },
        };
    if !side {
        return Ok(false);
    }
    // dividend = d·q + r, with no budget on the product.
    let product = mag_mul(&divisor.limbs, &q.limbs);
    let (negative, sum) = signed_add(
        divisor.negative != q.negative,
        &product,
        r.negative,
        &r.limbs,
    );
    Ok(signed_order((negative, &sum), (dividend.negative, &dividend.limbs)) == Ordering::Equal)
}

/// How [`float_steps`] counts the two zeros: as one place, the default, or as two.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{float_steps, Zeros};
///
/// assert_eq!(float_steps(-5e-324, 5e-324, Zeros::Same)?, 2);
/// assert_eq!(float_steps(-5e-324, 5e-324, Zeros::Apart)?, 3);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Zeros {
    /// −0.0 and +0.0 are one place, as `==` holds them equal: from −2^−1074 to 2^−1074 is two
    /// steps.
    #[default]
    Same,
    /// −0.0 is one place below +0.0, as their bits differ: from −2^−1074 to 2^−1074 is three
    /// steps.
    Apart,
}

impl crate::Choice for Zeros {
    const OPERATION: &'static str = "the zeros";
    const ALL: &'static [Self] = &[Self::Same, Self::Apart];
    const WORDS: &'static [&'static str] = &["same", "apart"];
}

/// The unit [`float_error`] gives an error in: the error itself, the default, or units in the
/// last place of the claimed double or of the value.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{float_error, ErrorUnit, WideRational};
///
/// let tenth = WideRational::parse("1/10", 64)?;
/// assert_eq!(float_error(&tenth, 0.1, ErrorUnit::Exact)?.to_string(), "1/180143985094819840");
/// assert_eq!(float_error(&tenth, 0.1, ErrorUnit::ClaimUlp)?.to_string(), "2/5");
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ErrorUnit {
    /// The claim's exact value less the value, a fraction.
    #[default]
    Exact,
    /// That over the unit in the last place of the claimed double: `2^(E − 1075)` for a biased
    /// exponent `E` from 1 to 2046, and `2^−1074` for a subnormal and for either zero.
    ClaimUlp,
    /// That over the unit in the last place of the binade that holds the value: `2^max(t − 52,
    /// −1074)` for `2^t <= |v| < 2^(t+1)`, the exponent unbounded above, and `2^−1074` for 0.
    ValueUlp,
}

impl crate::Choice for ErrorUnit {
    const OPERATION: &'static str = "an error unit";
    const ALL: &'static [Self] = &[Self::Exact, Self::ClaimUlp, Self::ValueUlp];
    const WORDS: &'static [&'static str] = &["exact", "claim_ulp", "value_ulp"];
}

/// The refusal of a NaN among the doubles.
fn no_place() -> Error {
    Error::OutsideDomain {
        operation: "the doubles between",
        reason: "NaN has no place among the doubles".into(),
    }
}

/// The place of a double among the doubles, by its 64-bit encoding (Brent and Zimmermann 2010,
/// §3.1.5): its magnitude's bits, negated below zero, where −0.0 is +0.0's place under
/// [`Zeros::Same`] and one below it under [`Zeros::Apart`].
fn place(x: f64, zeros: Zeros) -> Result<i128, Error> {
    if x.is_nan() {
        return Err(no_place());
    }
    let bits = x.to_bits();
    let magnitude = i128::from(bits & !(1 << 63));
    Ok(match (bits >> 63 == 1, zeros) {
        (false, _) => magnitude,
        (true, Zeros::Same) => -magnitude,
        (true, Zeros::Apart) => -magnitude - 1,
    })
}

/// The signed number of doubles from `from` to `to`: the place of `to` less the place of
/// `from`, where a place is a double's 64-bit encoding read as a whole number, its magnitude's
/// bits negated below zero (Brent and Zimmermann 2010, §3.1.5, p. 84: "Adding 1 to this 64-bit
/// integer yields the next double-precision number to x, away from zero"). The subnormals are
/// counted the same way, each `2^−1074` above the last; the two infinities sit one place past
/// the largest finite double; the two zeros are one place or two as `zeros` says.
///
/// It is above zero where `to` lies above `from`, and at most `2·0x7ff0_0000_0000_0000 + 1`
/// in magnitude, from −∞ to +∞ under [`Zeros::Apart`]. A NaN at either end is `OutsideDomain`;
/// nothing else is refused.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{float_steps, Zeros};
///
/// assert_eq!(float_steps(1.0, 2.0, Zeros::Same)?, 1 << 52);
/// assert_eq!(float_steps(0.1, 0.2, Zeros::Same)?, 1 << 52);
/// assert_eq!(float_steps(0.0, -0.0, Zeros::Same)?, 0);
/// assert_eq!(float_steps(0.0, -0.0, Zeros::Apart)?, -1);
/// assert_eq!(float_steps(f64::MAX, f64::INFINITY, Zeros::Same)?, 1);
/// assert!(float_steps(f64::NAN, 1.0, Zeros::Same).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn float_steps(from: f64, to: f64, zeros: Zeros) -> Result<i128, Error> {
    let start = place(from, zeros)?;
    Ok(place(to, zeros)? - start)
}

/// Whether `claimed` is [`float_steps`]`(from, to, zeros)`.
///
/// It is written apart from the method and calls nothing of it. Each end is read by its own
/// decoding of the bits into a sign, a binade and a significand, the sign and magnitude form
/// `(−1)^s·m·2^e` of Brent and Zimmermann (2010, §3.1), and the doubles from +0.0 to the end's
/// magnitude are counted binade by binade: `2^52` below the least normal (+0.0 and the
/// subnormals), `2^52` in each normal binade below the end's, then the end's significand less
/// `2^52` within its own, and one more for +∞ past the largest. The count is signed by the end's
/// sign, the zeros as `zeros` says, and the difference held to `claimed`. A NaN end is
/// `OutsideDomain`, as the method refuses it; it refuses nothing else.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_float_steps, Zeros};
///
/// assert!(check_float_steps(-1.0, 1.0, 9_214_364_837_600_034_816, Zeros::Same)?);
/// assert!(check_float_steps(-1.0, 1.0, 9_214_364_837_600_034_817, Zeros::Apart)?);
/// assert!(!check_float_steps(-1.0, 1.0, 9_214_364_837_600_034_817, Zeros::Same)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_float_steps(from: f64, to: f64, claimed: i128, zeros: Zeros) -> Result<bool, Error> {
    // The doubles from +0.0 to an end, counted binade by binade, signed by the end's sign.
    let counted = |x: f64| -> Result<i128, Error> {
        let bits = x.to_bits();
        let negative = bits >> 63 == 1;
        let biased = i128::from((bits >> 52) & 0x7ff);
        let fraction = i128::from(bits & ((1 << 52) - 1));
        let binade: i128 = 1 << 52;
        let magnitude = match biased {
            0x7ff if fraction != 0 => {
                return Err(Error::OutsideDomain {
                    operation: "the doubles between",
                    reason: "NaN has no place among the doubles".into(),
                })
            }
            // +∞: the places below the least normal, the 2045 binades below the largest's, the
            // largest's significand, 2^53 − 1, less 2^52 within its own, and one place more.
            0x7ff => binade + 2045 * binade + (binade - 1) + 1,
            // +0.0 and the subnormals, each 2^−1074 above the last.
            0 => fraction,
            // The places below the least normal, the binades below the end's, and the
            // significand, 2^52 + fraction, less 2^52 within its own.
            _ => {
                let significand = binade + fraction;
                binade + (biased - 1) * binade + (significand - binade)
            }
        };
        Ok(match (negative, zeros) {
            (false, _) => magnitude,
            (true, Zeros::Same) => -magnitude,
            (true, Zeros::Apart) => -magnitude - 1,
        })
    };
    let start = counted(from)?;
    Ok(counted(to)? - start == claimed)
}

/// The exponent `u` of the unit in the last place of a claimed double, `2^u`: `E − 1075` for a
/// biased exponent `E` from 1 to 2046, and −1074 for a subnormal and for either zero (Brent
/// and Zimmermann 2010, §3.1, p. 80: `ulp(x) = β^e` for an integer significand of `n` digits).
fn claim_unit(claimed: f64) -> i64 {
    let biased = (claimed.to_bits() >> 52) & 0x7ff;
    if biased == 0 {
        -1074
    } else {
        biased as i64 - 1075
    }
}

/// The exponent `u` of the unit in the last place of the binade that holds `|v|`, `2^u`:
/// `max(t − 52, −1074)` for `2^t <= |v| < 2^(t+1)`, with the exponent unbounded above, and
/// −1074 for 0.
fn value_unit(v: &WideRational) -> i64 {
    let (p, q) = (&v.numerator.limbs, &v.denominator.limbs);
    if p.is_empty() {
        return -1074;
    }
    // 2^(k−1) < |p|/q < 2^(k+1) for k the difference of the bit lengths; t is k where |p| is at
    // least q·2^k, and k − 1 otherwise.
    let k = v.numerator.bits() as i64 - v.denominator.bits() as i64;
    let at_least = if k >= 0 {
        mag_cmp(p, &shifted_up(q, k as u64)) != Ordering::Less
    } else {
        mag_cmp(&shifted_up(p, k.unsigned_abs()), q) != Ordering::Less
    };
    let t = if at_least { k } else { k - 1 };
    (t - 52).max(-1074)
}

/// The error of the double `claimed` against the exact `value`, in `unit`: the claim's exact
/// value less the value, signed, above zero where the claim lies above the value, an exact
/// fraction in lowest terms; with [`ErrorUnit::ClaimUlp`] over the unit in the last place of the
/// claim, and with [`ErrorUnit::ValueUlp`] over that of the binade holding the value. Its
/// magnitude in the claim's unit is Goldberg's error in units in the last place (1991, "Relative
/// Error and Ulps"); the units are Brent and Zimmermann's (2010, §3.1, p. 80), the value's
/// continued past the largest double with the exponent unbounded, as their rounding is first
/// taken (§3.1.9, p. 88).
///
/// The result is at the value's budget. A claim that is a NaN or an infinity is
/// `OutsideDomain`, as [`WideRational::from_f64`] refuses it; then `BudgetSpent` where the
/// claim's exact value, the error or its quotient by the unit needs more limbs than the value's
/// budget (a claim needs at most 17 a part).
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{float_error, ErrorUnit, WideRational};
///
/// let below_one = WideRational::parse("9007199254740991/9007199254740992", 64)?; // 1 − 2^−53
/// assert_eq!(float_error(&below_one, 1.0, ErrorUnit::ClaimUlp)?.to_string(), "1/2");
/// // The value lies in the binade below the claim's, whose unit is half the claim's.
/// assert_eq!(float_error(&below_one, 1.0, ErrorUnit::ValueUlp)?.to_string(), "1");
/// assert!(float_error(&below_one, f64::INFINITY, ErrorUnit::Exact).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn float_error(
    value: &WideRational,
    claimed: f64,
    unit: ErrorUnit,
) -> Result<WideRational, Error> {
    let budget = value.budget();
    let error = WideRational::from_f64(claimed, budget)?.checked_sub(value)?;
    let unit = match unit {
        ErrorUnit::Exact => return Ok(error),
        ErrorUnit::ClaimUlp => claim_unit(claimed),
        ErrorUnit::ValueUlp => value_unit(value),
    };
    // The error over 2^unit, in lowest terms under the value's budget.
    let (n, d) = (&error.numerator, &error.denominator);
    if unit >= 0 {
        lowest(
            n.negative,
            n.limbs.clone(),
            shifted_up(&d.limbs, unit as u64),
            budget,
        )
    } else {
        lowest(
            n.negative,
            shifted_up(&n.limbs, unit.unsigned_abs()),
            d.limbs.clone(),
            budget,
        )
    }
}

/// Whether `error` is [`float_error`]`(value, claimed, unit)`.
///
/// It is written apart from the method and calls nothing of it. It reads the claim's exact value
/// `m·2^k` by its own decoding of the bits, and the unit as a power `2^u`: for
/// [`ErrorUnit::ClaimUlp`] from that decoding, for [`ErrorUnit::ValueUlp`] from the bit lengths
/// of the value's parts and one comparison with `2^t`, each power of two built by its own
/// squaring. Then, for `value = p/q` and `error = a/b`, it holds `a·q·2^u = b·(m·2^k·q − p)`
/// (with `u = 0` for [`ErrorUnit::Exact`]) by products on magnitudes with no budget, both sides
/// times one power of two that makes every exponent whole, so that it answers for every value
/// the constructors take. A NaN or infinite claim is `OutsideDomain`, as the method refuses it;
/// it refuses nothing else.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{check_float_error, ErrorUnit, WideRational};
///
/// let w = |text: &str| WideRational::parse(text, 64);
/// assert!(check_float_error(&w("1/10")?, 0.1, &w("2/5")?, ErrorUnit::ClaimUlp)?);
/// assert!(!check_float_error(&w("1/10")?, 0.1, &w("2/5")?, ErrorUnit::Exact)?);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn check_float_error(
    value: &WideRational,
    claimed: f64,
    error: &WideRational,
    unit: ErrorUnit,
) -> Result<bool, Error> {
    let bits = claimed.to_bits();
    let negative = bits >> 63 == 1;
    let (biased, fraction) = ((bits >> 52) & 0x7ff, bits & ((1 << 52) - 1));
    if biased == 0x7ff {
        return Err(Error::OutsideDomain {
            operation: "an exact float",
            reason: format!("{claimed} is not a finite number"),
        });
    }
    // The claim (−1)^s·m·2^k, a subnormal or a zero with the least normal's k.
    let (m, k) = if biased == 0 {
        (fraction, -1074)
    } else {
        (fraction | 1 << 52, biased as i64 - 1075)
    };
    let m = if m == 0 { Vec::new() } else { vec![m] };
    // 2^n by squaring.
    let two_to = |n: i64| {
        let (mut out, mut base, mut n) = (vec![1], vec![2], n as u64);
        while n > 0 {
            if n & 1 == 1 {
                out = mag_mul(&out, &base);
            }
            n >>= 1;
            if n > 0 {
                base = mag_mul(&base, &base);
            }
        }
        out
    };
    let (p, q) = (&value.numerator, &value.denominator);
    let u = match unit {
        ErrorUnit::Exact => 0,
        ErrorUnit::ClaimUlp => k,
        ErrorUnit::ValueUlp if p.limbs.is_empty() => -1074,
        ErrorUnit::ValueUlp => {
            // 2^(j−1) < |p|/q < 2^(j+1) for j the difference of the bit lengths, and t = j where
            // |p| is at least q·2^j, j − 1 otherwise.
            let length = |limbs: &[u64]| {
                64 * limbs.len() as i64
                    - limbs.last().map_or(0, |top| i64::from(top.leading_zeros()))
            };
            let j = length(&p.limbs) - length(&q.limbs);
            let at_least = if j >= 0 {
                mag_cmp(&p.limbs, &mag_mul(&q.limbs, &two_to(j))) != Ordering::Less
            } else {
                mag_cmp(&mag_mul(&p.limbs, &two_to(-j)), &q.limbs) != Ordering::Less
            };
            (if at_least { j } else { j - 1 } - 52).max(-1074)
        }
    };
    // a·q·2^(u+s) = b·(m·q·2^(k+s) − p·2^s), with s making every exponent whole.
    let s = 0.max(-u).max(-k);
    let (a, b) = (&error.numerator, &error.denominator);
    let left = mag_mul(&mag_mul(&a.limbs, &q.limbs), &two_to(u + s));
    let claim = mag_mul(&mag_mul(&m, &q.limbs), &two_to(k + s));
    let (difference_negative, difference) = signed_add(
        negative,
        &claim,
        !p.negative,
        &mag_mul(&p.limbs, &two_to(s)),
    );
    let right = mag_mul(&b.limbs, &difference);
    Ok(signed_order((a.negative, &left), (difference_negative, &right)) == Ordering::Equal)
}

/// The most rows of a [`Matrix`], and the most columns: 64.
pub const MAX_ORDER: usize = 64;

/// The most work a [`Matrix`] may ask for: `rows · (columns + rows + 1) · budget` limbs, 2^20, the
/// whole numbers [`solve`] holds at once times the limbs each may hold.
pub const MAX_WORK_LIMBS: usize = 1 << 20;

/// The largest budget of a [`Matrix`]: 1,024 limbs, a quarter of [`MAX_LIMBS`], so that every
/// quantity [`verify_elimination`] and [`verify_solution`] form from a value [`eliminate`] or
/// [`solve`] gives fits the ceiling.
pub const MAX_MATRIX_LIMBS: u32 = MAX_LIMBS / 4;

/// The refusal of a shape or a budget by one of the matrices' operations.
fn shape_refused(operation: &'static str, reason: String) -> Error {
    Error::OutsideDomain { operation, reason }
}

/// The budget of a matrix or an elimination, where it is 1 to [`MAX_MATRIX_LIMBS`].
fn matrix_budget(budget: u32, operation: &'static str) -> Result<u32, Error> {
    if (1..=MAX_MATRIX_LIMBS).contains(&budget) {
        Ok(budget)
    } else {
        Err(shape_refused(
            operation,
            format!("a matrix's budget is 1 to {MAX_MATRIX_LIMBS} limbs, and {budget} was given"),
        ))
    }
}

/// Each fraction at `budget`, or `BudgetSpent` where a part needs more limbs.
fn held_at(values: &[WideRational], budget: u32) -> Result<Vec<WideRational>, Error> {
    values.iter().map(|x| x.with_budget(budget)).collect()
}

/// Which row of the pivot column a step of [`eliminate`] or [`solve`] takes. The column is not a
/// choice: it is the first, after the last pivot's, that holds an entry not zero in a row not yet
/// taken.
///
/// The rank, the pivot columns, the reduced rows, the null space and the determinant do not depend
/// on the rule, nor does the point [`solve`] gives; the pivot rows, the factors `lower` and
/// `upper`, a refuting combination and a refusal past the budget do. `FewestBits` is the crate's
/// own rule. The default is `First`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{eliminate, Matrix, Pivot, WideRational};
///
/// let w = |text: &str| WideRational::parse(text, 4);
/// let a = Matrix::new(2, 2, vec![w("6")?, w("1")?, w("1")?, w("2")?], 4)?;
/// let (first, fewest) = (eliminate(&a, Pivot::First)?, eliminate(&a, Pivot::FewestBits)?);
/// assert_eq!((first.pivot_rows(), fewest.pivot_rows()), (&[0, 1][..], &[1, 0][..]));
/// assert_eq!((first.reduced(), first.determinant()), (fewest.reduced(), fewest.determinant()));
/// assert_eq!(first.determinant().map(ToString::to_string), Some("11".to_string()));
/// assert_eq!(Pivot::default(), Pivot::First);
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Pivot {
    /// The first row not yet taken whose entry in the pivot column is not zero.
    #[default]
    First,
    /// The row not yet taken whose entry in the pivot column, a whole number held, has the fewest
    /// bits; of those, the first.
    FewestBits,
}

impl crate::Choice for Pivot {
    const OPERATION: &'static str = "a pivot rule";
    const ALL: &'static [Self] = &[Self::First, Self::FewestBits];
    const WORDS: &'static [&'static str] = &["first", "fewest_bits"];
}

/// A matrix of wide fractions, every entry held at one budget of at most [`MAX_MATRIX_LIMBS`].
///
/// At most [`MAX_ORDER`] rows and columns, and `rows · (columns + rows + 1) · budget` at most
/// [`MAX_WORK_LIMBS`]. Equality goes by the shape and the numbers; the budget is not part of the
/// value, nor of its bytes.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{Matrix, WideRational};
/// use fastwsp::Error;
///
/// let w = |text: &str| WideRational::parse(text, 2);
/// let a = Matrix::new(1, 2, vec![w("1/2")?, w("-3")?], 2)?;
/// assert_eq!((a.rows(), a.columns(), a.budget()), (1, 2, 2));
/// assert_eq!(a.entry(0, 1), Some(&w("-3")?));
/// assert_eq!(a.entry(1, 0), None);
/// assert!(matches!(Matrix::new(1, 2, vec![w("1")?], 2), Err(Error::OutsideDomain { .. })));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Matrix {
    rows: usize,
    columns: usize,
    entries: Vec<WideRational>,
    budget: u32,
}

impl Matrix {
    /// The `rows × columns` matrix of `entries`, row by row, under `budget` limbs. Refused with
    /// `OutsideDomain`, operation "a wide matrix", in this order: a budget outside `1 ..=`
    /// [`MAX_MATRIX_LIMBS`]; more than [`MAX_ORDER`] rows or columns; `entries` not
    /// `rows · columns` long; and `rows · (columns + rows + 1) · budget` past [`MAX_WORK_LIMBS`].
    /// An entry that needs more limbs than the budget is `BudgetSpent`.
    pub fn new(
        rows: usize,
        columns: usize,
        entries: Vec<WideRational>,
        budget: u32,
    ) -> Result<Self, Error> {
        const OPERATION: &str = "a wide matrix";
        let budget = matrix_budget(budget, OPERATION)?;
        if rows > MAX_ORDER || columns > MAX_ORDER {
            return Err(shape_refused(
                OPERATION,
                format!("a matrix has at most {MAX_ORDER} rows and columns, and {rows} × {columns} was given"),
            ));
        }
        if entries.len() != rows * columns {
            return Err(shape_refused(
                OPERATION,
                format!(
                    "a {rows} × {columns} matrix has {} entries, and {} were given",
                    rows * columns,
                    entries.len()
                ),
            ));
        }
        let work = rows * (columns + rows + 1) * budget as usize;
        if work > MAX_WORK_LIMBS {
            return Err(shape_refused(
                OPERATION,
                format!(
                    "a {rows} × {columns} matrix at a budget of {budget} limbs asks for {work} limbs of work, past {MAX_WORK_LIMBS}"
                ),
            ));
        }
        Ok(Self {
            rows,
            columns,
            entries: held_at(&entries, budget)?,
            budget,
        })
    }

    /// The number of rows.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// The number of columns.
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// The number of limbs each part of an entry may hold.
    pub fn budget(&self) -> u32 {
        self.budget
    }

    /// The entry at `(row, column)`, or `None` outside the matrix.
    pub fn entry(&self, row: usize, column: usize) -> Option<&WideRational> {
        (row < self.rows && column < self.columns)
            .then(|| &self.entries[row * self.columns + column])
    }

    /// The canonical bytes: the line `wide matrix <rows> <columns>`, padded with spaces so that it
    /// and its line feed fill a multiple of 8 bytes, then the bytes of every entry, row by row.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = head(format!("wide matrix {} {}", self.rows, self.columns)).into_bytes();
        for x in &self.entries {
            out.extend_from_slice(&x.bytes());
        }
        out
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(&self.bytes());
        hex(&hasher.finish())
    }
}

impl PartialEq for Matrix {
    fn eq(&self, o: &Self) -> bool {
        self.rows == o.rows && self.columns == o.columns && self.entries == o.entries
    }
}

impl Eq for Matrix {}

/// What [`eliminate`] gives and [`verify_elimination`] checks: the rank, the pivot rows in the
/// order taken and the pivot columns, increasing; the factors of the pivot rows, `lower`
/// (`rank × rank`, 1 on its diagonal and 0 above it) and `upper` (`rank × columns`, row `k` 0
/// before its pivot column and not 0 at it), with `lower · upper` the pivot rows of the matrix; the
/// reduced rows (`rank × columns`, the identity on the pivot columns), of which every row of the
/// matrix is a combination; and, for a square matrix, the determinant.
///
/// The constructor tests the shapes alone; whether the value belongs to a matrix is the
/// checker's. Equality goes by every field but the budget.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{eliminate, Matrix, Pivot, WideRational};
///
/// let w = |n: i64| WideRational::parse(&n.to_string(), 4);
/// let a = Matrix::new(3, 3, (1..=9).map(w).collect::<Result<_, _>>()?, 4)?;
/// let e = eliminate(&a, Pivot::First)?;
/// assert_eq!((e.rank(), e.pivot_rows(), e.pivot_columns()), (2, &[0, 1][..], &[0, 1][..]));
/// let reduced: Vec<String> = e.reduced().iter().map(ToString::to_string).collect();
/// assert_eq!(reduced, ["1", "0", "-1", "0", "1", "2"]);
/// let null: Vec<Vec<String>> =
///     e.null_space().iter().map(|v| v.iter().map(ToString::to_string).collect()).collect();
/// assert_eq!(null, [["1", "-2", "1"]]);
/// assert_eq!(e.determinant().map(ToString::to_string), Some("0".to_string()));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Elimination {
    rows: usize,
    columns: usize,
    pivot_rows: Vec<usize>,
    pivot_columns: Vec<usize>,
    lower: Vec<WideRational>,
    upper: Vec<WideRational>,
    reduced: Vec<WideRational>,
    determinant: Option<WideRational>,
    budget: u32,
}

impl Elimination {
    /// A claimed elimination of a `rows × columns` matrix, as given: [`verify_elimination`] says
    /// whether it belongs to a matrix. Refused with `OutsideDomain`, operation "a wide
    /// elimination": more than [`MAX_ORDER`] rows or columns; pivot rows and pivot columns of
    /// different lengths; a pivot row repeated or not below `rows`; pivot columns not rising or not
    /// below `columns`; `lower` not `rank · rank` long, or `upper` or `reduced` not
    /// `rank · columns`; a determinant given for a matrix that is not square or missing for one
    /// that is; and a budget outside `1 ..=` [`MAX_MATRIX_LIMBS`]. An entry that needs more limbs
    /// than the budget is `BudgetSpent`.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        rows: usize,
        columns: usize,
        pivot_rows: Vec<usize>,
        pivot_columns: Vec<usize>,
        lower: Vec<WideRational>,
        upper: Vec<WideRational>,
        reduced: Vec<WideRational>,
        determinant: Option<WideRational>,
        budget: u32,
    ) -> Result<Self, Error> {
        const OPERATION: &str = "a wide elimination";
        let refused = |reason: String| Err(shape_refused(OPERATION, reason));
        let budget = matrix_budget(budget, OPERATION)?;
        if rows > MAX_ORDER || columns > MAX_ORDER {
            return refused(format!(
                "a matrix has at most {MAX_ORDER} rows and columns, and {rows} × {columns} was given"
            ));
        }
        let rank = pivot_rows.len();
        if pivot_columns.len() != rank {
            return refused(format!(
                "{rank} pivot rows and {} pivot columns",
                pivot_columns.len()
            ));
        }
        let mut seen = vec![false; rows];
        for &i in &pivot_rows {
            if i >= rows || std::mem::replace(&mut seen[i], true) {
                return refused(format!(
                    "the pivot row {i} is repeated or not a row of {rows}"
                ));
            }
        }
        let rising = pivot_columns.windows(2).all(|pair| pair[0] < pair[1]);
        if !rising || pivot_columns.last().is_some_and(|&c| c >= columns) {
            return refused(format!(
                "the pivot columns {pivot_columns:?} do not rise below {columns}"
            ));
        }
        if lower.len() != rank * rank
            || upper.len() != rank * columns
            || reduced.len() != rank * columns
        {
            return refused(format!(
                "lower has {} entries, upper {} and reduced {}, where a rank of {rank} and {columns} columns ask for {}, {} and {}",
                lower.len(),
                upper.len(),
                reduced.len(),
                rank * rank,
                rank * columns,
                rank * columns
            ));
        }
        if determinant.is_some() != (rows == columns) {
            return refused(format!(
                "a determinant is given exactly for a square matrix, and this one is {rows} × {columns}"
            ));
        }
        Ok(Self {
            rows,
            columns,
            pivot_rows,
            pivot_columns,
            lower: held_at(&lower, budget)?,
            upper: held_at(&upper, budget)?,
            reduced: held_at(&reduced, budget)?,
            determinant: determinant.map(|d| d.with_budget(budget)).transpose()?,
            budget,
        })
    }

    /// The number of rows of the matrix.
    pub fn rows(&self) -> usize {
        self.rows
    }

    /// The number of columns of the matrix.
    pub fn columns(&self) -> usize {
        self.columns
    }

    /// The number of limbs each part of an entry may hold.
    pub fn budget(&self) -> u32 {
        self.budget
    }

    /// The rank: the number of pivots.
    pub fn rank(&self) -> usize {
        self.pivot_rows.len()
    }

    /// The pivot rows, in the order they were taken.
    pub fn pivot_rows(&self) -> &[usize] {
        &self.pivot_rows
    }

    /// The pivot columns, increasing.
    pub fn pivot_columns(&self) -> &[usize] {
        &self.pivot_columns
    }

    /// `lower`, `rank × rank`, row by row.
    pub fn lower(&self) -> &[WideRational] {
        &self.lower
    }

    /// `upper`, `rank × columns`, row by row.
    pub fn upper(&self) -> &[WideRational] {
        &self.upper
    }

    /// The reduced rows, `rank × columns`, row by row.
    pub fn reduced(&self) -> &[WideRational] {
        &self.reduced
    }

    /// The determinant: `Some` exactly for a square matrix.
    pub fn determinant(&self) -> Option<&WideRational> {
        self.determinant.as_ref()
    }

    /// A basis of the null space, read from the reduced rows: for each column `f` that is not a
    /// pivot column, increasing, the vector that is 1 at `f`, 0 at every other column that is not a
    /// pivot column, and minus the reduced row's entry at `f` at each pivot column.
    pub fn null_space(&self) -> Vec<Vec<WideRational>> {
        let n = self.columns;
        let mut pivot_of = vec![None; n];
        for (k, &c) in self.pivot_columns.iter().enumerate() {
            pivot_of[c] = Some(k);
        }
        let whole = |v: u64| WideRational::integer(&WideInteger::small(v, self.budget));
        (0..n)
            .filter(|&f| pivot_of[f].is_none())
            .map(|f| {
                (0..n)
                    .map(|g| match pivot_of[g] {
                        Some(k) => self.reduced[k * n + f].negated(),
                        None => whole(u64::from(g == f)),
                    })
                    .collect()
            })
            .collect()
    }

    /// The canonical bytes: the line `wide elimination <rows> <columns> <rank> <d>`, `d` 1 where a
    /// determinant follows and 0 where none does, padded with spaces so that it and its line feed
    /// fill a multiple of 8 bytes; the pivot rows in the order taken and then the pivot columns,
    /// each a `u64` little-endian; then the bytes of the entries of `lower`, of `upper` and of the
    /// reduced rows, row by row, and of the determinant.
    pub fn bytes(&self) -> Vec<u8> {
        let mut out = head(format!(
            "wide elimination {} {} {} {}",
            self.rows,
            self.columns,
            self.rank(),
            u8::from(self.determinant.is_some())
        ))
        .into_bytes();
        for &i in self.pivot_rows.iter().chain(&self.pivot_columns) {
            out.extend_from_slice(&(i as u64).to_le_bytes());
        }
        for x in self
            .lower
            .iter()
            .chain(&self.upper)
            .chain(&self.reduced)
            .chain(&self.determinant)
        {
            out.extend_from_slice(&x.bytes());
        }
        out
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(&self.bytes());
        hex(&hasher.finish())
    }
}

impl PartialEq for Elimination {
    fn eq(&self, o: &Self) -> bool {
        self.rows == o.rows
            && self.columns == o.columns
            && self.pivot_rows == o.pivot_rows
            && self.pivot_columns == o.pivot_columns
            && self.lower == o.lower
            && self.upper == o.upper
            && self.reduced == o.reduced
            && self.determinant == o.determinant
    }
}

impl Eq for Elimination {}

/// What [`solve`] gives and [`verify_solution`] checks: a point `x` with `A x = b`, one entry a
/// column, or a combination `y` of the equations with `y A = 0` and `y b ≠ 0`, one entry a row,
/// which proves that no point exists.
///
/// Its budget is the smallest of its entries' budgets, [`MAX_LIMBS`] when it has none. Equality
/// goes by the kind and the numbers.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{solve, verify_solution, Matrix, Pivot, Solution, WideRational};
///
/// let w = |n: i64| WideRational::parse(&n.to_string(), 4);
/// // Dantzig (1963, p. 71): x1 + x2 + x3 = 5 and x1 + x2 + x3 = 4 give 0 = 1.
/// let a = Matrix::new(2, 3, vec![w(1)?; 6], 4)?;
/// let b = [w(5)?, w(4)?];
/// let answer = solve(&a, &b, Pivot::First)?;
/// assert_eq!(answer, Solution::refuted(vec![w(1)?, w(-1)?]));
/// assert!(verify_solution(&a, &b, &answer)?.is_empty());
/// assert!(!verify_solution(&a, &b, &Solution::solved(vec![w(5)?, w(0)?, w(0)?]))?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Solution {
    solved: bool,
    vector: Vec<WideRational>,
    budget: u32,
}

impl Solution {
    fn of(solved: bool, vector: Vec<WideRational>) -> Self {
        let budget = vector
            .iter()
            .map(WideRational::budget)
            .min()
            .unwrap_or(MAX_LIMBS);
        Self {
            solved,
            vector,
            budget,
        }
    }

    /// A claimed point, one entry a column. It refuses nothing.
    pub fn solved(x: Vec<WideRational>) -> Self {
        Self::of(true, x)
    }

    /// A claimed combination of the equations, one entry a row. It refuses nothing.
    pub fn refuted(y: Vec<WideRational>) -> Self {
        Self::of(false, y)
    }

    /// Whether it is a point.
    pub fn is_solved(&self) -> bool {
        self.solved
    }

    /// The point, where it is one.
    pub fn point(&self) -> Option<&[WideRational]> {
        self.solved.then_some(&self.vector[..])
    }

    /// The combination, where it is one.
    pub fn combination(&self) -> Option<&[WideRational]> {
        (!self.solved).then_some(&self.vector[..])
    }

    /// The smallest of its entries' budgets, [`MAX_LIMBS`] when it has none.
    pub fn budget(&self) -> u32 {
        self.budget
    }

    /// The canonical bytes: the line `wide solution <kind> <length>`, `kind` `x` for a point and
    /// `y` for a combination, padded with spaces so that it and its line feed fill a multiple of 8
    /// bytes, then the bytes of every entry.
    pub fn bytes(&self) -> Vec<u8> {
        let kind = if self.solved { 'x' } else { 'y' };
        let mut out = head(format!("wide solution {kind} {}", self.vector.len())).into_bytes();
        for x in &self.vector {
            out.extend_from_slice(&x.bytes());
        }
        out
    }

    /// The SHA-256 of the bytes, in lowercase hex.
    pub fn digest(&self) -> String {
        let mut hasher = Sha256::new();
        hasher.update(&self.bytes());
        hex(&hasher.finish())
    }
}

impl PartialEq for Solution {
    fn eq(&self, o: &Self) -> bool {
        self.solved == o.solved && self.vector == o.vector
    }
}

impl Eq for Solution {}

/// The rows of `a`, with `b` beside them where it is given, cleared of their denominators: row `i`
/// times `L_i`, the least common multiple of its denominators, built one denominator at a time;
/// with `b`, the identity of order `rows` set beside, not cleared. The rows held and the `L_i`, or
/// `BudgetSpent` where an `L_i` or a cleared entry needs more limbs than the matrix's budget.
fn cleared_rows(
    a: &Matrix,
    b: Option<&[WideRational]>,
) -> Result<(Vec<Vec<WideInteger>>, Vec<WideInteger>), Error> {
    let (m, n, budget) = (a.rows, a.columns, a.budget);
    let mut held = Vec::with_capacity(m);
    let mut multipliers = Vec::with_capacity(m);
    for i in 0..m {
        let row: Vec<&WideRational> = a.entries[i * n..(i + 1) * n]
            .iter()
            .chain(b.map(|b| &b[i]))
            .collect();
        let mut lcm = vec![1u64];
        for x in &row {
            let d = &x.denominator.limbs;
            let common = mag_gcd(&lcm, d);
            let part = if common == [1] {
                lcm
            } else {
                long_division(&lcm, &common, 64).quotient
            };
            lcm = mag_mul(&part, d);
        }
        let multiplier = WideInteger::from_parts(false, lcm, budget)?;
        let mut cleared = Vec::with_capacity(row.len() + if b.is_some() { m } else { 0 });
        for x in &row {
            let share = long_division(&multiplier.limbs, &x.denominator.limbs, 64).quotient;
            cleared.push(WideInteger::from_parts(
                x.numerator.negative,
                mag_mul(&x.numerator.limbs, &share),
                budget,
            )?);
        }
        if b.is_some() {
            cleared.extend((0..m).map(|k| WideInteger::small(u64::from(k == i), budget)));
        }
        held.push(cleared);
        multipliers.push(multiplier);
    }
    Ok((held, multipliers))
}

/// What the elimination leaves: the numbers held at the end, row by row; the pivots in the order
/// taken, with their values `p_1 .. p_rank`; and, where asked, each pivot row as held before its
/// step over the first `eligible` columns, and each pivot column as every row held it then.
struct Run {
    held: Vec<Vec<WideInteger>>,
    pivot_rows: Vec<usize>,
    pivot_columns: Vec<usize>,
    pivots: Vec<WideInteger>,
    rows_before: Vec<Vec<WideInteger>>,
    columns_before: Vec<Vec<WideInteger>>,
}

/// The elimination free of fractions on rows of whole numbers, with pivots in the first `eligible`
/// columns: step `k` takes the first column after the last pivot's with an entry not zero in a row
/// not yet taken, and in it the row `pivot` names, its entry `p_k`; then every other row, pivot
/// rows included, becomes `(W(i, j)·p_k − W(i, c_k)·W(r_k, j)) / p_(k−1)`, entry by entry, the
/// division exact, `p_0 = 1`. Each number held is a minor of the rows, so each division is exact;
/// the products on the way are formed with no budget, and a number held that needs more limbs than
/// `budget` is `BudgetSpent`.
fn run_elimination(
    mut held: Vec<Vec<WideInteger>>,
    eligible: usize,
    pivot: Pivot,
    budget: u32,
    keep: bool,
) -> Result<Run, Error> {
    let m = held.len();
    let mut taken = vec![false; m];
    let mut run = Run {
        held: Vec::new(),
        pivot_rows: Vec::new(),
        pivot_columns: Vec::new(),
        pivots: Vec::new(),
        rows_before: Vec::new(),
        columns_before: Vec::new(),
    };
    let (mut before, mut before_negative) = (vec![1u64], false);
    let mut from = 0;
    while let Some((r, c)) = (from..eligible).find_map(|c| {
        let candidates = (0..m).filter(|&i| !taken[i] && held[i][c].signum() != 0);
        match pivot {
            Pivot::First => candidates.min(),
            Pivot::FewestBits => candidates.min_by_key(|&i| held[i][c].bits()),
        }
        .map(|r| (r, c))
    }) {
        let row = held[r].clone();
        let p = row[c].clone();
        if keep {
            run.rows_before.push(row[..eligible].to_vec());
            run.columns_before
                .push(held.iter().map(|h| h[c].clone()).collect());
        }
        for (i, line) in held.iter_mut().enumerate() {
            if i == r {
                continue;
            }
            let factor = line[c].clone();
            for (x, y) in line.iter_mut().zip(&row) {
                let left = mag_mul(&x.limbs, &p.limbs);
                let right = mag_mul(&factor.limbs, &y.limbs);
                let (negative, numerator) = signed_add(
                    x.negative != p.negative,
                    &left,
                    factor.negative == y.negative,
                    &right,
                );
                let quotient = if before == [1] {
                    numerator
                } else {
                    long_division(&numerator, &before, 64).quotient
                };
                *x = WideInteger::from_parts(negative != before_negative, quotient, budget)?;
            }
        }
        taken[r] = true;
        (before, before_negative) = (p.limbs.clone(), p.negative);
        run.pivot_rows.push(r);
        run.pivot_columns.push(c);
        run.pivots.push(p);
        from = c + 1;
    }
    run.held = held;
    Ok(run)
}

/// `numerator / denominator` of two signed magnitudes in lowest terms at `budget`, or
/// `BudgetSpent` where a reduced part needs more limbs.
fn fraction_of(
    numerator: (bool, Vec<u64>),
    denominator: (bool, &[u64]),
    budget: u32,
) -> Result<WideRational, Error> {
    lowest(
        numerator.0 != denominator.0,
        numerator.1,
        denominator.1.to_vec(),
        budget,
    )
}

/// The rank, the null space and the determinant of `a`, with the factors and the reduced rows
/// that prove them, by elimination free of fractions under the pivot rule `pivot`.
///
/// Each row is cleared of its denominators, multiplied by `L_i`, the least common multiple of
/// them; then step `k` takes as pivot the first column after the last pivot's with an entry not
/// zero in a row not yet taken, and in it the row [`Pivot`] names, its entry `p_k`, and every
/// other row, pivot rows included, becomes `(W(i, j)·p_k − W(i, c_k)·W(r_k, j)) / p_(k−1)`, the
/// division exact, `p_0 = 1`, so that every whole number held is a minor of the cleared rows. Row
/// `k` of `upper` is the row `r_k` as held before step `k`, over `p_(k−1)·L_(r_k)`; `lower[t][k]`,
/// `t > k`, is the number held at `(r_t, c_k)` before step `k`, times `L_(r_k)`, over
/// `p_k·L_(r_t)`; the reduced row `t` is the row `r_t` at the end over `p_rank`. A square
/// matrix's determinant is 0 where the rank falls short, and otherwise the product of the diagonal
/// of `upper` with the sign of the order of the pivot rows.
///
/// `BudgetSpent { budget }`, the matrix's budget, exactly where an `L_i`, a cleared entry, a
/// whole number held at any step, a reduced part of an entry of `lower`, `upper` or the reduced
/// rows, or, for a square matrix of full rank, a reduced part of a product of the first `s`
/// entries of `upper`'s diagonal needs more limbs than the budget. The products on the way are
/// formed with no budget, and nothing partial is returned.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{eliminate, verify_elimination, Matrix, Pivot, WideRational};
///
/// let w = |text: &str| WideRational::parse(text, 4);
/// // A row that starts with zero: the pivot of the first column is in the third row.
/// let a = Matrix::new(3, 3, ["0", "1", "2", "0", "3", "4", "5", "6", "7"].map(w).into_iter().collect::<Result<_, _>>()?, 4)?;
/// let e = eliminate(&a, Pivot::First)?;
/// assert_eq!((e.rank(), e.pivot_rows()), (3, &[2, 0, 1][..]));
/// assert_eq!(e.determinant(), Some(&w("-10")?));
/// assert!(verify_elimination(&a, &e)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn eliminate(a: &Matrix, pivot: Pivot) -> Result<Elimination, Error> {
    let (n, budget) = (a.columns, a.budget);
    let (held, multipliers) = cleared_rows(a, None)?;
    let Run {
        held,
        pivot_rows,
        pivot_columns,
        pivots,
        rows_before,
        columns_before,
    } = run_elimination(held, n, pivot, budget, true)?;
    let rank = pivot_rows.len();
    let one = [1u64];
    let last = pivots
        .last()
        .map_or((false, &one[..]), |p| (p.negative, &p.limbs[..]));
    let mut upper = Vec::with_capacity(rank * n);
    for (k, row) in rows_before.into_iter().enumerate() {
        // p_(k−1)·L_(r_k), p_0 = 1.
        let (negative, before) = match k {
            0 => (false, one.to_vec()),
            _ => (pivots[k - 1].negative, pivots[k - 1].limbs.clone()),
        };
        let below = mag_mul(&before, &multipliers[pivot_rows[k]].limbs);
        for x in row {
            upper.push(fraction_of(
                (x.negative, x.limbs),
                (negative, &below),
                budget,
            )?);
        }
    }
    let mut lower = Vec::with_capacity(rank * rank);
    for (t, &i) in pivot_rows.iter().enumerate() {
        for k in 0..rank {
            lower.push(match k.cmp(&t) {
                Ordering::Less => {
                    let x = &columns_before[k][i];
                    let above = mag_mul(&x.limbs, &multipliers[pivot_rows[k]].limbs);
                    let below = mag_mul(&pivots[k].limbs, &multipliers[i].limbs);
                    fraction_of((x.negative, above), (pivots[k].negative, &below), budget)?
                }
                Ordering::Equal => WideRational::integer(&WideInteger::small(1, budget)),
                Ordering::Greater => WideRational::integer(&WideInteger::small(0, budget)),
            });
        }
    }
    let mut reduced = Vec::with_capacity(rank * n);
    for &i in &pivot_rows {
        for x in &held[i] {
            reduced.push(fraction_of((x.negative, x.limbs.clone()), last, budget)?);
        }
    }
    let determinant = if a.rows != n {
        None
    } else if rank < n {
        Some(WideRational::integer(&WideInteger::small(0, budget)))
    } else {
        // The product of the diagonal of upper, each partial product under the budget.
        let mut product = WideRational::integer(&WideInteger::small(1, budget));
        for k in 0..n {
            product = product.checked_mul(&upper[k * n + k])?;
        }
        let inversions = (0..n)
            .flat_map(|s| (s + 1..n).map(move |t| (s, t)))
            .filter(|&(s, t)| pivot_rows[s] > pivot_rows[t])
            .count();
        Some(if inversions % 2 == 1 {
            product.negated()
        } else {
            product
        })
    };
    Ok(Elimination {
        rows: a.rows,
        columns: n,
        pivot_rows,
        pivot_columns,
        lower,
        upper,
        reduced,
        determinant,
        budget,
    })
}

/// A solution of `A x = b`, or a combination of the equations that refutes it, by elimination
/// free of fractions on `[A' | b' | I]` under the pivot rule `pivot`, its pivots in the first
/// `columns + 1` columns: each row of `A` with `b`'s entry cleared of its denominators, and the
/// identity of order `rows` set beside.
///
/// Where the column of `b` is not a pivot column, the point `x` is the reduced rows' entry in that
/// column at each pivot column and 0 at every other, and `A x = b`. Where it is, pivot `k`, the
/// combination `y` is read from the identity's columns of the row `r_k`, `y_i` the number held at
/// `(r_k, columns + 1 + i)` times `L_i` over `p_k`, and `y A = 0` with `y b = 1`: no point exists
/// (Dantzig 1963, §4-1). Exactly one of the two is given. A matrix of no row gives the point 0.
///
/// Refused: `b` not `rows` long, `OutsideDomain`, operation "a wide solution"; an entry of `b`
/// past the matrix's budget, `BudgetSpent`; then `BudgetSpent { budget }` exactly where an `L_i`,
/// a cleared entry, a whole number held at any step or a reduced part of an entry of `x` or `y`
/// needs more limbs than the budget. Nothing partial is returned.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{solve, verify_solution, Matrix, Pivot, Solution, WideRational};
///
/// let w = |n: i64| WideRational::parse(&n.to_string(), 4);
/// // Dantzig (1963, p. 72): x1 − x2 + x3 = 2 and 2x1 + x2 − x3 = 7, with x3 = 0.
/// let a = Matrix::new(2, 3, vec![w(1)?, w(-1)?, w(1)?, w(2)?, w(1)?, w(-1)?], 4)?;
/// let b = [w(2)?, w(7)?];
/// let answer = solve(&a, &b, Pivot::First)?;
/// assert_eq!(answer, Solution::solved(vec![w(3)?, w(1)?, w(0)?]));
/// assert!(verify_solution(&a, &b, &answer)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn solve(a: &Matrix, b: &[WideRational], pivot: Pivot) -> Result<Solution, Error> {
    let (m, n, budget) = (a.rows, a.columns, a.budget);
    if b.len() != m {
        return Err(shape_refused(
            "a wide solution",
            format!(
                "a matrix of {m} rows takes a right-hand side of {m}, and {} was given",
                b.len()
            ),
        ));
    }
    let b = held_at(b, budget)?;
    let (held, multipliers) = cleared_rows(a, Some(&b))?;
    let run = run_elimination(held, n + 1, pivot, budget, false)?;
    let one = [1u64];
    let last = run
        .pivots
        .last()
        .map_or((false, &one[..]), |p| (p.negative, &p.limbs[..]));
    if let (Some(&c), Some(&row)) = (run.pivot_columns.last(), run.pivot_rows.last()) {
        if c == n {
            let mut y = Vec::with_capacity(m);
            for (x, l) in run.held[row][n + 1..].iter().zip(&multipliers) {
                y.push(fraction_of(
                    (x.negative, mag_mul(&x.limbs, &l.limbs)),
                    last,
                    budget,
                )?);
            }
            return Ok(Solution::refuted(y));
        }
    }
    let mut x = vec![WideRational::integer(&WideInteger::small(0, budget)); n];
    for (&c, &i) in run.pivot_columns.iter().zip(&run.pivot_rows) {
        let h = &run.held[i][n];
        x[c] = fraction_of((h.negative, h.limbs.clone()), last, budget)?;
    }
    Ok(Solution::solved(x))
}

/// The sum, in order, of the products of the pairs, each factor restated at [`MAX_LIMBS`]: `None`
/// for the empty sum, `BudgetSpent { budget: 4096 }` where a reduced part passes the ceiling. The
/// checkers' own.
fn sum_of_products<'a>(
    pairs: impl Iterator<Item = (&'a WideRational, &'a WideRational)>,
) -> Result<Option<WideRational>, Error> {
    let mut sum: Option<WideRational> = None;
    for (x, y) in pairs {
        let term = x
            .with_budget(MAX_LIMBS)?
            .checked_mul(&y.with_budget(MAX_LIMBS)?)?;
        sum = Some(match sum {
            None => term,
            Some(s) => s.checked_add(&term)?,
        });
    }
    Ok(sum)
}

/// Whether a sum, `None` being zero, is the fraction `target`. The checkers' own.
fn sum_is(sum: Option<&WideRational>, target: &WideRational) -> bool {
    sum.map_or(target.numerator().signum() == 0, |s| s == target)
}

/// The reasons `claimed` is not an elimination of `a`, empty where it is one.
///
/// It is written apart from [`eliminate`] and calls nothing of it, using only the number types'
/// own arithmetic and order on values restated at [`MAX_LIMBS`]. The steps run in this order and
/// the first reason found ends the check: (1) the shapes, by the checker's own comparisons; (2) the
/// structure, `lower` 1 on its diagonal and 0 above it, row `k` of `upper` 0 before its pivot
/// column and not 0 at it, the reduced rows the identity on the pivot columns; (3)
/// `lower · upper` is the pivot rows of `a`, each sum taken in order; (4) every row of `a` is its
/// entries in the pivot columns times the reduced rows; (5) for a square `a`, the determinant is 0
/// where the rank falls short, and otherwise the product of `upper`'s diagonal with the sign of the
/// order of the pivot rows, 1 for the `0 × 0` matrix.
///
/// A value that passes proves the rank, the null space [`Elimination::null_space`] reads and the
/// determinant, whatever rows were taken. Where a quantity passes the ceiling, which only a forged
/// value can need, the answer is `BudgetSpent { budget: 4096 }`: nothing is accepted unchecked.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{eliminate, verify_elimination, Elimination, Matrix, Pivot, WideRational};
///
/// let w = |n: i64| WideRational::parse(&n.to_string(), 4);
/// let a = Matrix::new(2, 2, vec![w(1)?, w(2)?, w(3)?, w(4)?], 4)?;
/// let e = eliminate(&a, Pivot::First)?;
/// assert!(verify_elimination(&a, &e)?.is_empty());
/// // The same value with its determinant changed is refused, with its reason.
/// let forged = Elimination::new(2, 2, e.pivot_rows().to_vec(), e.pivot_columns().to_vec(),
///     e.lower().to_vec(), e.upper().to_vec(), e.reduced().to_vec(), Some(w(2)?), 4)?;
/// assert_eq!(verify_elimination(&a, &forged)?.len(), 1);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_elimination(a: &Matrix, claimed: &Elimination) -> Result<Vec<String>, Error> {
    let reason = |text: String| Ok(vec![text]);
    let (m, n) = (a.rows(), a.columns());
    let e = claimed;
    // (1) The shapes.
    if e.rows != m || e.columns != n {
        return reason(format!(
            "the elimination is of a {} × {} matrix, and the matrix is {m} × {n}",
            e.rows, e.columns
        ));
    }
    let (rows, columns) = (&e.pivot_rows, &e.pivot_columns);
    let r = rows.len();
    if columns.len() != r {
        return reason(format!(
            "{r} pivot rows and {} pivot columns",
            columns.len()
        ));
    }
    for (k, &i) in rows.iter().enumerate() {
        if i >= m || rows[..k].contains(&i) {
            return reason(format!("the pivot row {i} is repeated or not a row of {m}"));
        }
    }
    for (k, &c) in columns.iter().enumerate() {
        if c >= n || (k > 0 && columns[k - 1] >= c) {
            return reason(format!("the pivot columns do not rise below {n} at {c}"));
        }
    }
    if e.lower.len() != r * r || e.upper.len() != r * n || e.reduced.len() != r * n {
        return reason("the factors and the reduced rows are not of the rank's shape".into());
    }
    if e.determinant.is_some() != (m == n) {
        return reason("a determinant is given exactly for a square matrix".into());
    }
    // (2) The structure, with no arithmetic.
    let zero = |x: &WideRational| x.numerator().signum() == 0;
    let one = |x: &WideRational| x.numerator().signum() > 0 && x.numerator() == x.denominator();
    for t in 0..r {
        for k in t..r {
            let x = &e.lower[t * r + k];
            if !(if k == t { one(x) } else { zero(x) }) {
                return reason(format!(
                    "lower is not 1 on its diagonal and 0 above it at ({t}, {k})"
                ));
            }
        }
    }
    for (k, &c) in columns.iter().enumerate() {
        if (0..c).any(|j| !zero(&e.upper[k * n + j])) || zero(&e.upper[k * n + c]) {
            return reason(format!(
                "row {k} of upper is not 0 before its pivot column {c} and not 0 at it"
            ));
        }
    }
    for k in 0..r {
        for (t, &c) in columns.iter().enumerate() {
            let x = &e.reduced[k * n + c];
            if !(if k == t { one(x) } else { zero(x) }) {
                return reason(format!(
                    "the reduced rows are not the identity on the pivot columns at ({k}, {c})"
                ));
            }
        }
    }
    // (3) lower · upper is the pivot rows of a.
    for (t, &i) in rows.iter().enumerate() {
        for j in 0..n {
            let sum = sum_of_products((0..r).map(|k| (&e.lower[t * r + k], &e.upper[k * n + j])))?;
            if !sum_is(sum.as_ref(), &a.entries[i * n + j]) {
                return reason(format!(
                    "lower · upper is not the matrix's row {i} at column {j}"
                ));
            }
        }
    }
    // (4) Every row of a is its entries in the pivot columns times the reduced rows.
    for i in 0..m {
        for j in 0..n {
            let sum = sum_of_products(
                columns
                    .iter()
                    .enumerate()
                    .map(|(k, &c)| (&a.entries[i * n + c], &e.reduced[k * n + j])),
            )?;
            if !sum_is(sum.as_ref(), &a.entries[i * n + j]) {
                return reason(format!(
                    "the matrix at ({i}, {j}) is not its pivot columns times the reduced rows"
                ));
            }
        }
    }
    // (5) The determinant of a square matrix.
    if let Some(d) = &e.determinant {
        let holds = if r < n {
            zero(d)
        } else {
            let mut product: Option<WideRational> = None;
            for k in 0..n {
                let x = e.upper[k * n + k].with_budget(MAX_LIMBS)?;
                product = Some(match product {
                    None => x,
                    Some(p) => p.checked_mul(&x)?,
                });
            }
            let inversions = (0..n)
                .flat_map(|s| (s + 1..n).map(move |t| (s, t)))
                .filter(|&(s, t)| rows[s] > rows[t])
                .count();
            match product {
                None => one(d),
                Some(p) if inversions % 2 == 1 => p.negated() == *d,
                Some(p) => p == *d,
            }
        };
        if !holds {
            return reason("the determinant is not the one the factors prove".into());
        }
    }
    Ok(Vec::new())
}

/// The reasons `claimed` is not a solution of `A x = b` or a refutation of it, empty where it is
/// one.
///
/// It is written apart from [`solve`] and calls nothing of it, using only the number types' own
/// arithmetic and order on values restated at [`MAX_LIMBS`]. `b` not `rows` long is
/// `OutsideDomain`, operation "a wide solution", as `solve` refuses it. A point must have one
/// entry a column and `A x = b`, row by row; a combination one entry a row, `y A = 0`, column by
/// column, and `y b ≠ 0`, which proves that no point exists (McConnell, Mehlhorn, Näher and
/// Schweitzer 2011, §9.2). The first reason found ends the check. Where a quantity passes the
/// ceiling, which only a forged value can need, the answer is `BudgetSpent { budget: 4096 }`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::wide::{verify_solution, Matrix, Solution, WideRational};
///
/// let w = |text: &str| WideRational::parse(text, 4);
/// let a = Matrix::new(2, 2, ["2", "1", "1", "3"].map(w).into_iter().collect::<Result<_, _>>()?, 4)?;
/// let b = [w("3")?, w("5")?];
/// assert!(verify_solution(&a, &b, &Solution::solved(vec![w("4/5")?, w("7/5")?]))?.is_empty());
/// assert_eq!(verify_solution(&a, &b, &Solution::solved(vec![w("1")?, w("1")?]))?.len(), 1);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_solution(
    a: &Matrix,
    b: &[WideRational],
    claimed: &Solution,
) -> Result<Vec<String>, Error> {
    let (m, n) = (a.rows(), a.columns());
    if b.len() != m {
        return Err(shape_refused(
            "a wide solution",
            format!(
                "a matrix of {m} rows takes a right-hand side of {m}, and {} was given",
                b.len()
            ),
        ));
    }
    let reason = |text: String| Ok(vec![text]);
    let v = &claimed.vector;
    if claimed.solved {
        if v.len() != n {
            return reason(format!("a point of {} entries for {n} columns", v.len()));
        }
        for (i, target) in b.iter().enumerate() {
            let sum = sum_of_products((0..n).map(|j| (&a.entries[i * n + j], &v[j])))?;
            if !sum_is(sum.as_ref(), target) {
                return reason(format!("row {i} of A x is not b's entry"));
            }
        }
    } else {
        if v.len() != m {
            return reason(format!("a combination of {} entries for {m} rows", v.len()));
        }
        for j in 0..n {
            let sum = sum_of_products((0..m).map(|i| (&v[i], &a.entries[i * n + j])))?;
            if sum.as_ref().is_some_and(|s| s.numerator().signum() != 0) {
                return reason(format!("column {j} of y A is not 0"));
            }
        }
        let sum = sum_of_products(v.iter().zip(b))?;
        if sum.is_none_or(|s| s.numerator().signum() == 0) {
            return reason("y b is 0".into());
        }
    }
    Ok(Vec::new())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::hash_map::DefaultHasher;

    const EXTREMES: [i128; 9] = [
        i128::MIN,
        i128::MIN + 1,
        -(1 << 64),
        -1,
        0,
        1,
        1 << 64,
        i128::MAX - 1,
        i128::MAX,
    ];

    fn w(n: i128) -> WideInteger {
        WideInteger::new(n, DEFAULT_LIMBS).unwrap()
    }

    fn p(text: &str) -> WideInteger {
        WideInteger::parse(text, MAX_LIMBS).unwrap()
    }

    fn r(text: &str) -> WideRational {
        WideRational::parse(text, MAX_LIMBS).unwrap()
    }

    fn spent(budget: u32) -> Error {
        Error::BudgetSpent { budget }
    }

    fn outside<T: std::fmt::Debug>(result: Result<T, Error>, operation: &str) {
        match result {
            Err(Error::OutsideDomain { operation: o, .. }) => assert_eq!(o, operation),
            other => panic!("expected OutsideDomain({operation}), got {other:?}"),
        }
    }

    /// Two to the `k`, by doubling.
    fn two_to(k: u32) -> WideInteger {
        let two = WideInteger::new(2, MAX_LIMBS).unwrap();
        (0..k).fold(WideInteger::new(1, MAX_LIMBS).unwrap(), |x, _| {
            x.checked_mul(&two).unwrap()
        })
    }

    /// A fixed sequence of 64-bit words, for the seeded cases: the same on every run.
    struct Words(u64);

    impl Words {
        fn next(&mut self) -> u64 {
            self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut z = self.0;
            z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            z ^ (z >> 31)
        }

        /// A number of at most `limbs` limbs, of either sign, at the ceiling's budget.
        fn wide(&mut self, limbs: usize) -> WideInteger {
            let held = 1 + (self.next() as usize) % limbs;
            let limbs = trim((0..held).map(|_| self.next()).collect());
            WideInteger::from_parts(self.next() & 1 == 1, limbs, MAX_LIMBS).unwrap()
        }
    }

    /// The digits of `n` in base `2^bits`, least significant first.
    fn digits(mut n: u64, bits: u32) -> Vec<u64> {
        let mut out = Vec::new();
        while n > 0 {
            out.push(n & ((1 << bits) - 1));
            n >>= bits;
        }
        out
    }

    /// Every dividend below `dividends` by every divisor of `divisors` at `bits`: each quotient
    /// and remainder against the machine's, and the counts of the two rare steps as
    /// (divisions with an add-back, divisions with a correction, most add-backs, most corrections).
    fn exhaustive(bits: u32, dividends: u64, divisors: std::ops::RangeInclusive<u64>) -> [u32; 4] {
        let mut seen = [0u32; 4];
        for v in divisors {
            for u in 0..dividends {
                let d = divide_digits(&digits(u, bits), &digits(v, bits), bits).unwrap();
                assert_eq!(d.quotient, digits(u / v, bits), "{u} by {v}");
                assert_eq!(d.remainder, digits(u % v, bits), "{u} by {v}");
                seen[0] += u32::from(d.add_backs > 0);
                seen[1] += u32::from(d.corrections > 0);
                seen[2] = seen[2].max(d.add_backs);
                seen[3] = seen[3].max(d.corrections);
            }
        }
        seen
    }

    #[test]
    fn every_pair_of_8_bit_values_agrees_with_i128() {
        for a in -128i128..=127 {
            for b in -128i128..=127 {
                let (x, y) = (w(a), w(b));
                assert_eq!(x.checked_add(&y).unwrap().to_i128().unwrap(), a + b);
                assert_eq!(x.checked_sub(&y).unwrap().to_i128().unwrap(), a - b);
                assert_eq!(x.checked_mul(&y).unwrap().to_i128().unwrap(), a * b);
                assert_eq!(x.cmp(&y), a.cmp(&b));
                assert_eq!(x == y, a == b);
                assert_eq!(x.to_string(), a.to_string());
                let g = x.gcd(&y).unwrap();
                let mut e = (a.unsigned_abs(), b.unsigned_abs());
                while e.1 != 0 {
                    e = (e.1, e.0 % e.1);
                }
                assert_eq!(g.to_i128().unwrap(), e.0 as i128, "gcd({a}, {b})");
                assert_eq!(g, y.gcd(&x).unwrap());
                assert_eq!(g, x.negated().gcd(&y).unwrap());
                if g.signum() != 0 {
                    let (xa, yb) = (x.div_rem(&g).unwrap(), y.div_rem(&g).unwrap());
                    assert_eq!((xa.remainder.signum(), yb.remainder.signum()), (0, 0));
                    assert_eq!(xa.quotient.gcd(&yb.quotient).unwrap(), w(1));
                }
                if b == 0 {
                    outside(x.div_rem(&y), "wide division");
                    outside(
                        check_division(&x, &y, &Division::new(w(0), w(0))),
                        "wide division",
                    );
                    continue;
                }
                let d = x.div_rem(&y).unwrap();
                assert_eq!(d.quotient.to_i128().unwrap(), a.div_euclid(b), "{a} by {b}");
                assert_eq!(
                    d.remainder.to_i128().unwrap(),
                    a.rem_euclid(b),
                    "{a} by {b}"
                );
                assert!(check_division(&x, &y, &d).unwrap());
                let one = w(1);
                for wrong in [
                    Division::new(d.quotient.checked_add(&one).unwrap(), d.remainder.clone()),
                    Division::new(d.quotient.clone(), d.remainder.checked_add(&one).unwrap()),
                    // The same arithmetic with a remainder out of range.
                    Division::new(
                        d.quotient.checked_add(&one).unwrap(),
                        d.remainder.checked_sub(&y).unwrap(),
                    ),
                    Division::new(
                        d.quotient.checked_sub(&one).unwrap(),
                        d.remainder.checked_add(&y).unwrap(),
                    ),
                ] {
                    assert!(
                        !check_division(&x, &y, &wrong).unwrap(),
                        "{a} by {b}: {wrong:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_extremes_of_i128_are_held_and_narrowed_exactly() {
        for a in EXTREMES {
            let x = w(a);
            assert_eq!(x.to_i128().unwrap(), a);
            assert_eq!(x.to_string(), a.to_string());
            assert_eq!(WideInteger::parse(&a.to_string(), 2).unwrap(), x);
            assert_eq!(x.signum() as i128, a.signum());
            assert_eq!(
                u128::from(x.bits()),
                128 - u128::from(a.unsigned_abs().leading_zeros())
            );
            for b in EXTREMES {
                let y = w(b);
                assert_eq!(x.cmp(&y), a.cmp(&b));
                assert_eq!(x.checked_add(&y).unwrap().to_i128().ok(), a.checked_add(b));
                assert_eq!(x.checked_sub(&y).unwrap().to_i128().ok(), a.checked_sub(b));
                assert_eq!(x.checked_mul(&y).unwrap().to_i128().ok(), a.checked_mul(b));
                if b != 0 {
                    let d = x.div_rem(&y).unwrap();
                    assert_eq!(d.quotient.to_i128().ok(), a.checked_div_euclid(b));
                    assert_eq!(
                        d.remainder.to_i128().ok(),
                        a.checked_rem_euclid(b).or(Some(0))
                    );
                    assert!(check_division(&x, &y, &d).unwrap());
                }
            }
        }
        let (min, max) = (w(i128::MIN), w(i128::MAX));
        assert_eq!(
            min.checked_mul(&min).unwrap().to_string(),
            "28948022309329048855892746252171976963317496166410141009864396001978282409984"
        );
        assert_eq!(
            max.checked_mul(&max).unwrap().to_string(),
            "28948022309329048855892746252171976962977213799489202546401021394546514198529"
        );
        let square = min.checked_mul(&min).unwrap();
        assert_eq!((square.bits(), square.limbs()), (255, 4));
        // −2^127 by −1: a quotient an i128 does not hold.
        let d = min.div_rem(&w(-1)).unwrap();
        assert_eq!(
            d.quotient.to_string(),
            "170141183460469231731687303715884105728"
        );
        assert_eq!(d.remainder, w(0));
        let narrow = Error::Overflow {
            operation: "narrowing a wide integer",
        };
        assert_eq!(d.quotient.to_i128(), Err(narrow.clone()));
        assert_eq!(min.negated().to_i128(), Err(narrow.clone()));
        assert_eq!(two_to(200).to_i128(), Err(narrow));
        assert_eq!(w(0).negated(), w(0));
        assert_eq!((w(0).limbs(), w(0).bits(), w(0).signum()), (0, 0, 0));
    }

    #[test]
    fn euclidean_division_takes_both_signs() {
        for (n, d, q, rest) in [
            (-7, 2, -4, 1),
            (7, -2, -3, 1),
            (-7, -2, 4, 1),
            (7, 2, 3, 1),
            (-8, 2, -4, 0),
        ] {
            assert_eq!(w(n).div_rem(&w(d)).unwrap(), Division::new(w(q), w(rest)));
        }
    }

    #[test]
    fn every_division_of_base_4_is_right_and_the_rare_steps_are_counted() {
        // 61,440 divisions: every dividend of five digits by every divisor of two and three.
        assert_eq!(exhaustive(2, 1024, 4..=63), [5_321, 26_551, 2, 7]);
    }

    #[test]
    fn every_division_of_base_8_is_right() {
        // 2,064,384 divisions in a release build; the divisors of two digits in a debug build.
        if cfg!(debug_assertions) {
            exhaustive(3, 4096, 8..=63);
        } else {
            assert_eq!(exhaustive(3, 4096, 8..=511), [68_032, 676_325, 1, 5]);
        }
    }

    #[test]
    fn the_add_back_runs_at_every_digit_size() {
        let run = |u: &[u64], v: &[u64], bits| {
            let d = divide_digits(u, v, bits).unwrap();
            (d.quotient, d.remainder, d.corrections, d.add_backs)
        };
        assert_eq!(
            run(&[3, 0, 1 << 63], &[1, 0, 1 << 61], 64),
            (vec![3], vec![0, 0, 1 << 61], 0, 1)
        );
        assert_eq!(
            run(&[3, 0, 8], &[1, 0, 2], 4),
            (vec![3], vec![0, 0, 2], 0, 1)
        );
        assert_eq!(
            run(&[3, 0, 4], &[1, 0, 1], 3),
            (vec![3], vec![0, 0, 1], 0, 1)
        );
        assert_eq!(
            run(&[0, 0, 2], &[1, 0, 1], 4),
            (vec![1], vec![15, 15], 0, 1)
        );
        assert_eq!(
            run(&[0, 0, 0, 1], &[1, 0, 1], 4),
            (vec![15], vec![1, 15], 1, 1)
        );
        assert_eq!(
            run(&[0, 0, 0, 1], &[2, 0, 1], 4),
            (vec![15], vec![2, 14], 2, 0)
        );
        assert_eq!(
            run(&[0, 0, 1, 1], &[1, 1, 1], 4),
            (vec![15], vec![1, 0, 1], 2, 1)
        );
        // The 64-bit case as numbers, through the type.
        let n = p("3138550867693340381917894711603833208051177722232017256451");
        let d = n
            .div_rem(&p(
                "784637716923335095479473677900958302012794430558004314113",
            ))
            .unwrap();
        assert_eq!(d.quotient, w(3));
        assert_eq!(
            d.remainder,
            p("784637716923335095479473677900958302012794430558004314112")
        );
        // Zeros on top are dropped, a short dividend is its own remainder, one digit divides by itself.
        assert_eq!(run(&[5, 0, 0], &[3, 0], 4), (vec![1], vec![2], 0, 0));
        assert_eq!(run(&[5, 1], &[0, 0, 1], 4), (vec![], vec![5, 1], 0, 0));
        assert_eq!(run(&[], &[7], 4), (vec![], vec![], 0, 0));
        assert_eq!(
            run(&[u64::MAX, u64::MAX], &[u64::MAX], 64),
            (vec![1, 1], vec![], 0, 0)
        );
    }

    #[test]
    fn digit_division_refuses_what_is_not_a_digit_list() {
        outside(divide_digits(&[1], &[1], 0), "digit division");
        outside(divide_digits(&[1], &[1], 65), "digit division");
        outside(divide_digits(&[4], &[1], 2), "digit division");
        outside(divide_digits(&[1], &[4], 2), "digit division");
        outside(divide_digits(&[1], &[0, 0], 4), "digit division");
        outside(divide_digits(&[1], &[], 4), "digit division");
        let long = vec![0u64; MAX_DIGITS + 1];
        assert_eq!(divide_digits(&long, &[1], 4), Err(spent(262_144)));
        assert_eq!(divide_digits(&[1], &long, 4), Err(spent(262_144)));
        let d = divide_digits(&long[1..], &[1], 4).unwrap();
        assert!(d.quotient.is_empty() && d.remainder.is_empty());
        assert_eq!(
            divide_digits(&[u64::MAX], &[u64::MAX], 64)
                .unwrap()
                .quotient,
            [1]
        );
    }

    #[test]
    fn seeded_pairs_keep_the_laws_at_256_and_4096_bits() {
        let mut words = Words(1);
        for limbs in [4usize, 64] {
            for case in 0..1000 {
                let (a, b, c) = (words.wide(limbs), words.wide(limbs), words.wide(limbs));
                // Law 8: the ring's laws.
                assert_eq!(a.checked_add(&b).unwrap(), b.checked_add(&a).unwrap());
                assert_eq!(a.checked_mul(&b).unwrap(), b.checked_mul(&a).unwrap());
                let (ab, bc) = (a.checked_add(&b).unwrap(), b.checked_add(&c).unwrap());
                assert_eq!(ab.checked_add(&c).unwrap(), a.checked_add(&bc).unwrap());
                let (ab, bc) = (a.checked_mul(&b).unwrap(), b.checked_mul(&c).unwrap());
                assert_eq!(ab.checked_mul(&c).unwrap(), a.checked_mul(&bc).unwrap());
                let spread = a
                    .checked_mul(&b)
                    .unwrap()
                    .checked_add(&a.checked_mul(&c).unwrap());
                assert_eq!(
                    a.checked_mul(&b.checked_add(&c).unwrap()).unwrap(),
                    spread.unwrap()
                );
                assert_eq!(a.checked_sub(&a).unwrap().signum(), 0);
                // Law 6: text and bytes.
                assert_eq!(WideInteger::parse(&a.to_string(), MAX_LIMBS).unwrap(), a);
                let read = WideInteger::read(&a.bytes(), MAX_LIMBS).unwrap();
                assert_eq!((&read, read.digest()), (&a, a.digest()));
                if b.signum() == 0 {
                    continue;
                }
                // Laws 2, 3 and 4: the division, its check, and the kernel on the magnitudes.
                let d = ab.div_rem(&b).unwrap();
                assert_eq!(
                    d.quotient
                        .checked_mul(&b)
                        .unwrap()
                        .checked_add(&d.remainder)
                        .unwrap(),
                    ab
                );
                assert_eq!(
                    (d.quotient.clone(), d.remainder.signum()),
                    (a.clone(), 0),
                    "case {case}"
                );
                let d = a.div_rem(&b).unwrap();
                assert!(d.remainder.signum() >= 0);
                assert_eq!(mag_cmp(&d.remainder.limbs, &b.limbs), Ordering::Less);
                assert!(check_division(&a, &b, &d).unwrap());
                let off = Division::new(d.quotient.clone(), d.remainder.checked_add(&b).unwrap());
                assert!(!check_division(&a, &b, &off).unwrap());
                let kernel = divide_digits(&a.limbs, &b.limbs, 64).unwrap();
                let unsigned = WideInteger::from_parts(false, a.limbs.clone(), MAX_LIMBS).unwrap();
                let size = WideInteger::from_parts(false, b.limbs.clone(), MAX_LIMBS).unwrap();
                let plain = unsigned.div_rem(&size).unwrap();
                assert_eq!(
                    (plain.quotient.limbs, plain.remainder.limbs),
                    (kernel.quotient, kernel.remainder)
                );
                // Law 5: the greatest common divisor, on a tenth of the wide cases.
                if limbs == 64 && case % 10 != 0 {
                    continue;
                }
                let g = ab.gcd(&bc).unwrap();
                let (x, y) = (ab.div_rem(&g).unwrap(), bc.div_rem(&g).unwrap());
                assert_eq!((x.remainder.signum(), y.remainder.signum()), (0, 0));
                assert_eq!(x.quotient.gcd(&y.quotient).unwrap(), w(1));
                assert_eq!(g, bc.gcd(&ab.negated()).unwrap());
                assert!(g.signum() > 0 && g.div_rem(&b).unwrap().remainder.signum() == 0);
            }
        }
    }

    #[test]
    fn known_numbers_come_out_digit_for_digit() {
        // 2^64 squared, at three limbs and refused at two.
        let two_64 = WideInteger::parse("18446744073709551616", 3).unwrap();
        assert_eq!(
            two_64.checked_mul(&two_64).unwrap().to_string(),
            "340282366920938463463374607431768211456"
        );
        let narrow = two_64.with_budget(2).unwrap();
        assert_eq!(narrow.checked_mul(&narrow), Err(spent(2)));
        // gcd(2^200 − 1, 2^120 − 1) = 2^40 − 1.
        let one = w(1);
        let (a, b) = (
            two_to(200).checked_sub(&one).unwrap(),
            two_to(120).checked_sub(&one).unwrap(),
        );
        assert_eq!(a.gcd(&b).unwrap().to_string(), "1099511627775");
        assert_eq!(w(0).gcd(&w(0)).unwrap(), w(0));
        assert_eq!(w(0).gcd(&w(-6)).unwrap(), w(6));
        // C(7785, 30), each step an exact division.
        let mut c = w(1);
        for i in 0..30 {
            let d = c
                .checked_mul(&w(7785 - i))
                .unwrap()
                .div_rem(&w(i + 1))
                .unwrap();
            assert_eq!(d.remainder.signum(), 0);
            c = d.quotient;
        }
        assert_eq!(
            c.to_string(),
            "1948950396057842392681500460678181161040496324591323594173385667839390036805507218352"
        );
        assert_eq!((c.to_string().len(), c.bits(), c.limbs()), (85, 281, 5));
        // (7/8)^48 and a third beside 2^-130.
        let step = r("7/8");
        let power = (0..48).fold(r("1"), |x, _| x.checked_mul(&step).unwrap());
        assert_eq!(
            power.to_string(),
            "36703368217294125441230211032033660188801/22300745198530623141535718272648361505980416"
        );
        assert_eq!(
            (power.numerator().limbs(), power.denominator().limbs()),
            (3, 3)
        );
        assert_eq!(
            power.to_rational(),
            Err(Error::Overflow {
                operation: "narrowing a wide rational"
            })
        );
        let tiny = WideRational::new(&w(1), &two_to(130)).unwrap();
        assert_eq!(
            r("1/3").checked_add(&tiny).unwrap().to_string(),
            "1361129467683753853853498429727072845827/4083388403051261561560495289181218537472"
        );
    }

    #[test]
    fn text_is_read_strictly_and_written_one_way() {
        assert_eq!(p("-0"), w(0));
        assert_eq!(p("-0").to_string(), "0");
        assert_eq!(p("0007"), w(7));
        assert_eq!(
            p("-00012345678901234567890123456789").to_string(),
            "-12345678901234567890123456789"
        );
        assert_eq!(
            p("10000000000000000000").to_string(),
            "10000000000000000000"
        );
        assert_eq!(
            p("100000000000000000000000000000000000000")
                .to_string()
                .len(),
            39
        );
        for text in ["", "+1", "1.5", " 1", "1 ", "-", "--1", "1/2", "0x10", "١"] {
            let refused = Error::GrammarError {
                errors: vec![(1, format!("{text:?} is not a whole number"))],
            };
            assert_eq!(WideInteger::parse(text, 64), Err(refused));
        }
        for text in [
            "", "1/-2", "+1/2", "1/", "/2", "1.", ".5", "1/2/3", "1.5/2", " 1/2",
        ] {
            let refused = Error::GrammarError {
                errors: vec![(1, format!("{text:?} is not a rational number"))],
            };
            assert_eq!(WideRational::parse(text, 64), Err(refused));
        }
        outside(WideRational::parse("1/0", 64), "wide rational");
        outside(WideRational::parse("1/000", 64), "wide rational");
        assert_eq!(r("6/4").to_string(), "3/2");
        assert_eq!(r("-6/3").to_string(), "-2");
        assert_eq!(r("-0.50").to_string(), "-1/2");
        assert_eq!(r("0/5").to_string(), "0");
        assert_eq!(r("-0"), r("0.000"));
        assert_eq!(r("12.345"), r("2469/200"));
        for text in ["3/2", "-3/2", "0", "-7", "123456789012345678901234567891/7"] {
            assert_eq!(r(text).to_string(), text);
            assert_eq!(r(&r(text).to_string()), r(text));
        }
        // A number of 40 digits needs three limbs: read at three, refused at two.
        let wide = "1000000000000000000000000000000000000000";
        assert_eq!(WideInteger::parse(wide, 2), Err(spent(2)));
        assert_eq!(WideInteger::parse(wide, 3).unwrap().limbs(), 3);
        assert_eq!(WideRational::parse(wide, 2), Err(spent(2)));
        assert_eq!(
            WideRational::parse(&format!("{wide}/{wide}"), 1)
                .unwrap()
                .to_string(),
            "1"
        );
    }

    #[test]
    fn the_bytes_are_canonical_and_the_digests_are_fixed() {
        let line = |text: &str| {
            let mut bytes = text.as_bytes().to_vec();
            while !(bytes.len() + 1).is_multiple_of(8) {
                bytes.push(b' ');
            }
            bytes.push(b'\n');
            bytes
        };
        let with = |text: &str, limbs: &[u64]| {
            let mut bytes = line(text);
            limbs
                .iter()
                .for_each(|l| bytes.extend_from_slice(&l.to_le_bytes()));
            bytes
        };
        for (n, head, limbs, digest) in [
            (
                0,
                "wide integer 0 0",
                vec![],
                "06fa855ad1466571f9e8611b84ebeeb0f38d1020c06b0a3d62140353bc526e0e",
            ),
            (
                -1,
                "wide integer - 1",
                vec![1],
                "da267325386de507e6485c934a62073e6abfdbeb3681ce4adc8c4ec949a061b0",
            ),
            (
                i128::MIN,
                "wide integer - 2",
                vec![0, 1 << 63],
                "7ff8bb302c89684623f36bf361e58bebb696441e8d83b6311681b14ffe3d2a3d",
            ),
            (
                i128::MAX,
                "wide integer + 2",
                vec![u64::MAX, u64::MAX >> 1],
                "8753dff40f8621cf6a611ecb7e237f15e4a502ef7a593b73271ce8317861a5fc",
            ),
        ] {
            let x = w(n);
            assert_eq!(x.bytes(), with(head, &limbs));
            assert_eq!(x.bytes().len(), 24 + 8 * limbs.len());
            assert_eq!(x.digest(), digest);
            let read = WideInteger::read(&x.bytes(), 2).unwrap();
            assert_eq!((&read, read.budget(), read.digest()), (&x, 2, x.digest()));
        }
        let half = WideRational::new(&w(6), &w(-4)).unwrap();
        assert_eq!(half, r("-3/2"));
        assert_eq!(half.bytes(), with("wide rational - 1 1", &[3, 2]));
        assert_eq!(half.bytes().len(), 40);
        assert_eq!(
            half.digest(),
            "9c1ce996c82ffa3eb2c18f8d183b6489b55fe3daec535081e46523984da2b65a"
        );
        assert_eq!(r("0").bytes(), with("wide rational 0 0 1", &[1]));
        assert_eq!(
            r("0").digest(),
            "67b4c00dbabddf259026ca974a514d7b5fb362c50659419128f01ad2d1142747"
        );
        let step = r("7/8");
        let power = (0..48).fold(r("1"), |x, _| x.checked_mul(&step).unwrap());
        assert_eq!(power.bytes().len(), 72);
        assert!(power.bytes().starts_with(b"wide rational + 3 3    \n"));
        assert_eq!(
            power.digest(),
            "1e6ce6fbf9806bccaa4afeae876117a274f61aeb6ed39bec8ea3047d84d9098a"
        );
        for x in [&half, &r("0"), &power] {
            let read = WideRational::read(&x.bytes(), 3).unwrap();
            assert_eq!((&read, read.budget(), read.digest()), (x, 3, x.digest()));
        }
        assert_eq!(WideRational::read(&power.bytes(), 2), Err(spent(2)));
        assert_eq!(WideInteger::read(&w(i128::MAX).bytes(), 1), Err(spent(1)));
        // A header of 32 bytes: the two counts hold seven digits together.
        let big = WideInteger::read(&with("wide integer + 1000", &[1; 1000]), MAX_LIMBS).unwrap();
        let wide = WideRational::new(&big, &two_to(64 * 999 + 1)).unwrap();
        assert_eq!(wide.bytes().len(), 32 + 8 * 2000);
        assert!(wide
            .bytes()
            .starts_with(b"wide rational + 1000 1000      \n"));
        assert_eq!(WideRational::read(&wide.bytes(), 1000).unwrap(), wide);

        // What is not exactly as written is refused.
        let integer = "reading a wide integer";
        outside(
            WideInteger::read(&with("wide integer + 2", &[5, 0]), 64),
            integer,
        );
        outside(
            WideInteger::read(&with("wide integer 0 1", &[5]), 64),
            integer,
        );
        outside(
            WideInteger::read(&with("wide integer + 0", &[]), 64),
            integer,
        );
        outside(
            WideInteger::read(&with("wide integer - 0", &[]), 64),
            integer,
        );
        outside(
            WideInteger::read(&with("wide integer + 2", &[5]), 64),
            integer,
        );
        outside(
            WideInteger::read(&with("wide integer + 1", &[5, 6]), 64),
            integer,
        );
        outside(
            WideInteger::read(&with("wide integer + 01", &[5]), 64),
            integer,
        );
        outside(
            WideInteger::read(&with("wide integer + +1", &[5]), 64),
            integer,
        );
        outside(
            WideInteger::read(&with("wide integer  + 1", &[5]), 64),
            integer,
        );
        outside(
            WideInteger::read(&with("wide integer x 1", &[5]), 64),
            integer,
        );
        outside(
            WideInteger::read(&with("wide rational + 1 1", &[5, 1]), 64),
            integer,
        );
        outside(
            WideInteger::read(b"wide integer + 1\n\x05\0\0\0\0\0\0\0", 64),
            integer,
        );
        outside(WideInteger::read(b"", 64), integer);
        outside(WideInteger::read(&[0xff; 40], 64), integer);
        let seven = w(7).bytes();
        outside(WideInteger::read(&seven[..seven.len() - 1], 64), integer);
        outside(
            WideInteger::read(&[seven.clone(), vec![0]].concat(), 64),
            integer,
        );
        outside(
            WideInteger::read(&[seven.clone(), vec![0; 8]].concat(), 64),
            integer,
        );
        let rational = "reading a wide rational";
        outside(
            WideRational::read(&with("wide rational + 1 1", &[2, 4]), 64),
            rational,
        );
        outside(
            WideRational::read(&with("wide rational + 1 0", &[2]), 64),
            rational,
        );
        outside(
            WideRational::read(&with("wide rational + 1 1", &[2, 0]), 64),
            rational,
        );
        outside(
            WideRational::read(&with("wide rational 0 0 1", &[2]), 64),
            rational,
        );
        outside(
            WideRational::read(&with("wide rational 0 1 1", &[0, 1]), 64),
            rational,
        );
        outside(
            WideRational::read(&with("wide rational + 2 1", &[3, 0, 2]), 64),
            rational,
        );
        outside(
            WideRational::read(&with("wide rational + 1 2", &[3, 2, 0]), 64),
            rational,
        );
        outside(
            WideRational::read(&with("wide rational + 9 1", &[3, 2]), 64),
            rational,
        );
        outside(
            WideRational::read(&with("wide rational + 1", &[3, 2]), 64),
            rational,
        );
        outside(
            WideRational::read(&with("wide integer + 1", &[3]), 64),
            rational,
        );
        let bytes = half.bytes();
        outside(WideRational::read(&bytes[..bytes.len() - 1], 64), rational);
        outside(
            WideRational::read(&[bytes, vec![0; 8]].concat(), 64),
            rational,
        );
    }

    #[test]
    fn a_budget_is_stated_kept_and_never_passed() {
        for budget in [0, MAX_LIMBS + 1, u32::MAX] {
            outside(WideInteger::new(1, budget), "wide budget");
            outside(WideInteger::parse("1", budget), "wide budget");
            outside(WideInteger::read(&w(1).bytes(), budget), "wide budget");
            outside(w(1).with_budget(budget), "wide budget");
            outside(WideRational::parse("1", budget), "wide budget");
            outside(WideRational::read(&r("1").bytes(), budget), "wide budget");
            outside(r("1").with_budget(budget), "wide budget");
            outside(
                WideRational::from_rational(&Rational::ONE, budget),
                "wide budget",
            );
        }
        assert_eq!(WideInteger::new(i128::MAX, 1), Err(spent(1)));
        assert_eq!(
            WideInteger::new(i128::MAX, 2).unwrap().with_budget(1),
            Err(spent(1))
        );
        assert_eq!(WideInteger::new(i128::MIN, 2).unwrap().limbs(), 2);
        assert_eq!(WideInteger::new(0, 1).unwrap().limbs(), 0);
        assert_eq!(
            WideRational::from_rational(&Rational::integer(i128::MAX), 1),
            Err(spent(1))
        );
        // A result stands at the smaller budget, and holds no more limbs than it.
        let (a, b) = (
            WideInteger::new(u64::MAX.into(), 5).unwrap(),
            WideInteger::new(u64::MAX.into(), 1).unwrap(),
        );
        assert_eq!(a.checked_add(&b), Err(spent(1)));
        assert_eq!(a.checked_mul(&b), Err(spent(1)));
        assert_eq!(a.negated().checked_sub(&b), Err(spent(1)));
        assert_eq!(a.checked_sub(&b).unwrap().budget(), 1);
        assert_eq!(b.checked_sub(&a).unwrap().budget(), 1);
        assert_eq!(a.div_rem(&b).unwrap().quotient.budget(), 1);
        assert_eq!(a.gcd(&b).unwrap().budget(), 1);
        let wide = two_to(64).with_budget(5).unwrap();
        assert_eq!(wide.gcd(&WideInteger::new(0, 1).unwrap()), Err(spent(1)));
        assert_eq!(
            wide.div_rem(&WideInteger::new(1, 1).unwrap()),
            Err(spent(1))
        );
        assert_eq!(
            WideInteger::new(-1, 1).unwrap().div_rem(&two_to(65)),
            Err(spent(1))
        );
        assert_eq!((a.budget(), a.negated().budget(), b.budget()), (5, 5, 1));
        // (7/8)^42 stands in two limbs a part; one step more needs three for 2^129.
        let step = WideRational::parse("7/8", 2).unwrap();
        let power = (0..42).fold(WideRational::parse("1", 2).unwrap(), |x, _| {
            x.checked_mul(&step).unwrap()
        });
        assert_eq!((power.denominator().bits(), power.budget()), (127, 2));
        assert_eq!(power.checked_mul(&step), Err(spent(2)));
        assert_eq!(
            power.checked_add(&WideRational::parse("1/5", 2).unwrap()),
            Err(spent(2))
        );
        assert_eq!(power.with_budget(1), Err(spent(1)));
        // What is computed on the way may pass the budget; only the reduced result is held to it.
        let back = power.checked_div(&power).unwrap();
        assert_eq!((back.to_string().as_str(), back.budget()), ("1", 2));
        assert_eq!(power.checked_sub(&power).unwrap().to_string(), "0");
        let one = <WideRational as Scalar>::one();
        assert_eq!(
            Scalar::add(&<WideRational as Scalar>::zero(), &power)
                .unwrap()
                .budget(),
            2
        );
        assert_eq!(Scalar::mul(&one, &power).unwrap().budget(), 2);
        assert_eq!(WideRational::integer(&b).budget(), 1);
    }

    #[test]
    fn a_wide_rational_is_a_scalar() {
        let (zero, one) = (
            <WideRational as Scalar>::zero(),
            <WideRational as Scalar>::one(),
        );
        assert_eq!((zero.to_string().as_str(), zero.budget()), ("0", MAX_LIMBS));
        assert_eq!((one.to_string().as_str(), one.budget()), ("1", MAX_LIMBS));
        let x = WideRational::parse("-5/3", 7).unwrap();
        assert_eq!(Scalar::add(&x, &one).unwrap(), r("-2/3"));
        assert_eq!(Scalar::mul(&x, &x).unwrap(), r("25/9"));
        assert_eq!(
            (
                Scalar::relu(&x).to_string().as_str(),
                Scalar::relu(&x).budget()
            ),
            ("0", 7)
        );
        assert_eq!(Scalar::relu(&x.negated()), r("5/3"));
        assert_eq!(Scalar::relu(&zero), zero);
        assert_eq!(
            Scalar::tanh(&x),
            Err(Error::InexactRefused { operation: "tanh" })
        );
        assert_eq!(
            Scalar::tanh(&zero),
            Err(Error::InexactRefused { operation: "tanh" })
        );
    }

    #[test]
    fn fractions_of_8_bit_values_agree_with_rational() {
        let others = ["-5/3", "0", "7/128", "127", "-1/127"];
        for a in -128i128..=127 {
            for b in -128i128..=127 {
                if b == 0 {
                    outside(WideRational::new(&w(a), &w(b)), "wide rational");
                    outside(check_fraction(&w(a), &w(b), &r("1")), "wide rational");
                    continue;
                }
                let (x, exact) = (
                    WideRational::new(&w(a), &w(b)).unwrap(),
                    Rational::new(a, b).unwrap(),
                );
                assert_eq!(x.to_rational().unwrap(), exact);
                assert_eq!(WideRational::from_rational(&exact, 64).unwrap(), x);
                assert_eq!(x.to_string(), exact.to_string());
                // Law 7: a positive denominator, lowest terms, and the value by cross-multiplication.
                assert_eq!(x.denominator().signum(), 1);
                assert_eq!(x.numerator().gcd(x.denominator()).unwrap(), w(1));
                assert!(check_fraction(&w(a), &w(b), &x).unwrap());
                assert!(!check_fraction(&w(a + 1), &w(b), &x).unwrap());
                for other in others {
                    let (y, e) = (r(other), other.parse::<Rational>().unwrap());
                    assert_eq!(
                        x.checked_add(&y).unwrap().to_rational().unwrap(),
                        exact.checked_add(&e).unwrap()
                    );
                    assert_eq!(
                        x.checked_sub(&y).unwrap().to_rational().unwrap(),
                        exact.checked_sub(&e).unwrap()
                    );
                    assert_eq!(
                        x.checked_mul(&y).unwrap().to_rational().unwrap(),
                        exact.checked_mul(&e).unwrap()
                    );
                    assert_eq!(x.cmp(&y), exact.cmp(&e));
                    assert_eq!(x == y, exact == e);
                    if e != Rational::ZERO {
                        assert_eq!(
                            x.checked_div(&y).unwrap().to_rational().unwrap(),
                            exact.checked_div(&e).unwrap()
                        );
                    } else {
                        outside(x.checked_div(&y), "wide rational");
                    }
                }
            }
        }
    }

    #[test]
    fn a_rational_goes_wide_and_back_at_its_ends() {
        for n in EXTREMES {
            for d in [1, 2, 3, i128::MAX, i128::MAX - 1] {
                let exact = Rational::new(n, d).unwrap();
                let wide = WideRational::from_rational(&exact, 2).unwrap();
                assert_eq!(wide.to_rational().unwrap(), exact);
                assert_eq!(wide.to_string(), exact.to_string());
                assert_eq!(wide.negated().negated(), wide);
            }
        }
        let top = WideRational::from_rational(&Rational::integer(i128::MAX), 2).unwrap();
        let sum = top.checked_add(&top).unwrap();
        assert_eq!(sum.to_string(), "340282366920938463463374607431768211454");
        assert_eq!(sum.checked_add(&sum), Err(spent(2)));
        let wider = sum.with_budget(3).unwrap();
        assert_eq!(wider.checked_add(&wider).unwrap().numerator().bits(), 129);
        assert_eq!(
            sum.to_rational(),
            Err(Error::Overflow {
                operation: "narrowing a wide rational"
            })
        );
    }

    #[test]
    fn seeded_fractions_keep_the_field_laws() {
        let mut words = Words(2);
        let mut next = |limbs: usize| loop {
            let (n, d) = (words.wide(limbs), words.wide(limbs));
            if d.signum() != 0 {
                return WideRational::new(&n, &d).unwrap();
            }
        };
        for case in 0..300 {
            let limbs = if case % 3 == 0 { 4 } else { 1 };
            let (a, b, c) = (next(limbs), next(limbs), next(limbs));
            assert_eq!(a.checked_add(&b).unwrap(), b.checked_add(&a).unwrap());
            assert_eq!(a.checked_mul(&b).unwrap(), b.checked_mul(&a).unwrap());
            let (ab, bc) = (a.checked_add(&b).unwrap(), b.checked_add(&c).unwrap());
            assert_eq!(ab.checked_add(&c).unwrap(), a.checked_add(&bc).unwrap());
            let (ab, bc) = (a.checked_mul(&b).unwrap(), b.checked_mul(&c).unwrap());
            assert_eq!(ab.checked_mul(&c).unwrap(), a.checked_mul(&bc).unwrap());
            let spread = a
                .checked_mul(&b)
                .unwrap()
                .checked_add(&a.checked_mul(&c).unwrap())
                .unwrap();
            assert_eq!(a.checked_mul(&b.checked_add(&c).unwrap()).unwrap(), spread);
            assert_eq!(a.checked_sub(&a).unwrap().to_string(), "0");
            assert_eq!(a.checked_add(&b).unwrap().checked_sub(&b).unwrap(), a);
            if a.numerator().signum() != 0 {
                assert_eq!(a.checked_div(&a).unwrap().to_string(), "1");
                assert_eq!(b.checked_div(&a).unwrap().checked_mul(&a).unwrap(), b);
            }
            // Law 7: order and equality by cross-multiplication.
            let left = a.numerator().checked_mul(b.denominator()).unwrap();
            let right = b.numerator().checked_mul(a.denominator()).unwrap();
            assert_eq!(a.cmp(&b), left.cmp(&right));
            assert_eq!(a == b, left == right);
            assert_eq!(a.denominator().signum(), 1);
            assert_eq!(a.numerator().gcd(a.denominator()).unwrap(), w(1));
            // Law 6: text and bytes.
            assert_eq!(WideRational::parse(&a.to_string(), MAX_LIMBS).unwrap(), a);
            let read = WideRational::read(&a.bytes(), MAX_LIMBS).unwrap();
            assert_eq!((&read, read.digest()), (&a, a.digest()));
            assert!(check_fraction(ab.numerator(), ab.denominator(), &ab).unwrap());
            assert!(!check_fraction(
                ab.numerator(),
                ab.denominator(),
                &ab.checked_add(&r("1")).unwrap()
            )
            .unwrap());
        }
    }

    #[test]
    fn a_check_at_the_ceiling_answers_and_never_passes_what_is_false() {
        let ones = |limbs: usize, sign: char| {
            let mut bytes = head(format!("wide integer {sign} {limbs}")).into_bytes();
            bytes.resize(bytes.len() + 8 * limbs, 0xff);
            WideInteger::read(&bytes, MAX_LIMBS).unwrap()
        };
        let top = ones(MAX_LIMBS as usize, '+');
        assert_eq!((top.limbs(), top.bits()), (4096, 262_144));
        assert_eq!(top.checked_add(&w(1)), Err(spent(64)));
        assert_eq!(
            top.checked_add(&WideInteger::new(1, MAX_LIMBS).unwrap()),
            Err(spent(4096))
        );
        assert_eq!(top.checked_mul(&top), Err(spent(4096)));
        assert_eq!(top.checked_sub(&top).unwrap().signum(), 0);
        // A true division whose check forms a product of 4,097 limbs: answered, with no budget
        // on the product, where 0.9.21 and before refused it with BudgetSpent { budget: 4096 }.
        let (n, two) = (
            ones(MAX_LIMBS as usize, '-'),
            WideInteger::new(2, MAX_LIMBS).unwrap(),
        );
        let d = n.div_rem(&two).unwrap();
        assert_eq!(
            (d.quotient.limbs(), d.remainder.to_string().as_str()),
            (4096, "1")
        );
        assert_eq!(check_division(&n, &two, &d), Ok(true));
        let turned = Division::new(d.quotient.negated(), d.remainder.clone());
        assert_eq!(n.div_rem(&two.negated()), Ok(turned.clone()));
        assert_eq!(check_division(&n, &two.negated(), &turned), Ok(true));
        let off = Division::new(d.quotient.checked_add(&m(1)).unwrap(), d.remainder.clone());
        assert_eq!(check_division(&n, &two, &off), Ok(false));
        assert!(check_division(&top, &two, &top.div_rem(&two).unwrap()).unwrap());
        // A fraction of two numbers of 4,096 limbs against one of three limbs a part: false,
        // where the cross-products of 4,099 limbs were refused.
        let step = r("7/8");
        let power = (0..48).fold(r("1"), |x, _| x.checked_mul(&step).unwrap());
        assert_eq!(check_fraction(&top, &top, &power), Ok(false));
        assert!(check_fraction(&top, &top, &r("1")).unwrap());
        assert_eq!(WideRational::new(&top, &top).unwrap().to_string(), "1");
        // (2^262,144 − 1) / (2^262,143 + 1) shares the factor 3: its true value checked by
        // cross-products of 8,191 limbs, and its neighbour and other sign refused.
        let below = self::power(262_143).checked_add(&m(1)).unwrap();
        let v = WideRational::new(&top, &below).unwrap();
        assert_eq!(
            (v.numerator().limbs(), v.denominator().limbs()),
            (4096, 4096)
        );
        assert_eq!(check_fraction(&top, &below, &v), Ok(true));
        assert_eq!(
            check_fraction(&top.negated(), &below, &v.negated()),
            Ok(true)
        );
        assert_eq!(
            check_fraction(&top, &below.negated(), &v.negated()),
            Ok(true)
        );
        assert_eq!(check_fraction(&top, &below, &v.negated()), Ok(false));
        let next = WideRational::new(&top, &below.checked_add(&m(1)).unwrap()).unwrap();
        assert_eq!(check_fraction(&top, &below, &next), Ok(false));
        // A check does not go by an operand's own budget.
        let (small, big) = (
            WideInteger::new(6, 1).unwrap(),
            two_to(100).with_budget(2).unwrap(),
        );
        let d = Division::new(small.clone(), WideInteger::new(0, 1).unwrap());
        assert!(check_division(&big.checked_mul(&w(6)).unwrap(), &big, &d).unwrap());
    }

    #[test]
    fn equal_numbers_hash_alike_whatever_their_budget() {
        let hash = |x: &dyn Fn(&mut DefaultHasher)| {
            let mut hasher = DefaultHasher::new();
            x(&mut hasher);
            hasher.finish()
        };
        let (a, b) = (
            WideInteger::new(-5, 1).unwrap(),
            WideInteger::new(-5, 9).unwrap(),
        );
        assert_eq!(a, b);
        assert_eq!(hash(&|h| a.hash(h)), hash(&|h| b.hash(h)));
        assert_ne!(hash(&|h| a.hash(h)), hash(&|h| a.negated().hash(h)));
        let (x, y) = (
            WideRational::parse("2/4", 1).unwrap(),
            WideRational::parse("0.5", 9).unwrap(),
        );
        assert_eq!(x, y);
        assert_eq!(hash(&|h| x.hash(h)), hash(&|h| y.hash(h)));
        assert!(a < WideInteger::new(-4, 3).unwrap() && x > WideRational::parse("1/3", 2).unwrap());
        assert!(r("-1/2") < r("-1/3") && r("-1/3") < r("0") && r("0") < r("1/3"));
    }

    #[test]
    fn read_refuses_in_one_order() {
        // The budget first of all.
        outside(WideInteger::read(b"nothing", 0), "wide budget");
        outside(WideRational::read(b"nothing", 4097), "wide budget");
        // A count above the ceiling is outside the domain at every budget, whatever follows it.
        let mut over = head("wide integer + 4097".to_string()).into_bytes();
        over.extend_from_slice(&vec![1u8; 8 * 4097]);
        outside(
            WideInteger::read(&over, MAX_LIMBS),
            "reading a wide integer",
        );
        outside(WideInteger::read(&over[..40], 1), "reading a wide integer");
        let mut over = head("wide rational + 4097 1".to_string()).into_bytes();
        over.extend_from_slice(&vec![1u8; 8 * 4098]);
        outside(
            WideRational::read(&over, MAX_LIMBS),
            "reading a wide rational",
        );
        // Three limbs under a budget of two: the length, then the form, and the budget last.
        let three = two_to(130);
        let bytes = three.bytes();
        assert_eq!(WideInteger::read(&bytes, 2), Err(spent(2)));
        assert_eq!(WideInteger::read(&bytes, 3), Ok(three.clone()));
        let end = bytes.len();
        outside(
            WideInteger::read(&bytes[..end - 8], 2),
            "reading a wide integer",
        );
        let mut longer = bytes.clone();
        longer.extend_from_slice(&[0u8; 8]);
        outside(WideInteger::read(&longer, 2), "reading a wide integer");
        let mut zero_on_top = bytes.clone();
        zero_on_top[end - 8..].fill(0);
        outside(WideInteger::read(&zero_on_top, 2), "reading a wide integer");
        let mut wrong_sign = bytes.clone();
        wrong_sign[13] = b'0';
        outside(WideInteger::read(&wrong_sign, 2), "reading a wide integer");
        // A fraction not in lowest terms is told before the budget is.
        let third = WideRational::new(&three, &WideInteger::new(3, MAX_LIMBS).unwrap()).unwrap();
        let bytes = third.bytes();
        assert_eq!(WideRational::read(&bytes, 2), Err(spent(2)));
        assert_eq!(WideRational::read(&bytes, 3), Ok(third));
        let end = bytes.len();
        let mut unreduced = bytes.clone();
        unreduced[end - 8] = 4;
        outside(WideRational::read(&unreduced, 2), "reading a wide rational");
        outside(
            WideRational::read(&bytes[..end - 8], 2),
            "reading a wide rational",
        );
    }

    #[test]
    fn a_digit_is_one_of_the_ten_ascii_digits() {
        let refused =
            |result: Result<WideRational, Error>| matches!(result, Err(Error::GrammarError { .. }));
        for text in ["\u{ff11}", "1\u{ff11}", "-\u{ff11}", "\u{0661}"] {
            assert!(
                matches!(WideInteger::parse(text, 8), Err(Error::GrammarError { .. })),
                "{text}"
            );
            assert!(refused(WideRational::parse(text, 8)), "{text}");
        }
        for text in ["1/\u{ff11}", "\u{ff11}/2", "1.\u{ff11}", "\u{ff11}.5"] {
            assert!(refused(WideRational::parse(text, 8)), "{text}");
        }
    }

    #[test]
    fn a_working_product_passes_the_ceiling_where_the_result_does_not() {
        let three = WideInteger::new(3, MAX_LIMBS).unwrap();
        // 2^262080 and 2^262143 each hold 4,096 limbs, the ceiling. Three times the first still
        // fits; three times the second holds 4,097 limbs, and only as a working product.
        for (top_limb, bits, fits) in [(1u64, 262_081u64, true), (1 << 63, 262_144, false)] {
            let mut bytes = head("wide integer + 4096".to_string()).into_bytes();
            bytes.resize(bytes.len() + 8 * 4095, 0);
            bytes.extend_from_slice(&top_limb.to_le_bytes());
            let top = WideInteger::read(&bytes, MAX_LIMBS).unwrap();
            assert_eq!((top.limbs(), top.bits()), (MAX_LIMBS, bits));
            assert_eq!(top.checked_mul(&three).is_ok(), fits);
            let x = WideRational::new(&top, &three).unwrap();
            let y = WideRational::new(&three, &top).unwrap();
            assert_eq!(x.checked_mul(&y), Ok(WideRational::one()));
            assert_eq!(x.checked_div(&x), Ok(WideRational::one()));
            assert_eq!(y.checked_div(&y), Ok(WideRational::one()));
            assert_eq!(x.checked_sub(&x), Ok(WideRational::zero()));
            // The order is taken through the working products, with no refusal.
            assert!(y < x && x > y && x.cmp(&x) == Ordering::Equal);
            // A result that does not fit is still refused.
            assert_eq!(x.checked_mul(&x), Err(spent(MAX_LIMBS)));
        }
    }

    #[test]
    fn a_part_written_past_twice_the_ceiling_is_refused_before_it_is_reduced() {
        // 2^524288, the first number of 8,193 limbs, has 157,827 digits: 157,826 nines still fit
        // the 8,192 limbs a working product may hold, and 157,828 nines do not.
        let (fits, past) = ("9".repeat(157_826), "9".repeat(157_828));
        let one = Ok(WideRational::one());
        assert_eq!(WideRational::parse(&format!("{fits}/{fits}"), 1), one);
        let working = Err(spent(2 * MAX_LIMBS));
        assert_eq!(WideRational::parse(&format!("{past}/{past}"), 1), working);
        assert_eq!(
            WideRational::parse(&format!("1/{past}"), MAX_LIMBS),
            working
        );
        assert_eq!(
            WideRational::parse(&format!("0.{past}"), MAX_LIMBS),
            working
        );
        // Zeros in front hold no limb, so they are read whatever their number.
        let zeros = "0".repeat(200_000);
        assert_eq!(
            WideRational::parse(&format!("{zeros}6/{zeros}4"), 1),
            Ok(r("3/2"))
        );
        // A zero denominator is refused as one, however long the numerator.
        outside(
            WideRational::parse(&format!("{past}/0"), 1),
            "wide rational",
        );
        // What fits the working size and not the budget is refused with the budget.
        assert_eq!(
            WideRational::parse(&format!("{fits}/7"), MAX_LIMBS),
            Err(spent(MAX_LIMBS))
        );
    }

    /// The worked numbers of Brent & Zimmermann's Modern Computer Arithmetic (2010, version 0.5.9),
    /// each by its printed page.
    #[test]
    fn the_worked_numbers_of_brent_and_zimmermann_come_out() {
        // Page 16, the example of Algorithm 1.6 (BasecaseDivRem): A = 766 970 544 842 443 844 by
        // B = 862 664 913 gives the quotient 889 071 217 and the remainder 778 334 723.
        let (a, b) = (766_970_544_842_443_844_u64, 862_664_913_u64);
        let (q, r) = (889_071_217_u64, 778_334_723_u64);
        let division = w(a.into()).div_rem(&w(b.into())).unwrap();
        assert!(division.quotient == w(q.into()) && division.remainder == w(r.into()));
        assert_eq!(
            check_division(&w(a.into()), &w(b.into()), &division),
            Ok(true)
        );
        // The same numbers through the one kernel, at every digit size at which the divisor holds
        // two digits or more: 29 bits and below.
        for bits in 1..=29 {
            assert!(digits(b, bits).len() >= 2);
            let d = divide_digits(&digits(a, bits), &digits(b, bits), bits).unwrap();
            assert_eq!(
                (d.quotient, d.remainder),
                (digits(q, bits), digits(r, bits)),
                "{bits} bits"
            );
        }
        // Page 3: 6 006 004 009 001 003 × 7 001 002 001 007 = 42 048 046 085 072 086 042 070 010 021.
        let product = w(6_006_004_009_001_003)
            .checked_mul(&w(7_001_002_001_007))
            .unwrap();
        assert!(product == p("42048046085072086042070010021"));
        // Page 4: with a = 123 and b = 456, the product is 56088.
        assert!(w(123).checked_mul(&w(456)).unwrap() == w(56_088));
        // Page 30, Euclid's algorithm on a = 427 419 669 081 and b = 321 110 693 270: the first
        // quotients are 1, 3, 48; a − b and −3a + 4b are 106 308 975 811 and 2 183 765 837; and
        // −148a + 197b and 441a − 587b are 695 550 202 and 97 115 231.
        let (a, b) = (w(427_419_669_081), w(321_110_693_270));
        let first = a.div_rem(&b).unwrap();
        assert!(first.quotient == w(1) && first.remainder == w(106_308_975_811));
        let second = b.div_rem(&first.remainder).unwrap();
        assert!(second.quotient == w(3) && second.remainder == w(2_183_765_837));
        let third = first.remainder.div_rem(&second.remainder).unwrap();
        assert!(third.quotient == w(48));
        let combined = |s: i128, t: i128| {
            let (left, right) = (w(s).checked_mul(&a).unwrap(), w(t).checked_mul(&b).unwrap());
            left.checked_add(&right).unwrap()
        };
        assert!(combined(1, -1) == first.remainder && combined(-3, 4) == second.remainder);
        let (x, y) = (combined(-148, 197), combined(441, -587));
        assert!(x == w(695_550_202) && y == w(97_115_231));
        // Each pair may take the place of the one before it, so the three have one greatest
        // common divisor. The book does not print it.
        let common = a.gcd(&b).unwrap();
        assert!(common == first.remainder.gcd(&second.remainder).unwrap());
        assert!(common == x.gcd(&y).unwrap());
    }

    fn m(n: i128) -> WideInteger {
        WideInteger::new(n, MAX_LIMBS).unwrap()
    }

    /// Two to the `k`, its limbs written directly, at the ceiling's budget.
    fn power(k: u64) -> WideInteger {
        let mut limbs = vec![0u64; (k / 64) as usize];
        limbs.push(1 << (k % 64));
        WideInteger {
            negative: false,
            limbs,
            budget: MAX_LIMBS,
        }
    }

    /// The largest number of 4,096 limbs, 2^262,144 − 1.
    fn top() -> WideInteger {
        power(262_144).checked_sub(&m(1)).unwrap()
    }

    fn q(n: &WideInteger, d: &WideInteger) -> WideRational {
        WideRational::new(n, d).unwrap()
    }

    /// The bits of the nearest float.
    fn nearest(x: &WideRational) -> u64 {
        x.nearest_f64().unwrap().to_bits()
    }

    /// The floor of the square root of a `u128`, by bisection: the largest r with r² ≤ n.
    fn bisected(n: u128) -> u128 {
        let (mut lo, mut hi) = (0u128, 1u128 << 64);
        while hi - lo > 1 {
            let mid = lo + (hi - lo) / 2;
            if mid.checked_mul(mid).is_some_and(|m| m <= n) {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        lo
    }

    /// The passes of the iteration from the start `sqrt_rem` takes: one long division each.
    fn passes(n: &WideInteger) -> usize {
        let half = n.bits().div_ceil(2);
        let mut start = vec![0u64; (half / 64) as usize];
        start.push(1 << (half % 64));
        let mut count = 0;
        newton_root(&n.limbs, start, &mut |_| count += 1);
        count
    }

    fn root_of(n: &WideInteger) -> (WideInteger, WideInteger) {
        let root = n.sqrt_rem().unwrap();
        (root.root, root.remainder)
    }

    #[test]
    fn the_square_root_of_brent_and_zimmermann_comes_out() {
        // Page 26: SqrtRem on m = 123 456 789 gives s = 11 111 and r = 2 468.
        let book = m(123_456_789);
        assert_eq!(root_of(&book), (m(11_111), m(2_468)));
        assert_eq!(check_root(&book, &book.sqrt_rem().unwrap()), Ok(true));
        let run = |start: u64| {
            let mut seen = Vec::new();
            let root = newton_root(&book.limbs, vec![start], &mut |u| seen.push(u[0]));
            (root, seen)
        };
        // SqrtInt from u = m: "we successively get s = 61 728 395, 30 864 198, ..., 11 111, 11 111".
        let printed = [
            61_728_395, 30_864_198, 15_432_100, 7_716_053, 3_858_034, 1_929_032, 964_547, 482_337,
            241_296, 120_903, 60_962, 31_493, 17_706, 12_339, 11_172, 11_111, 11_111,
        ];
        assert_eq!(run(123_456_789), (vec![11_111], printed.to_vec()));
        // From 12 000 the page prints "s = 11 144, then s = 11 111"; the stopping test forms 11 111
        // once more.
        assert_eq!(run(12_000), (vec![11_111], vec![11_144, 11_111, 11_111]));
        // From the start sqrt_rem takes, 2^14, as 123 456 789 has 27 bits.
        assert_eq!(book.bits(), 27);
        assert_eq!(
            run(1 << 14),
            (vec![11_111], vec![11_959, 11_141, 11_111, 11_111])
        );
    }

    #[test]
    fn the_square_root_is_the_floor_with_its_remainder() {
        let cases: [(i128, i128, i128); 7] = [
            (0, 0, 0),
            (1, 1, 0),
            (2, 1, 1),
            (3, 1, 2),
            (4, 2, 0),
            (u64::MAX as i128, 4_294_967_295, 8_589_934_590),
            (1 << 64, 4_294_967_296, 0),
        ];
        for (n, s, r) in cases {
            assert_eq!(root_of(&m(n)), (m(s), m(r)), "{n}");
        }
        let max = root_of(&m(i128::MAX));
        assert_eq!(
            max,
            (m(13_043_817_825_332_782_212), m(9_119_501_915_260_492_783))
        );
        assert_eq!(root_of(&power(254)), (power(127), m(0)));
        // A perfect square, one less and one more, at every size the tests reach.
        for k in [1u64, 31, 32, 63, 64, 65, 127, 128, 1000, 4095] {
            let s = power(k).checked_add(&m(3)).unwrap();
            let square = s.checked_mul(&s).unwrap();
            let one = m(1);
            assert_eq!(root_of(&square), (s.clone(), m(0)));
            let below = square.checked_sub(&one).unwrap();
            let twice = s.checked_add(&s).unwrap();
            assert_eq!(
                root_of(&below),
                (
                    s.checked_sub(&one).unwrap(),
                    twice.checked_sub(&m(2)).unwrap()
                )
            );
            assert_eq!(root_of(&square.checked_add(&one).unwrap()), (s, one));
        }
        // Both parts stand at the number's budget, which they always fit.
        let one_limb = WideInteger::new(u64::MAX.into(), 1)
            .unwrap()
            .sqrt_rem()
            .unwrap();
        assert_eq!(
            (one_limb.root.budget(), one_limb.remainder.budget()),
            (1, 1)
        );
        // The refusal: a number below zero, in sqrt_rem and in check_root.
        for n in [-1, i128::MIN] {
            outside(m(n).sqrt_rem(), "a wide square root");
            outside(
                check_root(&m(n), &Root::new(m(0), m(0))),
                "a wide square root",
            );
        }
    }

    #[test]
    fn the_root_of_a_number_at_the_ceiling_is_found_and_checked() {
        // 2^262,144 − 1: the root 2^131,072 − 1 of 2,048 limbs, the remainder 2^131,073 − 2.
        let n = top();
        let root = n.sqrt_rem().unwrap();
        let s = power(131_072).checked_sub(&m(1)).unwrap();
        assert_eq!(root.root.limbs(), 2048);
        assert!(root.root == s);
        assert!(root.remainder == power(131_073).checked_sub(&m(2)).unwrap());
        assert_eq!(check_root(&n, &root), Ok(true));
        assert_eq!(passes(&n), 2);
        let next = Root::new(power(131_072), m(0));
        assert_eq!(check_root(&n, &next), Ok(false));
    }

    #[test]
    fn every_root_below_2_16_and_seeded_ones_keep_the_law() {
        let mut most = 0;
        for n in 1..1u32 << 16 {
            most = most.max(passes(&m(n.into())));
        }
        assert_eq!(most, 5);
        for n in 0..1u32 << 16 {
            let (s, r) = root_of(&m(n.into()));
            let (s, r) = (s.to_i128().unwrap(), r.to_i128().unwrap());
            assert_eq!(s as u128, bisected(n.into()), "{n}");
            assert!(s * s + r == i128::from(n) && 0 <= r && r <= 2 * s);
        }
        let mut words = Words(17);
        for _ in 0..2_000 {
            let n =
                (u128::from(words.next()) << 64 | u128::from(words.next())) >> (words.next() % 128);
            let x =
                WideInteger::from_parts(false, trim(vec![n as u64, (n >> 64) as u64]), 2).unwrap();
            let (s, r) = root_of(&x);
            let s = s.to_i128().unwrap() as u128;
            assert_eq!(s, bisected(n));
            assert_eq!(r.to_i128().unwrap() as u128, n - s * s);
        }
        let rounds = if cfg!(debug_assertions) { 20 } else { 200 };
        for limbs in [4usize, 64] {
            for _ in 0..rounds {
                let n = words.wide(limbs);
                let n = if n.signum() < 0 { n.negated() } else { n };
                let root = n.sqrt_rem().unwrap();
                let (s, r) = (&root.root, &root.remainder);
                let next = s.checked_add(&m(1)).unwrap();
                assert!(s.checked_mul(s).unwrap() <= n && n < next.checked_mul(&next).unwrap());
                assert!(s.checked_mul(s).unwrap().checked_add(r).unwrap() == n);
                assert!(*r <= s.checked_add(s).unwrap() && r.signum() >= 0);
                assert_eq!(check_root(&n, &root), Ok(true));
            }
        }
    }

    #[test]
    fn a_root_that_is_not_the_floor_is_false() {
        let w = |n: i128| WideInteger::new(n, 64).unwrap();
        assert_eq!(check_root(&w(17), &Root::new(w(4), w(1))), Ok(true));
        assert_eq!(check_root(&w(17), &Root::new(w(3), w(8))), Ok(false));
        assert_eq!(check_root(&w(17), &Root::new(w(5), w(-8))), Ok(false));
        assert_eq!(check_root(&w(16), &Root::new(w(4), w(0))), Ok(true));
        assert_eq!(check_root(&w(0), &Root::new(w(0), w(0))), Ok(true));
        assert_eq!(check_root(&w(0), &Root::new(w(1), w(-1))), Ok(false));
        // Every claim of a root and a remainder from −3 to 40 against every number below 400:
        // exactly one is true, the floor's.
        for n in 0..400 {
            let mut passed = Vec::new();
            for s in -3..=40 {
                for r in -3..=40 {
                    if check_root(&w(n), &Root::new(w(s), w(r))).unwrap() {
                        passed.push((s, r));
                    }
                }
            }
            let s = bisected(n as u128) as i128;
            assert_eq!(passed, vec![(s, n - s * s)], "{n}");
        }
        // A root with more bits than half the number's is false before any product, however its
        // remainder reads; and a forged root of the ceiling's size is answered, never refused.
        let n = top();
        assert_eq!(check_root(&m(3), &Root::new(m(2), m(-1))), Ok(false));
        assert_eq!(check_root(&n, &Root::new(n.clone(), m(0))), Ok(false));
        assert_eq!(check_root(&n, &Root::new(m(0), n.clone())), Ok(false));
        assert_eq!(check_root(&n, &Root::new(m(-1), m(0))), Ok(false));
    }

    #[test]
    fn the_nearest_floats_of_the_worked_examples_come_out_bit_for_bit() {
        let (one, two, three) = (m(1), m(2), m(3));
        let x = |n: i128, d: i128| q(&m(n), &m(d));
        assert_eq!(nearest(&x(0, 1)), 0);
        assert_eq!(nearest(&x(1, 3)), 0x3fd5_5555_5555_5555);
        assert_eq!(
            nearest(&x(1, 3)) & ((1 << 52) - 1) | 1 << 52,
            6_004_799_503_160_661
        );
        assert_eq!(nearest(&x(1, 10)), 0x3fb9_9999_9999_999a);
        assert_eq!(nearest(&x(-1, 10)), 0xbfb9_9999_9999_999a);
        // Ties: 2^53 + 1 goes down to the even 2^53, 2^53 + 3 up to the even 2^53 + 4.
        assert_eq!(nearest(&x((1 << 53) + 1, 1)), 0x4340_0000_0000_0000);
        assert_eq!(nearest(&x((1 << 53) + 3, 1)), 0x4340_0000_0000_0002);
        assert_eq!(nearest(&x(i128::MAX, 1)), 0x47e0_0000_0000_0000);
        assert_eq!(nearest(&x(i128::MIN, 1)), 0xc7e0_0000_0000_0000);
        assert_eq!(nearest(&x(u64::MAX.into(), 1)), 0x43f0_0000_0000_0000);
        // The largest float, and the last fraction below the midpoint to 2^1024.
        let largest = power(1024).checked_sub(&power(971)).unwrap();
        let midpoint = power(1024).checked_sub(&power(970)).unwrap();
        let below = midpoint.checked_sub(&one).unwrap();
        assert_eq!(
            nearest(&WideRational::integer(&largest)),
            0x7fef_ffff_ffff_ffff
        );
        assert_eq!(
            nearest(&WideRational::integer(&below)),
            0x7fef_ffff_ffff_ffff
        );
        let overflow = Err(Error::Overflow {
            operation: "the nearest float",
        });
        for past in [midpoint.clone(), top(), power(1024), power(4000)] {
            assert_eq!(WideRational::integer(&past).nearest_f64(), overflow);
            assert_eq!(
                WideRational::integer(&past).negated().nearest_f64(),
                overflow
            );
        }
        // The subnormal floats: 2^−1074; 2^−1075, a tie, to the even 0; 3/2^1076; just above
        // half the least one; ties at 3 and 5 halves of it, to the even 2 each.
        let tiny = |n: &WideInteger, k: u64| q(n, &power(k));
        assert_eq!(nearest(&tiny(&one, 1074)), 1);
        assert_eq!(nearest(&tiny(&one, 1074).negated()), 0x8000_0000_0000_0001);
        assert_eq!(nearest(&tiny(&one, 1075)), 0);
        assert_eq!(nearest(&tiny(&three, 1076)), 1);
        let just_above = tiny(&one, 1075).checked_add(&tiny(&one, 1200)).unwrap();
        assert_eq!(nearest(&just_above), 1);
        assert_eq!(nearest(&tiny(&three, 1075)), 2);
        assert_eq!(nearest(&tiny(&m(5), 1075)), 2);
        assert_eq!(nearest(&tiny(&one, 1050)), 0x0000_0000_0100_0000);
        // Zeros keep the sign: −2^−1076 is −0.0, and 0 is +0.0.
        assert_eq!(nearest(&tiny(&one, 1076).negated()), 0x8000_0000_0000_0000);
        assert_eq!(nearest(&tiny(&one, 1075).negated()), 0x8000_0000_0000_0000);
        // The least normal float and the midpoint below it, the tie going to the normal, even.
        assert_eq!(nearest(&tiny(&one, 1022)), 0x0010_0000_0000_0000);
        let between = tiny(&one, 1022).checked_sub(&tiny(&one, 1075)).unwrap();
        assert_eq!(nearest(&between), 0x0010_0000_0000_0000);
        let under = between.checked_sub(&tiny(&one, 1200)).unwrap();
        assert_eq!(nearest(&under), 0x000f_ffff_ffff_ffff);
        // Decimals: 314159/100000; 12345678901234567·10^6; 17976931348623158·10^292.
        assert_eq!(nearest(&x(314_159, 100_000)), 0x4009_21f9_f01b_866e);
        assert_eq!(
            nearest(&r("12345678901234567000000")),
            0x4484_ea15_b273_b38a
        );
        let edge = r(&format!("17976931348623158{}", "0".repeat(292)));
        assert_eq!(nearest(&edge), 0x7fef_ffff_ffff_ffff);
        // Parts that fill the ceiling: 1/(2^262,144 − 1) of either sign, and a ratio near 1.
        let n = top();
        assert_eq!(nearest(&q(&one, &n)), 0);
        assert_eq!(nearest(&q(&one, &n).negated()), 0x8000_0000_0000_0000);
        let near_one = q(&n, &n.checked_sub(&two).unwrap());
        assert_eq!(nearest(&near_one), 0x3ff0_0000_0000_0000);
        assert_eq!(check_nearest(&near_one, 1.0), Ok(true));
        for b in [0x3fef_ffff_ffff_ffff_u64, 0x3ff0_0000_0000_0001] {
            assert_eq!(check_nearest(&near_one, f64::from_bits(b)), Ok(false));
        }
    }

    #[test]
    fn a_claimed_float_is_checked_against_the_midpoints_to_its_neighbours() {
        let third = q(&m(1), &m(3));
        let x = third.nearest_f64().unwrap();
        let near = |b: u64| f64::from_bits(b);
        assert_eq!(check_nearest(&third, x), Ok(true));
        assert_eq!(check_nearest(&third, near(x.to_bits() - 1)), Ok(false));
        assert_eq!(check_nearest(&third, near(x.to_bits() + 1)), Ok(false));
        assert_eq!(check_nearest(&third, -x), Ok(false));
        let half = q(&m(1), &power(1075));
        assert_eq!(check_nearest(&half, 0.0), Ok(true));
        assert_eq!(check_nearest(&half, near(1)), Ok(false));
        assert_eq!(check_nearest(&half, -0.0), Ok(false));
        let largest = near(0x7fef_ffff_ffff_ffff);
        let below = power(1024).checked_sub(&power(970)).unwrap();
        let at = WideRational::integer(&below);
        let below = WideRational::integer(&below.checked_sub(&m(1)).unwrap());
        assert_eq!(check_nearest(&below, largest), Ok(true));
        assert_eq!(check_nearest(&at, largest), Ok(false));
        let zero = q(&m(0), &m(1));
        assert_eq!(check_nearest(&zero, -0.0), Ok(false));
        assert_eq!(check_nearest(&zero, 0.0), Ok(true));
        for not_finite in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -f64::NAN] {
            assert_eq!(check_nearest(&third, not_finite), Ok(false));
            assert_eq!(check_nearest(&zero, not_finite), Ok(false));
        }
        // At the ends of the range: far above and far below, by the bit lengths alone.
        let n = top();
        let huge = WideRational::integer(&n);
        assert_eq!(check_nearest(&huge, largest), Ok(false));
        assert_eq!(check_nearest(&huge, f64::INFINITY), Ok(false));
        let small = q(&m(1), &n);
        assert_eq!(check_nearest(&small, 0.0), Ok(true));
        assert_eq!(check_nearest(&small, near(1)), Ok(false));
        assert_eq!(check_nearest(&small.negated(), -0.0), Ok(true));
        assert_eq!(check_nearest(&small.negated(), 0.0), Ok(false));
    }

    #[test]
    fn the_nearest_float_keeps_its_laws_on_small_and_seeded_fractions() {
        // Every p/q with |p| < 2^8 and 1 ≤ q < 2^8: the double nearest, as Rational's division of
        // two exact doubles gives it, its check true, its neighbours false, and its oddness.
        let mut values = Vec::new();
        for p in -255i128..256 {
            for d in 1i128..256 {
                let x = q(&m(p), &m(d));
                let f = x.nearest_f64().unwrap();
                assert_eq!(f.to_bits(), Rational::new(p, d).unwrap().to_f64().to_bits());
                if p != 0 {
                    assert_eq!(nearest(&x.negated()), f.to_bits() ^ 1 << 63, "{p}/{d}");
                }
                values.push((Rational::new(p, d).unwrap(), f));
            }
        }
        values.sort_by_key(|a| a.0);
        assert!(values.windows(2).all(|v| v[0].1 <= v[1].1));
        // Seeded fractions of parts of up to 40 limbs, one part of each scaled by up to 2^2199: the
        // check passes the float given and is false for its two neighbours and its sign turned, and
        // the float lies in Rational's enclosure wherever the fraction is a Rational.
        let mut words = Words(23);
        let rounds = if cfg!(debug_assertions) { 300 } else { 3_000 };
        let mut sorted = Vec::new();
        for i in 0..rounds {
            let size = [1usize, 2, 3, 17, 18, 40][i % 6];
            let (a, b) = (words.wide(size), words.wide(size));
            if b.signum() == 0 {
                continue;
            }
            let shift = words.next() % 2200;
            let a = if i % 2 == 0 {
                a.checked_mul(&power(shift)).unwrap()
            } else {
                a
            };
            let b = if i % 2 == 1 {
                b.checked_mul(&power(shift)).unwrap()
            } else {
                b
            };
            let x = q(&a, &b);
            let Ok(f) = x.nearest_f64() else {
                // Refused exactly at 2^1024 − 2^970 and above.
                let limit = WideRational::integer(&power(1024).checked_sub(&power(970)).unwrap());
                let magnitude = if x.numerator().signum() < 0 {
                    x.negated()
                } else {
                    x.clone()
                };
                assert!(magnitude >= limit);
                continue;
            };
            assert_eq!(check_nearest(&x, f), Ok(true));
            let bits = f.to_bits();
            if bits & !(1 << 63) != 0 {
                assert_eq!(check_nearest(&x, f64::from_bits(bits - 1)), Ok(false));
                assert_eq!(nearest(&x.negated()), bits ^ 1 << 63);
            }
            assert_eq!(check_nearest(&x, f64::from_bits(bits + 1)), Ok(false));
            assert_eq!(check_nearest(&x, -f), Ok(false));
            if let Ok(rational) = x.to_rational() {
                let (lo, hi) = rational.enclose();
                assert!(lo <= f && f <= hi);
            }
            sorted.push((x, f));
        }
        sorted.sort_by(|a, b| a.0.cmp(&b.0));
        assert!(sorted.windows(2).all(|v| v[0].1 <= v[1].1));
        // A value that is a double gives that double, wherever Rational reads the double.
        for _ in 0..rounds {
            let f = f64::from_bits(words.next() & 0x7fef_ffff_ffff_ffff);
            let Ok(exact) = Rational::from_f64(f) else {
                continue;
            };
            let x = WideRational::from_rational(&exact, MAX_LIMBS).unwrap();
            assert_eq!(nearest(&x), f.to_bits());
            assert_eq!(nearest(&x.negated()), (-f).to_bits());
        }
    }

    #[test]
    fn the_root_and_float_checkers_call_nothing_of_what_they_check() {
        let source = include_str!("wide.rs");
        for text in [
            source.to_string(),
            source.replace("\r\n", "\n").replace('\n', "\r\n"),
        ] {
            let close = if text.contains("\r\n") {
                "\r\n}\r\n"
            } else {
                "\n}\n"
            };
            let body = |head: &str| {
                let start = text.find(head).expect("the checker");
                let end = start + text[start..].find(close).expect("its end");
                text[start..end].to_string()
            };
            let (root, near) = (body("pub fn check_root("), body("pub fn check_nearest("));
            assert!(root.len() > 300 && near.len() > 1_000, "{root}{near}");
            // The method of each, the private functions it and the division rest on, and the
            // refusals it writes: a checker writes its own.
            for name in [
                "sqrt_rem",
                "newton_root",
                "negative_root",
                "halved",
                "nearest_f64",
                "shifted_up",
                "long_division",
                "mag_",
                "from_parts",
                "Root::new",
                "Root {",
                "Cow",
                "overflow",
            ] {
                assert!(!root.contains(name), "check_root names {name}");
                assert!(!near.contains(name), "check_nearest names {name}");
            }
            // Neither reads a float as anything but its bits, and neither does float arithmetic.
            for name in [" as f64", "f64::from", "powi", "ldexp", "1.0", "0.5"] {
                assert!(!near.contains(name), "check_nearest names {name}");
            }
            // The checkers of a chosen direction, and the private functions they rest on: none
            // names a method of this module, a released checker, or what the methods rest on,
            // and none does float arithmetic.
            let checkers = [
                body("pub fn check_f64("),
                body("pub fn check_f64_exact("),
                body("pub fn check_nearest_exact("),
                body("pub fn check_enclosure("),
                body("fn claim_of_bits("),
                body("fn claim_of_value("),
                body("fn claim_holds("),
            ];
            assert!(checkers[6].len() > 3_000 && checkers[5].len() > 800);
            for checker in &checkers {
                for name in [
                    "sqrt_rem",
                    "newton_root",
                    "negative_root",
                    "halved",
                    "nearest_f64",
                    "shifted_up",
                    "long_division",
                    "mag_",
                    "from_parts",
                    "Cow",
                    "overflow",
                    "to_f64",
                    "enclose_f64",
                    "f64_of",
                    "from_f64",
                    "check_nearest(",
                    "check_root",
                    "check_fraction",
                    "check_division",
                    "rounded_bits",
                    "step_of",
                    "Step::",
                    "wide_of",
                    "LARGEST_BITS",
                    "INFINITE_BITS",
                    " as f64",
                    "f64::from",
                    "powi",
                    "ldexp",
                    "1.0",
                    "0.5",
                ] {
                    assert!(!checker.contains(name), "a checker names {name}: {checker}");
                }
            }
        }
    }

    const DIRECTIONS: [Rounding; 6] = [
        Rounding::NearestEven,
        Rounding::Floor,
        Rounding::Ceiling,
        Rounding::TowardsZero,
        Rounding::AwayFromZero,
        Rounding::NearestAway,
    ];
    const EDGES: [Edge; 3] = [Edge::Refuse, Edge::Extended, Edge::Largest];
    const MAX_BITS: u64 = 0x7fef_ffff_ffff_ffff;
    const INF_BITS: u64 = 0x7ff0_0000_0000_0000;

    /// The exact value of a float, by `from_f64`.
    fn exact(x: f64) -> WideRational {
        WideRational::from_f64(x, 17).unwrap()
    }

    /// The bits of the rounding, or `None` where it is refused with the nearest float's Overflow.
    fn rounded(v: &WideRational, d: Rounding, e: Edge) -> Option<u64> {
        match v.to_f64(d, e) {
            Ok(x) => Some(x.to_bits()),
            Err(Error::Overflow {
                operation: "the nearest float",
            }) => None,
            other => panic!("{other:?}"),
        }
    }

    /// The fraction `count·2^k`.
    fn times_two_to(count: i128, k: i64) -> WideRational {
        if k >= 0 {
            WideRational::integer(&m(count).checked_mul(&power(k as u64)).unwrap())
        } else {
            q(&m(count), &power(k.unsigned_abs()))
        }
    }

    /// The values the laws are held on: the edges of the range and of the zeros, each with a
    /// hair either side, both signs, and seeded fractions of up to 400 bits a part.
    fn sample(rounds: usize) -> Vec<WideRational> {
        let hair = times_two_to(1, -1200);
        let mut out = vec![q(&m(0), &m(1))];
        let mut add = |x: WideRational| {
            for y in [
                x.checked_sub(&hair).unwrap(),
                x.clone(),
                x.checked_add(&hair).unwrap(),
            ] {
                out.push(y.negated());
                out.push(y);
            }
        };
        for (count, k) in [
            (1, -1074),
            (1, -1075),
            (3, -1076),
            (1, -1073),
            (1, -1022),
            ((1 << 53) - 1, -1075),
            (1, 0),
            (1, -1),
            ((1 << 53) + 1, 0),
            ((1 << 53) - 1, 971),
            ((1 << 54) - 1, 970),
            (1, 1024),
            (1, 1100),
        ] {
            add(times_two_to(count, k));
        }
        for (n, d) in [(1, 3), (1, 10), (2, 3), (-7, 11)] {
            add(q(&m(n), &m(d)));
        }
        let mut words = Words(2_026_122_501);
        for _ in 0..rounds {
            let (a, b) = (words.wide(7), words.wide(7));
            if b.signum() != 0 {
                out.push(q(&a, &b));
            }
        }
        out
    }

    #[test]
    fn the_exact_value_of_a_float_is_read_from_its_bits() {
        // Seven floats: the value and the limbs of its larger part.
        let cases: [(f64, &str, u32); 7] = [
            (0.1, "3602879701896397/36028797018963968", 1),
            (1.0, "1", 1),
            (-2.5, "-5/2", 1),
            (-0.0, "0", 1),
            (5e-324, "", 17),
            (2.2250738585072014e-308, "", 16),
            (f64::MAX, "", 16),
        ];
        for (x, text, limbs) in cases {
            let v = WideRational::from_f64(x, 17).unwrap();
            if !text.is_empty() {
                assert_eq!(v.to_string(), text);
            }
            assert_eq!(v.numerator().limbs().max(v.denominator().limbs()), limbs);
        }
        assert!(exact(5e-324) == q(&m(1), &power(1074)));
        assert!(exact(2.2250738585072014e-308) == q(&m(1), &power(1022)));
        let largest = power(1024).checked_sub(&power(971)).unwrap();
        assert!(exact(f64::MAX) == WideRational::integer(&largest));
        assert_eq!(largest.bits(), 1024);
        assert!(exact(-f64::MAX) == WideRational::integer(&largest).negated());
        // The refusals, in order: the budget, then NaN and the infinities, then the budget spent.
        outside(WideRational::from_f64(f64::NAN, 0), "wide budget");
        outside(WideRational::from_f64(1.0, MAX_LIMBS + 1), "wide budget");
        for x in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY, -f64::NAN] {
            outside(WideRational::from_f64(x, 1), "an exact float");
        }
        assert_eq!(
            WideRational::from_f64(f64::INFINITY, 1),
            Err(Error::OutsideDomain {
                operation: "an exact float",
                reason: "inf is not a finite number".into()
            })
        );
        for (x, budget) in [(5e-324, 16), (2.2250738585072014e-308, 15), (f64::MAX, 15)] {
            assert_eq!(
                WideRational::from_f64(x, budget),
                Err(Error::BudgetSpent { budget })
            );
            assert!(WideRational::from_f64(x, budget + 1).is_ok());
        }
        assert_eq!(WideRational::from_f64(1.5, 1).unwrap().budget(), 1);
        // Every boundary float and seeded bit patterns, both signs, give their exact
        // value, which gives the float back in every direction under every edge (-0.0 gives 0,
        // so +0.0); the value agrees with Rational's reading wherever that reads it.
        let mut words = Words(4);
        let rounds = if cfg!(debug_assertions) {
            2_000
        } else {
            50_000
        };
        let boundary = [
            0,
            1,
            2,
            0x000f_ffff_ffff_ffff,
            0x0010_0000_0000_0000,
            0x3ff0_0000_0000_0000,
        ];
        let patterns = boundary
            .into_iter()
            .chain([MAX_BITS - 1, MAX_BITS])
            .chain((0..rounds).map(|_| words.next() & MAX_BITS));
        for b in patterns {
            for x in [f64::from_bits(b), -f64::from_bits(b)] {
                let v = exact(x);
                let back = if b == 0 { 0 } else { x.to_bits() };
                for d in DIRECTIONS {
                    for e in EDGES {
                        assert_eq!(rounded(&v, d, e), Some(back), "{x:e}");
                    }
                }
                assert_eq!(
                    v.enclose_f64(Edge::Refuse),
                    Ok((f64::from_bits(back), f64::from_bits(back)))
                );
                if let Ok(r) = Rational::from_f64(x) {
                    assert!(v == WideRational::from_rational(&r, 2).unwrap());
                }
            }
        }
    }

    #[test]
    fn the_directions_and_edges_give_the_worked_figures() {
        const R: Option<u64> = None;
        let s = |b: u64| Some(b);
        let (max, inf, neg) = (s(MAX_BITS), s(INF_BITS), 1u64 << 63);
        let v1 = WideRational::from_rational(
            &Rational::new(1_252_281_126_245_216_946_637, 9_938_239_455_012_149).unwrap(),
            2,
        )
        .unwrap();
        let one_by = |k: u64| q(&m(1), &power(k));
        let at_max = WideRational::integer(
            &power(1024)
                .checked_sub(&power(971))
                .unwrap()
                .checked_add(&m(1))
                .unwrap(),
        );
        let big = WideRational::integer(&power(1100));
        // Each row: the value, then for Refuse, Extended and Largest the bits of NearestEven,
        // Floor, Ceiling and TowardsZero.
        let same = |row: [Option<u64>; 4]| [row, row, row];
        let rows: Vec<(WideRational, [[Option<u64>; 4]; 3])> = vec![
            (
                q(&m(1), &m(3)),
                same([
                    s(0x3fd5_5555_5555_5555),
                    s(0x3fd5_5555_5555_5555),
                    s(0x3fd5_5555_5555_5556),
                    s(0x3fd5_5555_5555_5555),
                ]),
            ),
            (
                q(&m(-1), &m(3)),
                same([
                    s(0xbfd5_5555_5555_5555),
                    s(0xbfd5_5555_5555_5556),
                    s(0xbfd5_5555_5555_5555),
                    s(0xbfd5_5555_5555_5555),
                ]),
            ),
            (
                q(&m(1), &m(10)),
                same([
                    s(0x3fb9_9999_9999_999a),
                    s(0x3fb9_9999_9999_9999),
                    s(0x3fb9_9999_9999_999a),
                    s(0x3fb9_9999_9999_9999),
                ]),
            ),
            (
                at_max.clone(),
                [[max, max, R, max], [max, max, inf, max], [max; 4]],
            ),
            (big.clone(), [[R; 4], [inf, max, inf, max], [max; 4]]),
            (
                big.negated(),
                [
                    [R; 4],
                    [
                        s(INF_BITS | neg),
                        s(INF_BITS | neg),
                        s(MAX_BITS | neg),
                        s(MAX_BITS | neg),
                    ],
                    [s(MAX_BITS | neg); 4],
                ],
            ),
            (one_by(1100), same([s(0), s(0), s(1), s(0)])),
            (
                one_by(1100).negated(),
                same([s(neg), s(neg | 1), s(neg), s(neg)]),
            ),
            (q(&m(0), &m(1)), same([s(0); 4])),
            (
                v1.clone(),
                same([
                    s(0x40fe_c365_5a94_83fb),
                    s(0x40fe_c365_5a94_83fa),
                    s(0x40fe_c365_5a94_83fb),
                    s(0x40fe_c365_5a94_83fa),
                ]),
            ),
        ];
        for (v, by_edge) in &rows {
            for (e, row) in EDGES.iter().zip(by_edge) {
                for (d, want) in DIRECTIONS.iter().zip(row) {
                    assert_eq!(rounded(v, *d, *e), *want, "{v} {d:?} {e:?}");
                    let claimed = want.map_or(f64::NAN, f64::from_bits);
                    assert_eq!(check_f64(v, claimed, *d, *e), Ok(want.is_some()));
                }
            }
        }
        // The example of Rational::to_f64's own documentation through f64_of, and Rational's own to_f64, 2.19 units away.
        let r = v1.to_rational().unwrap();
        assert_eq!(nearest_f64_of(&r).to_bits(), 0x40fe_c365_5a94_83fb);
        assert_eq!(r.to_f64().to_bits(), 0x40fe_c365_5a94_83fd);
        for (d, want) in DIRECTIONS.iter().zip([
            0x40fe_c365_5a94_83fb_u64,
            0x40fe_c365_5a94_83fa,
            0x40fe_c365_5a94_83fb,
            0x40fe_c365_5a94_83fa,
        ]) {
            assert_eq!(f64_of(&r, *d).to_bits(), want);
        }
        // The worked enclosures, under Refuse and Extended; every value refused under Largest.
        let pairs: [(WideRational, Option<(f64, f64)>); 6] = [
            (
                q(&m(1), &m(3)),
                Some((0.3333333333333333, 0.33333333333333337)),
            ),
            (
                q(&m(-1), &m(3)),
                Some((-0.33333333333333337, -0.3333333333333333)),
            ),
            (q(&m(1), &m(10)), Some((0.09999999999999999, 0.1))),
            (big.clone(), None),
            (one_by(1100), Some((0.0, 5e-324))),
            (q(&m(0), &m(1)), Some((0.0, 0.0))),
        ];
        for (v, want) in &pairs {
            let bits = |p: (f64, f64)| (p.0.to_bits(), p.1.to_bits());
            match want {
                Some(p) => {
                    assert_eq!(v.enclose_f64(Edge::Refuse).map(bits), Ok(bits(*p)));
                    assert_eq!(v.enclose_f64(Edge::Extended).map(bits), Ok(bits(*p)));
                    assert_eq!(check_enclosure(v, p.0, p.1, Edge::Refuse), Ok(true));
                    assert_eq!(check_enclosure(v, p.0, p.1, Edge::Largest), Ok(false));
                }
                None => {
                    assert_eq!(
                        v.enclose_f64(Edge::Refuse),
                        Err(Error::Overflow {
                            operation: "the nearest float"
                        })
                    );
                    assert_eq!(v.enclose_f64(Edge::Extended), Ok((f64::MAX, f64::INFINITY)));
                    assert_eq!(
                        check_enclosure(v, f64::MAX, f64::INFINITY, Edge::Extended),
                        Ok(true)
                    );
                    assert_eq!(
                        check_enclosure(v, f64::MAX, f64::INFINITY, Edge::Refuse),
                        Ok(false)
                    );
                }
            }
            assert_eq!(
                v.enclose_f64(Edge::Largest),
                Err(Error::OutsideDomain {
                    operation: "an enclosure",
                    reason: "a saturated end does not hold the value".into()
                })
            );
        }
        // Between the largest float and the nearest's refusal, the nearest is MAX and the
        // enclosure under Refuse is refused.
        assert_eq!(at_max.nearest_f64(), Ok(f64::MAX));
        assert!(at_max.enclose_f64(Edge::Refuse).is_err());
        assert_eq!(
            big.negated().enclose_f64(Edge::Extended),
            Ok((f64::NEG_INFINITY, -f64::MAX))
        );
        // A value just below zero: (−2^−1074, −0.0).
        let below = one_by(1100).negated().enclose_f64(Edge::Refuse).unwrap();
        assert_eq!((below.0.to_bits(), below.1.to_bits()), (neg | 1, neg));
    }

    #[test]
    fn each_direction_passes_the_largest_float_at_its_threshold() {
        // For v > 0 the result passes MAX from 2^1024 − 2^970 (NearestEven and NearestAway),
        // 2^1024 (Floor and TowardsZero) and just above MAX (Ceiling and AwayFromZero); mirrored
        // below zero. A hair either side of
        // each threshold, under every edge, held by the method and by both checkers.
        let hair = times_two_to(1, -1200);
        let thresholds = [
            times_two_to((1 << 53) - 1, 971),
            times_two_to((1 << 54) - 1, 970),
            times_two_to(1, 1024),
        ];
        let passes = |v: &WideRational, d: Rounding| {
            let (a, negative) = if v.numerator().signum() < 0 {
                (v.negated(), true)
            } else {
                (v.clone(), false)
            };
            match (d, negative) {
                (Rounding::NearestEven | Rounding::NearestAway, _) => a >= thresholds[1],
                (Rounding::TowardsZero, _)
                | (Rounding::Floor, false)
                | (Rounding::Ceiling, true) => a >= thresholds[2],
                _ => a > thresholds[0],
            }
        };
        for t in &thresholds {
            for v in [
                t.checked_sub(&hair).unwrap(),
                t.clone(),
                t.checked_add(&hair).unwrap(),
            ] {
                for v in [v.negated(), v] {
                    let negative = v.numerator().signum() < 0;
                    let sign = u64::from(negative) << 63;
                    for d in DIRECTIONS {
                        let beyond = passes(&v, d);
                        for e in EDGES {
                            let got = rounded(&v, d, e);
                            let low = matches!(
                                (d, negative),
                                (Rounding::TowardsZero, _)
                                    | (Rounding::Floor, false)
                                    | (Rounding::Ceiling, true)
                            );
                            if beyond {
                                let want = match e {
                                    Edge::Refuse => None,
                                    Edge::Largest => Some(sign | MAX_BITS),
                                    _ if low => Some(sign | MAX_BITS),
                                    _ => Some(sign | INF_BITS),
                                };
                                assert_eq!(got, want, "{d:?} {e:?}");
                            } else {
                                let got = got.unwrap();
                                assert_eq!(got & !(1 << 63), got & !(1 << 63) & MAX_BITS);
                                assert!(got & !(1 << 63) <= MAX_BITS);
                            }
                            // The edges agree wherever the result is within the range.
                            if !beyond {
                                assert_eq!(got, rounded(&v, d, Edge::Refuse));
                            }
                            let x = got.map_or(f64::NAN, f64::from_bits);
                            assert_eq!(check_f64(&v, x, d, e), Ok(got.is_some()));
                            let finite = got.filter(|b| b & !(1 << 63) <= MAX_BITS);
                            if let Some(b) = finite {
                                assert_eq!(
                                    check_f64_exact(&v, &exact(f64::from_bits(b)), d, e),
                                    Ok(true)
                                );
                            }
                            // The infinities and MAX claimed by value: an infinite result has no
                            // exact claim.
                            let largest = exact(f64::MAX);
                            let claimed = if negative { largest.negated() } else { largest };
                            assert_eq!(
                                check_f64_exact(&v, &claimed, d, e),
                                Ok(finite == Some(sign | MAX_BITS))
                            );
                        }
                    }
                }
            }
        }
        // Three traps of a rule read on the floats alone: Floor's −0.0 at 0, Ceiling's +0.0 at −2^−1080, Floor's MAX at
        // 2^1100 under Refuse; each false.
        let zero = q(&m(0), &m(1));
        let small = times_two_to(-1, -1080);
        let big = times_two_to(1, 1100);
        assert_eq!(
            check_f64(&zero, -0.0, Rounding::Floor, Edge::Refuse),
            Ok(false)
        );
        assert_eq!(
            check_f64(&zero, 0.0, Rounding::Ceiling, Edge::Refuse),
            Ok(true)
        );
        assert_eq!(
            check_f64(&zero, -0.0, Rounding::Ceiling, Edge::Refuse),
            Ok(false)
        );
        assert_eq!(
            check_f64(&small, 0.0, Rounding::Ceiling, Edge::Refuse),
            Ok(false)
        );
        assert_eq!(
            check_f64(&small, -0.0, Rounding::Ceiling, Edge::Refuse),
            Ok(true)
        );
        assert_eq!(
            check_f64(&big, f64::MAX, Rounding::Floor, Edge::Refuse),
            Ok(false)
        );
        assert_eq!(
            check_f64(&big, f64::MAX, Rounding::Floor, Edge::Extended),
            Ok(true)
        );
        assert_eq!(
            check_f64(&big.negated(), -f64::MAX, Rounding::Ceiling, Edge::Refuse),
            Ok(false)
        );
        // Negation fails at 0 alone: every direction gives +0.0 there.
        for d in DIRECTIONS {
            assert_eq!(rounded(&zero, d, Edge::Refuse), Some(0));
        }
        let floor = zero.to_f64(Rounding::Floor, Edge::Refuse).unwrap();
        let ceiling = zero.to_f64(Rounding::Ceiling, Edge::Refuse).unwrap();
        assert_ne!(floor.to_bits(), (-ceiling).to_bits());
    }

    #[test]
    fn the_directions_keep_their_laws() {
        let rounds = if cfg!(debug_assertions) { 60 } else { 2_000 };
        for v in sample(rounds) {
            let negative = v.numerator().signum() < 0;
            let is_float = rounded(&v, Rounding::Floor, Edge::Extended)
                == rounded(&v, Rounding::Ceiling, Edge::Extended);
            // The order of the floats with the infinities, by exact values.
            let at_or_below = |b: u64| {
                let x = f64::from_bits(b);
                x == f64::NEG_INFINITY || (x != f64::INFINITY && exact(x) <= v)
            };
            let at_or_above = |b: u64| {
                let x = f64::from_bits(b);
                x == f64::INFINITY || (x != f64::NEG_INFINITY && exact(x) >= v)
            };
            for e in EDGES {
                let [near, floor, ceiling, zero, away, near_away] =
                    DIRECTIONS.map(|d| rounded(&v, d, e));
                let a = if negative { v.negated() } else { v.clone() };
                let saturated = e == Edge::Largest && a > exact(f64::MAX);
                // Floor and Ceiling hold the value, the nearest one of the two.
                if let (Some(lo), Some(hi)) = (floor, ceiling) {
                    if saturated {
                        assert_eq!((lo, hi), (u64::from(negative) << 63 | MAX_BITS, lo));
                    } else {
                        assert!(at_or_below(lo) && at_or_above(hi), "{v}");
                        assert_eq!(lo == hi, is_float);
                        // The next float above lo, the infinity above MAX, −0.0 above −2^−1074.
                        if lo != hi {
                            let next = match lo {
                                0x8000_0000_0000_0001 => 0x8000_0000_0000_0000,
                                0xfff0_0000_0000_0000 => 0xffef_ffff_ffff_ffff,
                                b if b >> 63 == 1 => b - 1,
                                b => b + 1,
                            };
                            assert_eq!(hi, next, "{v}");
                        }
                    }
                }
                if let Some(x) = near {
                    assert!(Some(x) == floor || Some(x) == ceiling);
                }
                assert_eq!(zero, if negative { ceiling } else { floor });
                assert_eq!(away, if negative { floor } else { ceiling });
                // The two nearest differ only at a tie, where NearestAway takes the one farther
                // from zero.
                if near_away != near {
                    let (lo, hi) = (floor.unwrap(), ceiling.unwrap());
                    let mid = exact(f64::from_bits(lo)).checked_add(&exact(f64::from_bits(hi)));
                    assert!(mid.unwrap() == v.checked_add(&v).unwrap(), "{v}");
                    assert_eq!(near_away, away, "{v}");
                }
                // The edges agree wherever Refuse gives a result.
                for (d, got) in DIRECTIONS
                    .iter()
                    .zip([near, floor, ceiling, zero, away, near_away])
                {
                    if let Some(refused_not) = rounded(&v, *d, Edge::Refuse) {
                        assert_eq!(got, Some(refused_not));
                    }
                }
                // Negation.
                if v.numerator().signum() != 0 {
                    let w = v.negated();
                    let flip = |x: Option<u64>| x.map(|b| b ^ 1 << 63);
                    assert_eq!(rounded(&w, Rounding::Floor, e), flip(ceiling));
                    assert_eq!(rounded(&w, Rounding::NearestEven, e), flip(near));
                    assert_eq!(rounded(&w, Rounding::TowardsZero, e), flip(zero));
                    assert_eq!(rounded(&w, Rounding::AwayFromZero, e), flip(away));
                    assert_eq!(rounded(&w, Rounding::NearestAway, e), flip(near_away));
                }
                // The nearest is nearest_f64's under Refuse.
                if e == Edge::Refuse {
                    assert_eq!(near, v.nearest_f64().ok().map(f64::to_bits));
                }
            }
        }
        // On Rationals: f64_of is to_f64 of the same value at two limbs; the
        // nearest is held by check_nearest, and Floor and Ceiling hold the value between them by
        // the order of fractions, the nearest one of the two; and the times Rational's to_f64,
        // within three units, is not the nearest are counted.
        let mut words = Words(1);
        let rounds = if cfg!(debug_assertions) {
            3_000
        } else {
            100_000
        };
        let extremes = [
            (i128::MIN, 1),
            (i128::MIN + 1, 1),
            (i128::MAX, 1),
            (1, i128::MAX),
            (-1, i128::MAX),
            (i128::MIN, i128::MAX),
            (1_252_281_126_245_216_946_637, 9_938_239_455_012_149),
        ];
        let seeded = (0..rounds).map(|_| {
            let n = (u128::from(words.next()) << 64 | u128::from(words.next())) as i128
                >> (words.next() % 127);
            let d = ((u128::from(words.next()) << 64 | u128::from(words.next()))
                >> (1 + words.next() % 127)) as i128;
            (n, d.max(1))
        });
        let mut differ = 0;
        let mut count = 0;
        let three = WideRational::parse("3", 64).unwrap();
        let (mut largest, mut largest_at) = (WideRational::parse("0", 64).unwrap(), String::new());
        for (n, d) in extremes.into_iter().chain(seeded) {
            let r = Rational::new(n, d).unwrap();
            let wide = WideRational::from_rational(&r, 2).unwrap();
            for dir in DIRECTIONS {
                assert_eq!(
                    Some(f64_of(&r, dir).to_bits()),
                    rounded(&wide, dir, Edge::Refuse)
                );
            }
            let x = nearest_f64_of(&r);
            assert_eq!(x.to_bits(), wide.nearest_f64().unwrap().to_bits());
            assert_eq!(check_nearest(&wide, x), Ok(true));
            let (lo, hi) = (f64_of(&r, Rounding::Floor), f64_of(&r, Rounding::Ceiling));
            assert!(exact(lo) <= wide && wide <= exact(hi));
            assert!(x.to_bits() == lo.to_bits() || x.to_bits() == hi.to_bits());
            let crude = r.to_f64();
            // Within three units in the last place, of the claim and of the value.
            let held = wide.with_budget(64).unwrap();
            for unit in [ErrorUnit::ClaimUlp, ErrorUnit::ValueUlp] {
                let e = float_error(&held, crude, unit).unwrap();
                let size = if e.numerator().signum() < 0 {
                    e.negated()
                } else {
                    e
                };
                assert!(size < three, "{r} {unit:?} {size}");
                if size > largest {
                    (largest, largest_at) = (size, format!("{r} in {unit:?}"));
                }
            }
            count += 1;
            if crude.to_bits() != x.to_bits() {
                differ += 1;
            }
        }
        // Rational's to_f64 is not the nearest on a share of them: 23,043 of 100,007 in the release build.
        assert!(differ > 0 && differ < count, "{differ} of {count}");
        println!("Rational::to_f64 is not the nearest float in {differ} of {count}");
        // The module's example, 2.19 units, is among them.
        assert!(largest > WideRational::parse("2", 64).unwrap());
        println!("its largest error is {largest} units, at {largest_at}");
    }

    #[test]
    fn the_checkers_pass_exactly_what_the_methods_give() {
        let rounds = if cfg!(debug_assertions) { 25 } else { 600 };
        let specials = [
            0.0,
            -0.0,
            5e-324,
            -5e-324,
            1e-323,
            2.2250738585072014e-308,
            1.0,
            -1.0,
            f64::MAX,
            -f64::MAX,
            f64::from_bits(MAX_BITS - 1),
            f64::INFINITY,
            f64::NEG_INFINITY,
            f64::NAN,
        ];
        for v in sample(rounds) {
            for e in EDGES {
                for d in DIRECTIONS {
                    let got = rounded(&v, d, e);
                    let mut claims = specials.to_vec();
                    if let Some(b) = got {
                        for c in [b, b ^ 1 << 63, b.wrapping_sub(1), b + 1] {
                            claims.push(f64::from_bits(c));
                        }
                    }
                    for x in claims {
                        let truth = got == Some(x.to_bits());
                        assert_eq!(check_f64(&v, x, d, e), Ok(truth), "{v} {x:e} {d:?} {e:?}");
                        if x.is_finite() {
                            let c = exact(x);
                            // By value: a zero claim matches either zero; an infinity none.
                            let want = got.is_some_and(|b| {
                                let y = f64::from_bits(b);
                                y.is_finite() && exact(y) == c
                            });
                            assert_eq!(check_f64_exact(&v, &c, d, e), Ok(want), "{v} {x:e}");
                        }
                    }
                }
                // check_enclosure: the true pair, and each end a step off.
                match v.enclose_f64(e) {
                    Ok((lo, hi)) => {
                        assert_eq!(check_enclosure(&v, lo, hi, e), Ok(true));
                        assert_eq!(
                            check_enclosure(&v, hi, lo, e),
                            Ok(lo.to_bits() == hi.to_bits())
                        );
                        for (a, b) in [
                            (lo.to_bits() ^ 1, hi.to_bits()),
                            (lo.to_bits(), hi.to_bits() ^ 1),
                        ] {
                            assert_eq!(
                                check_enclosure(&v, f64::from_bits(a), f64::from_bits(b), e),
                                Ok(false)
                            );
                        }
                    }
                    Err(_) => {
                        for (lo, hi) in [
                            (f64::MAX, f64::INFINITY),
                            (f64::NEG_INFINITY, -f64::MAX),
                            (f64::MAX, f64::MAX),
                        ] {
                            assert_eq!(check_enclosure(&v, lo, hi, e), Ok(false));
                        }
                    }
                }
            }
            // The two nearest checks agree on every float claim, and an exact 0 claims either
            // zero.
            for x in specials {
                if x.is_finite() && x != 0.0 {
                    assert_eq!(check_nearest(&v, x), check_nearest_exact(&v, &exact(x)));
                }
            }
            let zero = q(&m(0), &m(1));
            assert_eq!(
                check_nearest_exact(&v, &zero),
                Ok(check_nearest(&v, 0.0).unwrap() || check_nearest(&v, -0.0).unwrap())
            );
            if let Ok(x) = v.nearest_f64() {
                assert_eq!(check_nearest_exact(&v, &exact(x)), Ok(true));
                assert_eq!(
                    check_f64(&v, x, Rounding::NearestEven, Edge::Refuse),
                    check_nearest(&v, x)
                );
            }
        }
        // Fourteen worked exact claims.
        let w = |text: &str| WideRational::parse(text, MAX_LIMBS).unwrap();
        let limit = WideRational::integer(&power(1024).checked_sub(&power(970)).unwrap());
        let below = limit.checked_sub(&w("1")).unwrap();
        let cases = [
            (w("1/3"), w("1/3"), false),
            (w("1/3"), exact(0.3333333333333333), true),
            (w("1/2"), w("1"), false),
            (w("1"), w("1"), true),
            (w("1/2"), w("1/2"), true),
            (times_two_to(-1, -1080), w("0"), true),
            (times_two_to(1, -1080), w("0"), true),
            (w("0"), w("0"), true),
            (limit.clone(), exact(f64::MAX), false),
            (below, exact(f64::MAX), true),
            (times_two_to(1, -1075), w("0"), true),
            (times_two_to(3, -1076), exact(5e-324), true),
            (w("1/10"), w("1/10"), false),
            (w("1/10"), exact(0.1), true),
        ];
        for (i, (v, c, want)) in cases.iter().enumerate() {
            assert_eq!(check_nearest_exact(v, c), Ok(*want), "C{}", i + 1);
        }
        // Two values at the edges of a binade: a lower midpoint half a unit below every claim would
        // pass the first, and a quarter unit below every power of two would refuse the second.
        let v = w("1").checked_sub(&times_two_to(3, -55)).unwrap();
        assert_eq!(check_nearest_exact(&v, &w("1")), Ok(false));
        let v = times_two_to(1, -1022)
            .checked_sub(&times_two_to(3, -1077))
            .unwrap();
        assert_eq!(check_nearest_exact(&v, &times_two_to(1, -1022)), Ok(true));
        // What is no float's value is false whatever the value: a denominator that is not a
        // power of two, an odd part of 54 bits, an exponent below −1074, 2^1024 and past it.
        for c in [
            w("1/3"),
            times_two_to((1 << 53) + 1, 0),
            times_two_to((1 << 53) + 1, -1074),
            times_two_to(3, -1075),
            times_two_to(1, -1075),
            times_two_to(1, 1024),
            WideRational::integer(&top()),
            q(&m(1), &top()),
        ] {
            for d in DIRECTIONS {
                for e in EDGES {
                    assert_eq!(check_f64_exact(&c, &c, d, e), Ok(false), "{d:?} {e:?}");
                }
            }
        }
        // And what is: 2^53 − 1 at the least exponent, a power of two at each end.
        for c in [
            times_two_to((1 << 53) - 1, -1074),
            times_two_to(1, 1023),
            times_two_to(1, -1074),
        ] {
            assert_eq!(
                check_f64_exact(&c, &c, Rounding::NearestEven, Edge::Refuse),
                Ok(true)
            );
        }
        // check_nearest_exact is check_f64_exact of NearestEven under Refuse.
        let (third, tenth) = (w("1/3"), exact(0.1));
        for e in EDGES {
            assert_eq!(
                check_nearest_exact(&third, &tenth),
                check_f64_exact(&third, &tenth, Rounding::NearestEven, e)
            );
        }
    }

    #[test]
    fn an_enclosure_and_a_root_hold_a_wide_fraction() {
        // Two floats either side of a fraction of up to 400 bits a part, from nearest_f64,
        // from_f64 and one comparison, are the enclosure enclose_f64 gives.
        let mut words = Words(5);
        let rounds = if cfg!(debug_assertions) { 200 } else { 20_000 };
        for _ in 0..rounds {
            let (a, b) = (words.wide(7), words.wide(7));
            if b.signum() == 0 {
                continue;
            }
            let v = q(&a, &b);
            let x = v.nearest_f64().unwrap();
            let step = |up: bool| {
                let bits = x.to_bits();
                let away = (x > 0.0 || bits == 0) == up;
                f64::from_bits(match (away, bits) {
                    (true, b) => b + 1,
                    (false, 0x8000_0000_0000_0000) => 1,
                    (false, 0) => 0x8000_0000_0000_0001,
                    (false, b) => b - 1,
                })
            };
            let ex = exact(x);
            let (lo, hi) = match ex.cmp(&v) {
                Ordering::Equal => (x, x),
                Ordering::Less => (x, step(true)),
                Ordering::Greater => (step(false), x),
            };
            assert!(exact(lo) <= v && v <= exact(hi));
            assert_eq!(v.enclose_f64(Edge::Refuse), Ok((lo, hi)));
            assert_eq!(check_enclosure(&v, lo, hi, Edge::Refuse), Ok(true));
        }
        // sqrt(p/q) lies in [s, s + 1]/2^k, s the floor of the root of ⌊p·4^k/q⌋.
        for _ in 0..rounds / 10 {
            let (p, d) = (words.wide(3), words.wide(3));
            let (p, d) = (
                if p.signum() < 0 { p.negated() } else { p },
                if d.signum() < 0 { d.negated() } else { d },
            );
            if d.signum() == 0 {
                continue;
            }
            let k = words.next() % 300;
            let scale = power(2 * k);
            let s = p
                .checked_mul(&scale)
                .unwrap()
                .div_rem(&d)
                .unwrap()
                .quotient
                .sqrt_rem()
                .unwrap()
                .root;
            let (lo, hi) = (s.clone(), s.checked_add(&m(1)).unwrap());
            let fraction = q(&p, &d);
            let square = |x: &WideInteger| q(&x.checked_mul(x).unwrap(), &scale);
            assert!(square(&lo) <= fraction && fraction < square(&hi));
        }
        // A share of pairs in order, 19/24, to its nearest float and back by its value.
        let share = q(&m(19), &m(24));
        let x = share.nearest_f64().unwrap();
        assert_eq!(x, 0.7916666666666666);
        assert_eq!(check_nearest_exact(&share, &exact(x)), Ok(true));
        assert_eq!(check_nearest_exact(&share, &share), Ok(false));
    }

    /// The directions in the order of the worked figures: floor, ceiling, towards zero, nearest;
    /// then away from zero and the nearest with a tie away, whose worked figures are their own.
    const FCTN: [Rounding; 6] = [
        Rounding::Floor,
        Rounding::Ceiling,
        Rounding::TowardsZero,
        Rounding::NearestEven,
        Rounding::AwayFromZero,
        Rounding::NearestAway,
    ];

    /// The worked whole numbers: the value, and its whole number in the four directions of `FCTN`.
    fn worked_wholes() -> Vec<(WideRational, [WideInteger; 4])> {
        let two_100 = power(100);
        let two_99 = power(99);
        let one = m(1);
        let w11 = |last: &str| p(&format!("-567137278201564105772291012386280352{last}"));
        let rows: Vec<(WideRational, [WideInteger; 4])> = vec![
            (r("-7/2"), [m(-4), m(-3), m(-3), m(-4)]),
            (r("5/2"), [m(2), m(3), m(2), m(2)]),
            (r("7/2"), [m(3), m(4), m(3), m(4)]),
            (r("-5/2"), [m(-3), m(-2), m(-2), m(-2)]),
            (r("1/3"), [m(0), m(1), m(0), m(0)]),
            (r("-1/3"), [m(-1), m(0), m(0), m(0)]),
            (r("0"), [m(0), m(0), m(0), m(0)]),
            {
                let v = two_100.checked_add(&one).unwrap();
                (
                    WideRational::integer(&v),
                    [v.clone(), v.clone(), v.clone(), v],
                )
            },
            (
                q(&two_100.checked_add(&one).unwrap(), &m(2)),
                [
                    two_99.clone(),
                    two_99.checked_add(&one).unwrap(),
                    two_99.clone(),
                    two_99.clone(),
                ],
            ),
            (
                q(&m(i128::MAX), &m(2)),
                [
                    power(126).checked_sub(&one).unwrap(),
                    power(126),
                    power(126).checked_sub(&one).unwrap(),
                    power(126),
                ],
            ),
            (
                q(&m(i128::MIN), &m(3)),
                [w11("43"), w11("42"), w11("42"), w11("43")],
            ),
        ];
        rows
    }

    /// The worked decimal places: the value, the places, and the four answers of `FCTN`.
    fn worked_places() -> Vec<(WideRational, i32, [WideRational; 4])> {
        [
            ("1/4", 1, ["1/5", "3/10", "1/5", "1/5"]),
            ("-1/4", 1, ["-3/10", "-1/5", "-1/5", "-1/5"]),
            ("1250", -2, ["1200", "1300", "1200", "1200"]),
            ("-1250", -2, ["-1300", "-1200", "-1200", "-1200"]),
            ("2/3", 3, ["333/500", "667/1000", "333/500", "667/1000"]),
            (
                "-2/3",
                3,
                ["-667/1000", "-333/500", "-333/500", "-667/1000"],
            ),
            ("3/200", 2, ["1/100", "1/50", "1/100", "1/50"]),
            ("1/40", 2, ["1/50", "3/100", "1/50", "1/50"]),
        ]
        .into_iter()
        .map(|(v, d, answers)| (r(v), d, answers.map(r)))
        .collect()
    }

    /// The worked quotients: dividend, divisor, the Euclidean pair, and the four pairs of `FCTN`.
    #[allow(clippy::type_complexity)]
    fn worked_quotients() -> Vec<(WideInteger, WideInteger, Division, [Division; 4])> {
        let d = |q: WideInteger, r: i128| Division::new(q, m(r));
        let small = |n: i128, dv: i128, e: (i128, i128), rows: [(i128, i128); 4]| {
            (m(n), m(dv), d(m(e.0), e.1), rows.map(|(q, r)| d(m(q), r)))
        };
        let big = p("-422550200076076467165567735126");
        let big_up = p("-422550200076076467165567735125");
        vec![
            small(-7, 2, (-4, 1), [(-4, 1), (-3, -1), (-3, -1), (-4, 1)]),
            small(7, -2, (-3, 1), [(-4, -1), (-3, 1), (-3, 1), (-4, -1)]),
            small(-7, -2, (4, 1), [(3, -1), (4, 1), (3, -1), (4, 1)]),
            small(7, 2, (3, 1), [(3, 1), (4, -1), (3, 1), (4, -1)]),
            small(-6, 4, (-2, 2), [(-2, 2), (-1, -2), (-1, -2), (-2, 2)]),
            small(6, -4, (-1, 2), [(-2, -2), (-1, 2), (-1, 2), (-2, -2)]),
            small(-5, 10, (-1, 5), [(-1, 5), (0, -5), (0, -5), (0, -5)]),
            small(15, 10, (1, 5), [(1, 5), (2, -5), (1, 5), (2, -5)]),
            (
                power(100).checked_add(&m(1)).unwrap().negated(),
                m(3),
                d(big.clone(), 1),
                [
                    d(big.clone(), 1),
                    d(big_up.clone(), -2),
                    d(big_up, -2),
                    d(big, 1),
                ],
            ),
        ]
    }

    /// Ten to the `k` as a fraction, for a whole `k` of either sign.
    fn tenth_power(k: i32) -> WideRational {
        let ten_k = (0..k.unsigned_abs()).fold(m(1), |x, _| x.checked_mul(&m(10)).unwrap());
        if k >= 0 {
            WideRational::integer(&ten_k)
        } else {
            q(&m(1), &ten_k)
        }
    }

    #[test]
    fn the_rounding_checkers_pass_the_worked_figures_and_refuse_their_neighbours() {
        for (v, answers) in worked_wholes() {
            for (rounding, c) in FCTN.iter().zip(&answers) {
                assert_eq!(check_whole(&v, c, *rounding), Ok(true), "{v} {rounding:?}");
                for k in [-2, -1, 1, 2] {
                    let other = c.checked_add(&m(k)).unwrap();
                    assert_eq!(check_whole(&v, &other, *rounding), Ok(false), "{v} {other}");
                }
            }
        }
        for (v, d, answers) in worked_places() {
            let step = tenth_power(-d);
            let fine = tenth_power(-d - 1);
            for (rounding, c) in FCTN.iter().zip(&answers) {
                assert_eq!(
                    check_rounded(&v, d, c, *rounding),
                    Ok(true),
                    "{v} {d} {rounding:?}"
                );
                for off in [step.clone(), step.negated(), fine.clone(), fine.negated()] {
                    let other = c.checked_add(&off).unwrap();
                    assert_eq!(
                        check_rounded(&v, d, &other, *rounding),
                        Ok(false),
                        "{v} {other}"
                    );
                }
            }
        }
        for (n, d, _, answers) in worked_quotients() {
            for (rounding, c) in FCTN.iter().zip(&answers) {
                assert_eq!(
                    check_division_rounded(&n, &d, c, *rounding),
                    Ok(true),
                    "{n} {d}"
                );
                // The other directions' answers, where they differ, and a quotient a step away.
                for o in &answers {
                    if o != c {
                        assert_eq!(check_division_rounded(&n, &d, o, *rounding), Ok(false));
                    }
                }
                for k in [-1, 1] {
                    let q2 = c.quotient.checked_add(&m(k)).unwrap();
                    let r2 = c
                        .remainder
                        .checked_sub(&d.checked_mul(&m(k)).unwrap())
                        .unwrap();
                    let o = Division::new(q2, r2);
                    assert_eq!(check_division_rounded(&n, &d, &o, *rounding), Ok(false));
                }
            }
        }
    }

    #[test]
    fn the_rounding_methods_give_the_worked_figures() {
        for (v, answers) in worked_wholes() {
            for (rounding, c) in FCTN.iter().zip(&answers) {
                assert_eq!(&v.whole(*rounding), c, "{v} {rounding:?}");
                assert_eq!(v.whole(*rounding).budget(), v.budget());
                assert_eq!(
                    &v.round_to(0, *rounding).unwrap(),
                    &WideRational::integer(c)
                );
                if let Ok(exact) = v.to_rational() {
                    assert_eq!(whole_of(&exact, *rounding), c.to_i128().unwrap());
                }
            }
        }
        for (v, d, answers) in worked_places() {
            for (rounding, c) in FCTN.iter().zip(&answers) {
                assert_eq!(
                    &v.round_to(d, *rounding).unwrap(),
                    c,
                    "{v} {d} {rounding:?}"
                );
                let exact = v.to_rational().unwrap();
                assert_eq!(
                    round_of(&exact, d, *rounding).unwrap(),
                    c.to_rational().unwrap()
                );
            }
        }
        for (n, d, euclidean, answers) in worked_quotients() {
            assert_eq!(n.div_rem(&d).unwrap(), euclidean);
            for (rounding, c) in FCTN.iter().zip(&answers) {
                assert_eq!(
                    &n.div_rem_rounded(&d, *rounding).unwrap(),
                    c,
                    "{n} {d} {rounding:?}"
                );
            }
        }
        // The default is the released tie to the even one.
        assert_eq!(Rounding::default(), Rounding::NearestEven);
    }

    #[test]
    fn away_from_zero_and_the_nearest_with_a_tie_away_give_their_worked_figures() {
        let (af, na) = (Rounding::AwayFromZero, Rounding::NearestAway);
        // Whole numbers: the value, then AwayFromZero and NearestAway; 5/2 is where NearestAway
        // and NearestEven part.
        for (v, a, n) in [
            ("7/2", 4, 4),
            ("-7/2", -4, -4),
            ("5/2", 3, 3),
            ("-5/2", -3, -3),
            ("1/3", 1, 0),
            ("-1/3", -1, 0),
            ("5/3", 2, 2),
            ("2", 2, 2),
            ("-2", -2, -2),
            ("0", 0, 0),
        ] {
            let v = r(v);
            for (d, c) in [(af, a), (na, n)] {
                assert_eq!(v.whole(d), m(c), "{v} {d:?}");
                assert_eq!(whole_of(&v.to_rational().unwrap(), d), c);
                assert_eq!(check_whole(&v, &m(c), d), Ok(true));
                assert_eq!(check_whole(&v, &m(c + 1), d), Ok(false));
            }
        }
        assert_eq!(r("5/2").whole(Rounding::NearestEven), m(2));
        // Decimal places: the value, the places, then the two.
        for (v, digits, a, n) in [
            ("1/4", 1, "3/10", "3/10"),
            ("-1/4", 1, "-3/10", "-3/10"),
            ("1/8", 2, "13/100", "13/100"),
            ("1/3", 1, "2/5", "3/10"),
            ("2/3", 3, "667/1000", "667/1000"),
            ("1250", -2, "1300", "1300"),
            ("-1250", -2, "-1300", "-1300"),
        ] {
            let v = r(v);
            for (d, c) in [(af, r(a)), (na, r(n))] {
                assert_eq!(v.round_to(digits, d), Ok(c.clone()), "{v} {digits} {d:?}");
                let exact = v.to_rational().unwrap();
                assert_eq!(round_of(&exact, digits, d), Ok(c.to_rational().unwrap()));
                assert_eq!(check_rounded(&v, digits, &c, d), Ok(true));
            }
        }
        // Quotients: dividend, divisor, then (quotient, remainder) for the two.
        for (n, dv, a, b) in [
            (7, 2, (4, -1), (4, -1)),
            (-7, 2, (-4, 1), (-4, 1)),
            (7, -2, (-4, -1), (-4, -1)),
            (-7, -2, (4, 1), (4, 1)),
            (1, 3, (1, -2), (0, 1)),
            (5, 3, (2, -1), (2, -1)),
            (-5, 3, (-2, 1), (-2, 1)),
            (6, 2, (3, 0), (3, 0)),
        ] {
            for (d, (q0, r0)) in [(af, a), (na, b)] {
                let want = Division::new(m(q0), m(r0));
                assert_eq!(
                    m(n).div_rem_rounded(&m(dv), d),
                    Ok(want.clone()),
                    "{n} {dv} {d:?}"
                );
                assert_eq!(check_division_rounded(&m(n), &m(dv), &want, d), Ok(true));
            }
        }
        // Doubles, under Refuse: the value, then the bits of AwayFromZero and NearestAway.
        let tiny = |count: i128, k: u64| q(&m(count), &power(k));
        let rows = [
            (r("1/10"), 0x3fb9_9999_9999_999a, 0x3fb9_9999_9999_999a),
            (r("1/3"), 0x3fd5_5555_5555_5556, 0x3fd5_5555_5555_5555),
            (r("-1/3"), 0xbfd5_5555_5555_5556, 0xbfd5_5555_5555_5555),
            (
                r("9007199254740993"),
                0x4340_0000_0000_0001,
                0x4340_0000_0000_0001,
            ),
            (
                r("-9007199254740993"),
                0xc340_0000_0000_0001,
                0xc340_0000_0000_0001,
            ),
            (
                r("9007199254740995"),
                0x4340_0000_0000_0002,
                0x4340_0000_0000_0002,
            ),
            (
                r("9007199254740993/9007199254740992"),
                0x3ff0_0000_0000_0001,
                0x3ff0_0000_0000_0001,
            ),
            (tiny(1, 1075), 1, 1),
            (tiny(3, 1076), 1, 1),
            (tiny(-1, 1075), 0x8000_0000_0000_0001, 0x8000_0000_0000_0001),
            (tiny(1, 1076), 1, 0),
            (tiny(-1, 1076), 0x8000_0000_0000_0001, 0x8000_0000_0000_0000),
            (r("0"), 0, 0),
        ];
        for (v, a, n) in &rows {
            for (d, bits) in [(af, *a), (na, *n)] {
                assert_eq!(rounded(v, d, Edge::Refuse), Some(bits), "{v} {d:?}");
                assert_eq!(
                    check_f64(v, f64::from_bits(bits), d, Edge::Refuse),
                    Ok(true)
                );
                if let Ok(exact) = v.to_rational() {
                    assert_eq!(f64_of(&exact, d).to_bits(), bits);
                }
            }
        }
        // 2^53 + 1 and 2^−1075 are ties: NearestEven takes the even neighbour, the other two the
        // one away from zero.
        assert_eq!(
            rounded(&rows[3].0, Rounding::NearestEven, Edge::Refuse),
            Some(0x4340_0000_0000_0000)
        );
        assert_eq!(
            rounded(&rows[7].0, Rounding::NearestEven, Edge::Refuse),
            Some(0)
        );
        // The edge: just above MAX passes it away from zero and not to nearest; at the tie
        // 2^1024 − 2^970 the nearest of either tie passes it.
        let just_above = times_two_to((1 << 53) - 1, 971)
            .checked_add(&times_two_to(1, -1200))
            .unwrap();
        let tie = times_two_to((1 << 54) - 1, 970);
        for (v, a, n) in [(&just_above, None, Some(MAX_BITS)), (&tie, None, None)] {
            assert_eq!(rounded(v, af, Edge::Refuse), a);
            assert_eq!(rounded(v, na, Edge::Refuse), n);
            assert_eq!(
                rounded(&v.negated(), af, Edge::Extended),
                Some(INF_BITS | 1 << 63)
            );
            assert_eq!(rounded(v, af, Edge::Largest), Some(MAX_BITS));
        }
        assert_eq!(rounded(&tie, na, Edge::Extended), Some(INF_BITS));
    }

    #[test]
    fn the_rounding_checkers_decide_every_claim_near_the_answer() {
        for num in -40i128..=40 {
            for den in 1..=9 {
                let v = q(&m(num), &m(den));
                for rounding in FCTN {
                    let answer = v.whole(rounding);
                    for k in -3..=3 {
                        let c = answer.checked_add(&m(k)).unwrap();
                        assert_eq!(check_whole(&v, &c, rounding), Ok(k == 0), "{v} {c}");
                    }
                }
            }
        }
        for num in -30i128..=30 {
            for den in 1..=8 {
                let v = q(&m(num), &m(den));
                for d in -2..=2 {
                    let fine = tenth_power(-d - 1);
                    for rounding in FCTN {
                        let answer = v.round_to(d, rounding).unwrap();
                        // Claims a tenth of a step apart: on the grid every tenth one.
                        for k in -19i128..=19 {
                            let c = answer
                                .checked_add(&fine.checked_mul(&q(&m(k), &m(1))).unwrap())
                                .unwrap();
                            assert_eq!(
                                check_rounded(&v, d, &c, rounding),
                                Ok(k == 0),
                                "{v} {d} {c}"
                            );
                        }
                    }
                }
            }
        }
        for n in -30i128..=30 {
            for d in -7i128..=7 {
                if d == 0 {
                    continue;
                }
                for rounding in FCTN {
                    let answer = m(n).div_rem_rounded(&m(d), rounding).unwrap();
                    let q0 = answer.quotient.to_i128().unwrap();
                    for q1 in q0 - 3..=q0 + 3 {
                        for shift in -1..=1 {
                            let claim = Division::new(m(q1), m(n - d * q1 + shift));
                            let truth = q1 == q0 && shift == 0;
                            assert_eq!(
                                check_division_rounded(&m(n), &m(d), &claim, rounding),
                                Ok(truth),
                                "{n} {d} {rounding:?} {q1} {shift}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// The values the laws of rounding are held on: small fractions, the ends of `i128` over small
    /// denominators, and seeded fractions of up to `limbs` limbs a part.
    fn rounding_sample(rounds: usize, limbs: usize) -> Vec<WideRational> {
        let mut out = Vec::new();
        for num in -12i128..=12 {
            for den in 1..=6 {
                out.push(q(&m(num), &m(den)));
            }
        }
        for e in EXTREMES {
            for den in [1, 2, 3, 7] {
                out.push(q(&m(e), &m(den)));
            }
        }
        let mut words = Words(2_026_122_601);
        for _ in 0..rounds {
            let (a, b) = (words.wide(limbs), words.wide(limbs));
            if b.signum() != 0 {
                out.push(q(&a, &b));
            }
        }
        out
    }

    #[test]
    fn whole_numbers_keep_their_laws_of_order_sign_shift_and_places() {
        let rounds = if cfg!(debug_assertions) { 200 } else { 2_000 };
        let sample = rounding_sample(rounds, 8);
        let half = q(&m(1), &m(2));
        for v in &sample {
            let [fl, ce, tz, ne, af, na] = FCTN.map(|rounding| v.whole(rounding));
            let as_fraction = |x: &WideInteger| WideRational::integer(x);
            // L3: order.
            assert!(as_fraction(&fl) <= *v && *v <= as_fraction(&ce), "{v}");
            let is_whole = v.denominator().limbs == [1];
            let gap = ce.checked_sub(&fl).unwrap();
            assert_eq!(gap, m(if is_whole { 0 } else { 1 }), "{v}");
            assert_eq!(
                tz,
                if v.numerator().signum() >= 0 {
                    fl.clone()
                } else {
                    ce.clone()
                }
            );
            assert!(ne == fl || ne == ce);
            let positive = v.numerator().signum() > 0;
            assert_eq!(af, if positive { ce.clone() } else { fl.clone() }, "{v}");
            let distance = v.checked_sub(&as_fraction(&ne)).unwrap();
            let distance = if distance.numerator().signum() < 0 {
                distance.negated()
            } else {
                distance
            };
            assert!(distance <= half, "{v}");
            if distance == half {
                assert_eq!(ne.limbs.first().copied().unwrap_or(0) % 2, 0, "{v}");
                assert_eq!(na, af, "{v}");
            } else {
                assert_eq!(na, ne, "{v}");
            }
            // L4: sign.
            let minus = v.negated();
            assert_eq!(minus.whole(Rounding::Floor), ce.negated());
            assert_eq!(minus.whole(Rounding::Ceiling), fl.negated());
            assert_eq!(minus.whole(Rounding::TowardsZero), tz.negated());
            assert_eq!(minus.whole(Rounding::NearestEven), ne.negated());
            assert_eq!(minus.whole(Rounding::AwayFromZero), af.negated());
            assert_eq!(minus.whole(Rounding::NearestAway), na.negated());
            // L5: whole shifts.
            for k in [-3i128, -2, -1, 1, 2, 3] {
                let shifted = v.checked_add(&WideRational::integer(&m(k))).unwrap();
                for rounding in FCTN {
                    let same_side = (v.numerator().signum() > 0
                        && shifted.numerator().signum() > 0)
                        || (v.numerator().signum() < 0 && shifted.numerator().signum() < 0);
                    let holds = match rounding {
                        Rounding::NearestEven => k % 2 == 0 || distance != half,
                        Rounding::NearestAway => distance != half || same_side,
                        Rounding::TowardsZero | Rounding::AwayFromZero => {
                            (v.numerator().signum() >= 0 && shifted.numerator().signum() >= 0)
                                || (v.numerator().signum() <= 0
                                    && shifted.numerator().signum() <= 0)
                        }
                        _ => true,
                    };
                    if holds {
                        assert_eq!(
                            shifted.whole(rounding),
                            v.whole(rounding).checked_add(&m(k)).unwrap(),
                            "{v} {k} {rounding:?}"
                        );
                    }
                }
            }
            // L7: decimal places are whole numbers at the scale of the grid.
            for d in [-3, -1, 0, 1, 2, 5] {
                let scale = tenth_power(d);
                for rounding in FCTN {
                    let Ok(placed) = v.round_to(d, rounding) else {
                        continue;
                    };
                    let k = v.checked_mul(&scale).unwrap().whole(rounding);
                    assert_eq!(
                        placed,
                        WideRational::integer(&k).checked_div(&scale).unwrap()
                    );
                }
            }
            assert_eq!(v.round_to(0, Rounding::Floor).unwrap(), as_fraction(&fl));
        }
        // L6: monotone, on the sample in order.
        let mut sorted = sample.clone();
        sorted.sort();
        for pair in sorted.windows(2) {
            for rounding in FCTN {
                assert!(pair[0].whole(rounding) <= pair[1].whole(rounding));
                for d in [-2, 0, 3] {
                    if let (Ok(a), Ok(b)) =
                        (pair[0].round_to(d, rounding), pair[1].round_to(d, rounding))
                    {
                        assert!(a <= b, "{} {} {d}", pair[0], pair[1]);
                    }
                }
            }
        }
        // F4: two decimals enclose the value, a step apart unless equal.
        for v in sample.iter().skip(150) {
            for d in [-5, 0, 7, 30] {
                let (Ok(lo), Ok(hi)) = (
                    v.round_to(d, Rounding::Floor),
                    v.round_to(d, Rounding::Ceiling),
                ) else {
                    continue;
                };
                assert!(lo <= *v && *v <= hi);
                if lo != hi {
                    assert_eq!(hi.checked_sub(&lo).unwrap(), tenth_power(-d));
                }
            }
        }
    }

    /// The quotient each direction gives of two `i128`, by its definition written here: the floor
    /// of `n/d` and the fraction above it, as a share of `|d|`, read from Euclid's division, then
    /// the candidate the direction takes. Not for `i128::MIN` by −1.
    fn defined_quotient(n: i128, d: i128, rounding: Rounding) -> (i128, i128) {
        let (euclid, rest) = (n.div_euclid(d), n.rem_euclid(d));
        // n/d = euclid + rest/d: for d < 0 a rest above zero puts the floor one lower.
        let (floor, above) = if d > 0 || rest == 0 {
            (euclid, rest.unsigned_abs())
        } else {
            (euclid - 1, d.unsigned_abs() - rest.unsigned_abs())
        };
        let ceiling = if above == 0 { floor } else { floor + 1 };
        let below_zero = (n < 0) != (d < 0);
        let q = match rounding {
            Rounding::Floor => floor,
            Rounding::Ceiling => ceiling,
            Rounding::AwayFromZero => {
                if below_zero {
                    floor
                } else {
                    ceiling
                }
            }
            Rounding::NearestAway => match (2 * above).cmp(&d.unsigned_abs()) {
                Ordering::Less => floor,
                Ordering::Greater => ceiling,
                Ordering::Equal if below_zero => floor,
                Ordering::Equal => ceiling,
            },
            Rounding::TowardsZero => {
                if floor < 0 {
                    ceiling
                } else {
                    floor
                }
            }
            Rounding::NearestEven => match (2 * above).cmp(&d.unsigned_abs()) {
                Ordering::Less => floor,
                Ordering::Greater => ceiling,
                Ordering::Equal => {
                    if floor % 2 == 0 {
                        floor
                    } else {
                        ceiling
                    }
                }
            },
        };
        // The remainder fits i128 though d·q may not: the wrapping steps give it exactly.
        (q, n.wrapping_sub(d.wrapping_mul(q)))
    }

    #[test]
    fn quotients_keep_boutes_conditions_and_the_hosts_results() {
        let pair = |x: &Division| {
            (
                x.quotient.to_i128().unwrap(),
                x.remainder.to_i128().unwrap(),
            )
        };
        // Every small dividend and divisor, against the definitions and the host's / and %.
        for n in -60i128..=60 {
            for d in -9i128..=9 {
                if d == 0 {
                    continue;
                }
                for rounding in FCTN {
                    let got = m(n).div_rem_rounded(&m(d), rounding).unwrap();
                    assert_eq!(
                        pair(&got),
                        defined_quotient(n, d, rounding),
                        "{n} {d} {rounding:?}"
                    );
                    assert_eq!(got.quotient, q(&m(n), &m(d)).whole(rounding));
                }
                assert_eq!(
                    pair(&m(n).div_rem_rounded(&m(d), Rounding::TowardsZero).unwrap()),
                    (n / d, n % d)
                );
                let euclid = m(n).div_rem(&m(d)).unwrap();
                let by_sign = if d > 0 {
                    Rounding::Floor
                } else {
                    Rounding::Ceiling
                };
                assert_eq!(euclid, m(n).div_rem_rounded(&m(d), by_sign).unwrap());
            }
        }
        // The ends of i128, by every small and extreme divisor.
        for n in EXTREMES {
            for d in EXTREMES.iter().copied().chain([2, -2, 3, -3, 10, -7]) {
                if d == 0 {
                    continue;
                }
                for rounding in FCTN {
                    let got = m(n).div_rem_rounded(&m(d), rounding).unwrap();
                    if n == i128::MIN && d == -1 {
                        // Rust's / and % overflow here; the quotient is 2^127, past i128.
                        assert_eq!(got.quotient, power(127));
                        assert_eq!(got.remainder, m(0));
                        continue;
                    }
                    assert_eq!(
                        pair(&got),
                        defined_quotient(n, d, rounding),
                        "{n} {d} {rounding:?}"
                    );
                    if rounding == Rounding::TowardsZero {
                        assert_eq!(pair(&got), (n / d, n % d));
                    }
                }
            }
        }
        // Seeded wide numbers: Boute's three conditions, the quotient the whole number of n/d, the
        // remainder's side, and div_rem as Floor or Ceiling by the divisor's sign.
        let (rounds, limbs) = if cfg!(debug_assertions) {
            (150, 16)
        } else {
            (1_500, 64)
        };
        let mut words = Words(2_026_122_602);
        for _ in 0..rounds {
            let (n, d) = (words.wide(limbs), words.wide(limbs));
            if d.signum() == 0 {
                continue;
            }
            let v = q(&n, &d);
            for rounding in FCTN {
                let got = n.div_rem_rounded(&d, rounding).unwrap();
                assert_eq!(got.quotient, v.whole(rounding));
                let back = d
                    .checked_mul(&got.quotient)
                    .unwrap()
                    .checked_add(&got.remainder)
                    .unwrap();
                assert_eq!(back, n);
                let (r, dm) = (&got.remainder.limbs, &d.limbs);
                assert_eq!(mag_cmp(r, dm), Ordering::Less);
                if got.remainder.signum() != 0 {
                    match rounding {
                        Rounding::Floor => assert_eq!(got.remainder.signum(), d.signum()),
                        Rounding::Ceiling => assert_eq!(got.remainder.signum(), -d.signum()),
                        Rounding::TowardsZero => assert_eq!(got.remainder.signum(), n.signum()),
                        Rounding::AwayFromZero => assert_eq!(got.remainder.signum(), -n.signum()),
                        Rounding::NearestEven => {
                            assert_ne!(mag_cmp(&mag_add(r, r), dm), Ordering::Greater)
                        }
                        Rounding::NearestAway => match mag_cmp(&mag_add(r, r), dm) {
                            Ordering::Less => {}
                            Ordering::Equal => assert_eq!(got.remainder.signum(), -n.signum()),
                            Ordering::Greater => panic!("{n} {d}"),
                        },
                    }
                }
                assert_eq!(check_division_rounded(&n, &d, &got, rounding), Ok(true));
            }
            let by_sign = if d.signum() > 0 {
                Rounding::Floor
            } else {
                Rounding::Ceiling
            };
            assert_eq!(
                n.div_rem(&d).unwrap(),
                n.div_rem_rounded(&d, by_sign).unwrap()
            );
        }
        // Refused as div_rem refuses: a divisor of zero, and a quotient past the smaller budget.
        for rounding in FCTN {
            outside(m(7).div_rem_rounded(&m(0), rounding), "wide division");
            let wide = power(200).with_budget(4).unwrap();
            let narrow = WideInteger::new(3, 1).unwrap();
            assert_eq!(wide.div_rem_rounded(&narrow, rounding), Err(spent(1)));
            assert_eq!(wide.div_rem(&narrow), Err(spent(1)));
            outside(
                check_division_rounded(&m(7), &m(0), &Division::new(m(0), m(7)), rounding),
                "wide division",
            );
        }
    }

    #[test]
    fn a_rational_rounds_as_rational_round_and_as_a_wide_fraction() {
        let mut values: Vec<Rational> = Vec::new();
        for e in EXTREMES {
            for den in [1, 2, 3, 7, 10, 1 << 64, i128::MAX] {
                values.push(Rational::new(e, den).unwrap());
            }
        }
        for num in -30i128..=30 {
            for den in 1..=12 {
                values.push(Rational::new(num, den).unwrap());
            }
        }
        let mut words = Words(2_026_122_603);
        let rounds = if cfg!(debug_assertions) { 300 } else { 3_000 };
        for _ in 0..rounds {
            let shift = words.next() % 127;
            let a = (words.next() as i128 | (words.next() as i128) << 64) >> shift;
            let b = (words.next() as i128 & i128::MAX) >> (words.next() % 127);
            if b != 0 {
                values.push(Rational::new(a, b).unwrap());
            }
        }
        for r in &values {
            let wide2 = WideRational::from_rational(r, 2).unwrap();
            let wide64 = WideRational::from_rational(r, 64).unwrap();
            // L1 for whole numbers, and L2.
            assert_eq!(
                whole_of(r, Rounding::NearestEven),
                r.round(0).unwrap().numerator()
            );
            for rounding in FCTN {
                assert_eq!(
                    whole_of(r, rounding),
                    wide2.whole(rounding).to_i128().unwrap(),
                    "{r}"
                );
            }
            for d in -40..=40 {
                // L1: the default is Rational::round, refusing where it refuses, with its error.
                assert_eq!(round_of(r, d, Rounding::NearestEven), r.round(d), "{r} {d}");
                for rounding in FCTN {
                    let one = round_of(r, d, rounding);
                    let two = wide2.round_to(d, rounding);
                    if let Ok(x) = &one {
                        // L2: wherever round_of answers, two limbs answer with it.
                        assert_eq!(
                            two.as_ref().map(|y| y.to_rational().unwrap()),
                            Ok(*x),
                            "{r} {d}"
                        );
                        assert_eq!(
                            wide64.round_to(d, rounding).unwrap().to_rational().unwrap(),
                            *x
                        );
                    } else {
                        assert!(matches!(one, Err(Error::Overflow { .. })), "{one:?}");
                    }
                }
            }
        }
        // The refusals of Rational::round, by their operations, in every direction.
        let big = Rational::integer(i128::MAX);
        let third = Rational::new(1, 3).unwrap();
        let multiplication = Err(Error::Overflow {
            operation: "rational multiplication",
        });
        let rounding_op = Err(Error::Overflow {
            operation: "rational rounding",
        });
        for rounding in FCTN {
            assert_eq!(round_of(&big, 1, rounding), multiplication);
            assert_eq!(round_of(&third, 39, rounding), rounding_op);
            assert_eq!(round_of(&third, -39, rounding), rounding_op);
            assert_eq!(round_of(&third, i32::MIN, rounding), rounding_op);
            assert_eq!(round_of(&third, i32::MAX, rounding), rounding_op);
            assert_eq!(round_of(&Rational::ZERO, 38, rounding), Ok(Rational::ZERO));
            assert_eq!(whole_of(&Rational::integer(i128::MIN), rounding), i128::MIN);
            assert_eq!(whole_of(&big, rounding), i128::MAX);
        }
        let floor = Rational::integer(i128::MAX - 7);
        assert_eq!(round_of(&big, -1, Rounding::Floor), Ok(floor));
        assert_eq!(round_of(&big, -1, Rounding::TowardsZero), Ok(floor));
        assert_eq!(round_of(&big, -1, Rounding::Ceiling), multiplication);
        assert_eq!(round_of(&big, -1, Rounding::NearestEven), multiplication);
        assert_eq!(
            round_of(&third, 38, Rounding::Floor).unwrap().denominator(),
            10i128.pow(38)
        );
        // A value at the end of i128 to one place is refused, though as a wide fraction its
        // answer is the value itself.
        let wide_big = WideRational::from_rational(&big, 3).unwrap();
        assert_eq!(
            wide_big.round_to(1, Rounding::Floor).unwrap().to_rational(),
            Ok(big)
        );
    }

    #[test]
    fn round_to_refuses_a_power_past_its_budget_before_it_is_formed() {
        let third = |budget: u32| WideRational::parse("1/3", budget).unwrap();
        for budget in [1u32, 2, 64] {
            let edge = (20 * budget) as i32;
            for rounding in FCTN {
                for d in [edge, -edge, i32::MIN, i32::MAX] {
                    assert_eq!(
                        third(budget).round_to(d, rounding),
                        Err(spent(budget)),
                        "{budget} {d}"
                    );
                }
            }
        }
        // One inside: the power formed by the checked product, refused exactly where it passes.
        let zero = |budget: u32| WideRational::parse("0", budget).unwrap();
        assert_eq!(
            zero(1).round_to(19, Rounding::Floor).map(|x| x.to_string()),
            Ok("0".into())
        );
        assert_eq!(zero(1).round_to(20, Rounding::Floor), Err(spent(1)));
        assert_eq!(
            zero(2)
                .round_to(38, Rounding::Ceiling)
                .map(|x| x.to_string()),
            Ok("0".into())
        );
        assert_eq!(zero(2).round_to(39, Rounding::Ceiling), Err(spent(2)));
        assert_eq!(
            zero(2)
                .round_to(-38, Rounding::Ceiling)
                .map(|x| x.to_string()),
            Ok("0".into())
        );
        assert_eq!(
            zero(64)
                .round_to(1_233, Rounding::Floor)
                .map(|x| x.to_string()),
            Ok("0".into())
        );
        assert_eq!(zero(64).round_to(1_234, Rounding::Floor), Err(spent(64)));
        assert_eq!(zero(64).round_to(1_279, Rounding::Floor), Err(spent(64)));
        // The scaled value in lowest terms must fit, and then the result: a third to 38 places
        // fits two limbs, and to −1 place i128::MAX's ceiling passes one.
        let t = third(2).round_to(38, Rounding::Ceiling).unwrap();
        assert_eq!(t, r(&format!("{}4/1{}", "3".repeat(37), "0".repeat(38))));
        let top_one =
            WideRational::from_rational(&Rational::integer(i128::from(u64::MAX)), 1).unwrap();
        assert_eq!(top_one.round_to(-1, Rounding::Ceiling), Err(spent(1)));
        assert_eq!(
            top_one.round_to(-1, Rounding::Floor).unwrap().to_string(),
            "18446744073709551610"
        );
        assert_eq!(top_one.round_to(1, Rounding::Floor), Err(spent(1)));
        // The checker refuses a power past the ceiling, and nothing below it.
        for rounding in FCTN {
            for d in [i32::MIN, i32::MAX, 81_920, -81_920] {
                assert_eq!(
                    check_rounded(&third(64), d, &third(64), rounding),
                    Err(spent(MAX_LIMBS))
                );
            }
        }
    }

    #[test]
    fn the_ceiling_answers_are_checked_and_the_power_of_the_ceiling_decided() {
        if cfg!(debug_assertions) {
            return;
        }
        // 10^78913 fits the ceiling, and 10^78914 does not: decided at MAX_LIMBS by both.
        let zero = WideRational::parse("0", MAX_LIMBS).unwrap();
        for rounding in FCTN {
            assert_eq!(zero.round_to(78_913, rounding), Ok(zero.clone()));
            assert_eq!(zero.round_to(78_914, rounding), Err(spent(MAX_LIMBS)));
            assert_eq!(zero.round_to(81_919, rounding), Err(spent(MAX_LIMBS)));
            assert_eq!(check_rounded(&zero, 78_913, &zero, rounding), Ok(true));
            assert_eq!(check_rounded(&zero, -78_913, &zero, rounding), Ok(true));
            assert_eq!(
                check_rounded(&zero, 78_914, &zero, rounding),
                Err(spent(MAX_LIMBS))
            );
        }
    }

    #[test]
    fn the_answers_at_the_ceiling_are_checked_and_never_refused() {
        let two = m(2);
        let v = q(&top(), &two);
        for value in [v.clone(), v.negated()] {
            for rounding in FCTN {
                let c = value.whole(rounding);
                assert_eq!(check_whole(&value, &c, rounding), Ok(true), "{rounding:?}");
                assert_eq!(
                    check_rounded(&value, 0, &WideRational::integer(&c), rounding),
                    Ok(true)
                );
                assert_eq!(value.round_to(0, rounding), Ok(WideRational::integer(&c)));
            }
        }
        assert_eq!(v.whole(Rounding::Ceiling), power(262_143));
        assert_eq!(v.whole(Rounding::NearestEven), power(262_143));
        for (n, d) in [
            (top(), two.clone()),
            (top().negated(), two.clone()),
            (top(), two.negated()),
            (top().negated(), two.negated()),
        ] {
            for rounding in FCTN {
                let got = n.div_rem_rounded(&d, rounding).unwrap();
                assert_eq!(
                    check_division_rounded(&n, &d, &got, rounding),
                    Ok(true),
                    "{rounding:?}"
                );
            }
        }
        let up = top().div_rem_rounded(&two, Rounding::Ceiling).unwrap();
        assert_eq!((up.quotient, up.remainder), (power(262_143), m(-1)));
    }

    #[test]
    fn the_rounding_checkers_call_nothing_of_the_methods() {
        let source = include_str!("wide.rs");
        for text in [
            source.to_string(),
            source.replace("\r\n", "\n").replace('\n', "\r\n"),
        ] {
            let close = if text.contains("\r\n") {
                "\r\n}\r\n"
            } else {
                "\n}\n"
            };
            let body = |head: &str| {
                let start = text.find(head).expect("the checker");
                let end = start + text[start..].find(close).expect("its end");
                text[start..end].to_string()
            };
            let checkers = [
                body("pub fn check_whole("),
                body("pub fn check_rounded("),
                body("pub fn check_division_rounded("),
                body("fn whole_holds("),
                body("fn signed_order("),
            ];
            assert!(checkers[1].len() > 1_000 && checkers[3].len() > 1_000);
            for (i, checker) in checkers.iter().enumerate() {
                for name in [
                    ".whole(",
                    "round_to",
                    "div_rem_rounded",
                    "whole_of",
                    "round_of",
                    "whole_i128",
                    "rounded_quotient",
                    "ten_to",
                    "long_division",
                    "short_division",
                    "mag_gcd",
                    "lowest",
                    "step_of",
                    "Step::",
                    "checked_div",
                    ".round(",
                    "check_division(",
                ] {
                    assert!(!checker.contains(name), "a rounding checker names {name}");
                }
                // Only the grid test of check_rounded divides, by the number type's division.
                assert_eq!(checker.contains("div_rem"), i == 1, "{checker}");
                // No product, sum or value under a budget, so that no answer of a method is refused:
                // only check_rounded forms a number under a budget, its power of ten at the
                // ceiling, by two products.
                for name in [
                    "from_parts",
                    "checked_add",
                    "checked_sub",
                    "WideRational::new",
                    "WideRational::integer",
                    "with_budget(self",
                ] {
                    assert!(!checker.contains(name), "a rounding checker names {name}");
                }
                let budgeted = checker.matches("checked_mul(").count();
                assert_eq!(budgeted, if i == 1 { 2 } else { 0 }, "{checker}");
                assert_eq!(checker.contains("WideInteger::new("), i == 1, "{checker}");
            }
        }
    }

    // Matrices (WIDE-BAREISS).

    const RULES: [Pivot; 2] = [Pivot::First, Pivot::FewestBits];

    fn mat(rows: usize, columns: usize, entries: &[&str], budget: u32) -> Matrix {
        Matrix::new(
            rows,
            columns,
            entries.iter().map(|t| r(t)).collect(),
            budget,
        )
        .unwrap()
    }

    fn texts(v: &[WideRational]) -> Vec<String> {
        v.iter().map(ToString::to_string).collect()
    }

    fn vector(entries: &[&str]) -> Vec<WideRational> {
        entries.iter().map(|t| r(t)).collect()
    }

    /// The identity of `rank` rows over `columns` columns, as text.
    fn identity(rank: usize, columns: usize) -> Vec<String> {
        (0..rank * columns)
            .map(|k| u8::from(k / columns == k % columns).to_string())
            .collect()
    }

    /// The determinant by expansion along the first row, in fractions at the largest budget,
    /// apart from the elimination.
    fn expanded(a: &[Vec<WideRational>]) -> WideRational {
        let a: Vec<Vec<WideRational>> = a
            .iter()
            .map(|row| {
                row.iter()
                    .map(|x| x.with_budget(MAX_LIMBS).unwrap())
                    .collect()
            })
            .collect();
        let a = &a[..];
        if a.is_empty() {
            return r("1");
        }
        let mut sum = r("0");
        for (j, x) in a[0].iter().enumerate() {
            let minor: Vec<Vec<WideRational>> = a[1..]
                .iter()
                .map(|row| {
                    row.iter()
                        .enumerate()
                        .filter(|&(k, _)| k != j)
                        .map(|(_, y)| y.clone())
                        .collect()
                })
                .collect();
            let term = x.checked_mul(&expanded(&minor)).unwrap();
            sum = if j % 2 == 0 {
                sum.checked_add(&term)
            } else {
                sum.checked_sub(&term)
            }
            .unwrap();
        }
        sum
    }

    fn rows_of(a: &Matrix) -> Vec<Vec<WideRational>> {
        (0..a.rows())
            .map(|i| {
                (0..a.columns())
                    .map(|j| a.entry(i, j).unwrap().clone())
                    .collect()
            })
            .collect()
    }

    /// The rank, the pivot columns, the reduced rows, the null space and the determinant, as text.
    type Invariants = (
        usize,
        Vec<usize>,
        Vec<String>,
        Vec<Vec<String>>,
        Option<String>,
    );

    /// The five values that do not depend on the rule (P1), as text.
    fn invariants(e: &Elimination) -> Invariants {
        (
            e.rank(),
            e.pivot_columns().to_vec(),
            texts(e.reduced()),
            e.null_space().iter().map(|v| texts(v)).collect(),
            e.determinant().map(ToString::to_string),
        )
    }

    const P127: &str = "170141183460469231731687303715884105728";
    const P127_1: &str = "170141183460469231731687303715884105727";
    const P128_1: &str = "340282366920938463463374607431768211455";

    #[test]
    fn the_worked_matrices_come_out_with_their_bytes() {
        let hilbert: Vec<String> = (0..16)
            .map(|k| format!("1/{}", k / 4 + k % 4 + 1))
            .collect();
        let hilbert: Vec<&str> = hilbert.iter().map(String::as_str).collect();
        let (min, max) = (format!("-{P127}"), P127_1.to_string());
        let m13 = [max.as_str(), min.as_str(), min.as_str(), max.as_str()];
        let lower13 = format!("-{P127}/{P127_1}");
        let upper13 = format!("-{P128_1}/{P127_1}");
        let (d13, d15) = (format!("-{P128_1}"), format!("-{P127}"));
        let e63 = "9223372036854775808";
        let m15 = [e63, e63, e63, &format!("-{e63}")].map(String::from);
        let m15: Vec<&str> = m15.iter().map(String::as_str).collect();
        // Name, shape, entries, budget; rank, R, C, determinant; lower, upper, reduced (None: the
        // identity), null space; the bytes of the matrix and of the elimination.
        type Row<'a> = (
            &'a str,
            (usize, usize),
            Vec<&'a str>,
            u32,
            (usize, Vec<usize>, Vec<usize>, Option<&'a str>),
            (
                Vec<&'a str>,
                Vec<&'a str>,
                Option<Vec<&'a str>>,
                Vec<Vec<&'a str>>,
            ),
            (usize, &'a str, usize, &'a str),
        );
        let table: Vec<Row> = vec![
            (
                "M1",
                (3, 3),
                vec!["2", "1", "1", "1", "3", "2", "1", "0", "0"],
                64,
                (3, vec![0, 1, 2], vec![0, 1, 2], Some("-1")),
                (
                    vec!["1", "0", "0", "1/2", "1", "0", "1/2", "-1/5", "1"],
                    vec!["2", "1", "1", "0", "5/2", "3/2", "0", "0", "-1/5"],
                    None,
                    vec![],
                ),
                (
                    360,
                    "b4ac20c0cda4b695ac1eb01b120bd3ebf532eb978475c39842db01f3e50e59e8",
                    1104,
                    "9cb96b35f5e19ac89711d8c5ec55fdee1e2ff55dbf4dd750202422e5dba9075b",
                ),
            ),
            (
                "M2",
                (2, 2),
                vec!["0", "1", "1", "0"],
                64,
                (2, vec![1, 0], vec![0, 1], Some("-1")),
                (
                    vec!["1", "0", "0", "1"],
                    vec!["1", "0", "0", "1"],
                    None,
                    vec![],
                ),
                (
                    160,
                    "8f6634b01f066f282017b59cb56fbfd36563dd56a7a169fe482ab410b0c0a389",
                    536,
                    "ef7c777797b07511bcf5ec01ea3bff09e71f2ac018317df841aa7dcd51070969",
                ),
            ),
            (
                "M3",
                (3, 3),
                vec!["1", "2", "3", "4", "5", "6", "7", "8", "9"],
                64,
                (2, vec![0, 1], vec![0, 1], Some("0")),
                (
                    vec!["1", "0", "4", "1"],
                    vec!["1", "2", "3", "0", "-3", "-6"],
                    Some(vec!["1", "0", "-1", "0", "1", "2"]),
                    vec![vec!["1", "-2", "1"]],
                ),
                (
                    376,
                    "1d404180c9374b103f40fb784332d75d93756c47cf1d47d6617c0643d9308207",
                    704,
                    "ab26f63f0cfa967363b199ce0030d96c5dc496f85bf4d234aea449617e20a89c",
                ),
            ),
            (
                "M4",
                (2, 2),
                vec!["1/2", "1/3", "1/4", "1/5"],
                64,
                (2, vec![0, 1], vec![0, 1], Some("1/60")),
                (
                    vec!["1", "0", "1/2", "1"],
                    vec!["1/2", "1/3", "0", "1/30"],
                    None,
                    vec![],
                ),
                (
                    176,
                    "6f3cac651f02e1b1476b99830da7c51cf91952eb3644191f7d24881ee854fbbc",
                    552,
                    "9f0384872935e899e73eb886a616259f2654c6eb2363c1d6c560eb50676ddee9",
                ),
            ),
            (
                "M5",
                (3, 3),
                vec!["0", "1", "2", "0", "3", "4", "5", "6", "7"],
                64,
                (3, vec![2, 0, 1], vec![0, 1, 2], Some("-10")),
                (
                    vec!["1", "0", "0", "0", "1", "0", "0", "3", "1"],
                    vec!["5", "6", "7", "0", "1", "2", "0", "0", "-2"],
                    None,
                    vec![],
                ),
                (
                    360,
                    "364c4df0cd30038863f1ed7a437db2b660796b80c91047d343a33693cabbe545",
                    1088,
                    "e79d22f77c8612dca83a724caf06a396e2492f97be2aad26788cf98eb7830ae5",
                ),
            ),
            (
                "M6",
                (2, 4),
                vec!["1", "2", "0", "3", "2", "4", "1", "7"],
                64,
                (2, vec![0, 1], vec![0, 2], None),
                (
                    vec!["1", "0", "2", "1"],
                    vec!["1", "2", "0", "3", "0", "0", "1", "1"],
                    Some(vec!["1", "2", "0", "3", "0", "0", "1", "1"]),
                    vec![vec!["-2", "1", "0", "0"], vec!["-3", "0", "-1", "1"]],
                ),
                (
                    328,
                    "1b1fcd2a94e4f173c9e1471cae3c91f8c136264a307d3d0f55be0d4caa45f2cc",
                    808,
                    "a81644287bfb001f8b8e437d38ae6ddabdec1ac30a5c8f0ab66abcc6e54ac7e6",
                ),
            ),
            (
                "M7",
                (4, 4),
                hilbert,
                64,
                (4, vec![0, 1, 2, 3], vec![0, 1, 2, 3], Some("1/6048000")),
                (
                    vec![
                        "1", "0", "0", "0", "1/2", "1", "0", "0", "1/3", "1", "1", "0", "1/4",
                        "9/10", "3/2", "1",
                    ],
                    vec![
                        "1", "1/2", "1/3", "1/4", "0", "1/12", "1/12", "3/40", "0", "0", "1/180",
                        "1/120", "0", "0", "0", "1/2800",
                    ],
                    None,
                    vec![],
                ),
                (
                    656,
                    "17bc711f57615be72c925ee16920c239d2228f364d51806eacfb283f593e9767",
                    1864,
                    "e51dfaa6f9efc1f72f6c3e9065595ecfe03d0b4a8135b0996af2b22e16aa6115",
                ),
            ),
            (
                "M8",
                (0, 0),
                vec![],
                64,
                (0, vec![], vec![], Some("1")),
                (vec![], vec![], None, vec![]),
                (
                    16,
                    "e4064c457bf88aaea3b85b3c14804c241eee15985c43ac01f7f8a700e68e9605",
                    72,
                    "7e3a677a12698e5ba177c6c294312a6ccb6c48be3b6c9fcd4ae0784c93e975b4",
                ),
            ),
            (
                "M9",
                (0, 3),
                vec![],
                64,
                (0, vec![], vec![], None),
                (
                    vec![],
                    vec![],
                    None,
                    vec![
                        vec!["1", "0", "0"],
                        vec!["0", "1", "0"],
                        vec!["0", "0", "1"],
                    ],
                ),
                (
                    16,
                    "49c43dd7f98addf4ad1e75fd05c1b365686ddcf90697f41a50e6fbe2789c6b11",
                    32,
                    "b3897686142cef95fb4538338e45384b8e10a5548b89e1a8c2ebf26c38da2bcb",
                ),
            ),
            (
                "M10",
                (3, 0),
                vec![],
                64,
                (0, vec![], vec![], None),
                (vec![], vec![], None, vec![]),
                (
                    16,
                    "04cffd26999411acd0a64f4777b2148a5bb6f6fdbe970806ba161d8828d81437",
                    32,
                    "c940ff266b583804cb85e61ed1fa6c3b1d1371703c3c04182bec86ebe0f20912",
                ),
            ),
            (
                "M11",
                (1, 1),
                vec!["0"],
                64,
                (0, vec![], vec![], Some("0")),
                (vec![], vec![], None, vec![vec!["1"]]),
                (
                    48,
                    "d727c395643de3d434abab68e35b63c8d6e9b7475e13ea3a7ee78a1f05b63157",
                    64,
                    "2b8daf01fe04919f2fad1c05d96369dae3e650e8e6d73cf99cc26599c3352a16",
                ),
            ),
            (
                "M12",
                (1, 1),
                vec![min.as_str()],
                64,
                (1, vec![0], vec![0], Some(min.as_str())),
                (vec!["1"], vec![min.as_str()], None, vec![]),
                (
                    64,
                    "5307bbe9622dcec05ec39dad1568316c7eaa8da1196c92ed568021091f8772e6",
                    224,
                    "2b5a331f0acf07ed7cfb0ece7ba729f0a54ffdeea2b423cba26107583d8f199e",
                ),
            ),
            (
                "M13",
                (2, 2),
                m13.to_vec(),
                2,
                (2, vec![0, 1], vec![0, 1], Some(d13.as_str())),
                (
                    vec!["1", "0", lower13.as_str(), "1"],
                    vec![P127_1, min.as_str(), "0", upper13.as_str()],
                    None,
                    vec![],
                ),
                (
                    208,
                    "9c3361bfdf460e4c05c6c6c73956323382f8e06463e30cc6deffc7df443ade9d",
                    608,
                    "7781751b1546a32cdde85210c843677a87acc086b2218829fe4488b9ddbaf0e2",
                ),
            ),
            (
                "M14",
                (3, 2),
                vec!["1", "1", "1", "-1", "2", "0"],
                64,
                (2, vec![0, 1], vec![0, 1], None),
                (
                    vec!["1", "0", "1", "1"],
                    vec!["1", "1", "0", "-2"],
                    None,
                    vec![],
                ),
                (
                    248,
                    "a7fb4b87af63f4a0aff5f0ee274b19994b49bd54adcbb2a48340209e88b87989",
                    512,
                    "69ebc6d18af9203457bc0b8bd8674f640eaaf73aa6f79bcd885b0b9ec3620223",
                ),
            ),
            (
                "M15",
                (2, 2),
                m15,
                2,
                (2, vec![0, 1], vec![0, 1], Some(d15.as_str())),
                (
                    vec!["1", "0", "1", "1"],
                    vec![e63, e63, "0", "-18446744073709551616"],
                    None,
                    vec![],
                ),
                (
                    176,
                    "1c97aa0590a1cab3155509959493dbbd97f8ce32c0adf5b21773befd90e7b66b",
                    568,
                    "780d29dbf41c8974c02b8e90884b0bc7c95d1853f357b700cf5433f55f62565b",
                ),
            ),
        ];
        for (
            name,
            (m, n),
            entries,
            budget,
            (rank, rows, columns, det),
            (lower, upper, reduced, null),
            bytes,
        ) in table
        {
            let a = mat(m, n, &entries, budget);
            let e = eliminate(&a, Pivot::First).unwrap();
            assert_eq!(
                (e.rank(), e.pivot_rows(), e.pivot_columns()),
                (rank, &rows[..], &columns[..]),
                "{name}"
            );
            assert_eq!(
                e.determinant().map(ToString::to_string).as_deref(),
                det,
                "{name}"
            );
            assert_eq!(
                (texts(e.lower()), texts(e.upper())),
                (
                    lower.iter().map(|s| s.to_string()).collect(),
                    upper.iter().map(|s| s.to_string()).collect()
                ),
                "{name}"
            );
            let reduced = reduced.map_or_else(
                || identity(rank, n),
                |v| v.iter().map(|s| s.to_string()).collect(),
            );
            assert_eq!(texts(e.reduced()), reduced, "{name}");
            let space: Vec<Vec<String>> = e.null_space().iter().map(|v| texts(v)).collect();
            let null: Vec<Vec<String>> = null
                .iter()
                .map(|v| v.iter().map(|s| s.to_string()).collect())
                .collect();
            assert_eq!(space, null, "{name}");
            assert_eq!(
                (a.bytes().len(), a.digest().as_str()),
                (bytes.0, bytes.1),
                "{name}"
            );
            assert_eq!(
                (e.bytes().len(), e.digest().as_str()),
                (bytes.2, bytes.3),
                "{name}"
            );
            assert_eq!(verify_elimination(&a, &e), Ok(vec![]), "{name}");
            if m == n {
                assert_eq!(e.determinant(), Some(&expanded(&rows_of(&a))), "{name}");
            }
            // The same value rebuilt through the constructor is equal, and passes.
            let rebuilt = Elimination::new(
                m,
                n,
                e.pivot_rows().to_vec(),
                e.pivot_columns().to_vec(),
                e.lower().to_vec(),
                e.upper().to_vec(),
                e.reduced().to_vec(),
                e.determinant().cloned(),
                budget,
            )
            .unwrap();
            assert_eq!(rebuilt, e, "{name}");
            for rule in RULES {
                assert_eq!(
                    invariants(&eliminate(&a, rule).unwrap()),
                    invariants(&e),
                    "{name}"
                );
            }
        }
        // M15 at a budget of one limb: every entry fits, and the second pivot, −2^127, does not.
        let m15 = Matrix::new(
            2,
            2,
            mat(2, 2, &[e63, e63, e63, &format!("-{e63}")], 2).entries,
            1,
        )
        .unwrap();
        assert_eq!(eliminate(&m15, Pivot::First), Err(spent(1)));
        assert_eq!(
            solve(&m15, &vector(&["1", "0"]), Pivot::First),
            Err(spent(1))
        );
        // M13 at one limb: i128::MIN needs two, and the matrix is refused.
        assert_eq!(
            Matrix::new(2, 2, vector(&m13), 1).map(|_| ()),
            Err(spent(1))
        );
    }

    #[test]
    fn the_worked_systems_come_out_with_their_bytes() {
        let m1 = ["2", "1", "1", "1", "3", "2", "1", "0", "0"];
        let m3 = ["1", "2", "3", "4", "5", "6", "7", "8", "9"];
        let m6 = ["1", "2", "0", "3", "2", "4", "1", "7"];
        // Name, shape, entries, b; solved, the point or the combination; the bytes.
        type System<'a> = (
            &'a str,
            (usize, usize),
            Vec<&'a str>,
            Vec<&'a str>,
            bool,
            Vec<&'a str>,
            usize,
            &'a str,
        );
        let table: Vec<System> = vec![
            (
                "S1",
                (2, 2),
                vec!["2", "1", "1", "3"],
                vec!["3", "5"],
                true,
                vec!["4/5", "7/5"],
                104,
                "da971adb784091e48e9b3d9be0cc1fd4f613be3876aa0291d41e0ae709aa99be",
            ),
            (
                "S2",
                (2, 2),
                vec!["1", "2", "2", "4"],
                vec!["1", "3"],
                false,
                vec!["-2", "1"],
                104,
                "41c943fcd521743c6a5d2ffe1bd40f2b00c7de748d1b5b951ed217309f63feb8",
            ),
            (
                "S3",
                (2, 4),
                m6.to_vec(),
                vec!["1", "2"],
                true,
                vec!["1", "0", "0", "0"],
                160,
                "f236ba52e236a487516cb2bfec7de18b890b575f9dd39d6dd170605578074230",
            ),
            (
                "S4",
                (2, 2),
                vec!["1/2", "1/3", "1/4", "1/5"],
                vec!["1", "1"],
                true,
                vec!["-8", "15"],
                104,
                "4df255b7a2fcf7f9aed7f1708b2c477e87a92e55107dac40bf107f2d4f200717",
            ),
            (
                "S5",
                (0, 2),
                vec![],
                vec![],
                true,
                vec!["0", "0"],
                88,
                "44111eabb99ade402e151b2d81412c768cc384009a96f4a67cae0956991653e3",
            ),
            (
                "S6",
                (2, 0),
                vec![],
                vec!["0", "5"],
                false,
                vec!["0", "1/5"],
                96,
                "0deca1144419e247d8429392f7c7ab80fc6404f52e252fa9c2733867f4c32090",
            ),
            (
                "S7",
                (2, 0),
                vec![],
                vec!["0", "0"],
                true,
                vec![],
                24,
                "62e8927965d1c395690879fb8954b8a17923b4e580bebd891d8bdf224965ee02",
            ),
            (
                "S8",
                (2, 2),
                vec!["0", "0", "0", "0"],
                vec!["0", "3"],
                false,
                vec!["0", "1/3"],
                96,
                "4dd44d63f6942c0d76ce6d569b9cb2f1a1f3817de78836c00be75315dc6828a9",
            ),
            (
                "S9",
                (3, 3),
                m1.to_vec(),
                vec!["4", "6", "1"],
                true,
                vec!["1", "1", "1"],
                144,
                "733caf68efc872ca2c341c40a2dcb204f8eaa9cee2e4b427c858db0414c67c97",
            ),
            (
                "S10",
                (3, 3),
                m3.to_vec(),
                vec!["6", "15", "24"],
                true,
                vec!["0", "3", "0"],
                128,
                "52b5a75f07c055cca7988a1cd2a71589664658967bc78e11f8b9cf6fdf00b0ef",
            ),
            (
                "S11",
                (3, 3),
                m3.to_vec(),
                vec!["1", "1", "2"],
                false,
                vec!["1", "-2", "1"],
                144,
                "2d26ef35f5c0255544b409dd41040077383f071c5bcf7417ebc237fb31cabe5f",
            ),
            (
                "S12",
                (2, 3),
                vec!["1"; 6],
                vec!["5", "4"],
                false,
                vec!["1", "-1"],
                104,
                "1376ae669f9a00118b54747aa8e14034716aa9ba183c23f7d46774df7c206d2c",
            ),
            (
                "S13",
                (2, 3),
                vec!["1", "-1", "1", "2", "1", "-1"],
                vec!["2", "7"],
                true,
                vec!["3", "1", "0"],
                136,
                "54844784fc50ff259bd918e12e4c71edc309b991ab9812962c415520c2aa67b5",
            ),
        ];
        for (name, (m, n), entries, b, solved, v, length, digest) in table {
            let (a, b) = (mat(m, n, &entries, 64), vector(&b));
            let got = solve(&a, &b, Pivot::First).unwrap();
            let want = if solved {
                Solution::solved(vector(&v))
            } else {
                Solution::refuted(vector(&v))
            };
            assert_eq!(got, want, "{name}");
            assert_eq!(
                (
                    got.is_solved(),
                    got.point().is_some(),
                    got.combination().is_some()
                ),
                (solved, solved, !solved)
            );
            assert_eq!(
                (got.bytes().len(), got.digest().as_str()),
                (length, digest),
                "{name}"
            );
            assert_eq!(verify_solution(&a, &b, &got), Ok(vec![]), "{name}");
            let other = solve(&a, &b, Pivot::FewestBits).unwrap();
            assert_eq!(other.is_solved(), solved, "{name}");
            assert_eq!(verify_solution(&a, &b, &other), Ok(vec![]), "{name}");
            if solved {
                assert_eq!(other, got, "{name}");
            }
            // The other kind, and an entry moved by one, are refused.
            let flipped = if solved {
                Solution::refuted(vector(&v))
            } else {
                Solution::solved(vector(&v))
            };
            assert_eq!(
                verify_solution(&a, &b, &flipped).unwrap().len(),
                1,
                "{name}"
            );
            for k in 0..v.len() {
                let mut moved = vector(&v);
                moved[k] = moved[k].checked_add(&r("1")).unwrap();
                let moved = if solved {
                    Solution::solved(moved)
                } else {
                    Solution::refuted(moved)
                };
                let reasons = verify_solution(&a, &b, &moved).unwrap();
                // A combination moved by one may still refute: it is refused only where y A ≠ 0
                // or y b = 0.
                if solved && m > 0 {
                    assert_eq!(reasons.len(), 1, "{name} {k}");
                }
            }
        }
        // The extremes: 3 × 0 with b = [0, 5, 0], with b = 0, and a b of the wrong length.
        let empty = Matrix::new(3, 0, vec![], 64).unwrap();
        let got = solve(&empty, &vector(&["0", "5", "0"]), Pivot::First).unwrap();
        assert_eq!(got, Solution::refuted(vector(&["0", "1/5", "0"])));
        assert_eq!(
            (got.bytes().len(), got.digest().as_str()),
            (
                128,
                "1e7e24d46c8d612e448e705743721539353417e5648054cdff9e121e6cd2b79d"
            )
        );
        assert_eq!(
            solve(&empty, &vector(&["0", "0", "0"]), Pivot::First),
            Ok(Solution::solved(vec![]))
        );
        outside(
            solve(&empty, &vector(&["0", "5"]), Pivot::First),
            "a wide solution",
        );
        outside(
            verify_solution(&empty, &vector(&["0", "5"]), &got),
            "a wide solution",
        );
        // 0 × 0 and 0 × 3.
        assert_eq!(
            solve(&mat(0, 0, &[], 64), &[], Pivot::First),
            Ok(Solution::solved(vec![]))
        );
        assert_eq!(
            solve(&mat(0, 3, &[], 64), &[], Pivot::FewestBits),
            Ok(Solution::solved(vector(&["0", "0", "0"])))
        );
        // A b entry past the matrix's budget: refusal 7, before any elimination.
        let one = mat(1, 1, &["1"], 1);
        assert_eq!(
            solve(&one, &[WideRational::integer(&two_to(64))], Pivot::First),
            Err(spent(1))
        );
        assert_eq!(Solution::solved(vec![]).budget(), MAX_LIMBS);
        assert_eq!(
            Solution::refuted(vec![WideRational::parse("1", 3).unwrap()]).budget(),
            3
        );
    }

    #[test]
    fn a_matrix_and_an_elimination_refuse_what_is_out_of_shape() {
        let refused = |result: Result<Matrix, Error>| outside(result, "a wide matrix");
        refused(Matrix::new(1, 1, vector(&["1"]), 0));
        refused(Matrix::new(1, 1, vector(&["1"]), MAX_MATRIX_LIMBS + 1));
        refused(Matrix::new(65, 0, vec![], 1));
        refused(Matrix::new(0, 65, vec![], 1));
        refused(Matrix::new(2, 2, vector(&["1", "2", "3"]), 64));
        refused(Matrix::new(23, 23, vec![r("0"); 529], 1024));
        assert_eq!(23 * 47 * 1024, 1_106_944);
        // The edges accepted: 64 × 64 at 64, 22 × 22 at 1,024, 64 × 64 at 1, budgets 1 and 1,024.
        assert_eq!(64 * 129 * 64, 528_384);
        for (m, n, budget) in [
            (64, 64, 64),
            (22, 22, 1024),
            (64, 64, 1),
            (1, 1, 1),
            (1, 1, 1024),
            (64, 0, 1),
            (0, 64, 1),
        ] {
            let a = Matrix::new(m, n, vec![r("0"); m * n], budget).unwrap();
            assert_eq!(eliminate(&a, Pivot::First).unwrap().rank(), 0);
        }
        assert_eq!(
            Matrix::new(1, 1, vec![WideRational::integer(&two_to(64))], 1).map(|_| ()),
            Err(spent(1))
        );
        // Equality ignores the budget; an entry outside is None.
        let (a, b) = (mat(1, 2, &["1", "2"], 1), mat(1, 2, &["1", "2"], 64));
        assert_eq!(a, b);
        assert_ne!(a, mat(2, 1, &["1", "2"], 1));
        assert_eq!((a.entry(0, 2), a.entry(1, 0)), (None, None));
        // The elimination's constructor: each shape refused in turn, and an entry past the budget.
        let e = eliminate(&mat(2, 2, &["1", "2", "3", "4"], 64), Pivot::First).unwrap();
        let build = |rows: usize,
                     columns: usize,
                     pr: Vec<usize>,
                     pc: Vec<usize>,
                     lower: Vec<WideRational>,
                     upper: Vec<WideRational>,
                     reduced: Vec<WideRational>,
                     det: Option<WideRational>,
                     budget: u32| {
            Elimination::new(rows, columns, pr, pc, lower, upper, reduced, det, budget)
        };
        let (l, u, d) = (e.lower().to_vec(), e.upper().to_vec(), e.reduced().to_vec());
        let det = e.determinant().cloned();
        let refused = |result: Result<Elimination, Error>| outside(result, "a wide elimination");
        refused(build(
            65,
            2,
            vec![0, 1],
            vec![0, 1],
            l.clone(),
            u.clone(),
            d.clone(),
            det.clone(),
            64,
        ));
        refused(build(
            2,
            2,
            vec![0],
            vec![],
            vec![],
            vec![],
            vec![],
            det.clone(),
            64,
        ));
        refused(build(
            2,
            2,
            vec![0, 0],
            vec![0, 1],
            l.clone(),
            u.clone(),
            d.clone(),
            det.clone(),
            64,
        ));
        refused(build(
            2,
            2,
            vec![0, 2],
            vec![0, 1],
            l.clone(),
            u.clone(),
            d.clone(),
            det.clone(),
            64,
        ));
        refused(build(
            2,
            2,
            vec![0, 1],
            vec![1, 0],
            l.clone(),
            u.clone(),
            d.clone(),
            det.clone(),
            64,
        ));
        refused(build(
            2,
            2,
            vec![0, 1],
            vec![0, 2],
            l.clone(),
            u.clone(),
            d.clone(),
            det.clone(),
            64,
        ));
        refused(build(
            2,
            2,
            vec![0, 1],
            vec![0, 1],
            l[1..].to_vec(),
            u.clone(),
            d.clone(),
            det.clone(),
            64,
        ));
        refused(build(
            2,
            2,
            vec![0, 1],
            vec![0, 1],
            l.clone(),
            u[1..].to_vec(),
            d.clone(),
            det.clone(),
            64,
        ));
        refused(build(
            2,
            2,
            vec![0, 1],
            vec![0, 1],
            l.clone(),
            u.clone(),
            d[1..].to_vec(),
            det.clone(),
            64,
        ));
        refused(build(
            2,
            2,
            vec![0, 1],
            vec![0, 1],
            l.clone(),
            u.clone(),
            d.clone(),
            None,
            64,
        ));
        refused(build(
            2,
            2,
            vec![0, 1],
            vec![0, 1],
            l.clone(),
            u.clone(),
            d.clone(),
            det.clone(),
            0,
        ));
        refused(build(
            2,
            2,
            vec![0, 1],
            vec![0, 1],
            l.clone(),
            u.clone(),
            d.clone(),
            det.clone(),
            1025,
        ));
        let past = vec![r("1"), r("0"), r("3"), WideRational::integer(&two_to(64))];
        assert_eq!(
            build(
                2,
                2,
                vec![0, 1],
                vec![0, 1],
                past,
                u.clone(),
                d.clone(),
                det.clone(),
                1
            )
            .map(|_| ()),
            Err(spent(1))
        );
        let value = build(2, 2, vec![0, 1], vec![0, 1], l, u, d, det, 7).unwrap();
        assert_eq!((value, e.budget()), (e.clone(), 64));
        assert_eq!(e.rows() * e.columns(), 4);
    }

    #[test]
    fn every_small_matrix_keeps_its_laws_under_both_rules() {
        // Every matrix of at most 6 entries, 1 to 3 rows and columns, from {−1, 0, 1, 2}.
        let values = ["-1", "0", "1", "2"];
        let (mut matrices, mut differing) = (0, 0);
        for (m, n) in (0..=3)
            .flat_map(|m| (0..=3).map(move |n| (m, n)))
            .filter(|&(m, n)| m * n <= 6)
        {
            for code in 0..4usize.pow((m * n) as u32) {
                let entries: Vec<&str> = (0..m * n)
                    .map(|k| values[code / 4usize.pow(k as u32) % 4])
                    .collect();
                let a = mat(m, n, &entries, 4);
                let (first, fewest) = (
                    eliminate(&a, Pivot::First).unwrap(),
                    eliminate(&a, Pivot::FewestBits).unwrap(),
                );
                assert_eq!(invariants(&first), invariants(&fewest), "{entries:?}");
                differing += usize::from(first.pivot_rows() != fewest.pivot_rows());
                matrices += 1;
                for e in [&first, &fewest] {
                    assert_eq!(verify_elimination(&a, e), Ok(vec![]), "{entries:?}");
                    assert_eq!(e.rank() + e.null_space().len(), n);
                    if m == n {
                        assert_eq!(e.determinant(), Some(&expanded(&rows_of(&a))));
                    }
                    for v in e.null_space() {
                        let zero = Solution::solved(v);
                        assert_eq!(verify_solution(&a, &vec![r("0"); m], &zero), Ok(vec![]));
                    }
                }
                if cfg!(debug_assertions) && code % 7 != 0 {
                    continue;
                }
                // Every b from {−1, 0, 1}: the same kind and the same point under both rules.
                for code_b in 0..3usize.pow(m as u32) {
                    let b: Vec<WideRational> = (0..m)
                        .map(|k| r(["-1", "0", "1"][code_b / 3usize.pow(k as u32) % 3]))
                        .collect();
                    let (x, y) = (
                        solve(&a, &b, Pivot::First).unwrap(),
                        solve(&a, &b, Pivot::FewestBits).unwrap(),
                    );
                    assert_eq!(x.is_solved(), y.is_solved());
                    if x.is_solved() {
                        assert_eq!(x, y);
                    }
                    for s in [&x, &y] {
                        assert_eq!(verify_solution(&a, &b, s), Ok(vec![]));
                    }
                    if let Some(c) = y.combination() {
                        let sum = c.iter().zip(&b).fold(r("0"), |s, (u, v)| {
                            s.checked_add(&u.checked_mul(v).unwrap()).unwrap()
                        });
                        assert_eq!(sum, r("1"));
                    }
                }
            }
        }
        assert_eq!((matrices, differing), (8_619, 1_983));
    }

    #[test]
    fn a_forged_elimination_is_refused_at_its_step() {
        let a = mat(3, 3, &["2", "1", "1", "1", "3", "2", "1", "0", "0"], 64);
        let e = eliminate(&a, Pivot::First).unwrap();
        let build = |pr: Vec<usize>,
                     pc: Vec<usize>,
                     lower: Vec<WideRational>,
                     upper: Vec<WideRational>,
                     reduced: Vec<WideRational>,
                     det: Option<WideRational>| {
            Elimination::new(3, 3, pr, pc, lower, upper, reduced, det, 64).unwrap()
        };
        let parts = || {
            (
                e.pivot_rows().to_vec(),
                e.pivot_columns().to_vec(),
                e.lower().to_vec(),
                e.upper().to_vec(),
                e.reduced().to_vec(),
                e.determinant().cloned(),
            )
        };
        let one = r("1");
        let refused = |forged: Elimination| {
            assert_eq!(
                verify_elimination(&a, &forged).unwrap().len(),
                1,
                "{forged:?}"
            )
        };
        for field in 0..3 {
            for k in 0..9 {
                let (pr, pc, mut l, mut u, mut d, det) = parts();
                let v = match field {
                    0 => &mut l,
                    1 => &mut u,
                    _ => &mut d,
                };
                v[k] = v[k].checked_add(&one).unwrap();
                refused(build(pr, pc, l, u, d, det));
            }
        }
        let (pr, pc, l, u, d, det) = parts();
        refused(build(
            pr.clone(),
            pc.clone(),
            l.clone(),
            u.clone(),
            d.clone(),
            Some(det.clone().unwrap().checked_add(&one).unwrap()),
        ));
        refused(build(
            pr.clone(),
            pc.clone(),
            l.clone(),
            u.clone(),
            d.clone(),
            Some(r("0")),
        ));
        refused(build(
            vec![1, 0, 2],
            pc.clone(),
            l.clone(),
            u.clone(),
            d.clone(),
            det.clone(),
        ));
        // Of another shape: a 2 × 2 elimination, or a rank short by one with its parts.
        let small = eliminate(&mat(2, 2, &["1", "2", "3", "4"], 64), Pivot::First).unwrap();
        assert_eq!(verify_elimination(&a, &small).unwrap().len(), 1);
        let short = Elimination::new(
            3,
            3,
            pr[..2].to_vec(),
            pc[..2].to_vec(),
            vec![l[0].clone(), l[1].clone(), l[3].clone(), l[4].clone()],
            u[..6].to_vec(),
            d[..6].to_vec(),
            Some(r("0")),
            64,
        )
        .unwrap();
        assert_eq!(verify_elimination(&a, &short).unwrap().len(), 1);
        // The controls: another valid choice of rows with its own factors, and a pivot row moved
        // to an equal row, each pass.
        let twice = mat(3, 2, &["1", "2", "1", "2", "0", "1"], 64);
        let e2 = eliminate(&twice, Pivot::First).unwrap();
        let moved = Elimination::new(
            3,
            2,
            vec![1, e2.pivot_rows()[1]],
            e2.pivot_columns().to_vec(),
            e2.lower().to_vec(),
            e2.upper().to_vec(),
            e2.reduced().to_vec(),
            None,
            64,
        )
        .unwrap();
        assert_eq!(verify_elimination(&twice, &moved), Ok(vec![]));
        let swap = mat(2, 2, &["1", "1", "1", "2"], 64);
        let other = Elimination::new(
            2,
            2,
            vec![1, 0],
            vec![0, 1],
            vector(&["1", "0", "1", "1"]),
            vector(&["1", "2", "0", "-1"]),
            vector(&["1", "0", "0", "1"]),
            Some(r("1")),
            64,
        )
        .unwrap();
        assert_eq!(verify_elimination(&swap, &other), Ok(vec![]));
        let wrong = Elimination::new(
            2,
            2,
            vec![1, 0],
            vec![0, 1],
            vector(&["1", "0", "1", "1"]),
            vector(&["1", "2", "0", "-1"]),
            vector(&["1", "0", "0", "1"]),
            Some(r("-1")),
            64,
        )
        .unwrap();
        assert_eq!(verify_elimination(&swap, &wrong).unwrap().len(), 1);
    }

    #[test]
    fn the_rules_differ_where_the_design_says_and_nowhere_else() {
        // P3: a refutation under each rule, each a proof.
        let a = mat(4, 1, &["2", "-2", "0", "1"], 64);
        let b = vector(&["1", "-3", "-2", "3"]);
        assert_eq!(
            solve(&a, &b, Pivot::First),
            Ok(Solution::refuted(vector(&["-1/2", "-1/2", "0", "0"])))
        );
        assert_eq!(
            solve(&a, &b, Pivot::FewestBits),
            Ok(Solution::refuted(vector(&["0", "1/3", "0", "2/3"])))
        );
        // P4: the budget depends on the rule, each way.
        let ahead = [
            "1443914797",
            "5597297493",
            "-8246471015",
            "-905785474",
            "5",
            "5",
        ];
        let behind = [
            "9",
            "1433162668",
            "5850832888",
            "-3307918989",
            "4",
            "-4968346840",
        ];
        for (entries, refused, answered, rows) in [
            (ahead, Pivot::First, Pivot::FewestBits, [2, 0]),
            (behind, Pivot::FewestBits, Pivot::First, [0, 1]),
        ] {
            let at = |budget: u32, rule: Pivot| eliminate(&mat(3, 2, &entries, budget), rule);
            assert_eq!(at(1, refused), Err(spent(1)), "{entries:?}");
            let e = at(1, answered).unwrap();
            assert_eq!(
                (e.rank(), e.pivot_columns(), e.pivot_rows()),
                (2, &[0, 1][..], &rows[..])
            );
            assert_eq!(invariants(&at(2, refused).unwrap()), invariants(&e));
        }
    }

    #[test]
    fn seeded_matrices_of_fractions_keep_their_laws() {
        let mut words = Words(0x5eed_0b4e_1550);
        let rounds = if cfg!(debug_assertions) { 30 } else { 60 };
        for round in 0..rounds {
            let (m, n) = (1 + words.next() as usize % 8, 1 + words.next() as usize % 8);
            let entries: Vec<WideRational> = (0..m * n)
                .map(|_| {
                    if words.next().is_multiple_of(5) {
                        return r("0");
                    }
                    let numerator = words.wide(1 + round % 2);
                    let denominator = words.wide(1).with_budget(MAX_LIMBS).unwrap();
                    let denominator = if denominator.signum() == 0 {
                        m_one()
                    } else {
                        denominator
                    };
                    WideRational::new(&numerator, &denominator).unwrap()
                })
                .collect();
            let a = Matrix::new(m, n, entries, 64).unwrap();
            let b: Vec<WideRational> = (0..m)
                .map(|_| WideRational::integer(&words.wide(1)))
                .collect();
            let (first, fewest) = (
                eliminate(&a, Pivot::First).unwrap(),
                eliminate(&a, Pivot::FewestBits).unwrap(),
            );
            assert_eq!(invariants(&first), invariants(&fewest));
            for e in [&first, &fewest] {
                assert_eq!(verify_elimination(&a, e), Ok(vec![]));
            }
            let (x, y) = (
                solve(&a, &b, Pivot::First).unwrap(),
                solve(&a, &b, Pivot::FewestBits).unwrap(),
            );
            assert_eq!(x.is_solved(), y.is_solved());
            if x.is_solved() {
                assert_eq!(x, y);
            }
            for s in [&x, &y] {
                assert_eq!(verify_solution(&a, &b, s), Ok(vec![]));
            }
        }
    }

    fn m_one() -> WideInteger {
        WideInteger::new(1, MAX_LIMBS).unwrap()
    }

    #[test]
    fn the_checkers_answer_every_value_at_the_largest_budget_and_refuse_a_forgery_past_it() {
        // Entries of 500 limbs at the largest budget: a determinant of two of them fills it, and
        // the checkers form quantities of up to twice that and one limb more.
        let mut words = Words(0x0b4e_1550_1024);
        let rounds = if cfg!(debug_assertions) { 1 } else { 2 };
        for _ in 0..rounds {
            let entries: Vec<WideRational> = (0..4)
                .map(|_| WideRational::integer(&words.wide(500)))
                .collect();
            let a = Matrix::new(2, 2, entries, MAX_MATRIX_LIMBS).unwrap();
            let b: Vec<WideRational> = (0..2)
                .map(|_| WideRational::integer(&words.wide(300)))
                .collect();
            for rule in RULES {
                if let Ok(e) = eliminate(&a, rule) {
                    assert_eq!(verify_elimination(&a, &e), Ok(vec![]));
                }
                if let Ok(s) = solve(&a, &b, rule) {
                    assert_eq!(verify_solution(&a, &b, &s), Ok(vec![]));
                }
            }
        }
        // Refusal 8: a forged point whose sum passes the ceiling at its fifth term.
        let a = Matrix::new(1, 5, vec![r("1"); 5], MAX_MATRIX_LIMBS).unwrap();
        let x: Vec<WideRational> = [65_521, 65_519, 65_497, 65_479, 65_449]
            .map(|e| WideRational::new(&m_one(), &power(e).checked_sub(&m_one()).unwrap()).unwrap())
            .to_vec();
        assert_eq!(
            verify_solution(&a, &[r("1")], &Solution::solved(x)),
            Err(spent(MAX_LIMBS))
        );
    }

    #[test]
    fn the_matrix_checkers_call_nothing_of_the_methods() {
        let source = include_str!("wide.rs");
        for text in [
            source.to_string(),
            source.replace("\r\n", "\n").replace('\n', "\r\n"),
        ] {
            let close = if text.contains("\r\n") {
                "\r\n}\r\n"
            } else {
                "\n}\n"
            };
            let body = |head: &str| {
                let start = text.find(head).expect("the checker");
                let end = start + text[start..].find(close).expect("its end");
                text[start..end].to_string()
            };
            let checkers = [
                body("pub fn verify_elimination("),
                body("pub fn verify_solution("),
                body("fn sum_of_products<"),
                body("fn sum_is("),
            ];
            assert!(checkers[0].len() > 3_000);
            for checker in &checkers {
                for name in [
                    "eliminate(",
                    "solve(",
                    "run_elimination",
                    "cleared_rows",
                    "fraction_of",
                    "Run {",
                    "lowest",
                    "mag_",
                    "long_division",
                    "signed_add",
                    "from_parts",
                    "null_space",
                    "checked_div",
                    ".div_rem",
                ] {
                    assert!(!checker.contains(name), "a matrix checker names {name}");
                }
            }
        }
    }

    // WIDE-ULPS: the doubles between two doubles, and a double's error against a value.

    const UNITS: [ErrorUnit; 3] = [ErrorUnit::Exact, ErrorUnit::ClaimUlp, ErrorUnit::ValueUlp];
    const BOTH_ZEROS: [Zeros; 2] = [Zeros::Same, Zeros::Apart];

    fn no_place_refusal() -> Error {
        Error::OutsideDomain {
            operation: "the doubles between",
            reason: "NaN has no place among the doubles".into(),
        }
    }

    #[test]
    fn the_steps_between_two_doubles_give_their_worked_figures() {
        let b = f64::from_bits;
        let rows: [(f64, f64, i128, i128); 12] = [
            (0.0, -0.0, 0, -1),
            (-0.0, 0.0, 0, 1),
            (0.0, 5e-324, 1, 1),
            (-5e-324, 5e-324, 2, 3),
            (1.0, 1.000_000_000_000_000_2, 1, 1),
            (1.0, 2.0, 1 << 52, 1 << 52),
            (0.1, 0.2, 1 << 52, 1 << 52),
            (
                -1.0,
                1.0,
                9_214_364_837_600_034_816,
                9_214_364_837_600_034_817,
            ),
            (f64::MAX, f64::INFINITY, 1, 1),
            (
                f64::NEG_INFINITY,
                f64::INFINITY,
                18_437_736_874_454_810_624,
                18_437_736_874_454_810_625,
            ),
            (f64::MIN_POSITIVE, b(0x000f_ffff_ffff_ffff), -1, -1),
            (b(0x40fe_c365_5a94_83fb), b(0x40fe_c365_5a94_83fd), 2, 2),
        ];
        for (from, to, same, apart) in rows {
            for (zeros, want) in [(Zeros::Same, same), (Zeros::Apart, apart)] {
                assert_eq!(
                    float_steps(from, to, zeros),
                    Ok(want),
                    "{from} {to} {zeros:?}"
                );
                assert_eq!(float_steps(to, from, zeros), Ok(-want));
                assert_eq!(check_float_steps(from, to, want, zeros), Ok(true));
                assert_eq!(check_float_steps(to, from, -want, zeros), Ok(true));
                for forged in [want - 1, want + 1, -want - 1, i128::MAX, i128::MIN] {
                    assert_eq!(check_float_steps(from, to, forged, zeros), Ok(false));
                }
            }
        }
        // A NaN at either end, of either sign and any payload, is refused by both alike, and
        // nothing else is.
        for x in [
            f64::NAN,
            -f64::NAN,
            b(0x7ff0_0000_0000_0001),
            b(0xfff8_0000_0000_0001),
        ] {
            for zeros in BOTH_ZEROS {
                assert_eq!(float_steps(x, 1.0, zeros), Err(no_place_refusal()));
                assert_eq!(float_steps(1.0, x, zeros), Err(no_place_refusal()));
                assert_eq!(float_steps(x, x, zeros), Err(no_place_refusal()));
                for claimed in [0, 1, i128::MIN] {
                    assert_eq!(
                        check_float_steps(x, 1.0, claimed, zeros),
                        Err(no_place_refusal())
                    );
                    assert_eq!(
                        check_float_steps(1.0, x, claimed, zeros),
                        Err(no_place_refusal())
                    );
                }
            }
        }
    }

    #[test]
    fn the_steps_keep_their_laws() {
        let rounds = if cfg!(debug_assertions) {
            3_000
        } else {
            200_000
        };
        let mut words = Words(2_027_010_101);
        let mut xs = vec![
            0.0,
            -0.0,
            5e-324,
            -5e-324,
            f64::MIN_POSITIVE,
            -f64::MIN_POSITIVE,
            1.0,
            -1.0,
            f64::MAX,
            f64::MIN,
            f64::INFINITY,
            f64::NEG_INFINITY,
        ];
        while xs.len() < 12 + rounds {
            // Seeded bit patterns, a third of them near zero or near the largest.
            let bits = match words.next() % 3 {
                0 => words.next() & 0x800f_ffff_ffff_ffff,
                1 => words.next() | 0x7fe0_0000_0000_0000,
                _ => words.next(),
            };
            if !f64::from_bits(bits).is_nan() {
                xs.push(f64::from_bits(bits));
            }
        }
        let most = 2 * 0x7ff0_0000_0000_0000_i128 + 1;
        for t in xs.windows(3) {
            let (a, b, c) = (t[0], t[1], t[2]);
            for zeros in BOTH_ZEROS {
                let steps = |x: f64, y: f64| float_steps(x, y, zeros).unwrap();
                let s = steps(a, b);
                assert_eq!(steps(b, a), -s);
                assert_eq!(s + steps(b, c), steps(a, c));
                assert!(s.abs() <= most);
                match a.partial_cmp(&b).unwrap() {
                    Ordering::Less => assert!(s > 0),
                    Ordering::Greater => assert!(s < 0),
                    Ordering::Equal => {
                        let same = a.to_bits() == b.to_bits() || zeros == Zeros::Same;
                        assert_eq!(s == 0, same, "{a} {b}");
                    }
                }
                assert_eq!(check_float_steps(a, b, s, zeros), Ok(true));
                assert_eq!(check_float_steps(a, b, s + 1, zeros), Ok(false));
                assert_eq!(check_float_steps(a, b, -s - 1, zeros), Ok(false));
                // One step to the next double up, two from −0.0 under Apart, past +0.0.
                if a != f64::INFINITY {
                    let one = if a.to_bits() == (-0.0f64).to_bits() && zeros == Zeros::Apart {
                        2
                    } else {
                        1
                    };
                    assert_eq!(steps(a, a.next_up()), one, "{a}");
                    assert_eq!(check_float_steps(a, a.next_up(), one, zeros), Ok(true));
                }
            }
        }
        // The doubles strictly between two places, walked one at a time from the least
        // subnormal below zero, number the steps less one.
        let mut x: f64 = -4.0 * 5e-324;
        let mut walked = 0;
        while x < 4.0 * 5e-324 {
            x = x.next_up();
            walked += 1;
        }
        assert_eq!(
            float_steps(-4.0 * 5e-324, 4.0 * 5e-324, Zeros::Same),
            Ok(walked)
        );
        assert_eq!(walked, 8);
    }

    #[test]
    fn the_error_of_a_double_gives_its_worked_figures() {
        let b = f64::from_bits;
        let example = "1252281126245216946637/9938239455012149";
        let rows: [(WideRational, f64, &str, &str, &str); 6] = [
            (
                r(example),
                b(0x40fe_c365_5a94_83fb),
                "1864503952677367/682950615025504691802865664",
                "1864503952677367/9938239455012149",
                "1864503952677367/9938239455012149",
            ),
            (
                r(example),
                b(0x40fe_c365_5a94_83fd),
                "21740982862701665/682950615025504691802865664",
                "21740982862701665/9938239455012149",
                "21740982862701665/9938239455012149",
            ),
            (r("1/10"), 0.1, "1/180143985094819840", "2/5", "2/5"),
            (
                r("9007199254740991/9007199254740992"),
                1.0,
                "1/9007199254740992",
                "1/2",
                "1",
            ),
            (
                r("54043195528445951/54043195528445952"),
                1.0,
                "1/54043195528445952",
                "1/12",
                "1/6",
            ),
            (times_two_to(1, -1075), 0.0, "", "-1/2", "-1/2"),
        ];
        let hair = times_two_to(1, -3000);
        for (value, claim, exact_text, claim_text, value_text) in rows {
            let exact_error = if exact_text.is_empty() {
                times_two_to(-1, -1075)
            } else {
                r(exact_text)
            };
            for (unit, want) in [
                (ErrorUnit::Exact, exact_error),
                (ErrorUnit::ClaimUlp, r(claim_text)),
                (ErrorUnit::ValueUlp, r(value_text)),
            ] {
                let got = float_error(&value, claim, unit).unwrap();
                assert_eq!(got, want, "{value} {claim} {unit:?}");
                assert_eq!(got.budget(), value.budget());
                assert_eq!(
                    float_error(&value.negated(), -claim, unit),
                    Ok(want.negated())
                );
                assert_eq!(check_float_error(&value, claim, &want, unit), Ok(true));
                for forged in [want.negated(), want.checked_add(&hair).unwrap()] {
                    assert_eq!(check_float_error(&value, claim, &forged, unit), Ok(false));
                }
            }
        }
        // The fourth and fifth rows are the factor of two between the units: the value lies just
        // below 1, in the binade whose unit is half the claim's.
        let e = float_error(&r("1/3"), 1.0 / 3.0, ErrorUnit::ClaimUlp).unwrap();
        assert_eq!(
            e,
            float_error(&r("1/3"), 1.0 / 3.0, ErrorUnit::ValueUlp).unwrap()
        );
        assert_eq!(e, r("-1/3"));
    }

    #[test]
    fn the_error_keeps_its_laws() {
        let rounds = if cfg!(debug_assertions) { 30 } else { 800 };
        let (half, one) = (r("1/2"), r("1"));
        let hair = times_two_to(1, -3000);
        let below = |e: &WideRational, bound: &WideRational, strict: bool| {
            let (a, b) = (e.clone(), e.negated());
            if strict {
                a < *bound && b < *bound
            } else {
                a <= *bound && b <= *bound
            }
        };
        for v in sample(rounds) {
            let is_float = rounded(&v, Rounding::Floor, Edge::Extended)
                == rounded(&v, Rounding::Ceiling, Edge::Extended);
            let sign = v.numerator().signum();
            for d in DIRECTIONS {
                let Ok(c) = v.to_f64(d, Edge::Refuse) else {
                    continue;
                };
                let exact_error = float_error(&v, c, ErrorUnit::Exact).unwrap();
                let from = exact(c).with_budget(v.budget()).unwrap();
                assert_eq!(exact_error, from.checked_sub(&v).unwrap());
                let at = exact_error.numerator().signum();
                // Zero exactly where the value is a double; of the direction's sign.
                assert_eq!(at == 0, is_float, "{v} {d:?}");
                match d {
                    Rounding::Floor => assert!(at <= 0),
                    Rounding::Ceiling => assert!(at >= 0),
                    Rounding::TowardsZero => assert!(at * sign <= 0),
                    Rounding::AwayFromZero => assert!(at * sign >= 0),
                    _ => {}
                }
                for unit in UNITS {
                    let e = float_error(&v, c, unit).unwrap();
                    assert_eq!(e.numerator().signum(), at);
                    if unit != ErrorUnit::Exact {
                        // Within half a unit for the nearest, below one for a direction.
                        let nearest = matches!(d, Rounding::NearestEven | Rounding::NearestAway);
                        if nearest {
                            assert!(below(&e, &half, false), "{v} {d:?} {unit:?} {e}");
                        } else {
                            assert!(below(&e, &one, true), "{v} {d:?} {unit:?} {e}");
                        }
                    }
                    assert_eq!(float_error(&v.negated(), -c, unit), Ok(e.negated()));
                    assert_eq!(check_float_error(&v, c, &e, unit), Ok(true));
                    let forged = e.checked_add(&hair).unwrap();
                    assert_eq!(check_float_error(&v, c, &forged, unit), Ok(false));
                    if at != 0 {
                        assert_eq!(check_float_error(&v, c, &e.negated(), unit), Ok(false));
                    }
                }
            }
        }
    }

    #[test]
    fn the_error_refuses_a_claim_that_is_no_number_and_a_claim_past_the_budget() {
        let third = r("1/3");
        let small = WideRational::parse("1/3", 16).unwrap();
        for c in [f64::NAN, -f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            for unit in UNITS {
                for v in [&third, &small] {
                    for got in [
                        float_error(v, c, unit).map(|_| false),
                        check_float_error(v, c, &third, unit),
                    ] {
                        assert!(
                            matches!(&got, Err(Error::OutsideDomain { operation: "an exact float", reason })
                                if reason.ends_with("is not a finite number")),
                            "{got:?}"
                        );
                    }
                }
            }
        }
        // The least subnormal holds 17 limbs: past a budget of 16, answered at 17, and the
        // checker answers at 16.
        for unit in UNITS {
            assert_eq!(float_error(&small, 5e-324, unit), Err(spent(16)));
            let at17 = WideRational::parse("1/3", 17).unwrap();
            let e = float_error(&at17, 5e-324, unit).unwrap();
            assert_eq!(e, float_error(&third, 5e-324, unit).unwrap());
            assert_eq!(check_float_error(&small, 5e-324, &e, unit), Ok(true));
        }
        // A value at one limb and a claim that fits it.
        let tiny = WideRational::parse("1/3", 1).unwrap();
        assert_eq!(
            float_error(&tiny, 0.25, ErrorUnit::ClaimUlp),
            Ok(WideRational::parse("-4503599627370496/3", 1).unwrap())
        );
    }

    #[test]
    fn the_error_checker_answers_at_the_ceiling() {
        // Just above 1 by 2^−262143, and the largest whole number of 4,096 limbs.
        let near_one = q(&power(262_143).checked_add(&m(1)).unwrap(), &power(262_143));
        let largest = WideRational::integer(&top());
        for (v, c) in [(near_one, 1.0), (largest, f64::MAX)] {
            for unit in UNITS {
                let e = float_error(&v, c, unit).unwrap();
                assert_eq!(check_float_error(&v, c, &e, unit), Ok(true), "{unit:?}");
                assert_eq!(check_float_error(&v, c, &e.negated(), unit), Ok(false));
            }
        }
    }

    #[test]
    fn the_steps_and_error_checkers_call_nothing_of_the_methods() {
        let source = include_str!("wide.rs");
        for text in [
            source.to_string(),
            source.replace("\r\n", "\n").replace('\n', "\r\n"),
        ] {
            let close = if text.contains("\r\n") {
                "\r\n}\r\n"
            } else {
                "\n}\n"
            };
            // The body of each, from its first brace, so that its own name is not read.
            let inside = |head: &str| {
                let start = text.find(head).expect("the checker");
                let end = start + text[start..].find(close).expect("its end");
                let open = start + text[start..end].find('{').expect("its body");
                text[open..end].to_string()
            };
            let checkers = [
                inside("pub fn check_float_steps("),
                inside("pub fn check_float_error("),
            ];
            assert!(checkers[0].len() > 600 && checkers[1].len() > 1_500);
            for checker in &checkers {
                for name in [
                    "float_steps",
                    "float_error",
                    "place(",
                    "no_place",
                    "claim_unit",
                    "value_unit",
                    "from_f64",
                    "claim_of_bits",
                    "claim_of_value",
                    "shifted_up",
                    "lowest",
                    "mag_gcd",
                    "long_division",
                    "checked_",
                    "from_parts",
                    "WideRational::new",
                    "with_budget",
                    ".bits()",
                    "to_f64",
                    " as f64",
                    "f64::from",
                    "powi",
                ] {
                    assert!(!checker.contains(name), "a checker names {name}");
                }
            }
        }
    }
}
