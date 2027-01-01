//! `num`: exact rationals; outward-rounded intervals; float mode with an error bound.
//!
//! Capabilities, indexed in [`crate::registry::CAPABILITIES`]:
//!
//! - NUM-RATIONAL exact rationals: [`Rational`], [`Scalar`], [`next_up`], [`next_down`], implemented
//! - NUM-INTERVAL outward-rounded intervals: [`Interval`], implemented
//! - NUM-FLOAT float mode with an error bound: [`float_error`], [`Float`], implemented
//! - NUM-LOG2-FIXED binary logarithm in fixed point, by squaring: [`log2_fixed`], [`LOG2_FRAC_BITS`], implemented
//! - NUM-COS-FIXED cosine in fixed point, exact: [`cos_fixed`], [`COS_FRAC_BITS`], implemented
//! - NUM-SHOWN a decimal as shown, read as every value that rounds to it: [`Shown`], [`Side`], [`verify_reading`], [`MAX_SHOWN_DIGITS`], implemented
//! - NUM-EXP-FIXED exp of a fraction between two bounds in fixed point, and exp(x) < q decided or left undecided: [`ExpFixed`], [`exp_fixed`], [`verify_exp_fixed`], [`ExpBelow`], [`exp_below`], [`verify_exp_below`], [`ExpVerdict`], [`BudgetEnd`], [`MAX_EXP_ARGUMENT`], [`MAX_EXP_PLACES`], [`MAX_EXP_EVALUATIONS`], implemented
//!
//! [`Float`] is the number type of float mode: an `f64` whose tanh is computed in the crate, so
//! that every platform gets the same bits. [`float_error`] bounds how far it lies from the exact
//! value.
//!
//! A [`Rational`] is a numerator and a positive denominator, both `i128`, always reduced. Every
//! operation is checked: one that would overflow is refused with [`Error::Overflow`], never
//! wrapped, and one outside its domain, such as a division by zero, with
//! [`Error::OutsideDomain`].
//!
//! [`log2_fixed`] and [`cos_fixed`] give a logarithm and a cosine in fixed point by integers
//! alone, so their bits are the same on every platform, where a float's last bits may differ
//! and flip a near tie.

use crate::error::amount;
use crate::ground::net::{grid, to_float, Act, Network};
use crate::ground::text::{hex, sha256};
use crate::ground::wide::{WideInteger, MAX_LIMBS};
use crate::Error;
use std::cmp::Ordering;
use std::fmt;
use std::ops::Rem;
use std::str::FromStr;

/// The numbers a network can be evaluated in.
pub trait Scalar: Clone + PartialOrd {
    /// The additive identity.
    fn zero() -> Self;
    /// The multiplicative identity.
    fn one() -> Self;
    /// `self + o`, or a refusal.
    fn add(&self, o: &Self) -> Result<Self, Error>;
    /// `self × o`, or a refusal.
    fn mul(&self, o: &Self) -> Result<Self, Error>;
    /// `max(0, self)`.
    fn relu(&self) -> Self;
    /// `tanh(self)`, or a refusal where it has no exact value.
    fn tanh(&self) -> Result<Self, Error>;
}

/// An exact rational number: `numerator / denominator`, reduced, with a positive denominator.
///
/// Two rationals are equal exactly when their reduced forms are, so equality, hashing and
/// ordering are exact.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Rational;
///
/// let a = Rational::new(6, -4)?;
/// assert_eq!((a.numerator(), a.denominator()), (-3, 2));
/// assert_eq!(a, "-3/2".parse()?);
/// let tenth = Rational::new(1, 10)?;
/// assert_eq!(tenth.checked_add(&tenth)?.checked_add(&tenth)?, Rational::new(3, 10)?);
/// assert!(Rational::new(1, 0).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Rational {
    num: i128,
    den: i128,
}

/// Euclid's algorithm on magnitudes: the greatest common divisor of `a` and `b`, 0 for two zeros.
/// Every gcd in the crate is this one, in the width its numbers need: `u128` for rationals, and
/// `u64` for a block's numerators, whose fold runs about a third faster in it. The magnitude of
/// `i128::MIN` is 2^127, which only a `u128` holds, so a gcd is taken on `unsigned_abs` and never
/// by negating an `i128`.
pub(crate) fn euclid<T>(mut a: T, mut b: T) -> T
where
    T: Copy + PartialEq + Default + Rem<Output = T>,
{
    while b != T::default() {
        (a, b) = (b, a % b);
    }
    a
}

/// The greatest common divisor of `|a|` and `|b|`, which is 2^127 for `gcd(i128::MIN, 0)`.
pub(crate) fn gcd(a: i128, b: i128) -> u128 {
    euclid(a.unsigned_abs(), b.unsigned_abs())
}

/// The content of whole numbers: the greatest common divisor of their magnitudes, 0 when there
/// are none or all are 0, and 2^127 when every one is 0 or `i128::MIN`.
pub(crate) fn content(numbers: impl IntoIterator<Item = i128>) -> u128 {
    numbers
        .into_iter()
        .fold(0, |g, x| euclid(g, x.unsigned_abs()))
}

/// The primitive factor of a row: the positive `f` that makes `f · row` whole numbers with no
/// common factor, its primitive part. It is the least common multiple of the denominators over
/// the content of the numerators. `None` for a zero row, which has none, and when either needs
/// more than 128 bits: the content is 2^127 for a row whose every numerator is 0 or `i128::MIN`.
pub(crate) fn primitive_factor(row: &[Rational]) -> Option<Rational> {
    let mut l: i128 = 1;
    let mut g: u128 = 0;
    for v in row {
        // l and the denominator are positive, so their gcd is at most either and fits an i128.
        l = (l / gcd(l, v.den) as i128).checked_mul(v.den)?;
        g = euclid(g, v.num.unsigned_abs());
    }
    Rational::new(l, i128::try_from(g).ok()?).ok()
}

fn overflow(operation: &'static str) -> Error {
    Error::Overflow { operation }
}

impl Rational {
    /// Zero.
    pub const ZERO: Self = Self { num: 0, den: 1 };
    /// One.
    pub const ONE: Self = Self { num: 1, den: 1 };

    /// `numerator / denominator`, reduced. A zero denominator is refused.
    pub fn new(numerator: i128, denominator: i128) -> Result<Self, Error> {
        if denominator == 0 {
            return Err(Error::OutsideDomain {
                operation: "a rational",
                reason: "the denominator is zero".into(),
            });
        }
        if numerator == 0 {
            return Ok(Self::ZERO);
        }
        let g = gcd(numerator, denominator);
        // g divides both, and g ≥ 1; it exceeds i128::MAX only when both are i128::MIN.
        let g = i128::try_from(g).map_err(|_| overflow("reducing a rational"))?;
        let (mut num, mut den) = (numerator / g, denominator / g);
        if den < 0 {
            num = num.checked_neg().ok_or(overflow("reducing a rational"))?;
            den = den.checked_neg().ok_or(overflow("reducing a rational"))?;
        }
        Ok(Self { num, den })
    }

    /// The integer `n`.
    pub const fn integer(n: i128) -> Self {
        Self { num: n, den: 1 }
    }

    /// The numerator of the reduced form; it carries the sign.
    pub const fn numerator(&self) -> i128 {
        self.num
    }

    /// The denominator of the reduced form; always positive.
    pub const fn denominator(&self) -> i128 {
        self.den
    }

    /// Whether this is a whole number.
    pub const fn is_integer(&self) -> bool {
        self.den == 1
    }

    /// `self + o`. A zero, or two whole numbers, take a short path without a gcd, which gives
    /// the reduced value and the overflow the general path gives.
    pub fn checked_add(&self, o: &Self) -> Result<Self, Error> {
        let op = "rational addition";
        if o.num == 0 {
            return Ok(*self);
        }
        if self.num == 0 {
            return Ok(*o);
        }
        if self.den == 1 && o.den == 1 {
            let num = self.num.checked_add(o.num).ok_or(overflow(op))?;
            return Ok(Self::integer(num));
        }
        let g = gcd(self.den, o.den) as i128; // both positive, so g ≤ min of them
        let (b, d) = (self.den / g, o.den / g);
        let num = self
            .num
            .checked_mul(d)
            .and_then(|x| o.num.checked_mul(b).and_then(|y| x.checked_add(y)))
            .ok_or(overflow(op))?;
        let den = self.den.checked_mul(d).ok_or(overflow(op))?;
        Self::new(num, den)
    }

    /// `−self`.
    pub fn checked_neg(&self) -> Result<Self, Error> {
        Ok(Self {
            num: self
                .num
                .checked_neg()
                .ok_or(overflow("rational negation"))?,
            den: self.den,
        })
    }

    /// `self − o`.
    pub fn checked_sub(&self, o: &Self) -> Result<Self, Error> {
        self.checked_add(&o.checked_neg()?)
    }

    /// `self × o`. A zero, or two whole numbers, take a short path without a gcd, which gives
    /// the reduced value and the overflow the general path gives.
    pub fn checked_mul(&self, o: &Self) -> Result<Self, Error> {
        let op = "rational multiplication";
        if self.num == 0 || o.num == 0 {
            return Ok(Self::ZERO);
        }
        if self.den == 1 && o.den == 1 {
            let num = self.num.checked_mul(o.num).ok_or(overflow(op))?;
            return Ok(Self::integer(num));
        }
        let g1 = gcd(self.num, o.den) as i128;
        let g2 = gcd(o.num, self.den) as i128;
        // gcd(0, d) = d for the positive d, so a zero factor still divides cleanly.
        let (g1, g2) = (g1.max(1), g2.max(1));
        let num = (self.num / g1)
            .checked_mul(o.num / g2)
            .ok_or(overflow(op))?;
        let den = (self.den / g2)
            .checked_mul(o.den / g1)
            .ok_or(overflow(op))?;
        Self::new(num, den)
    }

    /// `self ÷ o`. Division by zero is refused.
    pub fn checked_div(&self, o: &Self) -> Result<Self, Error> {
        if o.num == 0 {
            return Err(Error::OutsideDomain {
                operation: "rational division",
                reason: "division by zero".into(),
            });
        }
        let reciprocal = Self::new(o.den, o.num)?;
        self.checked_mul(&reciprocal)
    }

    /// `|self|`.
    pub fn checked_abs(&self) -> Result<Self, Error> {
        if self.num < 0 {
            self.checked_neg()
        } else {
            Ok(*self)
        }
    }

    /// Rounded to `digits` decimal places, a tie going to the even neighbour, as Python's
    /// `round` does: `5/2` gives 2, `7/2` gives 4, and `1/4` to one place gives `1/5`. Negative
    /// `digits` round to tens, hundreds and so on.
    pub fn round(&self, digits: i32) -> Result<Self, Error> {
        let op = "rational rounding";
        let scale = Self::integer(
            10i128
                .checked_pow(digits.unsigned_abs())
                .ok_or(overflow(op))?,
        );
        let scaled = if digits >= 0 {
            self.checked_mul(&scale)?
        } else {
            self.checked_div(&scale)?
        };
        let (n, d) = (scaled.num, scaled.den);
        let (floor, rem) = (n.div_euclid(d), n.rem_euclid(d));
        let up = match rem.cmp(&(d - rem)) {
            Ordering::Less => false,
            Ordering::Greater => true,
            Ordering::Equal => floor % 2 != 0,
        };
        let k = Self::integer(if up { floor + 1 } else { floor });
        if digits >= 0 {
            k.checked_div(&scale)
        } else {
            k.checked_mul(&scale)
        }
    }

    /// A double near the value, within three units in the last place, of the double and of the
    /// value's binade alike, as [`float_error`](crate::ground::wide::float_error) measures them:
    /// the numerator and the denominator are each rounded once, and their quotient once more, so
    /// it can be more than two units away (`1252281126245216946637/9938239455012149` is 2.19 in
    /// both). Where both are below `2^53` they are exact, and it is the nearest double.
    pub fn to_f64(&self) -> f64 {
        self.num as f64 / self.den as f64
    }

    /// The exact value of a finite `f64`. A value whose numerator or denominator needs more than
    /// 127 bits is refused with `Overflow`; NaN and the infinities with `OutsideDomain`.
    pub fn from_f64(x: f64) -> Result<Self, Error> {
        if !x.is_finite() {
            return Err(Error::OutsideDomain {
                operation: "an exact float",
                reason: format!("{x} is not a finite number"),
            });
        }
        if x == 0.0 {
            return Ok(Self::ZERO);
        }
        let bits = x.to_bits();
        let negative = bits >> 63 == 1;
        let exp = ((bits >> 52) & 0x7ff) as i32;
        let frac = bits & ((1u64 << 52) - 1);
        let (mut m, mut e) = if exp == 0 {
            (frac, -1074)
        } else {
            (frac | (1u64 << 52), exp - 1075)
        };
        let tz = m.trailing_zeros().min(e.unsigned_abs()) as i32;
        if e < 0 {
            m >>= tz;
            e += tz;
        }
        let overflow = || overflow("an exact float");
        let m = i128::from(m);
        let (num, den) = if e >= 0 {
            let num = if e > 126 {
                None
            } else {
                m.checked_mul(1i128 << e)
            };
            (num.ok_or_else(overflow)?, 1)
        } else if -e > 126 {
            return Err(overflow());
        } else {
            (m, 1i128 << -e)
        };
        Self::new(if negative { -num } else { num }, den)
    }

    /// The two adjacent doubles that enclose this value, `lo ≤ self ≤ hi`, or one double twice
    /// when it is exactly a double: the tightest pair, for every value. It is found by division
    /// in whole numbers, so no double is rounded to or read back on the way; a value that is not
    /// 0 lies between `2^-127` and `2^127` in size, where every double is normal.
    pub fn enclose(&self) -> (f64, f64) {
        adjacent(self.num, self.den).unwrap_or_else(|| self.divided())
    }

    /// [`enclose`](Self::enclose) by long division a bit at a time, for every value: nothing is
    /// formed larger than the denominator but the quotient's 54 bits.
    fn divided(&self) -> (f64, f64) {
        if self.num == 0 {
            return (0.0, 0.0);
        }
        let (a, b) = (self.num.unsigned_abs(), self.den.unsigned_abs());
        let bits = |v: u128| (128 - v.leading_zeros()) as i32;
        // a / b lies in (2^(bits(a) − bits(b) − 1), 2^(bits(a) − bits(b) + 1)), so a · 2^s / b lies
        // in (2^52, 2^54).
        let s = 53 - bits(a) + bits(b);
        let (mut q, mut exact) = if s >= 0 {
            let (mut q, mut rem) = (a / b, a % b);
            for _ in 0..s {
                // 2·rem ≥ b, asked without forming 2·rem, which may not fit.
                let bit = rem >= b - rem;
                q = 2 * q + u128::from(bit);
                rem = if bit { rem - (b - rem) } else { rem * 2 };
            }
            (q, rem == 0)
        } else {
            let k = s.unsigned_abs();
            let high = a >> k;
            (high / b, a & ((1 << k) - 1) == 0 && high.is_multiple_of(b))
        };
        // The value is in [q · 2^e, (q + 1) · 2^e).
        let mut e = -s;
        if q >> 53 != 0 {
            exact &= q & 1 == 0;
            q >>= 1;
            e += 1;
        }
        // 2^52 ≤ q < 2^53, and e runs from −180 to 75, so 2^e is a normal double: q · 2^e and
        // (q + 1) · 2^e are doubles, exactly, and no double lies between them.
        let scale = f64::from_bits(((e + 1023) as u64) << 52);
        let lo = q as f64 * scale;
        let hi = if exact { lo } else { (q + 1) as f64 * scale };
        if self.num < 0 {
            (-hi, -lo)
        } else {
            (lo, hi)
        }
    }
}

/// The next double above `x`: `x` itself for NaN and +∞.
pub fn next_up(x: f64) -> f64 {
    if x.is_nan() || x == f64::INFINITY {
        return x;
    }
    if x == 0.0 {
        return f64::from_bits(1);
    }
    let b = x.to_bits();
    f64::from_bits(if x > 0.0 { b + 1 } else { b - 1 })
}

/// The next double below `x`: `x` itself for NaN and −∞.
pub fn next_down(x: f64) -> f64 {
    -next_up(-x)
}

/// `a/b` against `c/d` for positive `b` and `d`, exactly, without overflow: when the cross
/// products would overflow, it compares the integer parts, then the reciprocals of the
/// remainders, as Euclid's algorithm does.
fn compare(mut a: i128, mut b: i128, mut c: i128, mut d: i128) -> Ordering {
    loop {
        if let (Some(x), Some(y)) = (a.checked_mul(d), c.checked_mul(b)) {
            return x.cmp(&y);
        }
        let (qa, ra) = (a.div_euclid(b), a.rem_euclid(b));
        let (qc, rc) = (c.div_euclid(d), c.rem_euclid(d));
        if qa != qc {
            return qa.cmp(&qc);
        }
        match (ra == 0, rc == 0) {
            (true, true) => return Ordering::Equal,
            (true, false) => return Ordering::Less,
            (false, true) => return Ordering::Greater,
            // ra/b < rc/d exactly when d/rc < b/ra.
            (false, false) => (a, b, c, d) = (d, rc, b, ra),
        }
    }
}

impl Ord for Rational {
    fn cmp(&self, o: &Self) -> Ordering {
        compare(self.num, self.den, o.num, o.den)
    }
}

impl PartialOrd for Rational {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

impl From<i64> for Rational {
    fn from(n: i64) -> Self {
        Self::integer(n.into())
    }
}

impl fmt::Display for Rational {
    /// `p` for a whole number, otherwise `p/q`: the form [`Rational::from_str`] reads back.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.den == 1 {
            write!(f, "{}", self.num)
        } else {
            write!(f, "{}/{}", self.num, self.den)
        }
    }
}

impl FromStr for Rational {
    type Err = Error;

    /// Reads `p`, `p/q` or a decimal `p.ddd`, each with an optional leading `-`, exactly: the
    /// notebook's number grammar, `-?\d+(/\d+|\.\d+)?`. A decimal is the rational it names:
    /// `0.1` is `1/10`. Leading zeros are read, and the value is reduced.
    fn from_str(text: &str) -> Result<Self, Error> {
        let refuse = || Error::GrammarError {
            errors: vec![(1, format!("{text:?} is not a rational number"))],
        };
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        let (negative, body) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let overflowed = || overflow("reading a rational");
        let magnitude = |s: &str| s.parse::<u128>().map_err(|_| overflowed());
        // The sign goes on before the numerator becomes an i128, so −2^127, a numerator a
        // rational holds, reads as it is written; a magnitude past either end is refused.
        let numerator = |m: u128| {
            if negative {
                0i128.checked_sub_unsigned(m)
            } else {
                i128::try_from(m).ok()
            }
            .ok_or_else(overflowed)
        };
        let denominator = |m: u128| i128::try_from(m).map_err(|_| overflowed());
        if let Some((p, q)) = body.split_once('/') {
            if !digits(p) || !digits(q) {
                return Err(refuse());
            }
            Self::new(numerator(magnitude(p)?)?, denominator(magnitude(q)?)?)
        } else if let Some((whole, frac)) = body.split_once('.') {
            if !digits(whole) || !digits(frac) {
                return Err(refuse());
            }
            let scale = u32::try_from(frac.len())
                .ok()
                .and_then(|n| 10u128.checked_pow(n))
                .ok_or_else(overflowed)?;
            let m = magnitude(whole)?
                .checked_mul(scale)
                .and_then(|w| magnitude(frac).ok().and_then(|f| w.checked_add(f)))
                .ok_or_else(overflowed)?;
            Self::new(numerator(m)?, denominator(scale)?)
        } else {
            if !digits(body) {
                return Err(refuse());
            }
            Ok(Self::integer(numerator(magnitude(body)?)?))
        }
    }
}

impl Scalar for Rational {
    fn zero() -> Self {
        Self::ZERO
    }

    fn one() -> Self {
        Self::ONE
    }

    fn add(&self, o: &Self) -> Result<Self, Error> {
        self.checked_add(o)
    }

    fn mul(&self, o: &Self) -> Result<Self, Error> {
        self.checked_mul(o)
    }

    fn relu(&self) -> Self {
        if self.num > 0 {
            *self
        } else {
            Self::ZERO
        }
    }

    /// tanh of a rational is irrational except at 0, so exact mode refuses it.
    fn tanh(&self) -> Result<Self, Error> {
        Err(Error::InexactRefused { operation: "tanh" })
    }
}

/// A number of float mode: an `f64`, with tanh computed in the crate from `+ − × ÷`, so that it
/// gives the same bits on every platform; the platform's tanh does not (SPEC §6.1).
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd)]
pub struct Float(pub f64);

const LN2_HI: f64 = 6.931_471_803_691_238e-1;
const LN2_LO: f64 = 1.908_214_929_270_587_7e-10;

/// e^x − 1 by its Taylor series, summed until a term no longer changes the sum. Used for
/// |x| ≤ 0.35, where it needs at most 17 terms.
fn expm1_series(x: f64) -> f64 {
    let (mut sum, mut term, mut k) = (x, x, 1.0);
    loop {
        k += 1.0;
        term *= x / k;
        let next = sum + term;
        if next == sum {
            return sum;
        }
        sum = next;
    }
}

/// e^x − 1 for 0 ≤ x ≤ 50: the series near 0, otherwise e^x = 2^k e^r with |r| ≤ ln 2 / 2.
fn expm1(x: f64) -> f64 {
    if x <= 0.35 {
        return expm1_series(x);
    }
    let k = (x / (LN2_HI + LN2_LO)).round();
    let r = (x - k * LN2_HI) - k * LN2_LO;
    // 2^k for 0 ≤ k ≤ 73, built from its bits: no call into the platform's maths library.
    let two_k = f64::from_bits(((k as u64) + 1023) << 52);
    (1.0 + expm1_series(r)) * two_k - 1.0
}

/// tanh, odd by construction: it is computed on |x| and the sign applied last, so tanh(−x) is
/// −tanh(x) bit for bit, zero's sign included. tanh(0) is 0 exactly and |tanh(x)| ≤ 1.
fn tanh(x: f64) -> f64 {
    if x.is_nan() {
        return x;
    }
    let a = x.abs();
    // tanh(a) rounds to 1 for a > 19.1.
    let t = if a > 20.0 {
        1.0
    } else {
        let e = expm1(2.0 * a);
        e / (e + 2.0)
    };
    if x.is_sign_negative() {
        -t
    } else {
        t
    }
}

impl Scalar for Float {
    fn zero() -> Self {
        Self(0.0)
    }

    fn one() -> Self {
        Self(1.0)
    }

    fn add(&self, o: &Self) -> Result<Self, Error> {
        Ok(Self(self.0 + o.0))
    }

    fn mul(&self, o: &Self) -> Result<Self, Error> {
        Ok(Self(self.0 * o.0))
    }

    fn relu(&self) -> Self {
        if self.0 > 0.0 {
            *self
        } else {
            Self(0.0)
        }
    }

    fn tanh(&self) -> Result<Self, Error> {
        Ok(Self(tanh(self.0)))
    }
}

/// An end of an interval: a double, rounded to the nearest and then stepped outward by one unit in
/// the last place, or an exact rational, which needs no step. The arithmetic of intervals is
/// written once over it, in [`Interval`]'s crate-private functions: [`Interval`] is its double
/// instance, and a range of exact rationals, a bound's, its rational one.
pub(crate) trait End: Copy + PartialOrd {
    /// Zero.
    const ZERO: Self;
    /// `a + b`, to the nearest double or exact; refused only where an exact sum overflows.
    fn plus(a: Self, b: Self) -> Result<Self, Error>;
    /// `a × b`, to the nearest double or exact; refused only where an exact product overflows.
    fn times(a: Self, b: Self) -> Result<Self, Error>;
    /// The next end below: one unit in the last place down for a double, itself when exact.
    fn down(self) -> Self;
    /// The next end above.
    fn up(self) -> Self;
    /// The lesser of two ends.
    fn least(a: Self, b: Self) -> Self;
    /// The greater of two ends.
    fn most(a: Self, b: Self) -> Self;
}

impl End for f64 {
    const ZERO: Self = 0.0;

    fn plus(a: Self, b: Self) -> Result<Self, Error> {
        Ok(a + b)
    }

    fn times(a: Self, b: Self) -> Result<Self, Error> {
        Ok(a * b)
    }

    fn down(self) -> Self {
        next_down(self)
    }

    fn up(self) -> Self {
        next_up(self)
    }

    fn least(a: Self, b: Self) -> Self {
        a.min(b)
    }

    fn most(a: Self, b: Self) -> Self {
        a.max(b)
    }
}

impl End for Rational {
    const ZERO: Self = Self::ZERO;

    fn plus(a: Self, b: Self) -> Result<Self, Error> {
        a.checked_add(&b)
    }

    fn times(a: Self, b: Self) -> Result<Self, Error> {
        a.checked_mul(&b)
    }

    fn down(self) -> Self {
        self
    }

    fn up(self) -> Self {
        self
    }

    fn least(a: Self, b: Self) -> Self {
        a.min(b)
    }

    fn most(a: Self, b: Self) -> Self {
        a.max(b)
    }
}

/// An interval `[lo, hi]` of doubles that contains a true value: after every operation that can
/// round (`+`, `×`), its ends move outward by one unit in the last place, so the true result
/// stays inside. `relu` maps ends to ends exactly and never widens (Moore 1966).
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{Interval, Rational};
///
/// let third = Rational::new(1, 3)?;
/// assert!(Interval::of(&third).contains(&third));
/// let near = Interval::around(&third, &Rational::new(1, 100)?)?;
/// assert!(near.contains(&Rational::new(33, 100)?));
/// assert!(!near.contains(&Rational::new(1, 2)?));
/// assert!(Interval::new(1.0, 0.0).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Interval {
    lo: f64,
    hi: f64,
}

impl Interval {
    /// `[lo, hi]`, with finite ends and `lo ≤ hi`.
    pub fn new(lo: f64, hi: f64) -> Result<Self, Error> {
        if lo.is_finite() && hi.is_finite() && lo <= hi {
            Ok(Self { lo, hi })
        } else {
            Err(Error::OutsideDomain {
                operation: "an interval",
                reason: format!("[{lo}, {hi}] is not a finite interval with lo ≤ hi"),
            })
        }
    }

    /// The tightest interval of doubles around an exact value.
    pub fn of(r: &Rational) -> Self {
        let (lo, hi) = r.enclose();
        Self { lo, hi }
    }

    /// An interval around `[r − radius, r + radius]`, the exact ends enclosed.
    pub fn around(r: &Rational, radius: &Rational) -> Result<Self, Error> {
        Ok(Self {
            lo: r.checked_sub(radius)?.enclose().0,
            hi: r.checked_add(radius)?.enclose().1,
        })
    }

    /// The lower end.
    pub const fn lo(&self) -> f64 {
        self.lo
    }

    /// The upper end.
    pub const fn hi(&self) -> f64 {
        self.hi
    }

    /// True when the exact value lies inside, ends included.
    pub fn contains(&self, r: &Rational) -> bool {
        let (lo, hi) = r.enclose();
        self.lo <= lo && hi <= self.hi
    }

    /// Ends a double operation gave, refused when either has left the finite range.
    fn finite((lo, hi): (f64, f64), operation: &'static str) -> Result<Self, Error> {
        if lo.is_finite() && hi.is_finite() {
            Ok(Self { lo, hi })
        } else {
            Err(overflow(operation))
        }
    }

    /// `[a] + [b]`: the sums of the ends, stepped outward.
    pub(crate) fn sum<T: End>(a: (T, T), b: (T, T)) -> Result<(T, T), Error> {
        Ok((T::plus(a.0, b.0)?.down(), T::plus(a.1, b.1)?.up()))
    }

    /// `[a] × [b]`: the least and greatest of the four products of ends, stepped outward.
    pub(crate) fn product<T: End>(a: (T, T), b: (T, T)) -> Result<(T, T), Error> {
        let p = [
            T::times(a.0, b.0)?,
            T::times(a.0, b.1)?,
            T::times(a.1, b.0)?,
            T::times(a.1, b.1)?,
        ];
        let lo = p[1..].iter().fold(p[0], |m, &x| T::least(m, x));
        let hi = p[1..].iter().fold(p[0], |m, &x| T::most(m, x));
        Ok((lo.down(), hi.up()))
    }

    /// `acc + w × [lo, hi]` for a point `w`: the sign of `w` picks which end of `[lo, hi]` each end
    /// of the sum takes, so two products do what four would. The low end is computed first, its
    /// product then its sum, so a refusal names the first operation that overflows.
    pub(crate) fn add_scaled<T: End>(acc: (T, T), w: T, (lo, hi): (T, T)) -> Result<(T, T), Error> {
        let (low, high) = if w >= T::ZERO { (lo, hi) } else { (hi, lo) };
        let lo = T::plus(acc.0, T::times(w, low)?.down())?.down();
        let hi = T::plus(acc.1, T::times(w, high)?.up())?.up();
        Ok((lo, hi))
    }

    /// `relu[lo, hi]`: each end through `max(0, ·)`, exactly, so it never widens.
    pub(crate) fn rectify<T: End>((lo, hi): (T, T)) -> (T, T) {
        let r = |x: T| if x > T::ZERO { x } else { T::ZERO };
        (r(lo), r(hi))
    }
}

impl PartialOrd for Interval {
    /// Ordered only when the intervals do not overlap, or are the same point.
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        if self.lo == self.hi && self == o {
            Some(Ordering::Equal)
        } else if self.hi < o.lo {
            Some(Ordering::Less)
        } else if self.lo > o.hi {
            Some(Ordering::Greater)
        } else {
            None
        }
    }
}

impl fmt::Display for Interval {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{:e}, {:e}]", self.lo, self.hi)
    }
}

impl Scalar for Interval {
    fn zero() -> Self {
        Self { lo: 0.0, hi: 0.0 }
    }

    fn one() -> Self {
        Self { lo: 1.0, hi: 1.0 }
    }

    fn add(&self, o: &Self) -> Result<Self, Error> {
        Self::finite(
            Self::sum((self.lo, self.hi), (o.lo, o.hi))?,
            "interval addition",
        )
    }

    fn mul(&self, o: &Self) -> Result<Self, Error> {
        Self::finite(
            Self::product((self.lo, self.hi), (o.lo, o.hi))?,
            "interval multiplication",
        )
    }

    /// Exact on the ends, so it never widens: `relu[−2, −1] = [0, 0]`.
    // Inlined across crates, as it was when its body had no call: two instructions behind a call
    // cost more than they do (measured, 0.8.5).
    #[inline]
    fn relu(&self) -> Self {
        let (lo, hi) = Self::rectify((self.lo, self.hi));
        Self { lo, hi }
    }

    /// Refused: the crate's tanh has no proven error bound yet, so an interval through it would
    /// not be known to contain the true value.
    fn tanh(&self) -> Result<Self, Error> {
        Err(Error::OutsideDomain {
            operation: "interval tanh",
            reason: "the crate's tanh has no proven error bound yet".into(),
        })
    }
}

/// `a + b` rounded up, for non-negative `a` and `b`.
fn add_up(a: f64, b: f64) -> f64 {
    next_up(a + b)
}

/// `a × b` rounded up, for non-negative `a` and `b`.
fn mul_up(a: f64, b: f64) -> f64 {
    next_up(a * b)
}

/// `|r|`, rounded up to a double.
fn abs_up(r: &Rational) -> Result<f64, Error> {
    Ok(r.checked_abs()?.enclose().1)
}

/// `γ_k = k u / (1 − k u)` with `u = 2^-53`, rounded up.
fn gamma(k: usize) -> f64 {
    let ku = k as f64 * (1.0 / (1u64 << 53) as f64);
    next_up(ku / (1.0 - ku))
}

/// True when every weight, input, product and partial sum of the exact pass at `x`, in the
/// float pass's order, is exactly a double. The float pass is then exact.
fn exact_in_floats(net: &Network<Rational>, x: &[Rational]) -> Result<bool, Error> {
    let is_double = |r: &Rational| {
        let (lo, hi) = r.enclose();
        lo == hi
    };
    if !x.iter().all(is_double) {
        return Ok(false);
    }
    let mut h = x.to_vec();
    for l in net.layers() {
        if l.act() == Act::Tanh {
            return Ok(false);
        }
        let mut next = Vec::with_capacity(l.rows());
        for i in 0..l.rows() {
            let mut z = Rational::ZERO;
            for (j, hj) in h.iter().enumerate() {
                let w = l.w(i, j);
                let p = w.checked_mul(hj)?;
                z = z.checked_add(&p)?;
                if !(is_double(w) && is_double(&p) && is_double(&z)) {
                    return Ok(false);
                }
            }
            z = z.checked_add(l.b(i))?;
            if !(is_double(l.b(i)) && is_double(&z)) {
                return Ok(false);
            }
            next.push(if l.act() == Act::Relu { z.relu() } else { z });
        }
        h = next;
    }
    Ok(true)
}

/// A bound on how far float mode's outputs can lie from the exact ones, over every point of a
/// domain (NUM-FLOAT, NB §9.4, §11.3). The float pass sums each unit's products left to right,
/// adds the bias last, and fuses nothing. For a layer with fan-in `n`, with `ĥ` the computed
/// inputs and `fl(·)` a weight as a double, the error of unit `i` is at most
///
/// $$e_i = \gamma_{n+1}\Bigl(\sum_j \lvert \mathrm{fl}(W_{ij})\rvert \lvert \hat h_j\rvert + \lvert \mathrm{fl}(b_i)\rvert\Bigr) + \sum_j \lvert W_{ij} - \mathrm{fl}(W_{ij})\rvert \lvert \hat h_j\rvert + \lvert b_i - \mathrm{fl}(b_i)\rvert + \sum_j \lvert W_{ij}\rvert\, e_j^{(\ell-1)}$$
///
/// relu is 1-Lipschitz and exact, so the error passes through it. The bound is computed with
/// every operation rounded up, so it is itself an upper bound. A point where every weight,
/// input, product and partial sum is exactly a double has error 0. A tanh layer is refused: the
/// crate's tanh has no proven error bound yet.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{float_error, Rational};
/// use fastwsp::ground::text::parse;
///
/// let net = parse("arch 1-1 linear\nL1.W[:, :] = [1/3]\nL1.b[:] = [1/7]")?;
/// let domain = [vec![Rational::integer(0), Rational::integer(1), Rational::integer(2)]];
/// let bound = float_error(&net, &domain)?;
/// assert!(bound > 0.0 && bound < 1e-12);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn float_error(net: &Network<Rational>, domain: &[Vec<Rational>]) -> Result<f64, Error> {
    if net.acts().contains(&Act::Tanh) {
        return Err(Error::OutsideDomain {
            operation: "the float error bound",
            reason: "the crate's tanh has no proven error bound yet".into(),
        });
    }
    let float = to_float(net);
    let mut worst: f64 = 0.0;
    for x in grid(domain, net.widths()[0])? {
        if exact_in_floats(net, &x)? {
            continue;
        }
        let mut h: Vec<f64> = x.iter().map(Rational::to_f64).collect();
        let mut e: Vec<f64> = x
            .iter()
            .zip(&h)
            .map(|(r, f)| abs_up(&r.checked_sub(&Rational::from_f64(*f)?)?))
            .collect::<Result<_, _>>()?;
        for (l, fl) in net.layers().iter().zip(float.layers()) {
            let g = gamma(l.cols() + 1);
            let mut next_h = Vec::with_capacity(l.rows());
            let mut next_e = Vec::with_capacity(l.rows());
            for i in 0..l.rows() {
                let (mut a, mut b, mut c) = (0.0, 0.0, 0.0);
                let mut z = 0.0;
                for j in 0..l.cols() {
                    let (w, fw) = (l.w(i, j), fl.w(i, j).0);
                    z += fw * h[j];
                    a = add_up(a, mul_up(fw.abs(), h[j].abs()));
                    let dw = abs_up(&w.checked_sub(&Rational::from_f64(fw)?)?)?;
                    b = add_up(b, mul_up(dw, h[j].abs()));
                    c = add_up(c, mul_up(abs_up(w)?, e[j]));
                }
                let fb = fl.b(i).0;
                z += fb;
                a = add_up(a, fb.abs());
                b = add_up(b, abs_up(&l.b(i).checked_sub(&Rational::from_f64(fb)?)?)?);
                next_e.push(add_up(add_up(mul_up(g, a), b), c));
                next_h.push(if l.act() == Act::Relu && z <= 0.0 {
                    0.0
                } else {
                    z
                });
            }
            h = next_h;
            e = next_e;
        }
        worst = e.iter().copied().fold(worst, f64::max);
    }
    Ok(worst)
}

/// The most binary places [`log2_fixed`] gives. Its truncations lower the result by less than
/// `2^(f − 59)` of a unit, which stays below one unit to 58 places; at 48 it is below `2^-11`, so a
/// result one below the floor needs the true value within `2^-11` of a unit above it.
pub const LOG2_FRAC_BITS: u32 = 48;

/// The most binary places [`cos_fixed`] gives.
pub const COS_FRAC_BITS: u32 = 62;

/// The doubles either side of `num / den`, or one double twice when it is exactly one, found in
/// integers: `None` for `den ≤ 0`, for a value outside `[2^-60, 2^60)` in magnitude other than 0,
/// and where `num · 2^s` passes `u128`, `s` the shift that puts 53 bits above the point once the
/// denominator's factors of two are taken out. Where it answers, it is [`Rational::enclose`]'s
/// answer for the value in lowest terms, by one division where the long division takes one for
/// each bit of the shift.
fn adjacent(num: i128, den: i128) -> Option<(f64, f64)> {
    if den <= 0 {
        return None;
    }
    if num == 0 {
        return Some((0.0, 0.0));
    }
    let a = num.unsigned_abs();
    let t = den.trailing_zeros();
    let b = den.unsigned_abs() >> t;
    let bits = |v: u128| (128 - v.leading_zeros()) as i32;
    // a / b lies in (2^(bits(a) − bits(b) − 1), 2^(bits(a) − bits(b) + 1)), so a · 2^s / b lies in
    // (2^52, 2^54).
    let s = 53 - bits(a) + bits(b);
    let (mut q, mut exact) = if s >= 0 {
        let s = s.unsigned_abs();
        if s > a.leading_zeros() {
            return None;
        }
        let n = a << s;
        (n / b, n.is_multiple_of(b))
    } else {
        let k = s.unsigned_abs();
        let high = a >> k;
        (high / b, a & ((1 << k) - 1) == 0 && high.is_multiple_of(b))
    };
    // The value is in [q · 2^e, (q + 1) · 2^e).
    let mut e = -s - t as i32;
    if q >> 53 != 0 {
        exact &= q & 1 == 0;
        q >>= 1;
        e += 1;
    }
    if !(-112..=7).contains(&e) {
        return None;
    }
    // q < 2^53 and q + 1 ≤ 2^53 are doubles; times 2^e, a normal double, each stays exact.
    let scale = f64::from_bits(((e + 1023) as u64) << 52);
    let lo = q as f64 * scale;
    let hi = if exact { lo } else { (q + 1) as f64 * scale };
    Some(if num < 0 { (-hi, -lo) } else { (lo, hi) })
}

/// [`Rational::new`]`(num, den)` enclosed by [`Rational::enclose`], without reducing it where the
/// doubles either side are found in integers. Refused as [`Rational::new`] refuses.
pub(crate) fn enclose_quotient(num: i128, den: i128) -> Result<(f64, f64), Error> {
    match adjacent(num, den) {
        Some(ends) => Ok(ends),
        None => Ok(Rational::new(num, den)?.enclose()),
    }
}

/// `floor(a · 2^s / b)` for `a ≥ 0`, `b > 0`, by long division a bit at a time, so that nothing
/// is formed larger than `b` but the quotient; `None` when the quotient leaves `u128`.
fn shifted_quotient(a: u128, b: u128, s: u32) -> Option<u128> {
    let mut q = a / b;
    let mut rem = a % b;
    for _ in 0..s {
        // 2·rem ≥ b, asked without forming 2·rem, which may not fit.
        let bit = rem >= b - rem;
        q = q.checked_mul(2)?.checked_add(u128::from(bit))?;
        rem = if bit { rem - (b - rem) } else { rem * 2 };
    }
    Some(q)
}

/// The integer square root: the largest `r` with `r² ≤ n`.
fn isqrt(n: u128) -> u128 {
    let mut r: u128 = 0;
    let mut bit: u128 = 1 << 126;
    let mut n = n;
    while bit > n {
        bit >>= 2;
    }
    while bit != 0 {
        if n >= r + bit {
            n -= r + bit;
            r = (r >> 1) + bit;
        } else {
            r >>= 1;
        }
        bit >>= 2;
    }
    r
}

/// The binary logarithm of a positive rational, in fixed point with `frac_bits` binary places,
/// by integers alone (NUM-LOG2-FIXED): `r` with `r ≤ ⌊log₂(x)·2^f⌋ ≤ r + 1`, the same on every
/// platform.
///
/// The whole part `n` comes from bit lengths. Then `y = x / 2^n`, in `[1, 2)`, is held as a
/// 62-bit fixed-point integer, and each of `f` squarings gives one binary place: the place is 1
/// when `y² ≥ 2`, and `y²` is then halved. Each squaring is truncated, which only lowers `y`, so
/// the result is never above the floor; the truncations together lower `log₂(x)·2^f` by less
/// than `2^(f − 59)`, so it is the floor itself unless the floor is that close, and then one
/// below. At a power of two nothing is truncated and the result is exact.
///
/// Refused with [`Error::OutsideDomain`] when `x ≤ 0`, or `frac_bits` passes
/// [`LOG2_FRAC_BITS`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{log2_fixed, Rational};
///
/// // log₂ 8 = 3, so with 4 binary places it is 3 · 16.
/// assert_eq!(log2_fixed(&Rational::integer(8), 4)?, 48);
/// // log₂ 3 = 1.58496…, and 1.58496… · 256 = 405.75…: the answer is 405, or one below.
/// let r = log2_fixed(&Rational::integer(3), 8)?;
/// assert!(r == 404 || r == 405);
/// assert!(log2_fixed(&Rational::integer(0), 8).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn log2_fixed(x: &Rational, frac_bits: u32) -> Result<i128, Error> {
    let out = |reason: String| Error::OutsideDomain {
        operation: "the fixed-point binary logarithm",
        reason,
    };
    if x.num <= 0 {
        return Err(out(format!("{x} is not positive")));
    }
    if frac_bits > LOG2_FRAC_BITS {
        return Err(out(format!(
            "{frac_bits} binary places; at most {LOG2_FRAC_BITS}"
        )));
    }
    let (num, den) = (x.num.unsigned_abs(), x.den.unsigned_abs());
    // n = ⌊log₂(num/den)⌋: the difference of bit lengths, or one less.
    let bits = |v: u128| i32::try_from(128 - v.leading_zeros()).unwrap_or(128);
    let mut n = bits(num) - bits(den);
    let at_least = if n >= 0 {
        num >= den << n.unsigned_abs()
    } else {
        num << n.unsigned_abs() >= den
    };
    if !at_least {
        n -= 1;
    }
    const P: i32 = 62;
    // y = ⌊x · 2^(P − n)⌋, in [2^P, 2^(P+1)): a shift, and one division unless x is whole,
    // where num · 2^(P − n) fits in u128; by long division where it does not.
    let mut y: u128 = if n <= P {
        let s = (P - n).unsigned_abs();
        if s > num.leading_zeros() {
            shifted_quotient(num, den, s)
                .ok_or_else(|| out("the scaled value does not fit".into()))?
        } else if den == 1 {
            num << s
        } else {
            (num << s) / den
        }
    } else {
        (num / den) >> (n - P).unsigned_abs()
    };
    let two: u128 = 2 << P;
    let mut r = i128::from(n) << frac_bits;
    for i in (0..frac_bits).rev() {
        // y < 2^(P+1) = 2^63, so it is a u64 and its square one widening product.
        let w = y as u64;
        y = (u128::from(w) * u128::from(w)) >> P;
        if y >= two {
            y >>= 1;
            r += 1 << i;
        }
    }
    Ok(r)
}

/// The cosine of two vectors in fixed point with `frac_bits` binary places, from their dot
/// product and squared norms, by integers alone (NUM-COS-FIXED): exactly
/// `sign(dot) · ⌊|dot| · 2^f / √(norm2_a · norm2_b)⌋`.
///
/// It is the integer square root of `⌊dot² · 2^(2f) / (norm2_a · norm2_b)⌋`, which has the
/// same floor, so a second party checks it with two products: `c² · na · nb ≤ dot² · 2^(2f) <
/// (|c| + 1)² · na · nb`. The result lies in `[−2^f, 2^f]`.
///
/// Refused with [`Error::OutsideDomain`] when a squared norm is not positive (a zero vector has
/// no direction), when `dot² > norm2_a · norm2_b`, which no two vectors give, or when
/// `frac_bits` passes [`COS_FRAC_BITS`]; with [`Error::Overflow`] when `dot²` or
/// `norm2_a · norm2_b` leaves `u128`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::cos_fixed;
///
/// // (1, 0) and (1, 1): the cosine is 1/√2, and ⌊256/√2⌋ = 181.
/// assert_eq!(cos_fixed(1, 1, 2, 8)?, 181);
/// // (1, 0) and (0, 1) are orthogonal; (1, 0) and (−1, 0) are opposite.
/// assert_eq!(cos_fixed(0, 1, 1, 8)?, 0);
/// assert_eq!(cos_fixed(-1, 1, 1, 8)?, -256);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn cos_fixed(dot: i128, norm2_a: i128, norm2_b: i128, frac_bits: u32) -> Result<i128, Error> {
    let out = |reason: String| Error::OutsideDomain {
        operation: "the fixed-point cosine",
        reason,
    };
    if norm2_a <= 0 || norm2_b <= 0 {
        return Err(out(format!(
            "the squared norms are {norm2_a} and {norm2_b}; each is positive"
        )));
    }
    if frac_bits > COS_FRAC_BITS {
        return Err(out(format!(
            "{frac_bits} binary places; at most {COS_FRAC_BITS}"
        )));
    }
    let too_big = || overflow("the fixed-point cosine");
    let d = dot.unsigned_abs();
    let dd = d.checked_mul(d).ok_or_else(too_big)?;
    let nn = norm2_a
        .unsigned_abs()
        .checked_mul(norm2_b.unsigned_abs())
        .ok_or_else(too_big)?;
    if dd > nn {
        return Err(out(format!(
            "dot² = {dd} passes norm2_a · norm2_b = {nn}, which no two vectors give"
        )));
    }
    // dd ≤ nn, so the quotient is at most 2^(2f) ≤ 2^124.
    let q = shifted_quotient(dd, nn, 2 * frac_bits).ok_or_else(too_big)?;
    let c = i128::try_from(isqrt(q)).map_err(|_| too_big())?;
    Ok(if dot < 0 { -c } else { c })
}

/// The most digits a shown number may have, before and after the point together, leading zeros
/// counted. Within it every value, end and scale of a [`Shown`] fits in an `i128`.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{Shown, MAX_SHOWN_DIGITS};
///
/// assert_eq!(MAX_SHOWN_DIGITS, 36);
/// assert!(Shown::read(&"9".repeat(36)).is_ok());
/// assert!(Shown::read(&"9".repeat(37)).is_err());
/// ```
pub const MAX_SHOWN_DIGITS: u32 = 36;

const OP_SHOWN: &str = "a shown number";

/// Where a fraction lies against every value a shown number may stand for: all of them below
/// it, all of them at or above it, or some on each side, so that the text cannot tell.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::Side;
///
/// assert_eq!(Side::read("at-or-above")?, Side::AtOrAbove);
/// assert_eq!(Side::CannotTell.as_str(), "cannot-tell");
/// assert_eq!(Side::ALL.map(Side::as_str), ["below", "at-or-above", "cannot-tell"]);
/// assert!(Side::read("above").is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Side {
    /// Every value that rounds to the text is below the fraction.
    Below,
    /// Every value that rounds to the text is at or above the fraction.
    AtOrAbove,
    /// Some values that round to the text lie on each side of the fraction.
    CannotTell,
}

impl Side {
    /// The three sides, in this order.
    pub const ALL: [Side; 3] = [Side::Below, Side::AtOrAbove, Side::CannotTell];

    /// The side's word: `below`, `at-or-above` or `cannot-tell`.
    pub const fn as_str(self) -> &'static str {
        match self {
            Side::Below => "below",
            Side::AtOrAbove => "at-or-above",
            Side::CannotTell => "cannot-tell",
        }
    }

    /// The side a word names.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] for any other word.
    pub fn read(word: &str) -> Result<Self, Error> {
        Side::ALL
            .into_iter()
            .find(|s| s.as_str() == word)
            .ok_or_else(|| Error::OutsideDomain {
                operation: OP_SHOWN,
                reason: format!("{word:?} is not below, at-or-above or cannot-tell"),
            })
    }
}

/// A decimal as it was shown, with its two ends: the value its digits name, how many digits
/// stand after the point, and the closed interval of every value that rounds to it, half a
/// unit of the last digit either side. The interval is closed because a rule for ties decides
/// each end, so it holds every value that any rounding to nearest shows as this text.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{Rational, Shown, Side};
///
/// let shown = Shown::read("0.50")?;
/// assert_eq!((shown.value(), shown.digits()), (&Rational::new(1, 2)?, 2));
/// assert_eq!((shown.lo(), shown.hi()), (&Rational::new(99, 200)?, &Rational::new(101, 200)?));
/// assert_eq!(shown.against(&Rational::new(51, 100)?), Side::Below);
/// assert_eq!(shown.against(&Rational::new(1, 2)?), Side::CannotTell);
/// assert_eq!(shown.decimal(), "0.50");
/// assert_eq!(shown.text(), "num-shown\nvalue 1/2\ndigits 2\nlo 99/200\nhi 101/200\n");
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Shown {
    value: Rational,
    digits: u32,
    lo: Rational,
    hi: Rational,
}

impl Shown {
    /// The decimal text `-?[0-9]+(\.[0-9]+)?`, in ASCII digits, read as shown: leading zeros
    /// and `-0` are read, and every digit counts towards [`MAX_SHOWN_DIGITS`].
    ///
    /// # Errors
    ///
    /// [`Error::GrammarError`] for a text outside the grammar, then [`Error::OutsideDomain`] for
    /// more than [`MAX_SHOWN_DIGITS`] digits.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::{Rational, Shown};
    ///
    /// let shown = Shown::read("-1.25")?;
    /// assert_eq!(shown.lo(), &Rational::new(-251, 200)?);
    /// assert_eq!(Shown::read("007.10")?.decimal(), "7.10");
    /// assert_eq!(Shown::read("1e3").unwrap_err().name(), "GrammarError");
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn read(decimal: &str) -> Result<Self, Error> {
        let body = decimal.strip_prefix('-').unwrap_or(decimal);
        let (whole, places) = body.split_once('.').unwrap_or((body, ""));
        let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
        if !digits(whole) || (body.contains('.') && !digits(places)) {
            return Err(Error::GrammarError {
                errors: vec![(
                    1,
                    format!("{decimal:?} is not a decimal of the form -?[0-9]+(.[0-9]+)?"),
                )],
            });
        }
        let count = whole.len() + places.len();
        if count > MAX_SHOWN_DIGITS as usize {
            return Err(Error::OutsideDomain {
                operation: OP_SHOWN,
                reason: format!("{count} digits; a shown number has at most {MAX_SHOWN_DIGITS}"),
            });
        }
        // At most 36 digits, at least one before the point: the value and its scale fit.
        let value: Rational = decimal.parse()?;
        Self::around(value, places.len() as u32)
    }

    /// A value already rounded to `digits` places after the point, at most 35.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`] when `digits` is above 35, when `value` is not a whole number
    /// of units of the last place, or when that number has more than [`MAX_SHOWN_DIGITS`]
    /// digits.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::{Rational, Shown};
    ///
    /// let quarter = Shown::new(Rational::new(1, 4)?, 2)?;
    /// assert_eq!((quarter.lo(), quarter.hi()), (&Rational::new(49, 200)?, &Rational::new(51, 200)?));
    /// assert_eq!(quarter.decimal(), "0.25");
    /// assert!(Shown::new(Rational::new(1, 3)?, 2).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(value: Rational, digits: u32) -> Result<Self, Error> {
        let refuse = |reason: String| Error::OutsideDomain {
            operation: OP_SHOWN,
            reason,
        };
        let most = MAX_SHOWN_DIGITS - 1;
        if digits > most {
            return Err(refuse(format!(
                "{digits} places; a shown number has at most {most}"
            )));
        }
        // The value has a decimal at these places exactly when its denominator divides 10^digits,
        // asked before any product is formed; then the product is the whole number m.
        let scale = 10i128.pow(digits);
        if scale % value.denominator() != 0 {
            return Err(refuse(format!(
                "{value} has no decimal of {}",
                amount(digits, "place")
            )));
        }
        let units = value
            .checked_mul(&Rational::integer(scale))
            .map_err(|_| refuse(format!("{value} has more than {MAX_SHOWN_DIGITS} digits")))?;
        if units.numerator().unsigned_abs() >= 10u128.pow(MAX_SHOWN_DIGITS) {
            return Err(refuse(format!(
                "{value} has more than {MAX_SHOWN_DIGITS} digits"
            )));
        }
        Self::around(value, digits)
    }

    /// The shown number of `value` at `digits` places, its ends half a unit either side.
    fn around(value: Rational, digits: u32) -> Result<Self, Error> {
        let half = Rational::new(1, 2 * 10i128.pow(digits))?;
        Ok(Self {
            value,
            digits,
            lo: value.checked_sub(&half)?,
            hi: value.checked_add(&half)?,
        })
    }

    /// The value the digits name.
    pub fn value(&self) -> &Rational {
        &self.value
    }

    /// How many digits stand after the point.
    pub fn digits(&self) -> u32 {
        self.digits
    }

    /// The lower end, `value − 1/(2 · 10^digits)`.
    pub fn lo(&self) -> &Rational {
        &self.lo
    }

    /// The upper end, `value + 1/(2 · 10^digits)`.
    pub fn hi(&self) -> &Rational {
        &self.hi
    }

    /// The one decimal text of this value with this many places: a `-` exactly when the value
    /// is below 0, one digit at least before the point and no other leading zero, and no point
    /// when `digits` is 0. [`Shown::read`] reads it back as this value.
    pub fn decimal(&self) -> String {
        let (n, d) = (
            self.value.numerator(),
            self.value.denominator().unsigned_abs(),
        );
        let (whole, mut rest) = (n.unsigned_abs() / d, n.unsigned_abs() % d);
        let mut out = String::with_capacity(MAX_SHOWN_DIGITS as usize + 2);
        if n < 0 {
            out.push('-');
        }
        out.push_str(&whole.to_string());
        if self.digits > 0 {
            out.push('.');
        }
        // The denominator divides 10^digits, so the long division ends after the last place,
        // and no remainder reaches 10^36.
        for _ in 0..self.digits {
            rest *= 10;
            out.push(char::from(b'0' + (rest / d) as u8));
            rest %= d;
        }
        out
    }

    /// Where `q` lies against every value that rounds to this text: [`Side::Below`] when the
    /// upper end is below `q`, [`Side::AtOrAbove`] when the lower end is at or above it, and
    /// otherwise [`Side::CannotTell`]. Never refused.
    pub fn against(&self, q: &Rational) -> Side {
        if self.hi < *q {
            Side::Below
        } else if self.lo >= *q {
            Side::AtOrAbove
        } else {
            Side::CannotTell
        }
    }

    /// Its canonical text: the lines `num-shown`, `value`, `digits`, `lo` and `hi`, each value
    /// after one space and each line ended by a line feed.
    pub fn text(&self) -> String {
        format!(
            "num-shown\nvalue {}\ndigits {}\nlo {}\nhi {}\n",
            self.value, self.digits, self.lo, self.hi
        )
    }

    /// [`text`](Self::text) as UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 of [`bytes`](Self::bytes), in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// The reasons `lo`, `hi` and `side` are not the reading of `decimal` against `q`, empty when
/// they are. Written apart from [`Shown`]: it scans the text again and forms each end as a
/// whole number over `10^(k + 1)`, for `k` digits after the point.
///
/// # Errors
///
/// What [`Shown::read`] refuses: [`Error::GrammarError`] for a text outside the grammar, then
/// [`Error::OutsideDomain`] for more than [`MAX_SHOWN_DIGITS`] digits.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{verify_reading, Rational, Side};
///
/// let (lo, hi) = (Rational::new(9, 20)?, Rational::new(11, 20)?);
/// let q = Rational::new(1, 2)?;
/// assert!(verify_reading("0.5", &q, &lo, &hi, Side::CannotTell)?.is_empty());
/// assert!(!verify_reading("0.5", &q, &lo, &hi, Side::Below)?.is_empty());
/// assert!(!verify_reading("0.50", &q, &lo, &hi, Side::CannotTell)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_reading(
    decimal: &str,
    q: &Rational,
    lo: &Rational,
    hi: &Rational,
    side: Side,
) -> Result<Vec<String>, Error> {
    let negative = decimal.starts_with('-');
    let rest = &decimal.as_bytes()[usize::from(negative)..];
    let (whole, places) = match rest.iter().position(|&b| b == b'.') {
        Some(p) => (&rest[..p], Some(&rest[p + 1..])),
        None => (rest, None),
    };
    let digits = |s: &[u8]| !s.is_empty() && s.iter().all(u8::is_ascii_digit);
    if !digits(whole) || places.is_some_and(|p| !digits(p)) {
        let errors = vec![(1, format!("{decimal:?} is not a shown decimal"))];
        return Err(Error::GrammarError { errors });
    }
    let places = places.unwrap_or_default();
    let count = whole.len() + places.len();
    if count > MAX_SHOWN_DIGITS as usize {
        let reason = format!("{count} digits; at most {MAX_SHOWN_DIGITS}");
        let operation = "a shown number";
        return Err(Error::OutsideDomain { operation, reason });
    }
    // |m| < 10^36, so 10 · |m| + 5 and 10^(k + 1) <= 10^36 fit in an i128.
    let k = places.len() as u32;
    let m = (whole.iter().chain(places)).fold(0i128, |m, &b| 10 * m + i128::from(b - b'0'));
    let m = if negative { -m } else { m };
    let low = Rational::new(10 * m - 5, 10i128.pow(k + 1))?;
    let high = Rational::new(10 * m + 5, 10i128.pow(k + 1))?;
    let mut reasons = Vec::new();
    for (name, given, want) in [("lower", lo, &low), ("upper", hi, &high)] {
        if given != want {
            let why = format!("the {name} end is {given}, and {decimal} gives {want}");
            reasons.push(why);
        }
    }
    let not = match side {
        Side::Below if high >= *q => "are not all below",
        Side::AtOrAbove if low < *q => "are not all at or above",
        Side::CannotTell if *q <= low || high < *q => "lie all below or all at or above",
        _ => return Ok(reasons),
    };
    reasons.push(format!("the values from {low} to {high} {not} {q}"));
    Ok(reasons)
}

/// The largest `|x|` an exponential in fixed point takes: `exp(4096)` has 5,910 bits before the
/// point. Within it, and within [`MAX_EXP_PLACES`], no whole number of the work or of a checker
/// passes [`MAX_LIMBS`] limbs.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{exp_fixed, Rational, MAX_EXP_ARGUMENT};
///
/// assert_eq!(MAX_EXP_ARGUMENT, 4_096);
/// assert_eq!(exp_fixed(&Rational::integer(-4_096), 64)?.hi().to_string(), "1");
/// assert!(exp_fixed(&Rational::integer(4_097), 0).is_err());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub const MAX_EXP_ARGUMENT: i128 = 4_096;

/// The most binary places of one enclosure of an exponential.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{exp_fixed, Rational, MAX_EXP_PLACES};
///
/// assert_eq!(MAX_EXP_PLACES, 65_536);
/// assert!(exp_fixed(&Rational::ONE, MAX_EXP_PLACES + 1).is_err());
/// ```
pub const MAX_EXP_PLACES: u32 = 65_536;

/// The most evaluations of one decision: at 64, 128, …, 65,536 places.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{exp_below, BudgetEnd, Rational, MAX_EXP_EVALUATIONS};
///
/// assert_eq!(MAX_EXP_EVALUATIONS, 11);
/// let (x, q) = (Rational::ONE, Rational::integer(3));
/// assert!(exp_below(&x, &q, MAX_EXP_EVALUATIONS + 1, BudgetEnd::Refuse).is_err());
/// ```
pub const MAX_EXP_EVALUATIONS: u32 = 11;

const OP_EXP: &str = "an exponential in fixed point";
const OP_BELOW: &str = "a decision on an exponential";

/// The most halvings and the largest guard a value built by hand may state: they bound a
/// checker's work.
const MAX_HALVINGS: u32 = 16;

/// What [`exp_below`] says of `exp(x) < q` (NUM-EXP-FIXED).
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{exp_below, BudgetEnd, ExpVerdict, Rational};
///
/// let d = exp_below(&Rational::ONE, &Rational::integer(3), 11, BudgetEnd::Refuse)?;
/// assert_eq!((d.verdict(), d.verdict().name()), (ExpVerdict::Below, "below"));
/// assert_eq!(ExpVerdict::AtLeast.name(), "at_least");
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum ExpVerdict {
    /// `exp(x) < q`, proved.
    Below,
    /// `exp(x) >= q`, proved.
    AtLeast,
    /// The enclosure holds `q`, so neither is proved.
    Undecided,
}

impl ExpVerdict {
    /// Its name in lower case: `below`, `at_least` or `undecided`.
    pub const fn name(&self) -> &'static str {
        match self {
            Self::Below => "below",
            Self::AtLeast => "at_least",
            Self::Undecided => "undecided",
        }
    }
}

/// What [`exp_below`] does where no evaluation of its budget decides: refuse, the default, or
/// answer [`ExpVerdict::Undecided`] with the last enclosure, which is still true.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{exp_below, BudgetEnd, ExpVerdict, Rational};
///
/// let (x, q) = (Rational::ONE, Rational::integer(3));
/// assert_eq!(BudgetEnd::default(), BudgetEnd::Refuse);
/// assert!(exp_below(&x, &q, 0, BudgetEnd::Refuse).is_err());
/// let d = exp_below(&x, &q, 0, BudgetEnd::Undecided)?;
/// assert_eq!((d.verdict(), d.evaluations()), (ExpVerdict::Undecided, 0));
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum BudgetEnd {
    /// Past the budget, [`Error::BudgetSpent`].
    #[default]
    Refuse,
    /// Past the budget, [`ExpVerdict::Undecided`] with the last enclosure.
    Undecided,
}

impl crate::Choice for BudgetEnd {
    const OPERATION: &'static str = "the end of a budget";
    const ALL: &'static [Self] = &[Self::Refuse, Self::Undecided];
    const WORDS: &'static [&'static str] = &["refuse", "undecided"];
}

/// Two whole numbers that hold `exp(x)` at `places` binary places, `lo / 2^places <= exp(x) <=
/// hi / 2^places`, and how they were shown: the argument halved `halvings` times, the work done
/// at `places + guard` places, and `terms` terms of the series summed before the remainder
/// (NUM-EXP-FIXED). The ends are held at the budget of
/// [`MAX_LIMBS`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{exp_fixed, Rational};
///
/// let e = exp_fixed(&Rational::ONE, 8)?;
/// // 2^8 e = 695.86…
/// assert_eq!((e.lo().to_string(), e.hi().to_string()), ("695".into(), "696".into()));
/// assert_eq!((e.halvings(), e.guard(), e.terms()), (1, 36, 13));
/// assert_eq!(
///     e.text(),
///     "num-exp-fixed\nx 1\nplaces 8\nlo 695\nhi 696\nhalvings 1\nguard 36\nterms 13\n"
/// );
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExpFixed {
    x: Rational,
    places: u32,
    lo: WideInteger,
    hi: WideInteger,
    halvings: u32,
    guard: u32,
    terms: u32,
}

/// Whether `|x| <= MAX_EXP_ARGUMENT`, decided on fractions: `|i128::MIN|` is not an `i128`.
fn exp_argument(x: &Rational, operation: &'static str) -> Result<(), Error> {
    let most = Rational::integer(MAX_EXP_ARGUMENT);
    let least = Rational::integer(-MAX_EXP_ARGUMENT);
    if *x > most || *x < least {
        return Err(Error::OutsideDomain {
            operation,
            reason: format!("|{x}| is above {MAX_EXP_ARGUMENT}"),
        });
    }
    Ok(())
}

impl ExpFixed {
    /// A claimed enclosure, as given; [`verify_exp_fixed`] says whether it is proved. `lo` and
    /// `hi` are held at the budget of [`MAX_LIMBS`].
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`], in this order: `places` above [`MAX_EXP_PLACES`]; `|x|` above
    /// [`MAX_EXP_ARGUMENT`]; `lo` below 0; `lo` above `hi`; `halvings` above 16 or `guard` above
    /// `MAX_EXP_PLACES / 2`; for `x = 0`, any of `halvings`, `guard`, `terms` not 0; otherwise
    /// `terms` 0 or above `places + guard + 2`.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::{ExpFixed, Rational};
    /// use fastwsp::ground::wide::WideInteger;
    ///
    /// let w = |n: i128| WideInteger::new(n, 4);
    /// let e = ExpFixed::new(Rational::ONE, 8, w(695)?, w(696)?, 1, 36, 13)?;
    /// assert_eq!(e.lo().budget(), 4096);
    /// assert!(ExpFixed::new(Rational::ONE, 8, w(697)?, w(696)?, 1, 36, 13).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        x: Rational,
        places: u32,
        lo: WideInteger,
        hi: WideInteger,
        halvings: u32,
        guard: u32,
        terms: u32,
    ) -> Result<Self, Error> {
        let refuse = |reason: String| Error::OutsideDomain {
            operation: OP_EXP,
            reason,
        };
        if places > MAX_EXP_PLACES {
            return Err(refuse(format!("{places} places; at most {MAX_EXP_PLACES}")));
        }
        exp_argument(&x, OP_EXP)?;
        if lo.signum() < 0 {
            return Err(refuse("the lower end is below 0".into()));
        }
        if lo > hi {
            return Err(refuse("the lower end is above the upper end".into()));
        }
        let most_guard = MAX_EXP_PLACES / 2;
        if halvings > MAX_HALVINGS || guard > most_guard {
            return Err(refuse(format!(
                "{halvings} halvings and a guard of {guard}; at most {MAX_HALVINGS} and {most_guard}"
            )));
        }
        let most_terms = places + guard + 2;
        if x == Rational::ZERO {
            if halvings != 0 || guard != 0 || terms != 0 {
                return Err(refuse(
                    "exp(0) is shown with no halvings, guard or terms".into(),
                ));
            }
        } else if terms == 0 || terms > most_terms {
            return Err(refuse(format!(
                "{}; between 1 and {most_terms}",
                amount(terms, "term")
            )));
        }
        Ok(Self {
            x,
            places,
            lo: lo.with_budget(MAX_LIMBS)?,
            hi: hi.with_budget(MAX_LIMBS)?,
            halvings,
            guard,
            terms,
        })
    }

    /// The argument.
    pub fn x(&self) -> &Rational {
        &self.x
    }

    /// The binary places of the ends.
    pub fn places(&self) -> u32 {
        self.places
    }

    /// The lower end, `lo / 2^places <= exp(x)`; never below 0.
    pub fn lo(&self) -> &WideInteger {
        &self.lo
    }

    /// The upper end, `exp(x) <= hi / 2^places`; never below `lo`.
    pub fn hi(&self) -> &WideInteger {
        &self.hi
    }

    /// `k`: the series is summed at `|x| / 2^k`.
    pub fn halvings(&self) -> u32 {
        self.halvings
    }

    /// `g`: the work is done at `places + g` binary places.
    pub fn guard(&self) -> u32 {
        self.guard
    }

    /// `d`: the terms summed before the remainder.
    pub fn terms(&self) -> u32 {
        self.terms
    }

    /// The lines after the first two, which a decision's text repeats.
    fn lines(&self) -> String {
        format!(
            "places {}\nlo {}\nhi {}\nhalvings {}\nguard {}\nterms {}\n",
            self.places, self.lo, self.hi, self.halvings, self.guard, self.terms
        )
    }

    /// Its canonical text: the lines `num-exp-fixed`, `x`, `places`, `lo`, `hi`, `halvings`,
    /// `guard` and `terms`, each value after one space and each line ended by a line feed.
    pub fn text(&self) -> String {
        format!("num-exp-fixed\nx {}\n{}", self.x, self.lines())
    }

    /// [`text`](Self::text) as UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 of [`bytes`](Self::bytes), in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// A whole number at the budget of `MAX_LIMBS`.
fn wide(n: i128) -> Result<WideInteger, Error> {
    WideInteger::new(n, MAX_LIMBS)
}

/// `2^n`, by squaring.
fn power_of_two(n: u32) -> Result<WideInteger, Error> {
    let (mut out, mut base, mut n) = (wide(1)?, wide(2)?, n);
    while n > 0 {
        if n & 1 == 1 {
            out = out.checked_mul(&base)?;
        }
        n >>= 1;
        if n > 0 {
            base = base.checked_mul(&base)?;
        }
    }
    Ok(out)
}

/// `floor(n / d)` or `ceil(n / d)` for `d > 0`, by the Euclidean division.
fn quotient(n: &WideInteger, d: &WideInteger, up: bool) -> Result<WideInteger, Error> {
    let division = n.div_rem(d)?;
    if up && division.remainder.signum() != 0 {
        return division.quotient.checked_add(&wide(1)?);
    }
    Ok(division.quotient)
}

/// `|numerator|` and the denominator of `x` as whole numbers.
fn parts(x: &Rational) -> Result<(WideInteger, WideInteger), Error> {
    let a = wide(x.numerator())?;
    let a = if a.signum() < 0 { a.negated() } else { a };
    Ok((a, wide(x.denominator())?))
}

/// Two whole numbers that hold `2^places · exp(x)`, by halving the argument, summing its Taylor
/// series forward with a bound on the remainder and squaring back, every step rounded outward
/// (Brent and Zimmermann 2010, §4.3 and §4.4, equations (4.18) and (4.21)); `exp(x) =
/// 1/exp(−x)` below zero (§4.3.2).
///
/// With `x = a/b`, `A = |a|` and `p = places`: `k`, the halvings, is the least with `2A <= b ·
/// 2^k`, so that `y = A/B`, `B = b · 2^k`, lies in `(0, 1/2]`; the guard is `g = ceil(1443 A /
/// (1000 b)) + 2k + 32` and the work is done at `w = p + g` places. From `l_0 = h_0 = 2^w`, `l_j =
/// floor(l_(j−1) · A / (B · j))` and `h_j = ceil(h_(j−1) · A / (B · j))`; `d`, the terms, is the
/// least `j >= 1` with `h_j <= 1`, and the sums are `L = l_0 + … + l_(d−1)` and `H = h_0 + … +
/// h_(d−1) + 2`, the remainder bounded by a geometric tail of two units. Then `k` squarings,
/// `L ← floor(L² / 2^w)` and `H ← ceil(H² / 2^w)`; and for `x > 0` the ends are `floor(L / 2^g)`
/// and `ceil(H / 2^g)`, for `x < 0` `floor(2^(w+p) / H)` and `ceil(2^(w+p) / L)`. `x = 0` gives
/// `2^p` twice. The ends are at most 2 apart, and at least 1 apart for `x != 0`, since exp of a
/// fraction other than 0 is not a fraction. The bytes are the same on every platform.
///
/// # Errors
///
/// [`Error::OutsideDomain`]: `places` above [`MAX_EXP_PLACES`], then `|x|` above
/// [`MAX_EXP_ARGUMENT`].
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{exp_fixed, verify_exp_fixed, Rational};
///
/// let e = exp_fixed(&Rational::integer(-10), 64)?;
/// // 2^64 exp(−10) = 837480885292947.4…
/// assert_eq!(e.lo().to_string(), "837480885292947");
/// assert_eq!(e.hi().to_string(), "837480885292948");
/// assert!(verify_exp_fixed(&Rational::integer(-10), &e)?.is_empty());
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn exp_fixed(x: &Rational, places: u32) -> Result<ExpFixed, Error> {
    if places > MAX_EXP_PLACES {
        return Err(Error::OutsideDomain {
            operation: OP_EXP,
            reason: format!("{places} places; at most {MAX_EXP_PLACES}"),
        });
    }
    exp_argument(x, OP_EXP)?;
    let fixed = |lo: WideInteger, hi: WideInteger, halvings, guard, terms| ExpFixed {
        x: *x,
        places,
        lo,
        hi,
        halvings,
        guard,
        terms,
    };
    if *x == Rational::ZERO {
        let one = power_of_two(places)?;
        return Ok(fixed(one.clone(), one, 0, 0, 0));
    }
    let (a, b) = parts(x)?;
    let two = wide(2)?;
    let twice = a.checked_add(&a)?;
    let (mut k, mut step) = (0u32, b.clone());
    while twice > step {
        step = step.checked_mul(&two)?;
        k += 1;
    }
    let log = quotient(
        &a.checked_mul(&wide(1443)?)?,
        &b.checked_mul(&wide(1000)?)?,
        true,
    )?;
    // |x| <= 4096, so the logarithm's bound is at most 5,911.
    let guard = log.to_i128()? as u32 + 2 * k + 32;
    let w = places + guard;
    let unit = power_of_two(w)?;
    let one = wide(1)?;
    let (mut l, mut h) = (unit.clone(), unit.clone());
    let (mut low, mut high) = (unit.clone(), unit.clone());
    let mut j = 1u32;
    let terms = loop {
        let divisor = step.checked_mul(&wide(j.into())?)?;
        l = quotient(&l.checked_mul(&a)?, &divisor, false)?;
        h = quotient(&h.checked_mul(&a)?, &divisor, true)?;
        if h <= one {
            break j;
        }
        low = low.checked_add(&l)?;
        high = high.checked_add(&h)?;
        j += 1;
    };
    high = high.checked_add(&two)?;
    for _ in 0..k {
        low = quotient(&low.checked_mul(&low)?, &unit, false)?;
        high = quotient(&high.checked_mul(&high)?, &unit, true)?;
    }
    let (lo, hi) = if x.numerator() > 0 {
        let shift = power_of_two(guard)?;
        (
            quotient(&low, &shift, false)?,
            quotient(&high, &shift, true)?,
        )
    } else {
        let top = power_of_two(w + places)?;
        (quotient(&top, &high, false)?, quotient(&top, &low, true)?)
    };
    Ok(fixed(lo, hi, k, guard, terms))
}

/// `2^n` for a checker, by squaring: its own, apart from the method's.
fn proof_power(n: u32) -> Result<WideInteger, Error> {
    let mut out = WideInteger::new(1, MAX_LIMBS)?;
    let mut base = WideInteger::new(2, MAX_LIMBS)?;
    for bit in 0..u32::BITS - n.leading_zeros() {
        if (n >> bit) & 1 == 1 {
            out = out.checked_mul(&base)?;
        }
        if bit + 1 < u32::BITS - n.leading_zeros() {
            base = base.checked_mul(&base)?;
        }
    }
    Ok(out)
}

/// `floor(n / d)` and `ceil(n / d)` for `d > 0`, for a checker.
fn proof_bounds(n: &WideInteger, d: &WideInteger) -> Result<(WideInteger, WideInteger), Error> {
    let division = n.div_rem(d)?;
    let up = match division.remainder.signum() {
        0 => division.quotient.clone(),
        _ => division
            .quotient
            .checked_add(&WideInteger::new(1, MAX_LIMBS)?)?,
    };
    Ok((division.quotient, up))
}

/// The reasons `enclosure` is not a proved enclosure of `exp(x)`, empty when it is. Written
/// apart from [`exp_fixed`], with code of its own: it evaluates again from the value's
/// `halvings`, `guard` and `terms`, each a witness and not a claim, the remainder after the
/// last term bounded by `ceil(4 h_d / 3)` units, which holds for any `d` once the argument is
/// at most one half; and it confirms the claimed ends where they lie outside its own. A value
/// with other parameters whose ends it still proves is accepted, and its ends are true. It
/// does no arithmetic on a claimed end, and refuses no value [`ExpFixed::new`] accepts.
///
/// # Errors
///
/// None within the constructor's bounds: [`Error::BudgetSpent`] from `ground::wide` is never
/// reached.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{exp_fixed, verify_exp_fixed, ExpFixed, Rational};
/// use fastwsp::ground::wide::WideInteger;
///
/// let x = Rational::new(1, 2)?;
/// let e = exp_fixed(&x, 16)?;
/// assert!(verify_exp_fixed(&x, &e)?.is_empty());
/// let up = e.lo().checked_add(&WideInteger::new(1, 4)?)?;
/// let forged = ExpFixed::new(x, 16, up, e.hi().clone(), 0, 33, 14)?;
/// assert_eq!(verify_exp_fixed(&x, &forged)?.len(), 1);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_exp_fixed(x: &Rational, enclosure: &ExpFixed) -> Result<Vec<String>, Error> {
    let e = enclosure;
    if e.x != *x {
        return Ok(vec![format!(
            "the enclosure is of exp({}), not exp({x})",
            e.x
        )]);
    }
    let p = e.places;
    if x.numerator() == 0 {
        let exact = proof_power(p)?;
        if e.lo <= exact && exact <= e.hi {
            return Ok(Vec::new());
        }
        return Ok(vec![format!(
            "the ends do not hold exp(0) = 1 at {p} places"
        )]);
    }
    let magnitude = WideInteger::new(x.numerator(), MAX_LIMBS)?;
    let a = if x.numerator() < 0 {
        magnitude.negated()
    } else {
        magnitude
    };
    let b = WideInteger::new(x.denominator(), MAX_LIMBS)?;
    let (k, w) = (e.halvings, p + e.guard);
    let big_b = b.checked_mul(&proof_power(k)?)?;
    if a.checked_add(&a)? > big_b {
        return Ok(vec![format!("{x} halved {k} times is above one half")]);
    }
    let unit = proof_power(w)?;
    let (mut l, mut h) = (unit.clone(), unit.clone());
    let mut low = WideInteger::new(0, MAX_LIMBS)?;
    let mut high = low.clone();
    for j in 1..=e.terms {
        low = low.checked_add(&l)?;
        high = high.checked_add(&h)?;
        let divisor = big_b.checked_mul(&WideInteger::new(j.into(), MAX_LIMBS)?)?;
        l = proof_bounds(&l.checked_mul(&a)?, &divisor)?.0;
        h = proof_bounds(&h.checked_mul(&a)?, &divisor)?.1;
    }
    // The terms from d on are at most h_d / (1 − y/(d + 1)) <= (4/3) h_d units.
    let four = WideInteger::new(4, MAX_LIMBS)?;
    let tail = proof_bounds(&h.checked_mul(&four)?, &WideInteger::new(3, MAX_LIMBS)?)?.1;
    high = high.checked_add(&tail)?;
    for _ in 0..k {
        low = proof_bounds(&low.checked_mul(&low)?, &unit)?.0;
        high = proof_bounds(&high.checked_mul(&high)?, &unit)?.1;
    }
    let (lo, hi) = if x.numerator() > 0 {
        let shift = proof_power(e.guard)?;
        (
            proof_bounds(&low, &shift)?.0,
            proof_bounds(&high, &shift)?.1,
        )
    } else {
        let top = proof_power(w + p)?;
        (proof_bounds(&top, &high)?.0, proof_bounds(&top, &low)?.1)
    };
    let mut reasons = Vec::new();
    if e.lo > lo {
        reasons.push(format!("the lower end is not proved at {p} places"));
    }
    if e.hi < hi {
        reasons.push(format!("the upper end is not proved at {p} places"));
    }
    Ok(reasons)
}

/// Whether `exp(x) < q`, and the enclosure that shows it (NUM-EXP-FIXED): the verdict, the
/// evaluations made, and the enclosure of the last, none where the answer is exact.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{exp_below, BudgetEnd, ExpVerdict, Rational};
///
/// let d = exp_below(&Rational::integer(0), &Rational::new(3, 2)?, 0, BudgetEnd::Refuse)?;
/// assert_eq!((d.verdict(), d.evaluations(), d.enclosure()), (ExpVerdict::Below, 0, None));
/// assert_eq!(d.text(), "num-exp-below\nx 0\nq 3/2\nverdict below\nevaluations 0\n");
/// # Ok::<(), fastwsp::Error>(())
/// ```
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ExpBelow {
    x: Rational,
    q: Rational,
    verdict: ExpVerdict,
    evaluations: u32,
    enclosure: Option<ExpFixed>,
}

impl ExpBelow {
    /// A claimed decision, as given; [`verify_exp_below`] says whether it is proved.
    ///
    /// # Errors
    ///
    /// [`Error::OutsideDomain`], in this order: `evaluations` above [`MAX_EXP_EVALUATIONS`];
    /// `|x|` above [`MAX_EXP_ARGUMENT`]; no enclosure with `evaluations >= 1`, or one with
    /// `evaluations` 0; an enclosure whose `x` is not `x` or whose places are not `64 ·
    /// 2^(evaluations − 1)`. The same for every verdict.
    ///
    /// # Example
    ///
    /// ```
    /// use fastwsp::ground::num::{exp_fixed, ExpBelow, ExpVerdict, Rational};
    ///
    /// let (x, q) = (Rational::ONE, Rational::integer(3));
    /// let e = exp_fixed(&x, 64)?;
    /// assert!(ExpBelow::new(x, q, ExpVerdict::Below, 1, Some(e.clone())).is_ok());
    /// assert!(ExpBelow::new(x, q, ExpVerdict::Below, 2, Some(e)).is_err());
    /// assert!(ExpBelow::new(x, q, ExpVerdict::Below, 1, None).is_err());
    /// # Ok::<(), fastwsp::Error>(())
    /// ```
    pub fn new(
        x: Rational,
        q: Rational,
        verdict: ExpVerdict,
        evaluations: u32,
        enclosure: Option<ExpFixed>,
    ) -> Result<Self, Error> {
        let refuse = |reason: String| Error::OutsideDomain {
            operation: OP_BELOW,
            reason,
        };
        if evaluations > MAX_EXP_EVALUATIONS {
            return Err(refuse(format!(
                "{}; at most {MAX_EXP_EVALUATIONS}",
                amount(evaluations, "evaluation")
            )));
        }
        exp_argument(&x, OP_BELOW)?;
        match (&enclosure, evaluations) {
            (None, 1..) => {
                return Err(refuse(format!(
                    "{} and no enclosure",
                    amount(evaluations, "evaluation")
                )));
            }
            (Some(_), 0) => return Err(refuse("an enclosure with no evaluation".into())),
            (Some(e), n) if e.x != x || e.places != 64 << (n - 1) => {
                return Err(refuse(format!(
                    "the enclosure is of exp({}) at {} places, and evaluation {n} is of exp({x}) at {}",
                    e.x,
                    e.places,
                    64u32 << (n - 1)
                )));
            }
            _ => {}
        }
        Ok(Self {
            x,
            q,
            verdict,
            evaluations,
            enclosure,
        })
    }

    /// The argument.
    pub fn x(&self) -> &Rational {
        &self.x
    }

    /// The bound.
    pub fn q(&self) -> &Rational {
        &self.q
    }

    /// What is shown of `exp(x) < q`.
    pub fn verdict(&self) -> ExpVerdict {
        self.verdict
    }

    /// The evaluations made: 0 where the answer is exact (or undecided at a budget of 0), and
    /// then there is no enclosure.
    pub fn evaluations(&self) -> u32 {
        self.evaluations
    }

    /// The enclosure of the last evaluation.
    pub fn enclosure(&self) -> Option<&ExpFixed> {
        self.enclosure.as_ref()
    }

    /// Its canonical text: the lines `num-exp-below`, `x`, `q`, `verdict` (its name) and
    /// `evaluations`, then, where there is an enclosure, the enclosure's lines after its first
    /// two.
    pub fn text(&self) -> String {
        let lines = self.enclosure.as_ref().map(ExpFixed::lines);
        format!(
            "num-exp-below\nx {}\nq {}\nverdict {}\nevaluations {}\n{}",
            self.x,
            self.q,
            self.verdict.name(),
            self.evaluations,
            lines.unwrap_or_default()
        )
    }

    /// [`text`](Self::text) as UTF-8.
    pub fn bytes(&self) -> Vec<u8> {
        self.text().into_bytes()
    }

    /// The SHA-256 of [`bytes`](Self::bytes), in lower-case hex.
    pub fn digest(&self) -> String {
        hex(&sha256(&self.bytes()))
    }
}

/// `ceil(num(q) · 2^places / den(q))`, the least whole number not below `q · 2^places`.
fn level(q: &Rational, places: u32) -> Result<WideInteger, Error> {
    let scaled = wide(q.numerator())?.checked_mul(&power_of_two(places)?)?;
    quotient(&scaled, &wide(q.denominator())?, true)
}

/// Whether `exp(x) < q`, decided by an enclosure that clears `q` (NUM-EXP-FIXED). `q <= 0` is
/// [`ExpVerdict::AtLeast`] and `x = 0` is decided by `1 < q`, exactly, with no evaluation.
/// Otherwise evaluation `i`, from 1 to `budget`, is [`exp_fixed`] at `p = 64 · 2^(i − 1)`
/// places, and the first whose enclosure clears `c = ceil(num(q) · 2^p / den(q))` decides:
/// [`ExpVerdict::Below`] where `hi < c`, [`ExpVerdict::AtLeast`] where `lo >= c`, each true by
/// the enclosure alone. The refinement is the one Brent and Zimmermann (2010, §3.1.8) name after
/// Ziv, with `q` the one boundary. It ends given places enough, since exp of a fraction other
/// than 0 is not a fraction; where none of the budget's evaluations decides, `end` chooses:
/// [`BudgetEnd::Refuse`] refuses and [`BudgetEnd::Undecided`] answers
/// [`ExpVerdict::Undecided`] with the last enclosure, or with none at a budget of 0. Where an
/// evaluation decides, both give the same answer.
///
/// # Errors
///
/// [`Error::OutsideDomain`]: `budget` above [`MAX_EXP_EVALUATIONS`], then `|x|` above
/// [`MAX_EXP_ARGUMENT`]; then, under [`BudgetEnd::Refuse`] only, [`Error::BudgetSpent`] where
/// no evaluation of the budget decides.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{exp_below, BudgetEnd, ExpVerdict, Rational};
///
/// // e = 2.71828182845…
/// let e = |q: Rational| exp_below(&Rational::ONE, &q, 11, BudgetEnd::Refuse);
/// assert_eq!(e(Rational::new(2_718_281_829, 1_000_000_000)?)?.verdict(), ExpVerdict::Below);
/// assert_eq!(e(Rational::new(2_718_281_828, 1_000_000_000)?)?.verdict(), ExpVerdict::AtLeast);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn exp_below(
    x: &Rational,
    q: &Rational,
    budget: u32,
    end: BudgetEnd,
) -> Result<ExpBelow, Error> {
    if budget > MAX_EXP_EVALUATIONS {
        return Err(Error::OutsideDomain {
            operation: OP_BELOW,
            reason: format!(
                "a budget of {}; at most {MAX_EXP_EVALUATIONS}",
                amount(budget, "evaluation")
            ),
        });
    }
    exp_argument(x, OP_BELOW)?;
    let answer = |verdict, evaluations, enclosure| ExpBelow {
        x: *x,
        q: *q,
        verdict,
        evaluations,
        enclosure,
    };
    if *q <= Rational::ZERO {
        return Ok(answer(ExpVerdict::AtLeast, 0, None));
    }
    if *x == Rational::ZERO {
        let verdict = if Rational::ONE < *q {
            ExpVerdict::Below
        } else {
            ExpVerdict::AtLeast
        };
        return Ok(answer(verdict, 0, None));
    }
    let mut last = None;
    for i in 1..=budget {
        let places = 64 << (i - 1);
        let e = exp_fixed(x, places)?;
        let c = level(q, places)?;
        if e.hi < c {
            return Ok(answer(ExpVerdict::Below, i, Some(e)));
        }
        if e.lo >= c {
            return Ok(answer(ExpVerdict::AtLeast, i, Some(e)));
        }
        last = Some(e);
    }
    match end {
        BudgetEnd::Refuse => Err(Error::BudgetSpent { budget }),
        BudgetEnd::Undecided => Ok(answer(ExpVerdict::Undecided, budget, last)),
    }
}

/// The reasons `decision` is not a proved answer to `exp(x) < q`, empty when it is. Written
/// apart from [`exp_below`]: with no evaluation it accepts [`ExpVerdict::AtLeast`] where `q <=
/// 0`, the answer of `1 < q` where `x = 0`, and [`ExpVerdict::Undecided`] exactly where neither
/// applies, since it claims nothing; with an enclosure it passes on every reason of
/// [`verify_exp_fixed`] and, with its own `c = ceil(num(q) · 2^places / den(q))`, holds
/// `Below` to `hi < c`, `AtLeast` to `lo >= c` and `Undecided` to `lo < c <= hi`. It does not
/// ask that no earlier evaluation would have decided, and refuses no value
/// [`ExpBelow::new`] accepts.
///
/// # Errors
///
/// None within the constructors' bounds.
///
/// # Example
///
/// ```
/// use fastwsp::ground::num::{exp_below, verify_exp_below, BudgetEnd, ExpBelow, ExpVerdict, Rational};
///
/// let (x, q) = (Rational::ONE, Rational::integer(3));
/// let d = exp_below(&x, &q, 11, BudgetEnd::Refuse)?;
/// assert!(verify_exp_below(&x, &q, &d)?.is_empty());
/// let turned = ExpBelow::new(x, q, ExpVerdict::AtLeast, 1, d.enclosure().cloned())?;
/// assert_eq!(verify_exp_below(&x, &q, &turned)?.len(), 1);
/// # Ok::<(), fastwsp::Error>(())
/// ```
pub fn verify_exp_below(
    x: &Rational,
    q: &Rational,
    decision: &ExpBelow,
) -> Result<Vec<String>, Error> {
    let d = decision;
    if d.x != *x || d.q != *q {
        let why = format!(
            "the decision is of exp({}) against {}, not of exp({x}) against {q}",
            d.x, d.q
        );
        return Ok(vec![why]);
    }
    let name = d.verdict.name();
    let Some(e) = &d.enclosure else {
        let zero = Rational::ZERO;
        let shown = match d.verdict {
            ExpVerdict::AtLeast => *q <= zero || (*x == zero && *q <= Rational::ONE),
            ExpVerdict::Below => *x == zero && Rational::ONE < *q,
            ExpVerdict::Undecided => *q > zero && *x != zero,
        };
        if shown {
            return Ok(Vec::new());
        }
        return Ok(vec![format!(
            "with no evaluation, {name} is not shown of exp({x}) against {q}"
        )]);
    };
    let mut reasons = verify_exp_fixed(x, e)?;
    let scaled =
        WideInteger::new(q.numerator(), MAX_LIMBS)?.checked_mul(&proof_power(e.places)?)?;
    let c = proof_bounds(&scaled, &WideInteger::new(q.denominator(), MAX_LIMBS)?)?.1;
    let shown = match d.verdict {
        ExpVerdict::Below => e.hi < c,
        ExpVerdict::AtLeast => e.lo >= c,
        ExpVerdict::Undecided => e.lo < c && c <= e.hi,
    };
    if !shown {
        reasons.push(format!(
            "the enclosure at {} places does not show {name} against {q}",
            e.places
        ));
    }
    Ok(reasons)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn euclid_gives_one_gcd_in_either_width() {
        for (a, b, g) in [
            (0u64, 0, 0),
            (0, 7, 7),
            (7, 0, 7),
            (12, 18, 6),
            (18, 12, 6),
            (17, 5, 1),
            (u64::MAX, u64::MAX, u64::MAX),
            (u64::MAX, u64::MAX - 1, 1),
            (1 << 63, 1 << 40, 1 << 40),
        ] {
            assert_eq!(euclid(a, b), g, "{a}, {b}");
            assert_eq!(euclid(u128::from(a), u128::from(b)), u128::from(g));
        }
        let top = 1u128 << 127;
        assert_eq!(euclid(top, 0), top);
        assert_eq!(euclid(top, 6), 2);
        assert_eq!(euclid(u128::MAX, top), 1);
        assert_eq!(gcd(i128::MIN, 0), top);
        assert_eq!(gcd(i128::MIN, i128::MIN), top);
        assert_eq!(gcd(i128::MIN, -1), 1);
        assert_eq!(gcd(-12, 18), 6);
    }

    #[test]
    fn the_content_is_the_gcd_of_the_magnitudes_and_two_to_the_127_for_i128_min_alone() {
        let min = i128::MIN;
        assert_eq!(content(std::iter::empty()), 0);
        assert_eq!(content([0, 0]), 0);
        assert_eq!(content([6, -9, 15]), 3);
        assert_eq!(content([-4]), 4);
        assert_eq!(content([min, 0]), 1 << 127);
        assert_eq!(content([min, min]), 1 << 127);
        assert_eq!(content([min, -1]), 1);
        assert_eq!(content([min, i128::MAX]), 1);
        assert_eq!(content([min, 1 << 100]), 1 << 100);
        assert_eq!(content([i128::MAX, i128::MAX]), i128::MAX as u128);
    }

    #[test]
    fn the_primitive_factor_makes_a_row_coprime_whole_numbers_or_is_none() {
        let q = |n, d| Rational::new(n, d).unwrap();
        let (zero, one, min) = (Rational::ZERO, Rational::ONE, i128::MIN);
        // 1/2 and -1/3, times 6, are 3 and -2; 2, 4 and -6, over 2, are 1, 2 and -3.
        assert_eq!(primitive_factor(&[q(1, 2), q(-1, 3)]), Some(q(6, 1)));
        assert_eq!(
            primitive_factor(&[q(2, 1), q(4, 1), q(-6, 1)]),
            Some(q(1, 2))
        );
        // A coprime whole row is its own primitive part, whatever zeros stand in it.
        assert_eq!(primitive_factor(&[q(3, 1), zero, q(-2, 1)]), Some(one));
        // A zero row has none, nor has the empty one.
        assert_eq!(primitive_factor(&[zero, zero]), None);
        assert_eq!(primitive_factor(&[]), None);
        // i128::MIN's magnitude, 2^127, is no i128: alone it has none; beside -1 or 2 it has one.
        assert_eq!(primitive_factor(&[q(min, 1)]), None);
        assert_eq!(primitive_factor(&[q(min, 1), zero]), None);
        assert_eq!(primitive_factor(&[q(min, 1), q(-1, 1)]), Some(one));
        assert_eq!(primitive_factor(&[q(min, 1), q(2, 1)]), Some(q(1, 2)));
        // The largest denominator alone, and two whose least common multiple is past 128 bits.
        assert_eq!(primitive_factor(&[q(1, i128::MAX)]), Some(q(i128::MAX, 1)));
        assert_eq!(
            primitive_factor(&[q(1, 1 << 100), q(1, 3i128.pow(40))]),
            None
        );
        // The factor makes every entry whole, and their content 1.
        let row = [q(-7, 12), q(35, 18), zero, q(14, 3)];
        let f = primitive_factor(&row).unwrap();
        let whole: Vec<Rational> = row.iter().map(|v| v.checked_mul(&f).unwrap()).collect();
        assert!(whole.iter().all(Rational::is_integer));
        assert_eq!(content(whole.iter().map(Rational::numerator)), 1);
        assert!(f > zero);
    }

    #[test]
    fn the_fixed_point_logarithm_is_the_floor_or_one_below_and_exact_at_powers_of_two() {
        for e in -126..=126i32 {
            let x = if e >= 0 {
                Rational::new(1i128 << e, 1).unwrap()
            } else {
                Rational::new(1, 1i128 << (-e)).unwrap()
            };
            for f in [0u32, 1, 16, 48] {
                assert_eq!(
                    log2_fixed(&x, f).unwrap(),
                    i128::from(e) << f,
                    "2^{e} at {f}"
                );
            }
        }
        assert_eq!(
            log2_fixed(&Rational::new(3, 2).unwrap(), 16).unwrap(),
            38336
        );
        assert_eq!(
            log2_fixed(&Rational::new(i128::MAX, 1).unwrap(), 0).unwrap(),
            126
        );
        assert_eq!(
            log2_fixed(&Rational::new(1, i128::MAX).unwrap(), 0).unwrap(),
            -127
        );
        // Against the float logarithm, which errs by far less than a unit at 16 places: never
        // above the true value, and at most one unit below.
        let mut s = crate::ground::seed::Seed(20261217).stream("check.log2");
        for _ in 0..20_000 {
            let num = i128::from(s.below(1 << 40).unwrap()) + 1;
            let den = i128::from(s.below(1 << 40).unwrap()) + 1;
            let x = Rational::new(num, den).unwrap();
            let r = log2_fixed(&x, 16).unwrap() as f64;
            let t = ((num as f64).log2() - (den as f64).log2()) * 65536.0;
            assert!(r <= t + 1e-6 && r > t - 1.0 - 1e-6, "{x}: {r} against {t}");
        }
        for (x, f) in [
            (Rational::ZERO, 16),
            (Rational::new(-2, 1).unwrap(), 16),
            (Rational::ONE, 49),
        ] {
            assert!(
                matches!(log2_fixed(&x, f), Err(Error::OutsideDomain { .. })),
                "{x} {f}"
            );
        }
    }

    /// [`log2_fixed`] as 0.8.12 computed it: the scaled value by long division a bit at a time,
    /// and each square a product of two `u128`.
    fn log2_by_long_division(x: &Rational, frac_bits: u32) -> i128 {
        let (num, den) = (x.num.unsigned_abs(), x.den.unsigned_abs());
        let bits = |v: u128| i32::try_from(128 - v.leading_zeros()).unwrap_or(128);
        let mut n = bits(num) - bits(den);
        let at_least = if n >= 0 {
            num >= den << n.unsigned_abs()
        } else {
            num << n.unsigned_abs() >= den
        };
        if !at_least {
            n -= 1;
        }
        const P: i32 = 62;
        let mut y: u128 = if n <= P {
            shifted_quotient(num, den, (P - n).unsigned_abs()).unwrap()
        } else {
            (num / den) >> (n - P).unsigned_abs()
        };
        let two: u128 = 2 << P;
        let mut r = i128::from(n) << frac_bits;
        for i in (0..frac_bits).rev() {
            y = (y * y) >> P;
            if y >= two {
                y >>= 1;
                r += 1 << i;
            }
        }
        r
    }

    /// The logarithm gives what the long division gave, at every place count: whole numbers up
    /// to 2^127 − 1, powers of two either side of 1, and rationals whose numerator shifted to 62
    /// places leaves `u128` and whose denominator is 1, odd, large or a power of two.
    #[test]
    fn the_logarithm_gives_what_the_long_division_gave() {
        let mut xs: Vec<Rational> = (1..=4096).map(Rational::integer).collect();
        for e in 0..127u32 {
            let p = 1i128 << e;
            xs.extend([p, p - 1, p + 1, p | (p >> 1)].map(|n| Rational::integer(n.max(1))));
            xs.push(Rational::new(1, p).unwrap());
            xs.push(Rational::new(3, p.max(4)).unwrap());
        }
        xs.extend(
            [
                (i128::MAX, 1),
                (1, i128::MAX),
                (i128::MAX, i128::MAX - 1),
                (i128::MAX - 1, i128::MAX),
                (i128::MAX, 3),
                (3, i128::MAX),
                (1 << 100, (1 << 99) + 1),
                ((1 << 64) + 1, 1 << 63),
                (u64::MAX.into(), 1),
            ]
            .map(|(n, d)| Rational::new(n, d).unwrap()),
        );
        let mut s = crate::ground::seed::Seed(20_261_222).stream("check.log2.long");
        for _ in 0..4000 {
            let mut big = || {
                let bits = 1 + s.below(127).unwrap();
                let x = (u128::from(s.next_u64()) << 64) | u128::from(s.next_u64());
                i128::try_from(x >> (128 - bits)).unwrap().max(1)
            };
            let (n, d) = (big(), big());
            xs.push(Rational::new(n, d).unwrap());
        }
        for x in &xs {
            for f in [0, 1, 2, 7, 16, 31, 47, LOG2_FRAC_BITS] {
                assert_eq!(
                    log2_fixed(x, f).unwrap(),
                    log2_by_long_division(x, f),
                    "{x} at {f}"
                );
            }
        }
    }

    #[test]
    fn the_fixed_point_cosine_is_the_exact_floor_with_the_dot_products_sign() {
        assert_eq!(cos_fixed(0, 2, 3, 16).unwrap(), 0);
        assert_eq!(cos_fixed(4, 4, 4, 16).unwrap(), 65536);
        assert_eq!(cos_fixed(-4, 4, 4, 16).unwrap(), -65536);
        assert_eq!(cos_fixed(7, 7, 7, 62).unwrap(), 1 << 62);
        assert_eq!(cos_fixed(1, 2, 1, 0).unwrap(), 0);
        // The floor, checked with two products: c²·na·nb ≤ d²·2^(2f) < (|c| + 1)²·na·nb.
        let mut s = crate::ground::seed::Seed(20261217).stream("check.cos");
        for _ in 0..5_000 {
            let draw = |s: &mut crate::ground::seed::Stream| i128::from(s.below(9).unwrap()) - 4;
            let a: Vec<i128> = (0..12).map(|_| draw(&mut s)).collect();
            let b: Vec<i128> = (0..12).map(|_| draw(&mut s)).collect();
            let dot: i128 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
            let (na, nb): (i128, i128) =
                (a.iter().map(|x| x * x).sum(), b.iter().map(|y| y * y).sum());
            if na == 0 || nb == 0 {
                continue;
            }
            let c = cos_fixed(dot, na, nb, 16).unwrap();
            assert!(c.signum() * dot.signum() >= 0);
            let (c, d) = (c.unsigned_abs(), dot.unsigned_abs());
            let target = (d * d) << 32;
            let nn = (na * nb).unsigned_abs();
            assert!(
                c * c * nn <= target && target < (c + 1) * (c + 1) * nn,
                "{dot} {na} {nb}"
            );
        }
        for (d, na, nb, f) in [(1, 0, 1, 16), (1, 1, -1, 16), (3, 2, 4, 16), (1, 1, 1, 63)] {
            assert!(
                matches!(cos_fixed(d, na, nb, f), Err(Error::OutsideDomain { .. })),
                "{d} {na} {nb} {f}"
            );
        }
        assert!(matches!(
            cos_fixed(i128::MAX, i128::MAX, i128::MAX, 16),
            Err(Error::Overflow { .. })
        ));
        for n in [
            0u128,
            1,
            2,
            3,
            4,
            15,
            16,
            17,
            u128::from(u64::MAX),
            u128::MAX,
        ] {
            let r = isqrt(n);
            assert!(
                r * r <= n
                    && r.checked_add(1)
                        .and_then(|r1| r1.checked_mul(r1))
                        .is_none_or(|q| q > n),
                "{n}"
            );
        }
    }

    #[test]
    fn the_crate_tanh_is_odd_bounded_and_zero_at_zero() {
        assert_eq!(tanh(0.0).to_bits(), 0.0f64.to_bits());
        assert_eq!(tanh(-0.0).to_bits(), (-0.0f64).to_bits());
        for k in -400..=400 {
            let t = f64::from(k) / 16.0;
            let (p, m) = (tanh(t), tanh(-t));
            assert_eq!(m.to_bits(), (-p).to_bits(), "t = {t}");
            assert!(p.abs() <= 1.0);
        }
        // The miss of a soft step: e^(-2t) <= 1 - tanh(t) <= 2 e^(-2t), at t = g m.
        for g in [1.0, 4.0, 16.0] {
            for k in 0..=12 {
                let t = g * f64::from(k) / 4.0;
                let miss = 1.0 - tanh(t);
                let e = (-2.0 * t).exp();
                assert!(miss <= 2.0 * e + 1e-15, "g {g} k {k}");
                assert!(miss + 1e-15 >= e || miss == 0.0, "g {g} k {k}");
            }
        }
    }

    #[test]
    fn a_whole_number_is_one_over_one_and_an_interval_around_a_value_encloses_it() {
        let q = |n, d| Rational::new(n, d).unwrap();
        for whole in [Rational::ZERO, Rational::integer(-4), q(6, 3)] {
            assert!(whole.is_integer(), "{whole}");
        }
        assert!(!q(1, 2).is_integer() && !q(-7, 3).is_integer());
        let near = Interval::around(&Rational::ONE, &q(1, 1000)).unwrap();
        assert_eq!((near.lo(), near.hi()), (0.999, 1.0010000000000001));
        assert!(near.contains(&q(999, 1000)) && near.contains(&q(1001, 1000)));
        assert!(!near.contains(&q(998, 1000)));
        let point = Interval::around(&q(3, 1), &Rational::ZERO).unwrap();
        assert_eq!(point, Interval::of(&q(3, 1)));
        assert!(matches!(
            Interval::around(&Rational::integer(i128::MAX), &Rational::ONE),
            Err(Error::Overflow { .. })
        ));
    }

    #[test]
    fn rounding_takes_a_tie_to_the_even_neighbour() {
        let q = |n, d| Rational::new(n, d).unwrap();
        assert_eq!(q(5, 2).round(0).unwrap(), q(2, 1));
        assert_eq!(q(7, 2).round(0).unwrap(), q(4, 1));
        assert_eq!(q(-5, 2).round(0).unwrap(), q(-2, 1));
        assert_eq!(q(-7, 2).round(0).unwrap(), q(-4, 1));
        assert_eq!(q(1, 4).round(1).unwrap(), q(1, 5));
        assert_eq!(q(256, 15625).round(3).unwrap(), q(2, 125));
        assert_eq!(q(1, 3).round(2).unwrap(), q(33, 100));
        assert_eq!(q(-2, 3).round(0).unwrap(), q(-1, 1));
        assert_eq!(q(1250, 1).round(-2).unwrap(), q(1200, 1));
        assert_eq!(q(1350, 1).round(-2).unwrap(), q(1400, 1));
        assert_eq!(q(7, 1).round(5).unwrap(), q(7, 1));
        assert!(matches!(q(1, 1).round(39), Err(Error::Overflow { .. })));
    }

    fn q(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    /// Addition by the general path alone, the reference its short paths are held to.
    fn general_add(a: &Rational, o: &Rational) -> Result<Rational, Error> {
        let op = "rational addition";
        let g = gcd(a.den, o.den) as i128;
        let (b, d) = (a.den / g, o.den / g);
        let num = a
            .num
            .checked_mul(d)
            .and_then(|x| o.num.checked_mul(b).and_then(|y| x.checked_add(y)))
            .ok_or(overflow(op))?;
        let den = a.den.checked_mul(d).ok_or(overflow(op))?;
        Rational::new(num, den)
    }

    /// Multiplication by the general path alone, the reference its short paths are held to.
    fn general_mul(a: &Rational, o: &Rational) -> Result<Rational, Error> {
        let op = "rational multiplication";
        let (g1, g2) = (gcd(a.num, o.den) as i128, gcd(o.num, a.den) as i128);
        let (g1, g2) = (g1.max(1), g2.max(1));
        let num = (a.num / g1).checked_mul(o.num / g2).ok_or(overflow(op))?;
        let den = (a.den / g2).checked_mul(o.den / g1).ok_or(overflow(op))?;
        Rational::new(num, den)
    }

    #[test]
    fn addition_and_multiplication_give_what_the_general_path_gives() {
        // Zeros, whole numbers and fractions, up to the ends of i128, so that every short path
        // meets the overflow the general path meets.
        let nums = [
            0,
            1,
            -1,
            2,
            -3,
            7,
            -12,
            1 << 63,
            -(1 << 64),
            3 << 62,
            i128::MAX / 2,
            i128::MIN / 2,
            i128::MAX - 1,
            i128::MAX,
            i128::MIN + 1,
            i128::MIN,
        ];
        let dens = [1, 2, 3, 6, 7, 1 << 64, i128::MAX];
        let values: Vec<Rational> = nums
            .iter()
            .flat_map(|&n| dens.iter().filter_map(move |&d| Rational::new(n, d).ok()))
            .collect();
        let (mut whole, mut overflows) = (0, 0);
        for a in &values {
            for b in &values {
                let (sum, product) = (a.checked_add(b), a.checked_mul(b));
                assert_eq!(sum, general_add(a, b), "{a} + {b}");
                assert_eq!(product, general_mul(a, b), "{a} × {b}");
                whole += usize::from(a.is_integer() && b.is_integer());
                overflows += usize::from(sum.is_err()) + usize::from(product.is_err());
            }
        }
        assert!(
            whole > 200 && overflows > 200,
            "{whole} whole pairs, {overflows} overflows"
        );
    }

    #[test]
    fn a_rational_is_reduced_with_a_positive_denominator() {
        let r = q(6, -4);
        assert_eq!((r.numerator(), r.denominator()), (-3, 2));
        assert_eq!(q(0, -7), Rational::ZERO);
        assert_eq!(q(10, 5), Rational::integer(2));
    }

    #[test]
    fn a_zero_denominator_is_refused() {
        assert_eq!(Rational::new(1, 0).unwrap_err().name(), "OutsideDomain");
    }

    #[test]
    fn arithmetic_is_exact() {
        // 1/3 + 1/6 = 1/2; 7/3 × 3/7 = 1; 1/10 three times is 3/10 exactly.
        assert_eq!(q(1, 3).checked_add(&q(1, 6)).unwrap(), q(1, 2));
        assert_eq!(q(7, 3).checked_mul(&q(3, 7)).unwrap(), Rational::ONE);
        let tenth = q(1, 10);
        let sum = tenth
            .checked_add(&tenth)
            .unwrap()
            .checked_add(&tenth)
            .unwrap();
        assert_eq!(sum, q(3, 10));
        assert_eq!(q(3, 4).checked_sub(&q(5, 4)).unwrap(), q(-1, 2));
        assert_eq!(
            q(3, 4).checked_div(&q(-3, 8)).unwrap(),
            Rational::integer(-2)
        );
        assert_eq!(q(-5, 7).checked_abs().unwrap(), q(5, 7));
        assert_eq!(q(-2, 4).checked_mul(&q(-4, 6)).unwrap(), q(1, 3));
    }

    #[test]
    fn division_by_zero_is_refused() {
        let e = Rational::ONE.checked_div(&Rational::ZERO).unwrap_err();
        assert_eq!(e.name(), "OutsideDomain");
    }

    #[test]
    fn overflow_is_refused_never_wrapped() {
        let big = Rational::integer(i128::MAX);
        assert_eq!(
            big.checked_add(&Rational::ONE).unwrap_err().name(),
            "Overflow"
        );
        assert_eq!(big.checked_mul(&big).unwrap_err().name(), "Overflow");
        let two_64 = Rational::integer(1 << 64);
        assert_eq!(two_64.checked_mul(&two_64).unwrap_err().name(), "Overflow");
        assert_eq!(
            Rational::integer(i128::MIN)
                .checked_neg()
                .unwrap_err()
                .name(),
            "Overflow"
        );
        assert_eq!(Rational::new(i128::MIN, -1).unwrap_err().name(), "Overflow");
    }

    #[test]
    fn ordering_is_exact_even_where_cross_products_overflow() {
        assert!(q(1, 3) < q(1, 2));
        assert!(q(-1, 2) < q(-1, 3));
        let a = q(i128::MAX - 1, i128::MAX);
        let b = q(i128::MAX - 2, i128::MAX - 1);
        // (M−1)/M − (M−2)/(M−1) = 1/(M(M−1)) > 0, though M(M−1) overflows.
        assert!(a > b);
        assert_eq!(a.cmp(&a), Ordering::Equal);
    }

    #[test]
    fn text_reads_back_what_display_writes() {
        for r in [q(7, 3), q(-3, 5), Rational::integer(-10), Rational::ZERO] {
            assert_eq!(r.to_string().parse::<Rational>().unwrap(), r);
        }
        assert_eq!("0.1".parse::<Rational>().unwrap(), q(1, 10));
        assert_eq!("-2.50".parse::<Rational>().unwrap(), q(-5, 2));
        assert_eq!("06/4".parse::<Rational>().unwrap(), q(3, 2));
        assert_eq!("-0.5".parse::<Rational>().unwrap(), q(-1, 2));
        for bad in [
            "", "-", "1/", "/2", "1.2.3", "1e3", " 1", "x", "nan", "inf", "+3", ".5", "3.", "1/-2",
            "1/2/3", "--1",
        ] {
            assert_eq!(bad.parse::<Rational>().unwrap_err().name(), "GrammarError");
        }
        assert_eq!(
            "1/0".parse::<Rational>().unwrap_err().name(),
            "OutsideDomain"
        );
    }

    /// i128's ends read back as Display writes them: −2^127 is a numerator a rational holds, so
    /// its text is read with its sign, never as 2^127 negated after. A magnitude one past either
    /// end is refused as an overflow, as before.
    #[test]
    fn the_ends_of_i128_read_back_as_they_are_written() {
        let (min, max) = (i128::MIN, i128::MAX);
        for r in [
            Rational::integer(min),
            Rational::integer(max),
            Rational::integer(min + 1),
            q(min, max),
            q(min, 3),
            q(max, 2),
            q(-1, max),
            q(1, max),
        ] {
            let text = r.to_string();
            assert_eq!(text.parse::<Rational>(), Ok(r), "{text}");
        }
        assert_eq!(
            "-170141183460469231731687303715884105728".parse::<Rational>(),
            Ok(Rational::integer(min))
        );
        // A decimal whose magnitude is 2^127 tenths: −2^127 / 10, reduced to −2^126 / 5.
        assert_eq!(
            "-17014118346046923173168730371588410572.8".parse::<Rational>(),
            Ok(q(min / 2, 5))
        );
        let overflow = Err(overflow("reading a rational"));
        for text in [
            "-170141183460469231731687303715884105729",
            "170141183460469231731687303715884105728",
            "-170141183460469231731687303715884105729/2",
            "1/170141183460469231731687303715884105728",
            "-17014118346046923173168730371588410572.9",
            "-340282366920938463463374607431768211456",
        ] {
            assert_eq!(text.parse::<Rational>(), overflow, "{text}");
        }
    }

    #[test]
    fn the_crates_tanh_is_odd_and_close_to_the_true_value() {
        // Reference values of tanh, to 17 significant digits.
        let known = [
            (0.0, 0.0),
            (1e-9, 1e-9),
            (0.1, 0.099_667_994_624_955_82),
            (0.5, 0.462_117_157_260_009_76),
            (1.0, 0.761_594_155_955_764_9),
            (2.0, 0.964_027_580_075_816_9),
            (5.0, 0.999_909_204_262_595_1),
            (25.0, 1.0),
        ];
        for (x, want) in known {
            let got = Float(x).tanh().unwrap().0;
            assert!(
                (got - want).abs() <= 4.0 * f64::EPSILON * want.abs().max(1e-300),
                "tanh({x}) = {got}"
            );
            assert_eq!(Float(-x).tanh().unwrap().0, -got);
        }
    }

    #[test]
    fn relu_and_tanh_follow_the_scalar_law() {
        assert_eq!(q(-3, 2).relu(), Rational::ZERO);
        assert_eq!(q(3, 2).relu(), q(3, 2));
        assert_eq!(Rational::ONE.tanh().unwrap_err().name(), "InexactRefused");
    }

    #[test]
    fn a_double_reads_exactly_and_a_rational_is_enclosed_tightly() {
        assert_eq!(Rational::from_f64(0.375).unwrap(), q(3, 8));
        assert_eq!(Rational::from_f64(-6.0).unwrap(), q(-6, 1));
        assert_eq!(
            Rational::from_f64(f64::NAN).unwrap_err().name(),
            "OutsideDomain"
        );
        assert_eq!(Rational::from_f64(1e300).unwrap_err().name(), "Overflow");
        let (lo, hi) = q(1, 3).enclose();
        assert_eq!(
            (lo.to_bits(), hi.to_bits()),
            (0x3fd5_5555_5555_5555, 0x3fd5_5555_5555_5556)
        );
        assert_eq!(q(3, 4).enclose(), (0.75, 0.75));
        let (lo, hi) = q(-1, 10).enclose();
        assert!(
            Rational::from_f64(lo).unwrap() < q(-1, 10)
                && q(-1, 10) < Rational::from_f64(hi).unwrap()
        );
        assert_eq!(next_up(lo), hi);
    }

    #[test]
    fn intervals_widen_after_rounding_and_relu_is_exact() {
        let one = Interval::one();
        let two = Interval::new(2.0, 2.0).unwrap();
        let s = one.add(&two).unwrap();
        assert_eq!(
            (s.lo().to_bits(), s.hi().to_bits()),
            (0x4007_ffff_ffff_ffff, 0x4008_0000_0000_0001)
        );
        let r = |lo, hi| Interval::new(lo, hi).unwrap().relu();
        assert_eq!(r(-2.0, -1.0), Interval::new(0.0, 0.0).unwrap());
        assert_eq!(r(-1.0, 2.0), Interval::new(0.0, 2.0).unwrap());
        assert_eq!(r(0.5, 3.0), Interval::new(0.5, 3.0).unwrap());
        // The sum and product of two enclosures contain the exact sum and product.
        for (a, b) in [
            (q(1, 3), q(2, 7)),
            (q(-5, 11), q(13, 17)),
            (q(22, 7), q(-1, 9)),
        ] {
            let (x, y) = (Interval::of(&a), Interval::of(&b));
            assert!(x.add(&y).unwrap().contains(&a.checked_add(&b).unwrap()));
            assert!(x.mul(&y).unwrap().contains(&a.checked_mul(&b).unwrap()));
        }
        assert_eq!(Interval::new(1.0, 0.0).unwrap_err().name(), "OutsideDomain");
        assert_eq!(one.tanh().unwrap_err().name(), "OutsideDomain");
    }

    #[test]
    fn the_interval_arithmetic_is_one_at_both_end_types() {
        // Exact ends: the operations are the exact ones, nothing stepped.
        let (a, b) = ((q(-1, 3), q(2, 5)), (q(-7, 2), q(1, 9)));
        assert_eq!(Interval::sum(a, b), Ok((q(-23, 6), q(23, 45))));
        assert_eq!(Interval::product(a, b), Ok((q(-7, 5), q(7, 6))));
        let w = q(-3, 1);
        assert_eq!(Interval::add_scaled(a, w, b), Ok((q(-2, 3), q(109, 10))));
        assert_eq!(
            Interval::add_scaled(a, w, b),
            Interval::sum(a, Interval::product((w, w), b).unwrap())
        );
        assert_eq!(Interval::rectify(a), (Rational::ZERO, q(2, 5)));
        assert_eq!(Interval::rectify((q(1, 7), q(2, 7))), (q(1, 7), q(2, 7)));
        // Double ends: Interval's own operations are these, bit for bit, and each end is rounded
        // to the nearest and stepped outward, so the result holds the exact one.
        let (x, y) = (Interval::of(&q(1, 3)), Interval::of(&q(-2, 7)));
        let ends = |i: Interval| (i.lo, i.hi);
        let m = x.mul(&y).unwrap();
        assert_eq!(
            (m.lo.to_bits(), m.hi.to_bits()),
            (0xbfb8_6186_1861_861b, 0xbfb8_6186_1861_8617)
        );
        assert_eq!(Interval::product(ends(x), ends(y)), Ok(ends(m)));
        assert_eq!(
            Interval::sum(ends(x), ends(y)),
            Ok(ends(x.add(&y).unwrap()))
        );
        let (lo, hi) =
            Interval::add_scaled(ends(x), 0.75, (y.lo, Interval::of(&q(1, 5)).hi)).unwrap();
        assert_eq!(
            (lo, hi),
            (0.119_047_619_047_618_97, 0.483_333_333_333_333_45)
        );
        let held = Interval::new(lo, hi).unwrap();
        assert!(held.contains(&q(5, 42)) && held.contains(&q(29, 60)));
        for (r, s) in [
            (q(1, 3), q(2, 7)),
            (q(-5, 11), q(13, 17)),
            (q(22, 7), q(-1, 9)),
        ] {
            let (i, j) = (ends(Interval::of(&r)), ends(Interval::of(&s)));
            let (e, f) = ((r, r), (s, s));
            for (double, exact) in [
                (Interval::sum(i, j), Interval::sum(e, f)),
                (Interval::product(i, j), Interval::product(e, f)),
            ] {
                let ((dl, dh), (el, eh)) = (double.unwrap(), exact.unwrap());
                let d = Interval::new(dl, dh).unwrap();
                assert!(d.contains(&el) && d.contains(&eh), "{d} {el} {eh}");
            }
        }
        // relu sends −0 to +0, as Interval's does.
        let (z0, z1) = Interval::rectify((-0.0_f64, -0.0));
        assert_eq!((z0.to_bits(), z1.to_bits()), (0, 0));
        // Extremes. Exact ends refuse by the operation that overflows, the low end before the
        // high one: here the low end's sum overflows before the high end's product would.
        let (half, quarter) = (
            Rational::integer(1 << 126),
            Rational::integer((1 << 125) + 1),
        );
        let big = (
            Rational::integer(i128::MAX / 2),
            Rational::integer(i128::MAX / 2),
        );
        assert_eq!(
            Interval::add_scaled(big, Rational::integer(2), (quarter, half)),
            Err(overflow("rational addition"))
        );
        assert_eq!(
            Interval::product((half, half), (Rational::integer(2), Rational::integer(2))),
            Err(overflow("rational multiplication"))
        );
        // An i128::MIN end: negating it overflows, adding to it does not, and relu sends it to 0.
        let min = (Rational::integer(i128::MIN), Rational::integer(i128::MIN));
        let (zero, minus_one) = ((Rational::ZERO, Rational::ZERO), q(-1, 1));
        assert_eq!(
            Interval::add_scaled(zero, minus_one, min),
            Err(overflow("rational multiplication"))
        );
        assert_eq!(Interval::add_scaled(zero, Rational::ONE, min), Ok(min));
        assert_eq!(
            Interval::sum(min, (Rational::ZERO, Rational::ONE)),
            Ok((min.0, Rational::integer(i128::MIN + 1)))
        );
        assert_eq!(Interval::sum(min, min), Err(overflow("rational addition")));
        assert_eq!(Interval::rectify(min), zero);
        // Double ends past the largest double are left infinite, for Interval to refuse.
        let top = (1e308, 1e308);
        let (lo, hi) = Interval::sum(top, top).unwrap();
        assert_eq!((lo, hi), (f64::MAX, f64::INFINITY));
        assert!(Interval::new(lo, hi).is_err());
        // A product past it leaves the low end at −∞; the high end, stepped up from −∞ to
        // −f64::MAX before its sum, stays finite and above the true value.
        let (lo, hi) = Interval::add_scaled(top, -1e308, (1e308, 1e308)).unwrap();
        assert_eq!((lo, hi), (f64::NEG_INFINITY, next_up(1e308 - f64::MAX)));
        assert!(Interval::new(lo, hi).is_err());
    }

    #[test]
    fn the_float_bound_holds_on_cancellation_and_is_zero_where_floats_are_exact() {
        use crate::ground::net::{evaluate, Mode, Outputs};
        use crate::ground::text::parse;
        let big = parse("arch 3-1 linear\nL1.W[:, :] = [9007199254740992, 1, -9007199254740992]")
            .unwrap();
        let x = [Rational::ONE; 3];
        let ones = vec![vec![Rational::ONE]; 3];
        assert_eq!(
            evaluate(&big, &x, Mode::Float).unwrap(),
            Outputs::Float(vec![0.0])
        );
        let bound = float_error(&big, &ones).unwrap();
        assert!((8.0..8.000_001).contains(&bound), "{bound}");
        let n0 = parse(
            "arch 3-4-4-2 relu relu linear\n\
             L1.W[:, :] = [1, -1/2, 3/4, -3/2, 1, 1/4, 1/2, 2, -1, -1/4, -3/4, 3/2]\n\
             L1.b[:] = [1/2, -1, 1/4, 0]\n\
             L2.W[:, :] = [3/4, -1, 1/2, 1, -1/2, 3/2, -3/4, 1/4, 1, 1/4, -2, -1/2, -1, 1/2, 1, -3/2]\n\
             L2.b[:] = [-1/4, 1/2, 0, 3/4]\n\
             L3.W[:, :] = [1, -3/4, 1/2, -1, -1/2, 1, -1/4, 3/2]\nL3.b[:] = [0, 1/4]",
        )
        .unwrap();
        let cube = vec![(-2..=2).map(Rational::integer).collect::<Vec<_>>(); 3];
        assert_eq!(float_error(&n0, &cube).unwrap(), 0.0);
        // Thirds are not doubles: the bound is positive, small, and holds at every point.
        let thirds = parse(
            "arch 2-3-1 relu linear\nL1.W[:, :] = [1/3, -2/3, 1/7, 5/3, -1/10, 2/9]\n\
             L1.b[:] = [1/3, -1/5, 2/7]\nL2.W[:, :] = [3/7, -1/3, 5/11]\nL2.b[:] = [1/13]",
        )
        .unwrap();
        let square = vec![(-3..=3).map(Rational::integer).collect::<Vec<_>>(); 2];
        let bound = float_error(&thirds, &square).unwrap();
        assert!(bound > 0.0 && bound < 1e-13, "{bound}");
        for x in grid(&square, 2).unwrap() {
            let exact = crate::ground::net::forward(&thirds, &x).unwrap()[0];
            let Outputs::Float(f) = evaluate(&thirds, &x, Mode::Float).unwrap() else {
                panic!()
            };
            let diff = Rational::from_f64(f[0])
                .unwrap()
                .checked_sub(&exact)
                .unwrap();
            assert!(diff.to_f64().abs() <= bound);
        }
    }

    #[test]
    fn rationals_whose_cross_products_overflow_still_compare_exactly() {
        let m = i128::MAX;
        // 1 − 1/m against 1 − 1/(m − 1): both cross products overflow; the first is larger.
        let (x, y) = (q(m - 1, m), q(m - 2, m - 1));
        assert!(x > y && y < x);
        assert_eq!(x.cmp(&x), Ordering::Equal);
        // Whole parts that differ decide at once.
        assert!(q(m, 2) > q(m - 2, 2));
        // 1 + 1/(m − 1) against 1 + 1/(m − 2): the second part decides, after one turn.
        assert!(q(m, m - 1) < q(m - 1, m - 2));
    }

    #[test]
    fn to_f64_can_pass_two_units_and_stays_within_three() {
        // Numerator and denominator both past 2^53, each rounded, and the quotient rounded again.
        let r = q(1252281126245216946637, 9938239455012149);
        let f = r.to_f64();
        let at = Rational::from_f64(f).unwrap();
        let unit = Rational::from_f64(next_up(f))
            .unwrap()
            .checked_sub(&at)
            .unwrap();
        let err = at.checked_sub(&r).unwrap();
        let err = if err < Rational::ZERO {
            Rational::ZERO.checked_sub(&err).unwrap()
        } else {
            err
        };
        assert!(err > unit.checked_mul(&q(2, 1)).unwrap());
        assert!(err < unit.checked_mul(&q(3, 1)).unwrap());
        let (lo, hi) = r.enclose();
        assert!(Rational::from_f64(lo).unwrap() < r && r < Rational::from_f64(hi).unwrap());
        assert_eq!(next_up(lo), hi);
    }

    #[test]
    fn a_value_too_small_to_read_back_is_enclosed_as_tightly() {
        // 1/(2^127 − 1) rounds to the double 2^-127, which no rational over i128 equals.
        let tiny = q(1, i128::MAX);
        let f = tiny.to_f64();
        assert_eq!(f.to_bits(), 0x3800_0000_0000_0000);
        assert!(matches!(Rational::from_f64(f), Err(Error::Overflow { .. })));
        // A subnormal double is refused the same way, never rounded to a value it is not.
        assert!(matches!(
            Rational::from_f64(5e-324),
            Err(Error::Overflow { .. })
        ));
        // It is just above 2^-127: that double and the next, found without reading either back.
        assert_eq!(tiny.enclose(), (f, next_up(f)));
        // And the largest: 2^127 − 1 lies between the last double below 2^127 and 2^127.
        let top = (1u128 << 127) as f64;
        assert_eq!(q(i128::MAX, 1).enclose(), (next_down(top), top));
        assert_eq!(q(-i128::MAX, 1).enclose(), (-top, -next_down(top)));
    }

    #[test]
    fn intervals_are_ordered_only_when_they_do_not_overlap() {
        let i = |lo, hi| Interval::new(lo, hi).unwrap();
        assert_eq!(i(1.0, 1.0).partial_cmp(&i(1.0, 1.0)), Some(Ordering::Equal));
        assert_eq!(i(0.0, 1.0).partial_cmp(&i(2.0, 3.0)), Some(Ordering::Less));
        assert_eq!(
            i(2.0, 3.0).partial_cmp(&i(0.0, 1.0)),
            Some(Ordering::Greater)
        );
        assert_eq!(i(0.0, 2.0).partial_cmp(&i(1.0, 3.0)), None);
        assert_eq!(i(0.0, 1.0).partial_cmp(&i(0.0, 1.0)), None);
        assert_eq!(i(0.5, 2.0).to_string(), "[5e-1, 2e0]");
    }

    #[test]
    fn an_interval_past_the_largest_double_is_refused() {
        let (big, ten) = (
            Interval::new(1e308, 1e308).unwrap(),
            Interval::new(10.0, 10.0).unwrap(),
        );
        let overflow = |operation| Err(Error::Overflow { operation });
        assert_eq!(big.mul(&ten), overflow("interval multiplication"));
        assert_eq!(big.add(&big), overflow("interval addition"));
    }

    #[test]
    fn one_is_one_in_every_number_type_and_tanh_keeps_nan() {
        assert_eq!(q(-7, 3).mul(&Rational::one()), Ok(q(-7, 3)));
        assert_eq!(Float(2.5).mul(&Float::one()), Ok(Float(2.5)));
        assert_eq!((Interval::one().lo(), Interval::one().hi()), (1.0, 1.0));
        assert_eq!(Rational::from(-3i64), Rational::integer(-3));
        assert!(Float(f64::NAN).tanh().unwrap().0.is_nan());
    }

    #[test]
    fn the_float_error_bound_refuses_tanh_and_is_0_only_where_all_is_doubles() {
        let tanh = crate::ground::text::parse("arch 1-1 tanh").unwrap();
        assert_eq!(
            float_error(&tanh, &[vec![Rational::ZERO]]),
            Err(Error::OutsideDomain {
                operation: "the float error bound",
                reason: "the crate's tanh has no proven error bound yet".into(),
            })
        );
        let triple = crate::ground::text::parse("arch 1-1 linear\nL1.W[0, 0] = 3").unwrap();
        assert_eq!(float_error(&triple, &[vec![Rational::integer(2)]]), Ok(0.0));
        assert!(float_error(&triple, &[vec![q(1, 3)]]).unwrap() > 0.0);
    }

    #[test]
    fn compare_holds_for_fractions_not_in_lowest_terms() {
        // Each cross product overflows, and the integer parts are equal: the remainders decide.
        let (b, d) = (1i128 << 100, (1i128 << 100) + 7);
        assert_eq!(compare(2 * b, b, 2 * d, d), Ordering::Equal);
        assert_eq!(compare(2 * b, b, 2 * d + 1, d), Ordering::Less);
        assert_eq!(compare(2 * b + 1, b, 2 * d, d), Ordering::Greater);
        assert_eq!(compare(2 * b + 1, b, 2 * d + 1, d), Ordering::Greater);
    }

    /// Where one division finds the doubles either side they are the long division's, for the
    /// value in lowest terms or not: whole numbers and their reciprocals, powers of two, doubles
    /// exactly, the extremes of `i128`, values just inside and outside the range, and random
    /// quotients of every size, either sign.
    #[test]
    fn the_doubles_found_by_one_division_are_the_long_divisions() {
        let mut pairs: Vec<(i128, i128)> = Vec::new();
        for k in 1..=2000i128 {
            pairs.extend([(k, 1), (1, k), (-k, 3), (k, 1 << 48), (k * 7 + 1, k + 11)]);
        }
        for e in 0..127u32 {
            let p = 1i128 << e;
            pairs.extend([
                (p, 1),
                (1, p),
                (p - 1, p),
                (p + 1, p.max(2)),
                (-p, 1),
                (3, p),
            ]);
        }
        let max = i128::MAX;
        pairs.extend([
            (max, 1),
            (1, max),
            (max, max - 1),
            (i128::MIN, 1),
            (i128::MIN, max),
            (-max, 1 << 70),
            (1, 1 << 60),
            ((1 << 60) - 1, 1),
            (1 << 60, 1),
            (1, (1 << 60) + 1),
            (0, 5),
        ]);
        let mut s = crate::ground::seed::Seed(20_261_222).stream("test.adjacent");
        for _ in 0..40_000 {
            let mut big = || {
                let bits = 1 + s.below(127).unwrap();
                let x = (u128::from(s.next_u64()) << 64) | u128::from(s.next_u64());
                i128::try_from(x >> (128 - bits)).unwrap().max(1)
            };
            let (n, d) = (big(), big());
            pairs.push((n, d));
            pairs.push((-n, d));
        }
        // A gain's ends: a sum in units of 2^-48 over N items.
        for k in 0..20_000u64 {
            let items = 1 + (k * 2_654_435_761) % (1 << (1 + k % 63));
            let lo = i128::from(k * 977) << (k % 60);
            pairs.push((lo, i128::from(items) << 48));
            pairs.push((-lo / 3, i128::from(items) << 48));
        }
        let mut found = 0;
        for &(n, d) in &pairs {
            let r = Rational::new(n, d).unwrap();
            if let Some(ends) = adjacent(n, d) {
                found += 1;
                let divided = r.divided();
                assert_eq!(
                    (ends.0.to_bits(), ends.1.to_bits()),
                    (divided.0.to_bits(), divided.1.to_bits()),
                    "{n}/{d}"
                );
                // The same in lowest terms, and scaled by a common factor where it fits.
                assert_eq!(adjacent(r.num, r.den), Some(ends), "{r}");
                if let (Some(n3), Some(d3)) = (n.checked_mul(3), d.checked_mul(3)) {
                    assert!(adjacent(n3, d3).is_none_or(|e| e == ends), "{n}/{d} by 3");
                }
            }
            assert_eq!(r.enclose(), adjacent(n, d).unwrap_or_else(|| r.divided()));
            // Either way the two are one double or neighbours.
            let (lo, hi) = r.enclose();
            assert!(lo == hi || next_up(lo) == hi, "{r}");
            assert_eq!(enclose_quotient(n, d), Ok(r.enclose()));
        }
        assert!(found > pairs.len() / 2, "{found} of {}", pairs.len());
        assert!(adjacent(1, 0).is_none() && adjacent(1, -2).is_none());
        assert!(enclose_quotient(1, 0).is_err());
        // Outside [2^-60, 2^60) the long division answers.
        assert!(adjacent(1 << 60, 1).is_none() && adjacent(1, (1 << 60) + 1).is_none());
        // 2^60 − 1 needs 60 bits: the doubles there are 128 apart.
        let top = (1u64 << 60) as f64;
        assert_eq!(adjacent((1 << 60) - 1, 1), Some((top - 128.0, top)));
    }

    /// `(floor(a · 2^k / b), whether nothing is left over)`, by the long division of school: a
    /// check written apart from the code it checks. `b < 2^127`, so twice a remainder fits.
    fn divided_by_hand(a: u128, b: u128, k: u32) -> (u128, bool) {
        let (mut q, mut rem) = (a / b, a % b);
        for _ in 0..k {
            rem *= 2;
            q = q.checked_mul(2).expect("a quotient near 2^53");
            if rem >= b {
                rem -= b;
                q += 1;
            }
        }
        (q, rem == 0)
    }

    /// How a positive rational below 1 stands to a positive normal double `m · 2^-k`, with no
    /// double read back as a rational: the doubles near a value under `2^-73` need more than 127
    /// bits.
    fn against(r: &Rational, x: f64) -> Ordering {
        let bits = x.to_bits();
        let exponent = ((bits >> 52) & 0x7ff) as i32;
        assert!(x > 0.0 && exponent > 0 && exponent < 1075, "{x}");
        let m = u128::from(bits & ((1 << 52) - 1) | (1 << 52));
        let k = (1075 - exponent).unsigned_abs();
        let (q, whole) = divided_by_hand(r.num.unsigned_abs(), r.den.unsigned_abs(), k);
        match q.cmp(&m) {
            Ordering::Equal if whole => Ordering::Equal,
            Ordering::Equal => Ordering::Greater,
            other => other,
        }
    }

    #[test]
    fn every_small_rational_is_enclosed_by_two_adjacent_doubles() {
        let holds = |r: Rational| {
            let (lo, hi) = r.enclose();
            assert_ne!(against(&r, lo), Ordering::Less, "{r}: below {lo:e}");
            assert_ne!(against(&r, hi), Ordering::Greater, "{r}: above {hi:e}");
            assert!(lo == hi || next_up(lo) == hi, "{r}: {lo:e} {hi:e}");
            assert_eq!(lo == hi, against(&r, lo) == Ordering::Equal, "{r}");
            // The same on the other side of 0.
            let minus = Rational::new(-r.num, r.den).unwrap();
            assert_eq!(minus.enclose(), (-hi, -lo), "{minus}");
        };
        // The double below this one reads back, the one above it does not, and it lies above both:
        // through 0.8.16 a walk from the rounded quotient stopped at the first double it could not
        // read back, and left this value outside.
        holds(q(1, ((1 << 53) + 3) << 22));
        // The smallest and the largest that are not 0, and doubles themselves down there.
        holds(q(1, i128::MAX));
        holds(q(1, 1 << 126));
        holds(q(3, 1 << 126));
        holds(q((1 << 53) - 1, 1 << 126));
        holds(q((1 << 53) + 1, 1 << 126));
        let mut s = crate::ground::seed::Seed(20_261_222).stream("test.enclose.small");
        let mut unread = 0;
        for _ in 0..40_000 {
            // A denominator of 75 to 127 bits under a numerator of 1 to 53: from 2^-127 to 2^-21.
            let bits = 75 + s.below(53).unwrap();
            let x = (u128::from(s.next_u64()) << 64) | u128::from(s.next_u64());
            let den = i128::try_from(x >> (128 - bits)).unwrap() | (1 << (bits - 1));
            let num = match s.below(4).unwrap() {
                0 => 1,
                1 => 1 + i128::from(s.below(1000).unwrap()),
                _ => 1 + i128::from(s.next_u64() >> (11 + s.below(53).unwrap())),
            };
            let r = q(num, den);
            unread += usize::from(Rational::from_f64(r.to_f64()).is_err());
            holds(r);
        }
        // Many of them have no double near them that a rational can hold.
        assert!(unread > 1000, "{unread}");
    }

    #[test]
    fn every_large_rational_is_enclosed_by_two_adjacent_doubles() {
        let mut s = crate::ground::seed::Seed(20_261_204).stream("test.enclose");
        // How often the quotient of two rounded doubles fell below, or above, the enclosure.
        let (mut below, mut above) = (0, 0);
        for _ in 0..20_000 {
            let big = |s: &mut crate::ground::seed::Stream| {
                let bits = 100 + s.below(26).unwrap();
                let x = (u128::from(s.next_u64()) << 64) | u128::from(s.next_u64());
                i128::try_from(x >> (128 - bits)).unwrap() | (1 << (bits - 1))
            };
            let (n, d) = (big(&mut s), big(&mut s));
            let r = Rational::new(if s.below(2).unwrap() == 0 { n } else { -n }, d).unwrap();
            let (lo, hi) = r.enclose();
            let exact = |x: f64| Rational::from_f64(x).unwrap();
            assert!(exact(lo) <= r && r <= exact(hi), "{r:?}");
            assert!(lo == hi || next_up(lo) == hi, "{r:?}: {lo} {hi}");
            below += usize::from(r.to_f64() < lo);
            above += usize::from(r.to_f64() > hi);
        }
        // It misses on both sides, so the enclosure cannot be read off that quotient.
        assert!(below > 0 && above > 0, "{below} below, {above} above");
    }
}

#[cfg(test)]
mod shown_tests {
    use super::*;

    fn r(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn sides(s: &Shown, qs: &[Rational]) -> Vec<&'static str> {
        qs.iter().map(|q| s.against(q).as_str()).collect()
    }

    #[test]
    fn the_worked_readings_hold_to_the_byte() {
        // N1.
        let s = Shown::read("0.50").unwrap();
        assert_eq!(
            (s.value(), s.digits(), s.lo(), s.hi()),
            (&r(1, 2), 2, &r(99, 200), &r(101, 200))
        );
        let qs = [r(1, 2), r(101, 200), r(51, 100), r(99, 200), r(49, 100)];
        assert_eq!(
            sides(&s, &qs),
            [
                "cannot-tell",
                "cannot-tell",
                "below",
                "at-or-above",
                "at-or-above"
            ]
        );
        assert_eq!(
            s.text(),
            "num-shown\nvalue 1/2\ndigits 2\nlo 99/200\nhi 101/200\n"
        );
        assert_eq!(s.bytes().len(), 50);
        assert_eq!(
            s.digest(),
            "7eaa6993f80ed1e801a41c305ed97d4ea00d82483aa4542bedf60d601ebdbb90"
        );
        // N2, with S5 against 27/50.
        let s = Shown::read("0.5").unwrap();
        assert_eq!((s.lo(), s.hi()), (&r(9, 20), &r(11, 20)));
        assert_eq!(
            sides(&s, &[r(1, 2), r(11, 20), r(9, 20), r(14, 25)]),
            ["cannot-tell", "cannot-tell", "at-or-above", "below"]
        );
        assert_eq!(s.against(&r(27, 50)), Side::CannotTell);
        assert_eq!(
            Shown::read("0.50").unwrap().against(&r(27, 50)),
            Side::Below
        );
        // N3.
        let s = Shown::read("-0.0").unwrap();
        assert_eq!(
            (s.value(), s.digits(), s.lo(), s.hi()),
            (&Rational::ZERO, 1, &r(-1, 20), &r(1, 20))
        );
        assert_eq!(s.decimal(), "0.0");
        assert_eq!(
            sides(&s, &[Rational::ZERO, r(1, 20), r(-1, 20), r(1, 10)]),
            ["cannot-tell", "cannot-tell", "at-or-above", "below"]
        );
        // N4, against the ends of i128.
        let s = Shown::read("7").unwrap();
        assert_eq!((s.digits(), s.lo(), s.hi()), (0, &r(13, 2), &r(15, 2)));
        let qs = [
            r(13, 2),
            r(15, 2),
            Rational::integer(8),
            Rational::integer(i128::MAX),
            Rational::integer(i128::MIN),
        ];
        assert_eq!(
            sides(&s, &qs),
            [
                "at-or-above",
                "cannot-tell",
                "below",
                "below",
                "at-or-above"
            ]
        );
        // N5: what Rational::round gives for 1/4 at one place, and the tie is inside.
        assert_eq!(r(1, 4).round(1).unwrap(), r(1, 5));
        let s = Shown::read("0.2").unwrap();
        assert_eq!(
            (s.lo(), s.hi(), s.against(&r(1, 4))),
            (&r(3, 20), &r(1, 4), Side::CannotTell)
        );
        // N6.
        let s = Shown::read("-1.25").unwrap();
        assert_eq!(
            (s.value(), s.lo(), s.hi()),
            (&r(-5, 4), &r(-251, 200), &r(-249, 200))
        );
        assert_eq!(
            sides(&s, &[r(-5, 4), r(-249, 200), r(-251, 200)]),
            ["cannot-tell", "cannot-tell", "at-or-above"]
        );
        assert_eq!(
            s.text(),
            "num-shown\nvalue -5/4\ndigits 2\nlo -251/200\nhi -249/200\n"
        );
        assert_eq!(s.bytes().len(), 54);
        assert_eq!(
            s.digest(),
            "f7f0e7f2478e8eb07c31d0d9276e1bbf0dd20f86c19190c0ff2268bfeb00ce27"
        );
        // N7.
        let s = Shown::read("007.10").unwrap();
        assert_eq!(
            (s.value(), s.digits(), s.lo(), s.hi()),
            (&r(71, 10), 2, &r(1419, 200), &r(1421, 200))
        );
        assert_eq!(s.decimal(), "7.10");
    }

    #[test]
    fn the_widest_readings_and_the_values_given_whole() {
        // N8: 36 nines, and the same with a sign.
        let nines = "9".repeat(36);
        let s = Shown::read(&nines).unwrap();
        let lo = r(1_999_999_999_999_999_999_999_999_999_999_999_997, 2);
        let hi = r(1_999_999_999_999_999_999_999_999_999_999_999_999, 2);
        assert_eq!((s.lo(), s.hi()), (&lo, &hi));
        let s = Shown::read(&format!("-{nines}")).unwrap();
        assert_eq!(
            (s.lo(), s.hi()),
            (&hi.checked_neg().unwrap(), &lo.checked_neg().unwrap())
        );
        assert_eq!(s.decimal(), format!("-{nines}"));
        // N9: 35 places, one digit before the point.
        let text = format!("0.{}1", "0".repeat(34));
        let s = Shown::read(&text).unwrap();
        let unit = 10i128.pow(35);
        assert_eq!(
            (s.value(), s.lo(), s.hi()),
            (&r(1, unit), &r(1, 2 * unit), &r(3, 2 * unit))
        );
        assert_eq!(s.against(&Rational::ZERO), Side::AtOrAbove);
        assert_eq!(s.decimal(), text);
        // N10.
        let s = Shown::new(r(1, 4), 2).unwrap();
        assert_eq!(
            (s.lo(), s.hi(), s.decimal()),
            (&r(49, 200), &r(51, 200), "0.25".into())
        );
        let s = Shown::new(Rational::integer(5), 0).unwrap();
        assert_eq!(
            (s.lo(), s.hi(), s.decimal()),
            (&r(9, 2), &r(11, 2), "5".into())
        );
        let s = Shown::new(Rational::integer(10i128.pow(36) - 1), 0).unwrap();
        assert_eq!((s.lo(), s.hi()), (&lo, &hi));
        assert_eq!(s, Shown::read(&nines).unwrap());
        // 35 places of 0, and the smallest unit at 35 places.
        assert_eq!(
            Shown::new(Rational::ZERO, 35).unwrap().decimal(),
            format!("0.{}", "0".repeat(35))
        );
        assert_eq!(
            Shown::new(r(-1, unit), 35).unwrap().decimal(),
            format!("-0.{}1", "0".repeat(34))
        );
    }

    #[test]
    fn every_refusal_by_its_name_in_order() {
        let name = |t: &str| Shown::read(t).unwrap_err().name();
        for t in [
            "", "-", "1e3", "+1", ".5", "5.", "1/2", "1,5", " 1", "1 ", "--1", "0x10", "1.2.3",
            "١", "1.٢", "-.5",
        ] {
            assert_eq!(name(t), "GrammarError", "{t:?}");
            assert_eq!(
                verify_reading(
                    t,
                    &Rational::ZERO,
                    &Rational::ZERO,
                    &Rational::ZERO,
                    Side::Below
                )
                .unwrap_err()
                .name(),
                "GrammarError",
                "{t:?}"
            );
        }
        let long = [
            "9".repeat(37),
            format!("0.{}", "0".repeat(36)),
            i128::MAX.to_string(),
            i128::MIN.to_string(),
            // A text outside the grammar is refused as that, however long.
            format!("{}x", "9".repeat(40)),
        ];
        for (i, t) in long.iter().enumerate() {
            let want = if i == 4 {
                "GrammarError"
            } else {
                "OutsideDomain"
            };
            assert_eq!(name(t), want, "{t}");
            assert_eq!(
                verify_reading(
                    t,
                    &Rational::ZERO,
                    &Rational::ZERO,
                    &Rational::ZERO,
                    Side::Below
                )
                .unwrap_err()
                .name(),
                want
            );
        }
        let e = Shown::read(&"9".repeat(37)).unwrap_err();
        assert_eq!(
            e.to_string(),
            "a shown number is not defined here: 37 digits; a shown number has at most 36"
        );
        let new = |v: Rational, d: u32| Shown::new(v, d).unwrap_err().name();
        for (v, d) in [
            (r(1, 3), 2),
            (r(1, 4), 1),
            (Rational::integer(10i128.pow(36)), 0),
            (r(1, 10i128.pow(36)), 36),
            (Rational::integer(i128::MAX), 0),
            (Rational::integer(i128::MIN), 0),
            (Rational::ZERO, 36),
            (Rational::ONE, u32::MAX),
            (r(1, i128::MAX), 35),
            (Rational::integer(i128::MAX), 35),
            (Rational::integer(-(10i128.pow(36))), 0),
        ] {
            assert_eq!(new(v, d), "OutsideDomain", "{v} {d}");
        }
        assert_eq!(Side::read("above").unwrap_err().name(), "OutsideDomain");
        assert_eq!(Side::read("Below").unwrap_err().name(), "OutsideDomain");
        for s in Side::ALL {
            assert_eq!(Side::read(s.as_str()).unwrap(), s);
        }
        // Not refusals: leading zeros, a negative zero, the widest of each form.
        for t in [
            "000",
            "-0",
            "-0.000",
            "0.00000000000000000000000000000000001",
        ] {
            assert!(Shown::read(t).is_ok(), "{t}");
        }
    }

    #[test]
    fn the_ends_hold_every_value_that_rounds_to_the_text() {
        // S1 and S2 on every p/d for p from -400 to 400 at 0, 1 and 2 places.
        let mut cases = 0;
        for d in [1, 2, 3, 4, 5, 7, 8, 16, 20, 40, 200, 400, 1000, 2000] {
            for p in -400..=400 {
                let x = r(p, d);
                for k in 0..3u32 {
                    let shown = x.round(k as i32).unwrap();
                    let s = Shown::new(shown, k).unwrap();
                    assert!(*s.lo() <= x && x <= *s.hi(), "{x} at {k}");
                    assert_eq!(s.hi().checked_sub(s.lo()).unwrap(), r(1, 10i128.pow(k)));
                    assert_eq!(
                        s.lo().checked_add(s.hi()).unwrap(),
                        shown.checked_mul(&Rational::integer(2)).unwrap()
                    );
                    // The other way: x lies strictly inside the ends of no other value at k places,
                    // since only the two neighbours' ends meet these.
                    let unit = r(1, 10i128.pow(k));
                    for other in [
                        shown.checked_sub(&unit).unwrap(),
                        shown.checked_add(&unit).unwrap(),
                    ] {
                        let o = Shown::new(other, k).unwrap();
                        assert!(!(*o.lo() < x && x < *o.hi()), "{x} at {k} inside {other}");
                    }
                    assert_eq!(Shown::read(&s.decimal()).unwrap(), s);
                    assert_eq!(s.decimal().parse::<Rational>().unwrap(), *s.value());
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 33_642);
    }

    #[test]
    fn the_side_moves_once_as_q_rises() {
        // S3 and S4 on every m from -60 to 60 at 0 to 3 places, against every a/b given.
        let qs: Vec<Rational> = (-40..=40)
            .flat_map(|a| [1, 2, 3, 4, 5, 8, 10, 20, 40].map(|b| r(a, b)))
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        for k in 0..4u32 {
            for m in -60i128..=60 {
                let text = if k == 0 {
                    m.to_string()
                } else {
                    format!(
                        "{}{}.{:0>w$}",
                        if m < 0 { "-" } else { "" },
                        m.abs() / 10i128.pow(k),
                        m.abs() % 10i128.pow(k),
                        w = k as usize
                    )
                };
                let s = Shown::read(&text).unwrap();
                let mut last = 0;
                for q in &qs {
                    let side = s.against(q);
                    let want = if *s.hi() < *q {
                        Side::Below
                    } else if *s.lo() >= *q {
                        Side::AtOrAbove
                    } else {
                        Side::CannotTell
                    };
                    assert_eq!(side, want);
                    assert_eq!(side == Side::CannotTell, *s.lo() < *q && *q <= *s.hi());
                    let rank = Side::ALL
                        .iter()
                        .position(|x| *x == side)
                        .map(|i| [2, 0, 1][i])
                        .unwrap();
                    assert!(rank >= last, "{text} against {q}");
                    last = rank;
                    // S7: the true reading passes, and every other side does not.
                    assert_eq!(
                        verify_reading(&text, q, s.lo(), s.hi(), side).unwrap(),
                        Vec::<String>::new()
                    );
                    for other in Side::ALL.into_iter().filter(|o| *o != side) {
                        assert!(!verify_reading(&text, q, s.lo(), s.hi(), other)
                            .unwrap()
                            .is_empty());
                    }
                }
            }
        }
    }

    #[test]
    fn a_zero_appended_narrows_the_ends_and_keeps_each_firm_side() {
        // S5.
        let qs: Vec<Rational> = (-30..=30).map(|a| r(a, 40)).collect();
        for t in [
            "0",
            "0.5",
            "-1.25",
            "7",
            "-0.0",
            "12.345",
            "99999999999999999999999999999999999",
        ] {
            let longer = if t.contains('.') {
                format!("{t}0")
            } else {
                format!("{t}.0")
            };
            let (a, b) = (Shown::read(t).unwrap(), Shown::read(&longer).unwrap());
            assert_eq!((b.value(), b.digits()), (a.value(), a.digits() + 1));
            assert!(*a.lo() < *b.lo() && *b.hi() < *a.hi());
            for q in &qs {
                if a.against(q) != Side::CannotTell {
                    assert_eq!(b.against(q), a.against(q));
                }
            }
        }
        // At the cap the longer text is refused.
        assert!(Shown::read(&format!("{}.0", "9".repeat(36))).is_err());
    }

    #[test]
    fn a_forged_end_or_side_gives_a_reason() {
        // S7, each end replaced by a neighbour and by an extreme.
        for (t, q) in [
            ("0.50", r(1, 2)),
            ("-1.25", r(-5, 4)),
            ("7", Rational::integer(8)),
            ("-0.0", Rational::ZERO),
        ] {
            let s = Shown::read(t).unwrap();
            let side = s.against(&q);
            assert!(verify_reading(t, &q, s.lo(), s.hi(), side)
                .unwrap()
                .is_empty());
            let tiny = r(1, 10i128.pow(30));
            for other in [
                s.lo().checked_add(&tiny).unwrap(),
                s.lo().checked_sub(&tiny).unwrap(),
                Rational::integer(i128::MAX),
                Rational::integer(i128::MIN),
                *s.hi(),
            ] {
                assert!(
                    !verify_reading(t, &q, &other, s.hi(), side)
                        .unwrap()
                        .is_empty(),
                    "{t} lo {other}"
                );
                if other != *s.hi() {
                    assert!(
                        !verify_reading(t, &q, s.lo(), &other, side)
                            .unwrap()
                            .is_empty(),
                        "{t} hi {other}"
                    );
                }
            }
            // A q moved inside its side's range keeps the reading true.
            let moved = if side == Side::Below {
                s.hi().checked_add(&Rational::ONE).unwrap()
            } else {
                q
            };
            assert!(verify_reading(t, &moved, s.lo(), s.hi(), s.against(&moved))
                .unwrap()
                .is_empty());
        }
    }

    #[test]
    fn each_reason_and_refusal_says_what_is_wrong() {
        // A false side is said of the values against q, in the side's own sense.
        let (lo, hi, half) = (r(9, 20), r(11, 20), r(1, 2));
        let reasons = |q: &Rational, side| verify_reading("0.5", q, &lo, &hi, side).unwrap();
        assert_eq!(
            reasons(&half, Side::Below),
            ["the values from 9/20 to 11/20 are not all below 1/2"]
        );
        assert_eq!(
            reasons(&half, Side::AtOrAbove),
            ["the values from 9/20 to 11/20 are not all at or above 1/2"]
        );
        assert_eq!(
            reasons(&Rational::ONE, Side::CannotTell),
            ["the values from 9/20 to 11/20 lie all below or all at or above 1"]
        );
        // A value with no decimal at its places is refused as that, even where the product on
        // the way would pass i128, and a count of one is in the singular.
        let third = Rational::new(1 << 100, 3i128.pow(60)).unwrap();
        let e = Shown::new(third, 10).unwrap_err().to_string();
        assert!(
            e.ends_with(&format!("{third} has no decimal of 10 places")),
            "{e}"
        );
        let e = Shown::new(r(1, 4), 1).unwrap_err().to_string();
        assert!(e.ends_with(": 1/4 has no decimal of 1 place"), "{e}");
        let e = Shown::new(Rational::integer(10i128.pow(36)), 0).unwrap_err();
        assert!(e.to_string().ends_with("has more than 36 digits"), "{e}");
    }

    #[test]
    fn the_checker_shares_nothing_with_the_method() {
        // The source as it is checked out, and with a carriage return before every line feed, as
        // a checkout on Windows writes it.
        let source = include_str!("num.rs");
        for text in [source.to_string(), source.replace('\n', "\r\n")] {
            let start = text.find("pub fn verify_reading").expect("the checker");
            let body = &text[start..start + text[start..].find("\n}").expect("its end") + 2];
            assert!(body.lines().count() <= 50, "{}", body.lines().count());
            for name in [
                "Shown", "against(", "around(", ".parse", "OP_SHOWN", ".round(",
            ] {
                assert!(!body.contains(name), "the checker names {name}");
            }
        }
    }
}

#[cfg(test)]
mod exp_tests {
    use super::*;
    use crate::ground::wide::{Edge, Rounding, WideRational};

    fn r(n: i128, d: i128) -> Rational {
        Rational::new(n, d).unwrap()
    }

    fn w(n: i128) -> WideInteger {
        WideInteger::new(n, MAX_LIMBS).unwrap()
    }

    fn refused_by(e: Error, by: &str) -> bool {
        matches!(e, Error::OutsideDomain { operation, .. } if operation == by)
    }

    // The worked vectors of the design: `x`, places, halvings, guard, terms, the ends where they
    // are short, and the bytes and digest of the text.
    /// `x`, places, halvings, guard, terms, the ends where they are short, and the bytes and the
    /// digest of the text.
    type Enclosure = (
        (i128, i128),
        u32,
        u32,
        u32,
        u32,
        &'static str,
        &'static str,
        usize,
        &'static str,
    );

    /// A name, `x`, `q`, the budget, the verdict, the evaluations, and the bytes and the digest.
    type Decision = (
        &'static str,
        (i128, i128),
        (i128, i128),
        u32,
        ExpVerdict,
        u32,
        usize,
        &'static str,
    );

    #[rustfmt::skip]
    const FIXED: [Enclosure; 25] = [
        ((0, 1), 0, 0, 0, 0, "1", "1", 64, "081e4ef26c69ad0d6bcfa62514f5d0f596018739341407ecad0cf5c201e55fe5"),
        ((0, 1), 8, 0, 0, 0, "256", "256", 68, "70057a1784d3b8092bfc21021e02d561e92b69b3bba76be84fc71f4aa6e88352"),
        ((1, 1), 0, 1, 36, 11, "2", "3", 66, "b8899fffa86af2dcf8114387f2f90db8c1502efb151c8bf40165fc8ff8f9886f"),
        ((1, 1), 8, 1, 36, 13, "695", "696", 70, "76f974067cb5bdefc02b13e818e983c85682aada198569fd41c1740571aea9d0"),
        ((1, 1), 64, 1, 36, 24, "50143449209799256682", "50143449209799256683", 105, "3d8472c703a3c64db86f01f14e41e52cbfe6714a5316a1bed2daff6300434a09"),
        ((-1, 1), 16, 1, 36, 15, "24109", "24110", 76, "04b73d4a5991fc18cd1c551c97df8d96dc28760a8340de94e0735dd164605b58"),
        ((-1, 1), 64, 1, 36, 24, "6786177901268885274", "6786177901268885275", 104, "c836341e8ed08df7bee4e30cb8aebf717004d72cc1bf5b6431a02e3580e959b5"),
        ((1, 2), 16, 0, 33, 14, "108050", "108051", 79, "dc946fc01f0d474bc1de8b710d155983694db7786a2ce165d2c6f50f7ca5dcf0"),
        ((-1, 2), 16, 0, 33, 14, "39749", "39750", 78, "a62e08750bd2a34c55188d9a464e19618e0eed0f00bf12f7c6ab0dfd36327efe"),
        ((2, 1), 16, 2, 39, 15, "484249", "484250", 77, "b982335ba4348af25f6e051856d274053bf9545d4681590dd4e6fd6c15ad5183"),
        ((10, 1), 16, 5, 57, 17, "1443526462", "1443526463", 86, "6637dead2acd8d721a9cda8075cd4c2e2e59fe11e6f0eca528f205ff6995c13e"),
        ((-10, 1), 64, 5, 57, 25, "837480885292947", "837480885292948", 97, "eca2d8e52bdb4ee4870a8309736ef51ad4cc946c2583ca62c50a0fbedf5d834f"),
        ((1, 3), 32, 0, 33, 16, "5994109723", "5994109724", 87, "f8d35e5c7b7b451e2208d9404a1b806a3cfbdb29b22070e8cb8271f9d425f966"),
        ((-7, 3), 32, 3, 42, 17, "416491430", "416491431", 86, "9efa85fbb64e294905bad4beb40dcc5df5f6a432e97032f29bc30fe2749335f8"),
        ((100, 1), 8, 8, 193, 39, "", "", 159, "4a21357065d26c06131c121ec4d24e1b094a93114e2307c3e17f52baa5f93723"),
        ((-100, 1), 160, 8, 193, 60, "54368", "54369", 80, "9b23a3bdd68327e38dcc2e4a9eb46550937a9c34b2a87b08532b693043c606ba"),
        ((1, 170141183460469231731687303715884105727), 64, 0, 33, 1, "18446744073709551616", "18446744073709551617", 144, "8a7b7ee29f2c0aae492a9be50ce088df180c26ca73f91a4e752f795987030d8a"),
        ((-1, 170141183460469231731687303715884105727), 64, 0, 33, 1, "18446744073709551615", "18446744073709551616", 145, "ecd592eecea1108a32d677c707acb7ed5b9355560ecbfdfbb0b0fe52d097afef"),
        ((1, 1099511627777), 40, 0, 33, 2, "1099511627776", "1099511627778", 104, "1d64af36488139037ffcf5fefb6388cab6342f498697a457ff3bccb7eae05265"),
        ((-1, 1099511627777), 40, 0, 33, 2, "1099511627774", "1099511627776", 105, "5877905684d12c370120252aefbef98f34eab7817d8a284ce7cf0597cef1c2e4"),
        ((4096, 1), 0, 13, 5969, 668, "", "", 3629, "c45a9a7977d6dcd950bec668ba76d65b3d73f0aa0adb7aacff3cf695b30d1c96"),
        ((-4096, 1), 64, 13, 5969, 674, "0", "1", 75, "ce65fad534f38171e66b3376bb3f6c526cfc1353c45122629a014337b6e74c18"),
        ((4096, 1), 64, 13, 5969, 674, "", "", 3670, "1ba1c8f8614c7391543114f5ff5b988a15f36586a02af97ba2434ff1035f5e22"),
        ((170141183460469231731687303715884105727, 41538374868278621028243970633760768), 64, 13, 5969, 674, "", "", 3741, "00b97e13dbb871d709b9e559473688ce14522df599530f94a5a3124e45214f9f"),
        ((-170141183460469231731687303715884105727, 41538374868278621028243970633760768), 64, 13, 5969, 674, "0", "1", 146, "5ca178046b19f9bd2d8d3611daccdb48d37fe28fd47b188a9ae02622b58db7d3"),
    ];

    #[rustfmt::skip]
    const DECISIONS: [Decision; 21] = [
        ("D1", (1, 1), (3, 1), 11, ExpVerdict::Below, 1, 137, "ee2db78df776307718053a22e4bdde355ae8e1760f465bf81f6a76a2f67675a9"),
        ("D2", (1, 1), (679570457, 250000000), 11, ExpVerdict::AtLeast, 1, 158, "f51ba6bf648cdbfbccac6d3391e0328f107fa6c5393a97c59a518c67f57b9d82"),
        ("D3", (1, 1), (2718281829, 1000000000), 11, ExpVerdict::Below, 1, 157, "01042d2486e1483a7e640615830f487f989ad79cacac8451417d1dff51ea96a7"),
        ("D4", (0, 1), (1, 1), 0, ExpVerdict::AtLeast, 0, 53, "5eb560ed86ea1eea77464bea36298a97c23fc399f0eea154e383cafcbfa7fc9c"),
        ("D5", (0, 1), (3, 2), 0, ExpVerdict::Below, 0, 52, "877367eaecf7fb0ec94355a1420a21e87d1ff23e22d8c1bb9f1275f3ece1aec5"),
        ("D6", (5, 1), (0, 1), 0, ExpVerdict::AtLeast, 0, 53, "f9bf9e71e8f6caf84e84ab85fa041c78dbc2259c965ec2a97edc41c72059bef1"),
        ("D7", (5, 1), (-7, 1), 0, ExpVerdict::AtLeast, 0, 54, "3209a44984450461436bd727a78e1f937f62f88b2202ca1dfd46767e3e4f362c"),
        ("D8", (1, 85070591730234615865843651857942052864), (85070591730234615865843651857942052865, 85070591730234615865843651857942052864), 11, ExpVerdict::AtLeast, 2, 293, "840ab836cdd7f6c3f7d3246811b095b25acf0c25d90051de09bcd1df1f0abd60"),
        ("D9", (1, 4611686018427387904), (42535295865117307942145197965825802241, 42535295865117307932921825928971026432), 11, ExpVerdict::AtLeast, 2, 274, "7c8aa32e53c71f0bd51cdd656a0061c7bad9e81962603ed6d3d390d5009148dc"),
        ("D10", (-100, 1), (1, 170141183460469231731687303715884105727), 11, ExpVerdict::Below, 2, 144, "84944fbd284ae7b43992f1bb1206c79f53a2160a4b994baad50f94f5790b6419"),
        ("D11", (88, 1), (170141183460469231731687303715884105727, 1), 11, ExpVerdict::Below, 1, 253, "b19725f6329f362719c227eaa8b45d0c57f5944c0292cad258b0e0ecfde1bdd4"),
        ("D12", (89, 1), (170141183460469231731687303715884105727, 1), 11, ExpVerdict::AtLeast, 1, 256, "02dcb5f5314e3345b294c1b647bea368239f6c29327c267a63683f360c37a99c"),
        ("D13", (-1, 1), (36787944117, 100000000000), 11, ExpVerdict::AtLeast, 1, 162, "f3066c79312d635f07367c9d0559ab5889ca22e7c3e2afdcf944bd1e5173b9a8"),
        ("D14", (-1, 1), (18393972059, 50000000000), 11, ExpVerdict::Below, 1, 158, "09d6d0358b0dbf4317fa7c54e29486361a61fe1c63d975dc10598dc38828d913"),
        ("D15", (4096, 1), (170141183460469231731687303715884105727, 1), 11, ExpVerdict::AtLeast, 1, 3743, "6ff1708d270e6294358808cee051acef98cd2f2db36c6eb6cc7b55e2ba0ba86c"),
        ("D16", (-4096, 1), (1, 170141183460469231731687303715884105727), 11, ExpVerdict::Below, 2, 148, "d02266ab9ae47a046a548bc35d8ea0c2a548442c9c100a444cebb745ed136ecc"),
        ("D17", (1, 50331648), (154019550987823383580677224005633, 154019547927729872281849439453184), 11, ExpVerdict::AtLeast, 3, 332, "9fd3e189200da1a378354ed693e2feaadbda65846d2ad5476e3916786a33a7be"),
        ("U1", (1, 1), (3, 1), 0, ExpVerdict::Undecided, 0, 54, "fd532a3fca449e64bf11e9d1a6cf8bd7a4a04bf06ddc1914c0193dae25f85812"),
        ("U2", (1, 85070591730234615865843651857942052864), (85070591730234615865843651857942052865, 85070591730234615865843651857942052864), 1, ExpVerdict::Undecided, 1, 255, "ec3d9ee6629ffd9d59e3a4420a0782dc9b39c02fd1dd7da20bcc9ffd108fb24c"),
        ("U3", (1, 50331648), (154019550987823383580677224005633, 154019547927729872281849439453184), 1, ExpVerdict::Undecided, 1, 215, "f8097118bc945d6d56bb1b994a7355742e02e6dadf50c927243b65f9498f2d5f"),
        ("U4", (1, 50331648), (154019550987823383580677224005633, 154019547927729872281849439453184), 2, ExpVerdict::Undecided, 2, 254, "41205752857452b60d869b15b4a18ae08eda7ad9a0633654e079240c13dd6acc"),
    ];

    fn small_fractions() -> Vec<Rational> {
        let mut xs: Vec<Rational> = (-6..=6)
            .flat_map(|a| (1..=4).map(move |b| r(a, b)))
            .collect();
        xs.sort();
        xs.dedup();
        xs
    }

    fn holds_enclosure(row: &Enclosure) {
        let &((n, d), p, k, g, t, lo, hi, bytes, digest) = row;
        let x = r(n, d);
        let e = exp_fixed(&x, p).unwrap();
        let shown = (e.x(), e.places(), e.halvings(), e.guard(), e.terms());
        assert_eq!(shown, (&x, p, k, g, t), "{x} at {p}");
        if !lo.is_empty() {
            assert_eq!(
                (e.lo().to_string(), e.hi().to_string()),
                (lo.into(), hi.into())
            );
        }
        assert_eq!(
            (e.bytes().len(), e.digest()),
            (bytes, digest.into()),
            "{x} at {p}"
        );
        let width = e.hi().checked_sub(e.lo()).unwrap();
        if x == Rational::ZERO {
            assert_eq!(width, w(0));
        } else {
            assert!(w(1) <= width && width <= w(2), "{x} at {p}");
        }
        assert_eq!((e.lo().budget(), e.hi().budget()), (MAX_LIMBS, MAX_LIMBS));
        assert!(verify_exp_fixed(&x, &e).unwrap().is_empty(), "{x} at {p}");
    }

    #[test]
    fn the_worked_enclosures_hold_to_the_byte() {
        FIXED.iter().for_each(holds_enclosure);
        let text = |n, p| exp_fixed(&r(n, 1), p).unwrap().text();
        let one = "num-exp-fixed\nx 0\nplaces 0\nlo 1\nhi 1\nhalvings 0\nguard 0\nterms 0\n";
        assert_eq!(text(0, 0), one);
        let small =
            "num-exp-fixed\nx -4096\nplaces 64\nlo 0\nhi 1\nhalvings 13\nguard 5969\nterms 674\n";
        assert_eq!(text(-4096, 64), small);
        let bits = |n, p| exp_fixed(&r(n, 1), p).unwrap().lo().bits();
        assert_eq!((bits(4096, 0), bits(4096, 64)), (5910, 5974));
        // Two units wide: the true value is 2^40 + 0.99999999999954…
        let e = exp_fixed(&r(1, (1 << 40) + 1), 40).unwrap();
        assert_eq!(e.hi().checked_sub(e.lo()).unwrap(), w(2));
        // Brent and Zimmermann, p. 134: the terms x^k/k! for x = −10, by t_j = x t_(j−1) / j.
        let mut terms = vec![Rational::ONE];
        for j in 1..10 {
            let next = terms[j - 1].checked_mul(&r(-10, j as i128)).unwrap();
            terms.push(next);
        }
        let shown: Vec<String> = terms.iter().map(ToString::to_string).collect();
        let book = [
            "1",
            "-10",
            "50",
            "-500/3",
            "1250/3",
            "-2500/3",
            "12500/9",
            "-125000/63",
            "156250/63",
            "-1562500/567",
        ];
        assert_eq!(shown, book);
        // The laws on small fractions.
        let xs = small_fractions();
        for p in [0u32, 1, 7, 24] {
            let ends: Vec<ExpFixed> = xs.iter().map(|x| exp_fixed(x, p).unwrap()).collect();
            let finer: Vec<ExpFixed> = xs.iter().map(|x| exp_fixed(x, p + 1).unwrap()).collect();
            let unit = power_of_two(2 * p).unwrap();
            for (i, (e, f)) in ends.iter().zip(&finer).enumerate() {
                // X4: refining keeps the value.
                assert!(e.lo().checked_add(e.lo()).unwrap() <= *f.hi());
                assert!(*f.lo() <= e.hi().checked_add(e.hi()).unwrap());
                // X5: exp(x) exp(−x) = 1, and the order of x.
                let j = xs
                    .iter()
                    .position(|y| *y == xs[i].checked_neg().unwrap())
                    .unwrap();
                assert!(e.lo().checked_mul(ends[j].lo()).unwrap() <= unit);
                assert!(unit <= e.hi().checked_mul(ends[j].hi()).unwrap());
                if let Some(next) = ends.get(i + 1) {
                    assert!(e.lo() <= next.hi());
                }
            }
        }
        // The ends as doubles: a caller's composition with the doubles of `ground::wide`,
        // outward, and not a method of the crate.
        let doubles = |x: Rational, p: u32| {
            let e = exp_fixed(&x, p).unwrap();
            let two_p = power_of_two(p).unwrap();
            let lo = WideRational::new(e.lo(), &two_p).unwrap();
            let hi = WideRational::new(e.hi(), &two_p).unwrap();
            (
                lo.to_f64(Rounding::Floor, Edge::Refuse).unwrap(),
                hi.to_f64(Rounding::Ceiling, Edge::Refuse).unwrap(),
            )
        };
        let (lo, hi) = doubles(Rational::ONE, 64);
        assert!(lo <= std::f64::consts::E && std::f64::consts::E <= hi && lo < hi);
        let (lo, hi) = doubles(r(-1, 1), 128);
        let inverse = 1.0 / std::f64::consts::E;
        assert!(lo <= hi && (hi - lo) <= f64::EPSILON * inverse && (lo - inverse).abs() < 1e-15);
    }

    #[test]
    fn the_worked_decisions_hold_to_the_byte() {
        for &(tag, (xn, xd), (qn, qd), budget, verdict, n, bytes, digest) in &DECISIONS {
            let (x, q) = (r(xn, xd), r(qn, qd));
            let end = match tag.starts_with('U') {
                true => BudgetEnd::Undecided,
                false => BudgetEnd::Refuse,
            };
            let d = exp_below(&x, &q, budget, end).unwrap();
            assert_eq!(
                (d.x(), d.q(), d.verdict(), d.evaluations()),
                (&x, &q, verdict, n),
                "{tag}"
            );
            assert_eq!(
                (d.bytes().len(), d.digest()),
                (bytes, digest.into()),
                "{tag}"
            );
            assert!(verify_exp_below(&x, &q, &d).unwrap().is_empty(), "{tag}");
            if end == BudgetEnd::Refuse {
                let other = exp_below(&x, &q, budget, BudgetEnd::Undecided).unwrap();
                assert_eq!(other, d, "{tag}");
            }
            if let Some(e) = d.enclosure() {
                assert_eq!(*e, exp_fixed(&x, 64 << (n - 1)).unwrap(), "{tag}");
                if verdict == ExpVerdict::Undecided {
                    let c = level(&q, e.places()).unwrap();
                    assert!(*e.lo() < c && c <= *e.hi(), "{tag}");
                }
            } else {
                assert_eq!(n, 0, "{tag}");
            }
        }
        let text = |x, q, b, end| exp_below(&x, &q, b, end).unwrap().text();
        let refuse = BudgetEnd::Refuse;
        let d1 = "num-exp-below\nx 1\nq 3\nverdict below\nevaluations 1\nplaces 64\n\
                  lo 50143449209799256682\nhi 50143449209799256683\nhalvings 1\nguard 36\nterms 24\n";
        assert_eq!(text(r(1, 1), r(3, 1), 11, refuse), d1);
        let d4 = "num-exp-below\nx 0\nq 1\nverdict at_least\nevaluations 0\n";
        assert_eq!(text(r(0, 1), r(1, 1), 0, refuse), d4);
        let d5 = "num-exp-below\nx 0\nq 3/2\nverdict below\nevaluations 0\n";
        assert_eq!(text(r(0, 1), r(3, 2), 0, refuse), d5);
        let u1 = "num-exp-below\nx 1\nq 3\nverdict undecided\nevaluations 0\n";
        assert_eq!(text(r(1, 1), r(3, 1), 0, BudgetEnd::Undecided), u1);
        let names = [
            ExpVerdict::Below,
            ExpVerdict::AtLeast,
            ExpVerdict::Undecided,
        ]
        .map(|v| v.name());
        assert_eq!(names, ["below", "at_least", "undecided"]);
        assert_eq!(BudgetEnd::default(), BudgetEnd::Refuse);
        // A spent budget is refused or left undecided, at each budget below the one that decides.
        let d8 = (r(1, 1 << 126), r((1 << 126) + 1, 1 << 126));
        let d9 = (r(1, 1 << 62), r((1 << 125) + (1 << 63) + 1, 1 << 125));
        let d17 = (
            r(1, 3 << 24),
            r(
                154019550987823383580677224005633,
                154019547927729872281849439453184,
            ),
        );
        let cases = [
            ((r(1, 1), r(3, 1)), 0..=0),
            (d8, 0..=1),
            (d9, 0..=1),
            (d17, 0..=2),
        ];
        for ((x, q), budgets) in cases {
            for b in budgets {
                let spent = exp_below(&x, &q, b, BudgetEnd::Refuse).unwrap_err();
                assert_eq!(spent, Error::BudgetSpent { budget: b });
                let d = exp_below(&x, &q, b, BudgetEnd::Undecided).unwrap();
                assert_eq!((d.verdict(), d.evaluations()), (ExpVerdict::Undecided, b));
                assert_eq!(
                    d.enclosure().map(ExpFixed::places),
                    (b > 0).then(|| 64 << (b - 1))
                );
                assert!(verify_exp_below(&x, &q, &d).unwrap().is_empty());
            }
            let full = exp_below(&x, &q, MAX_EXP_EVALUATIONS, BudgetEnd::Refuse).unwrap();
            assert_ne!(full.verdict(), ExpVerdict::Undecided);
        }
        let xs = small_fractions();
        // Both ends of the budget agree wherever the refusing one answers.
        let qs = [
            r(1, 2),
            r(1, 1),
            r(2, 1),
            r(5, 2),
            r(3, 1),
            r(1, 3),
            r(-1, 2),
        ];
        for x in &xs {
            for q in &qs {
                for b in 0..=2 {
                    let open = exp_below(x, q, b, BudgetEnd::Undecided).unwrap();
                    assert!(verify_exp_below(x, q, &open).unwrap().is_empty());
                    match exp_below(x, q, b, BudgetEnd::Refuse) {
                        Ok(d) => assert_eq!(d, open),
                        Err(e) => {
                            assert_eq!(e, Error::BudgetSpent { budget: b });
                            assert_eq!(open.verdict(), ExpVerdict::Undecided);
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn every_refusal_by_its_variant_and_operation() {
        let (one, big) = (Rational::ONE, r(4097, 1));
        for p in [MAX_EXP_PLACES + 1, u32::MAX] {
            assert!(refused_by(exp_fixed(&one, p).unwrap_err(), OP_EXP));
        }
        let e = exp_fixed(&big, MAX_EXP_PLACES + 1).unwrap_err().to_string();
        assert!(e.contains("places"), "{e}");
        for x in [big, r(8193, 2), r(i128::MAX, 1), r(i128::MIN, 1)] {
            assert!(refused_by(exp_fixed(&x, 0).unwrap_err(), OP_EXP), "{x}");
        }
        // Accepted: the ends of the argument, and a numerator of i128::MIN within them.
        for x in [
            r(4096, 1),
            r(-4096, 1),
            r(i128::MIN + 1, i128::MAX),
            r(i128::MIN, i128::MAX),
        ] {
            let e = exp_fixed(&x, 64).unwrap();
            assert!(verify_exp_fixed(&x, &e).unwrap().is_empty(), "{x}");
        }
        assert_eq!(r(i128::MIN + 1, i128::MAX), r(-1, 1));
        let new = |x, p, lo, hi, k, g, d| ExpFixed::new(x, p, w(lo), w(hi), k, g, d);
        let bad = [
            new(one, MAX_EXP_PLACES + 1, 0, 1, 0, 33, 1),
            new(big, 0, 0, 1, 0, 33, 1),
            new(one, 0, -1, 1, 1, 36, 11),
            new(one, 0, 3, 2, 1, 36, 11),
            new(one, 0, 2, 3, 17, 36, 11),
            new(one, 0, 2, 3, 1, MAX_EXP_PLACES / 2 + 1, 11),
            new(Rational::ZERO, 0, 1, 1, 0, 0, 1),
            new(one, 0, 2, 3, 1, 0, 0),
            new(one, 0, 2, 3, 1, 0, 3),
        ];
        for e in bad {
            assert!(refused_by(e.unwrap_err(), OP_EXP));
        }
        assert!(new(one, 0, 2, 3, 1, 0, 2).is_ok());
        let q = r(3, 1);
        for (b, x) in [
            (MAX_EXP_EVALUATIONS + 1, one),
            (u32::MAX, one),
            (0, big),
            (12, big),
        ] {
            let e = exp_below(&x, &Rational::ZERO, b, BudgetEnd::Undecided).unwrap_err();
            assert!(refused_by(e.clone(), OP_BELOW), "{b} {x}");
            assert_eq!(e.to_string().contains("budget"), b > MAX_EXP_EVALUATIONS);
        }
        let at_64 = exp_fixed(&one, 64).unwrap();
        let below = |x, n, e: Option<ExpFixed>| ExpBelow::new(x, q, ExpVerdict::Below, n, e);
        let bad = [
            below(one, MAX_EXP_EVALUATIONS + 1, None),
            below(big, 0, None),
            below(one, 1, None),
            below(one, 0, Some(at_64.clone())),
            below(r(2, 1), 1, Some(at_64.clone())),
            below(one, 2, Some(at_64.clone())),
        ];
        for d in bad {
            assert!(refused_by(d.unwrap_err(), OP_BELOW));
        }
        // Not refusals: no places; q not above 0; x = 0; a budget of 0 where the answer is exact.
        assert!(exp_fixed(&r(-7, 3), 0).is_ok());
        for (x, q) in [
            (one, Rational::ZERO),
            (one, r(-7, 1)),
            (Rational::ZERO, r(1, 2)),
        ] {
            assert_eq!(
                exp_below(&x, &q, 0, BudgetEnd::Refuse)
                    .unwrap()
                    .evaluations(),
                0
            );
        }
        let q_min = exp_below(
            &big.checked_sub(&one).unwrap(),
            &r(i128::MIN, 1),
            0,
            BudgetEnd::Refuse,
        );
        assert_eq!(q_min.unwrap().verdict(), ExpVerdict::AtLeast);
    }

    #[test]
    fn forged_values_are_refused_and_loosened_ones_pass() {
        let xs = [
            r(1, 1),
            r(-1, 1),
            r(1, 3),
            r(-7, 3),
            r(10, 1),
            r(-10, 1),
            r(1, (1 << 40) + 1),
        ];
        for x in xs {
            for p in [0, 1, 16, 64] {
                let e = exp_fixed(&x, p).unwrap();
                let (k, g, d) = (e.halvings(), e.guard(), e.terms());
                let made = |lo: &WideInteger, hi: &WideInteger, k, p| {
                    ExpFixed::new(x, p, lo.clone(), hi.clone(), k, g, d).unwrap()
                };
                let (lo, hi) = (e.lo().clone(), e.hi().clone());
                let check = |v: &ExpFixed| verify_exp_fixed(&x, v).unwrap();
                assert_eq!(
                    check(&made(&lo.checked_add(&w(1)).unwrap(), &hi, k, p)).len(),
                    1
                );
                assert_eq!(
                    check(&made(&lo, &hi.checked_sub(&w(1)).unwrap(), k, p)).len(),
                    1
                );
                let looser = lo.checked_sub(&w(1)).unwrap().max(w(0));
                assert!(check(&made(&looser, &hi.checked_add(&w(1)).unwrap(), k, p)).is_empty());
                let other = x.checked_add(&Rational::ONE).unwrap();
                assert_eq!(verify_exp_fixed(&other, &e).unwrap().len(), 1);
                if k >= 1 {
                    assert_eq!(check(&made(&lo, &hi, k - 1, p)).len(), 1, "{x} {p}");
                }
                if lo >= w(1) {
                    assert!(!check(&made(&lo, &hi, k, p + 1)).is_empty(), "{x} {p}");
                }
            }
        }
        // exp(0) at 0 places is exactly 1: ends that do not hold it are refused.
        let zero = ExpFixed::new(Rational::ZERO, 0, w(2), w(2), 0, 0, 0).unwrap();
        assert_eq!(verify_exp_fixed(&Rational::ZERO, &zero).unwrap().len(), 1);
        // −12 at 0 places is [0, 1], and so at 1 place: the kept ends are true and pass.
        let x = r(-12, 1);
        let e = exp_fixed(&x, 0).unwrap();
        let kept = ExpFixed::new(x, 1, w(0), w(1), e.halvings(), e.guard(), e.terms()).unwrap();
        assert!(verify_exp_fixed(&x, &kept).unwrap().is_empty());
        // Decisions turned, each through the constructor.
        let check = |x: Rational, q: Rational, v, d: &ExpBelow| {
            let turned = ExpBelow::new(x, q, v, d.evaluations(), d.enclosure().cloned()).unwrap();
            verify_exp_below(&x, &q, &turned).unwrap().len()
        };
        let (one, three) = (Rational::ONE, r(3, 1));
        let d1 = exp_below(&one, &three, 11, BudgetEnd::Refuse).unwrap();
        assert_eq!(check(one, three, ExpVerdict::AtLeast, &d1), 1);
        assert_eq!(check(one, three, ExpVerdict::Undecided, &d1), 1);
        let (x8, q8) = (r(1, 1 << 126), r((1 << 126) + 1, 1 << 126));
        let u2 = exp_below(&x8, &q8, 1, BudgetEnd::Undecided).unwrap();
        assert_eq!(check(x8, q8, ExpVerdict::Below, &u2), 1);
        assert_eq!(check(x8, q8, ExpVerdict::AtLeast, &u2), 1);
        let d4 = exp_below(&Rational::ZERO, &one, 0, BudgetEnd::Refuse).unwrap();
        assert_eq!(check(Rational::ZERO, one, ExpVerdict::Below, &d4), 1);
        assert_eq!(check(Rational::ZERO, one, ExpVerdict::Undecided, &d4), 1);
        let u1 = exp_below(&one, &three, 0, BudgetEnd::Undecided).unwrap();
        assert_eq!(check(one, three, ExpVerdict::AtLeast, &u1), 1);
        assert_eq!(verify_exp_below(&r(2, 1), &three, &d1).unwrap().len(), 1);
        assert_eq!(verify_exp_below(&one, &r(4, 1), &d1).unwrap().len(), 1);
        // A decision whose ends carry the least budget that holds them is still checked.
        let e = u2.enclosure().unwrap();
        let narrow = |v: &WideInteger| v.with_budget(2).unwrap();
        let rebuilt = ExpFixed::new(
            x8,
            64,
            narrow(e.lo()),
            narrow(e.hi()),
            0,
            e.guard(),
            e.terms(),
        );
        let again =
            ExpBelow::new(x8, q8, ExpVerdict::Undecided, 1, Some(rebuilt.unwrap())).unwrap();
        assert!(verify_exp_below(&x8, &q8, &again).unwrap().is_empty());
    }

    #[test]
    fn the_checkers_share_nothing_with_the_methods() {
        // The source as it is checked out, and with a carriage return before every line feed.
        let source = include_str!("num.rs");
        let calls = |body: &str, name: &str| {
            body.match_indices(name).any(|(i, _)| {
                let before = body[..i].chars().next_back();
                !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
            })
        };
        for text in [source.to_string(), source.replace('\n', "\r\n")] {
            let body = |start: &str| {
                let at = text.find(start).expect(start);
                text[at..at + text[at..].find("\n}").expect("its end") + 2].to_string()
            };
            for (checker, most) in [
                ("pub fn verify_exp_fixed", 80),
                ("pub fn verify_exp_below", 45),
                ("fn proof_power", 20),
                ("fn proof_bounds", 20),
            ] {
                let b = body(checker);
                assert!(
                    b.lines().count() <= most,
                    "{checker}: {}",
                    b.lines().count()
                );
                for name in [
                    "exp_fixed(",
                    "exp_below(",
                    "power_of_two(",
                    "quotient(",
                    "parts(",
                    "level(",
                    "wide(",
                    "exp_argument(",
                ] {
                    assert!(!calls(&b, name), "{checker} calls {name}");
                }
            }
            for method in [
                "pub fn exp_fixed",
                "pub fn exp_below",
                "fn power_of_two",
                "fn quotient",
                "fn parts",
                "fn level",
            ] {
                let b = body(method);
                for name in ["proof_", "verify_exp"] {
                    assert!(!b.contains(name), "{method} names {name}");
                }
            }
        }
    }
}
